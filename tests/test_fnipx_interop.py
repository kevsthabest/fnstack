#!/usr/bin/env python3
"""Real-binary Unicorn interop test: FNIPX.COM over FNSTACK.COM / FNUPPER.COM.

Loads the real compiled FNSTACK.COM (low, 0x2000) or FNUPPER.COM (UMB, 0xD000
with conventional 191-paragraph I/O bridge at 0x1200) and the real compiled
FNIPX.COM (0x4000) into disjoint 16-bit Unicorn segments and runs the full
DOSBox IPXNET handshake, deferred ESR delivery, outbound send, concurrent v2
UDP+ICMP consumer, and ACK-timeout failure cleanup.
"""
import argparse
import os
from collections import deque
from pathlib import Path
from struct import pack, unpack

from unicorn import Uc, UC_ARCH_X86, UC_MODE_16, UC_HOOK_INTR
from unicorn import x86_const as x

BRIDGE_SEG = 0x1200
LOW_SEG = 0x2000
UMB_SEG = 0xD000
SDA_SEG = 0x3800
SDA_OFF = 0x0100
FNIPX_SEG = 0x4000
STACK_SEG = 0x5000
GAME_SEG = 0x6000
SENTINEL_SEG = 0x7000
SENTINEL_OFF = 0x0100

STUB_SEG = 0x0700
PKT_SEG = 0x0800

MAC = bytes.fromhex("020000000002")
PEER_MAC = bytes.fromhex("020000000001")
LOCAL_IP = bytes([192, 0, 2, 2])
SERVER_IP = bytes([192, 0, 2, 1])
OTHER_PEER_IP = bytes([192, 0, 2, 99])
LOCAL_PORT = 8025
SERVER_PORT = 213
GAME_SOCKET = 0x869B
GAME_SOCKET_WIRE = pack(">H", GAME_SOCKET)
OUR_NODE = LOCAL_IP + pack(">H", LOCAL_PORT)
OTHER_NODE = OTHER_PEER_IP + pack(">H", LOCAL_PORT)


def lin(seg, off):
    return (seg << 4) + off


def ck(b):
    if len(b) % 2:
        b += b"\0"
    s = sum(unpack("!%dH" % (len(b) // 2), b))
    while s >> 16:
        s = (s & 65535) + (s >> 16)
    return s ^ 65535


def arp_reply(sha, spa, tha, tpa):
    body = pack("!HHBBH", 1, 0x0800, 6, 4, 2) + sha + spa + tha + tpa
    return (tha + sha + b"\x08\x06" + body).ljust(60, b"\0")


def ip_pkt(src_mac, dst_mac, src_ip, dst_ip, proto, l4):
    ip_hdr = pack("!BBHHHBBH", 0x45, 0, 20 + len(l4), 0, 0, 64, proto, 0) + src_ip + dst_ip
    ip_hdr = ip_hdr[:10] + pack("!H", ck(ip_hdr)) + ip_hdr[12:]
    if proto in (6, 17):
        pos = 16 if proto == 6 else 6
        l4 = l4[:pos] + b"\0\0" + l4[pos + 2 :]
        c = ck(src_ip + dst_ip + pack("!HH", proto, len(l4)) + l4)
        if proto == 17 and c == 0:
            c = 0xFFFF
        l4 = l4[:pos] + pack("!H", c) + l4[pos + 2 :]
    elif proto == 1:
        l4 = l4[:2] + b"\0\0" + l4[4:]
        l4 = l4[:2] + pack("!H", ck(l4)) + l4[4:]
    return (dst_mac + src_mac + b"\x08\x00" + ip_hdr + l4).ljust(60, b"\0")


def udp_pkt(src_mac, dst_mac, src_ip, dst_ip, sport, dport, data):
    return ip_pkt(src_mac, dst_mac, src_ip, dst_ip, 17, pack("!HHHH", sport, dport, 8 + len(data), 0) + data)


def icmp_pkt(src_mac, dst_mac, src_ip, dst_ip, itype, code, ident, seq, data):
    return ip_pkt(src_mac, dst_mac, src_ip, dst_ip, 1, pack("!BBHHH", itype, code, 0, ident, seq) + data)


def ipx_pkt(dest_net, dest_node, dest_sock, src_net, src_node, src_sock, payload=b"", ptype=0):
    total = 30 + len(payload)
    hdr = pack(">HHBB", 0xFFFF, total, 0, ptype)
    hdr += dest_net + dest_node + pack(">H", dest_sock)
    hdr += src_net + src_node + pack(">H", src_sock)
    return hdr + payload


class InteropEmu:
    def __init__(self, stack_image, fnipx_image, upper=False, suppress_ack=False):
        self.u = Uc(UC_ARCH_X86, UC_MODE_16)
        self.u.mem_map(0, 0x100000)
        self.upper = upper
        self.stack_seg = UMB_SEG if upper else LOW_SEG
        self.suppress_ack = suppress_ack
        self.strategy = 0x80
        self.allocated_bridge = False
        self.pkt_handles = []
        self.callback_seg = None
        self.receiver = None
        self.tick = 100
        self.stdout = bytearray()
        self.out = []
        self.udp_sent = []
        self.rx_queue = deque()
        self.exit_code = None
        self.tsr_paras = None
        self.pause_on_pump = False
        self.paused_for_rx = False
        self.clock_step = 0
        self.arp_answered = False
        self.reg_packets = []
        self.fnstack_mux = None
        self.fnstack_idle = None
        self.fnstack_tick = None

        self.u.mem_write(0x46C, pack("<I", self.tick))
        self.u.mem_write(lin(PKT_SEG, 3), b"PKT DRVR")
        # Default IRET stubs for chained IVT vectors
        for vec, off in ((0x2F, 0x00), (0x28, 0x10), (0x1C, 0x20), (0x20, 0x30), (0x21, 0x40)):
            self.u.mem_write(lin(STUB_SEG, off), b"\xcf")
            self._set_vec(vec, STUB_SEG, off)
        self._set_vec(0x60, PKT_SEG, 0x00)
        # Mock DOS SDA with current PSP = GAME_SEG
        self.u.mem_write(lin(SDA_SEG, SDA_OFF + 0x10), pack("<H", GAME_SEG))
        # Sentinel HLT/NOP target is never executed; emu_start stops on address match.
        self.u.mem_write(lin(SENTINEL_SEG, SENTINEL_OFF), b"\xf4")
        self.u.hook_add(UC_HOOK_INTR, self._intr)

        self.fnipx_bytes = Path(fnipx_image).read_bytes()
        self._install_fnstack(Path(stack_image).read_bytes())

    def reg(self, name, val=None):
        i = getattr(x, "UC_X86_REG_" + name)
        if val is None:
            return self.u.reg_read(i)
        self.u.reg_write(i, val)

    def ptr(self, seg, off):
        return self.reg(seg) * 16 + self.reg(off)

    def _get_vec(self, vec):
        return unpack("<HH", self.u.mem_read(vec * 4, 4))

    def _set_vec(self, vec, seg, off):
        self.u.mem_write(vec * 4, pack("<HH", off, seg))

    def _push_int_frame_and_jump(self, seg, off):
        frame = pack("<HHH", self.reg("IP"), self.reg("CS"), self.reg("EFLAGS") & 0xFFFF)
        sp = (self.reg("SP") - 6) & 0xFFFF
        self.reg("SP", sp)
        self.u.mem_write(lin(self.reg("SS"), sp), frame)
        self.reg("CS", seg)
        self.reg("IP", off)
        self.reg("EFLAGS", self.reg("EFLAGS") & ~0x200)

    def _advance_tick(self, delta=1):
        self.tick = (self.tick + delta) % 0x1800B0
        self.u.mem_write(0x46C, pack("<I", self.tick))

    def _on_tx_frame(self, f):
        self.out.append(f)
        # Simulated LAN peer + DOSBox IPXNET server
        if f[12:14] == b"\x08\x06" and f[20:22] == b"\x00\x01" and f[38:42] == SERVER_IP:
            self.rx_queue.append(arp_reply(PEER_MAC, SERVER_IP, MAC, LOCAL_IP))
        elif f[12:14] == b"\x08\x00" and f[23] == 17:
            sport, dport, ulen = unpack("!HHH", f[34:40])
            payload = f[42 : 42 + ulen - 8]
            dst_ip = f[30:34]
            self.udp_sent.append((dst_ip, sport, dport, payload))
            if dst_ip == SERVER_IP and dport == SERVER_PORT and len(payload) == 30:
                dest_sock = unpack(">H", payload[16:18])[0]
                dest_host = payload[10:14]
                if dest_sock == 2 and dest_host == b"\x00\x00\x00\x00":
                    self.reg_packets.append(payload)
                    if not self.suppress_ack:
                        ack = ipx_pkt(
                            b"\x00\x00\x00\x00",
                            OUR_NODE,
                            2,
                            b"\x00\x00\x00\x00",
                            SERVER_IP + pack(">H", SERVER_PORT),
                            2,
                        )
                        self.rx_queue.append(udp_pkt(PEER_MAC, MAC, SERVER_IP, LOCAL_IP, SERVER_PORT, sport, ack))
        elif f[12:14] == b"\x08\x00" and f[23] == 1 and f[34] == 8 and f[30:34] == SERVER_IP:
            ident, seq = unpack("!HH", f[38:42])
            n = unpack("!H", f[16:18])[0] - 28
            self.rx_queue.append(icmp_pkt(PEER_MAC, MAC, SERVER_IP, LOCAL_IP, 0, 0, ident, seq, f[42 : 42 + n]))

    def _intr(self, u, n, _):
        a = self.reg("AX")
        if n == 0x21:
            if a == 0x5800:
                self.reg("AX", self.strategy)
                self.reg("EFLAGS", self.reg("EFLAGS") & ~1)
            elif a == 0x5801:
                self.strategy = self.reg("BX")
                self.reg("EFLAGS", self.reg("EFLAGS") & ~1)
            elif a >> 8 == 0x48:
                assert self.reg("BX") == 191, self.reg("BX")
                self.allocated_bridge = True
                self.reg("AX", BRIDGE_SEG)
                self.reg("EFLAGS", self.reg("EFLAGS") & ~1)
            elif a >> 8 == 0x49:
                self.reg("EFLAGS", self.reg("EFLAGS") & ~1)
            elif a == 0x5D06:
                self.reg("DS", SDA_SEG)
                self.reg("SI", SDA_OFF)
                self.reg("EFLAGS", self.reg("EFLAGS") & ~1)
            elif a >> 8 == 0x35:
                vec = a & 0xFF
                off, seg = self._get_vec(vec)
                self.reg("ES", seg)
                self.reg("BX", off)
            elif a >> 8 == 0x25:
                vec = a & 0xFF
                self._set_vec(vec, self.reg("DS"), self.reg("DX"))
            elif a >> 8 == 0x09:
                self.stdout += bytes(u.mem_read(self.ptr("DS", "DX"), 200)).split(b"$", 1)[0]
            elif a >> 8 == 0x31:
                self.tsr_paras = self.reg("DX")
                u.emu_stop()
            elif a >> 8 == 0x4C:
                self.exit_code = a & 0xFF
                u.emu_stop()
            else:
                raise AssertionError(f"unexpected INT 21h AX={a:#x}")
        elif n == 0x2F:
            if self.clock_step and a in (0xD7F1, 0xD7F2):
                self._advance_tick(self.clock_step)
            off, seg = self._get_vec(0x2F)
            self._push_int_frame_and_jump(seg, off)
            if self.pause_on_pump and a in (0xD7F1, 0xD7F2) and self.rx_queue:
                self.paused_for_rx = True
                u.emu_stop()
        elif n == 0x7A:
            off, seg = self._get_vec(0x7A)
            self._push_int_frame_and_jump(seg, off)
        elif n == 0x28:
            if self.clock_step:
                self._advance_tick(self.clock_step)
            off, seg = self._get_vec(0x28)
            self._push_int_frame_and_jump(seg, off)
        elif n == 0x1C:
            off, seg = self._get_vec(0x1C)
            self._push_int_frame_and_jump(seg, off)
        elif n == 0x60:
            self.reg("EFLAGS", self.reg("EFLAGS") & ~1)
            if a == 0x201:
                self.callback_seg = self.reg("ES")
                self.receiver = self.reg("DI")
                if self.upper:
                    assert self.callback_seg < 0xA000, f"ATHPKT callback in UMB: {self.callback_seg:#x}"
                self.pkt_handles.append(len(self.pkt_handles) + 1)
                self.reg("AX", self.pkt_handles[-1])
            elif a == 0x600:
                if self.upper:
                    assert self.reg("ES") < 0xA000, f"ATHPKT MAC buf in UMB: {self.reg('ES'):#x}"
                u.mem_write(self.ptr("ES", "DI"), MAC)
            elif a == 0x400:
                if self.upper:
                    assert self.reg("DS") < 0xA000, f"ATHPKT TX buf in UMB: {self.reg('DS'):#x}"
                self._on_tx_frame(bytes(u.mem_read(self.ptr("DS", "SI"), self.reg("CX"))))
            elif a == 0x300:
                self.pkt_handles.pop()
            else:
                raise AssertionError(f"unexpected INT 60h AX={a:#x}")
        else:
            raise AssertionError(f"unexpected INT {n:#x}")

    def _install_fnstack(self, image):
        self.u.mem_write(lin(self.stack_seg, 0x100), image)
        self.u.mem_write(lin(self.stack_seg, 2), pack("<H", self.stack_seg + 0x1000))
        if self.upper:
            self.u.mem_write(lin(self.stack_seg, 0x2C), pack("<H", 0x1100))
        self.u.mem_write(lin(self.stack_seg, 0x80), b"\x00\r")
        for n in ("CS", "DS", "ES", "SS"):
            self.reg(n, self.stack_seg)
        self.reg("ESP", 0xFFFE)
        self.reg("EFLAGS", 0x0202)
        self.u.emu_start(lin(self.stack_seg, 0x100), 0, count=200000)
        assert self.exit_code is None and self.tsr_paras is not None, f"FNSTACK install failed: {self.stdout!r}"
        if self.upper:
            assert self.allocated_bridge
        self.fnstack_mux = self._get_vec(0x2F)
        self.fnstack_idle = self._get_vec(0x28)
        self.fnstack_tick = self._get_vec(0x1C)
        self.tsr_paras = None

    def _run_with_rx_pump(self, start_seg, start_ip, stop_addr, max_loops=2000, count_per_slice=5000000):
        self.pause_on_pump = True
        self.clock_step = 1
        self.paused_for_rx = False
        self.reg("CS", start_seg)
        self.u.emu_start(lin(start_seg, start_ip), stop_addr, count=count_per_slice)
        for _ in range(max_loops):
            if not self.paused_for_rx:
                break
            self.paused_for_rx = False
            pkt = self.rx_queue.popleft()
            saved = self.u.context_save()
            self.inject(pkt)
            self.u.context_restore(saved)
            self.u.emu_start(lin(self.reg("CS"), self.reg("IP")), stop_addr, count=count_per_slice)
        assert not self.paused_for_rx, "timed out pumping RX during interop run"
        self.pause_on_pump = False
        self.clock_step = 0

    def install_fnipx(self, tail=b" 192.0.2.1"):
        self.stdout.clear()
        self.exit_code = None
        self.tsr_paras = None
        self.u.mem_write(lin(FNIPX_SEG, 0x100), self.fnipx_bytes)
        self.u.mem_write(lin(FNIPX_SEG, 0x80), bytes([len(tail)]) + tail + b"\r")
        for n in ("CS", "DS", "ES", "SS"):
            self.reg(n, FNIPX_SEG)
        self.reg("ESP", 0xFFFE)
        self.reg("EFLAGS", 0x0202)
        self._run_with_rx_pump(FNIPX_SEG, 0x100, 0)
        return self.exit_code, self.tsr_paras, bytes(self.stdout)

    def invoke(self, seg, off, ax=0, bx=0, cx=0, dx=0, si=0x100, di=0, ds=GAME_SEG, es=GAME_SEG, interrupt=True, flags=0x0202):
        self.reg("CS", seg)
        self.reg("SS", STACK_SEG)
        self.reg("DS", ds)
        self.reg("ES", es)
        self.reg("AX", ax)
        self.reg("BX", bx)
        self.reg("CX", cx)
        self.reg("DX", dx)
        self.reg("SI", si)
        self.reg("DI", di)
        self.reg("EFLAGS", flags)
        frame = pack("<HH", SENTINEL_OFF, SENTINEL_SEG) + (pack("<H", flags) if interrupt else b"")
        sp = 0x0100 - len(frame)
        self.reg("ESP", sp)
        self.u.mem_write(lin(STACK_SEG, sp), frame)
        self.u.emu_start(lin(seg, off), lin(SENTINEL_SEG, SENTINEL_OFF), count=5000000)
        assert self.reg("SS") == STACK_SEG and self.reg("SP") == 0x0100, (hex(self.reg("SS")), hex(self.reg("SP")))
        return self.reg("AX")

    def inject(self, f):
        self.invoke(self.callback_seg, self.receiver, ax=0, bx=1, cx=len(f), ds=0x6300, interrupt=False)
        es_val = self.reg("ES")
        di_val = self.reg("DI")
        addr = lin(es_val, di_val)
        assert addr != 0, "RX ring full"
        self.u.mem_write(addr, f)
        self.invoke(self.callback_seg, self.receiver, ax=1, bx=1, cx=len(f), ds=es_val, si=di_val, interrupt=False)

    def int2f(self, ax, bx=0, cx=0, si=0x100, ds=GAME_SEG):
        off, seg = self._get_vec(0x2F)
        return self.invoke(seg, off, ax=ax, bx=bx, cx=cx, si=si, ds=ds, interrupt=True)

    def int7a(self, bx, ax=0, dx=0, si=0, es=GAME_SEG):
        off, seg = self._get_vec(0x7A)
        return self.invoke(seg, off, ax=ax, bx=bx, dx=dx, si=si, ds=GAME_SEG, es=es, interrupt=True)

    def int1c_tick(self):
        self._advance_tick(1)
        off, seg = self._get_vec(0x1C)
        self.invoke(seg, off, interrupt=True)

    def idle_pump(self):
        off, seg = self._get_vec(0x28)
        self.invoke(seg, off, interrupt=True)

    def poll(self):
        off, seg = self.fnstack_mux
        return self.invoke(seg, off, ax=0xD7F1, interrupt=True)


def run_interop_suite(stack_image, fnipx_image, upper):
    label = "FNUPPER.COM (UMB)" if upper else "FNSTACK.COM (low)"
    e = InteropEmu(stack_image, fnipx_image, upper=upper)

    # 1. Install real FNIPX.COM -> ARP + 30-byte IPXNET registration + ACK adoption
    exit_code, tsr_paras, out = e.install_fnipx(b" 192.0.2.1")
    assert exit_code is None and tsr_paras is not None, (label, exit_code, out)
    assert len(e.reg_packets) == 1, f"{label}: expected 1 reg packet, got {len(e.reg_packets)}"
    assert e.int2f(0xD704) == 0 and (e.reg("BX") & 1) == 1, f"{label}: consumer 1 not registered"

    # 2. INT 2Fh AX=7A00h detection and INT 7Ah BX=0009h local address
    assert (e.int2f(0x7A00) & 0xFF) == 0xFF
    assert e.reg("ES") == FNIPX_SEG
    e.int7a(0x0009, si=0x3000)
    local_addr = bytes(e.u.mem_read(lin(GAME_SEG, 0x3000), 10))
    assert local_addr == b"\x00\x00\x00\x00" + OUR_NODE, (label, local_addr.hex())

    # 3. Open socket 0x869B (wire order 0x9B86 in DX), post Listen ECB with ESR stub
    assert (e.int7a(0x0000, dx=0x9B86) & 0xFF) == 0
    # Real-mode ESR stub at GAME_SEG:0x2000: push ds; push cs; pop ds; inc byte [0x2010]; pop ds; retf
    e.u.mem_write(lin(GAME_SEG, 0x2000), bytes.fromhex("1E 0E 1F FE 06 10 20 1F CB"))
    e.u.mem_write(lin(GAME_SEG, 0x2010), b"\x00")
    ecb = bytearray(42)
    pack_esr = pack("<HH", 0x2000, GAME_SEG)
    ecb[4:8] = pack_esr
    ecb[8] = 0xFF
    ecb[10:12] = GAME_SOCKET_WIRE
    ecb[34:36] = pack("<H", 1)
    ecb[36:42] = pack("<HHH", 0x2200, GAME_SEG, 128)
    e.u.mem_write(lin(GAME_SEG, 0x2100), bytes(ecb))
    assert (e.int7a(0x0004, si=0x2100, es=GAME_SEG) & 0xFF) == 0

    inbound_ipx = ipx_pkt(b"\x00\x00\x00\x00", OUR_NODE, GAME_SOCKET, b"\x00\x00\x00\x00", OTHER_NODE, GAME_SOCKET, b"DOOM-TIC-42!")
    e.inject(udp_pkt(PEER_MAC, MAC, SERVER_IP, LOCAL_IP, SERVER_PORT, LOCAL_PORT, inbound_ipx))
    e.int1c_tick()
    # In case RX waited behind idle, also check after idle_pump
    if e.u.mem_read(lin(GAME_SEG, 0x2010), 1) != b"\x01":
        e.idle_pump()
    done_ecb = bytes(e.u.mem_read(lin(GAME_SEG, 0x2100), 36))
    esr_count = bytes(e.u.mem_read(lin(GAME_SEG, 0x2010), 1))[0]
    rx_data = bytes(e.u.mem_read(lin(GAME_SEG, 0x2200), 30 + 12))
    assert done_ecb[8] == 0 and done_ecb[9] == 0, (label, done_ecb[8:10].hex())
    assert esr_count == 1, f"{label}: ESR did not fire (count={esr_count})"
    assert rx_data[30:] == b"DOOM-TIC-42!", (label, rx_data)

    # 4. Send ECB to peer 192.0.2.99:8025 -> verify patched src_node and payload
    out_hdr = ipx_pkt(b"\x00\x00\x00\x00", OTHER_NODE, GAME_SOCKET, b"\x00\x00\x00\x00", b"\x00" * 6, GAME_SOCKET, b"")
    e.u.mem_write(lin(GAME_SEG, 0x2400), out_hdr)
    e.u.mem_write(lin(GAME_SEG, 0x2500), b"HI-PEER")
    secb = bytearray(48)
    secb[8] = 0xFF
    secb[10:12] = GAME_SOCKET_WIRE
    secb[28:34] = OTHER_NODE
    secb[34:36] = pack("<H", 2)
    secb[36:42] = pack("<HHH", 0x2400, GAME_SEG, 30)
    secb[42:48] = pack("<HHH", 0x2500, GAME_SEG, 7)
    e.u.mem_write(lin(GAME_SEG, 0x2300), bytes(secb))
    before = len(e.udp_sent)
    assert (e.int7a(0x0003, si=0x2300, es=GAME_SEG) & 0xFF) == 0
    assert len(e.udp_sent) == before + 1
    dst_ip, sport, dport, sent_ipx = e.udp_sent[-1]
    assert (dst_ip, sport, dport) == (SERVER_IP, LOCAL_PORT, SERVER_PORT)
    assert sent_ipx[22:28] == OUR_NODE and sent_ipx[30:] == b"HI-PEER", sent_ipx.hex()

    # 5. Concurrent v2 dynamic consumer (token 3) opens UDP socket + sends/receives ICMP ping
    assert e.int2f(0xD702, cx=0) == 0
    tok = e.reg("BX")
    assert tok == 3, tok
    e.u.mem_write(lin(GAME_SEG, 0x100), pack("<HHHH4sHHHHI", 24, 0, 0, 0, b"\0\0\0\0", 0x600, GAME_SEG, 64, 0, 0))
    assert e.int2f(0xD710, bx=tok, si=0x100) == 0
    uh = e.reg("CX")
    e.u.mem_write(lin(GAME_SEG, 0x600), b"PING-COEXIST")
    e.u.mem_write(lin(GAME_SEG, 0x100), pack("<HHHH4sHHHHI", 24, 18, 0x55AA, 1, SERVER_IP, 0x600, GAME_SEG, 12, 0, 0))
    assert e.int2f(0xD730, bx=tok, cx=0, si=0x100) == 0
    assert len(e.rx_queue) == 1, f"expected ICMP Echo Reply queued, got {len(e.rx_queue)}"
    e.inject(e.rx_queue.popleft())
    e.poll()
    e.u.mem_write(lin(GAME_SEG, 0x100), pack("<HHHH4sHHHHI", 24, 18, 0, 0, b"\0\0\0\0", 0x700, GAME_SEG, 64, 0, 0))
    assert e.int2f(0xD731, bx=tok, cx=0, si=0x100) == 0
    reply_hdr = bytes(e.u.mem_read(lin(GAME_SEG, 0x100), 20))
    rid, rseq = unpack("<HH", reply_hdr[4:8])
    rsrc = reply_hdr[8:12]
    rlen = unpack("<H", reply_hdr[18:20])[0]
    assert (rid, rseq, rsrc, rlen) == (0x55AA, 1, SERVER_IP, 12)
    assert bytes(e.u.mem_read(lin(GAME_SEG, 0x700), 12)) == b"PING-COEXIST"
    assert e.int2f(0xD711, bx=tok, cx=uh) == 0
    assert e.int2f(0xD703, bx=tok) == 0
    assert e.int2f(0xD704) == 0 and (e.reg("BX") & 1) == 1

    # 6. Failure cleanup (suppressed IPXNET ACK): exits 1 and releases UDP socket + token
    ef = InteropEmu(stack_image, fnipx_image, upper=upper, suppress_ack=True)
    fcode, fparas, _ = ef.install_fnipx(b" 192.0.2.1")
    assert fcode == 1 and fparas is None, (label, fcode, fparas)
    assert ef.int2f(0xD704) == 0 and ef.reg("BX") == 0, f"{label}: leaked FNIPX token {ef.reg('BX'):#x}"
    print(f"PASS FNIPX interop on {label}: reg/7A00/0009/ESR/send/v2-coexist/cleanup")


def main():
    root = Path(__file__).resolve().parents[1]
    default_fnipx = os.environ.get("FNIPX_COM", str(root.parent / "fnipx" / "FNIPX.COM"))
    ap = argparse.ArgumentParser()
    ap.add_argument("--fnipx", default=default_fnipx)
    args = ap.parse_args()
    assert Path(args.fnipx).is_file(), f"FNIPX.COM not found: {args.fnipx}"
    run_interop_suite(root / "FNSTACK.COM", args.fnipx, upper=False)
    run_interop_suite(root / "FNUPPER.COM", args.fnipx, upper=True)


if __name__ == "__main__":
    main()
