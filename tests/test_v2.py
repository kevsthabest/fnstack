"""End-to-end Unicorn verification of FNSTACK v2.0 and real compiled .COM companion tools."""
import hashlib
from pathlib import Path
import sys
from struct import pack, unpack

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import configure as cfg_mod
from unicorn import Uc, UC_ARCH_X86, UC_MODE_16, UC_HOOK_INTR
from unicorn import x86_const as x

MAC = bytes.fromhex("020000000002")
PEER_MAC = bytes.fromhex("020000000001")
GW_MAC = bytes.fromhex("0200000000fe")
LOCAL_IP = bytes([192, 0, 2, 2])
PEER_IP = bytes([192, 0, 2, 1])
GW_IP = bytes([192, 0, 2, 254])


def ck(b):
    if len(b) % 2:
        b += b"\0"
    s = sum(unpack("!%dH" % (len(b) // 2), b))
    while s >> 16:
        s = (s & 65535) + (s >> 16)
    return s ^ 65535


def arp_pkt(op, sha, spa, tha, tpa):
    eth_dst = b"\xff" * 6 if op == 1 else tha
    body = pack("!HHBBH", 1, 0x0800, 6, 4, op) + sha + spa + tha + tpa
    return (eth_dst + sha + b"\x08\x06" + body).ljust(60, b"\0")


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


def tcp_pkt(src_mac, dst_mac, src_ip, dst_ip, sport, dport, seq, ack, flags, win=8192, opts=b"", data=b""):
    hlen = 20 + len(opts)
    hdr = pack("!HHIIBBHHH", sport, dport, seq & 0xFFFFFFFF, ack & 0xFFFFFFFF, (hlen // 4) << 4, flags, win, 0, 0)
    return ip_pkt(src_mac, dst_mac, src_ip, dst_ip, 6, hdr + opts + data)


def icmp_pkt(src_mac, dst_mac, src_ip, dst_ip, itype, code, ident, seq, data):
    return ip_pkt(src_mac, dst_mac, src_ip, dst_ip, 1, pack("!BBHHH", itype, code, 0, ident, seq) + data)


class DosEmu:
    def __init__(self, image="FNSTACK.COM", tail=b"", upper=False, fake_ath=False):
        self.u = Uc(UC_ARCH_X86, UC_MODE_16)
        self.u.mem_map(0, 0x100000)
        self.base = 0xD0000 if upper else 0x20000
        self.bridge = 0x1200
        self.strategy = 0x80
        self.allocated = False
        self.active = []
        self.out = []
        self.stdout = bytearray()
        self.files = {}
        self.open_fds = {}
        self.next_fd = 5
        self.exit_code = None
        self.mux = None
        self.mux_seg = None
        self.callback_seg = None
        self.receiver = None
        self.tick = 100
        self.u.mem_write(0x46C, pack("<I", self.tick))
        self.u.mem_write(0x8003, b"PKT DRVR")
        self.u.mem_write(0x7000, b"\xcf")
        self.u.mem_write(0x7010, b"\xcf")
        self.u.mem_write(0x7020, b"\xcf")
        self.u.hook_add(UC_HOOK_INTR, self._intr)
        self.launching = False
        self.step_on_pump = None
        self.clock_step = 0
        self.clock_div = 1
        self._pump_count = 0
        self.fake_ath = fake_ath
        if fake_ath:
            # Stand-in for ATH5K.JLM's demand-poll verb: counts calls
            # at stub+0x10, answers BX=575Ah, AX=0, CF clear, RETF.
            stub = bytes([0x2E, 0xFF, 0x06, 0x10, 0x00, 0xBB, 0x5A, 0x57, 0x31, 0xC0, 0xF8, 0xCB])
            self.u.mem_write(0x70000, stub)
            self.u.mem_write(0x70010, pack("<H", 0))
        self.u.mem_write(self.base + 256, Path(image).read_bytes())
        self.u.mem_write(self.base + 2, pack("<H", (self.base >> 4) + 0x1000))
        if upper:
            self.u.mem_write(self.base + 0x2C, pack("<H", 0x1100))
        self.u.mem_write(self.base + 128, bytes([len(tail)]) + tail + b"\r")
        for n in ("CS", "DS", "ES", "SS"):
            self.reg(n, self.base >> 4)
        self.reg("ESP", 0xFFFE)
        self.u.emu_start(self.base + 256, 0, count=200000)
        assert self.exit_code is None, f"TSR install failed: {self.stdout!r}"
        assert self.mux is not None

    def reg(self, name, val=None):
        i = getattr(x, "UC_X86_REG_" + name)
        if val is None:
            return self.u.reg_read(i)
        self.u.reg_write(i, val)

    def ptr(self, seg, off):
        return self.reg(seg) * 16 + self.reg(off)

    def _read_cstr(self, addr):
        return bytes(self.u.mem_read(addr, 64)).split(b"\0", 1)[0]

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
                assert self.reg("BX") == 191
                self.allocated = True
                self.reg("AX", self.bridge)
                self.reg("EFLAGS", self.reg("EFLAGS") & ~1)
            elif a >> 8 == 0x49:
                self.reg("EFLAGS", self.reg("EFLAGS") & ~1)
            elif a == 0x352F:
                self.reg("ES", self.mux_seg or 0x700)
                self.reg("BX", self.mux or 0)
            elif a == 0x252F:
                self.mux = self.reg("DX")
                self.mux_seg = self.reg("DS")
            elif a == 0x3528:
                self.reg("ES", 0x700)
                self.reg("BX", 0x10)
            elif a == 0x2528:
                self.idle = self.reg("DX")
            elif a == 0x351C:
                self.reg("ES", 0x700)
                self.reg("BX", 0x20)
            elif a == 0x251C:
                self.tick_vec = self.reg("DX")
            elif a == 0x3560:
                self.reg("ES", 0x800)
                self.reg("BX", 0)
            elif a >> 8 == 0x09:
                self.stdout += bytes(u.mem_read(self.ptr("DS", "DX"), 200)).split(b"$", 1)[0]
            elif a >> 8 == 0x3C:
                name = self._read_cstr(self.ptr("DS", "DX")).decode()
                fd = self.next_fd
                self.next_fd += 1
                self.files[name] = bytearray()
                self.open_fds[fd] = (name, 0)
                self.reg("AX", fd)
                self.reg("EFLAGS", self.reg("EFLAGS") & ~1)
            elif a == 0x3D00:
                name = self._read_cstr(self.ptr("DS", "DX")).decode()
                if name not in self.files:
                    self.reg("AX", 2)
                    self.reg("EFLAGS", self.reg("EFLAGS") | 1)
                else:
                    fd = self.next_fd
                    self.next_fd += 1
                    self.open_fds[fd] = (name, 0)
                    self.reg("AX", fd)
                    self.reg("EFLAGS", self.reg("EFLAGS") & ~1)
            elif a >> 8 == 0x3F:
                fd = self.reg("BX")
                cnt = self.reg("CX")
                name, pos = self.open_fds[fd]
                chunk = bytes(self.files[name][pos : pos + cnt])
                self.open_fds[fd] = (name, pos + len(chunk))
                u.mem_write(self.ptr("DS", "DX"), chunk)
                self.reg("AX", len(chunk))
                self.reg("EFLAGS", self.reg("EFLAGS") & ~1)
            elif a >> 8 == 0x40:
                fd = self.reg("BX")
                cnt = self.reg("CX")
                data = bytes(u.mem_read(self.ptr("DS", "DX"), cnt))
                if fd in (1, 2):
                    self.stdout += data
                else:
                    name, pos = self.open_fds[fd]
                    self.files[name][pos : pos + cnt] = data
                    self.open_fds[fd] = (name, pos + cnt)
                self.reg("AX", cnt)
                self.reg("EFLAGS", self.reg("EFLAGS") & ~1)
            elif a >> 8 == 0x3E:
                self.open_fds.pop(self.reg("BX"), None)
                self.reg("EFLAGS", self.reg("EFLAGS") & ~1)
            elif a >> 8 == 0x31:
                self.tsr_size = self.reg("DX") * 16
                u.emu_stop()
            elif a >> 8 == 0x4C:
                self.exit_code = a & 255
                u.emu_stop()
            else:
                raise AssertionError(f"unexpected INT 21h AX={a:#x}")
        elif n == 0x2F:
            if a == 0x1684:
                # API entry-point query (ATH5K.JLM, ID FD0Ah). A DOS
                # chain with no matching ID answers ES:DI = 0.
                self.reg("ES", 0x7000 if self.fake_ath else 0)
                self.reg("DI", 0)
                return
            if a == 0xD700 and self.mux is None:
                return
            if self.clock_step and a in (0xD7F1, 0xD7F2):
                # clock_div models hardware: the BIOS tick is wall
                # time, not per-pump, so a wait sees many stationary
                # attempts between ticks.
                self._pump_count += 1
                if self._pump_count % self.clock_div == 0:
                    self.tick = (self.tick + self.clock_step) % 0x1800B0
                    u.mem_write(0x46C, pack("<I", self.tick))
            frame = pack("<HHH", self.reg("IP"), self.reg("CS"), self.reg("FLAGS"))
            self.reg("SP", self.reg("SP") - 6)
            u.mem_write(self.ptr("SS", "SP"), frame)
            self.reg("CS", self.mux_seg)
            self.reg("IP", self.mux)
            self.reg("EFLAGS", self.reg("EFLAGS") & ~0x200)
            if self.launching and a in (0xD7F1, 0xD7F2) and self.step_on_pump:
                u.emu_stop()
        elif n == 0x60:
            self.reg("EFLAGS", self.reg("EFLAGS") & ~1)
            if a == 0x201:
                self.callback_seg = self.reg("ES")
                self.receiver = self.reg("DI")
                self.active.append(len(self.active) + 1)
                self.reg("AX", self.active[-1])
            elif a == 0x600:
                u.mem_write(self.ptr("ES", "DI"), MAC)
            elif a == 0x400:
                self.out.append(bytes(u.mem_read(self.ptr("DS", "SI"), self.reg("CX"))))
            elif a == 0x300:
                self.active.pop()
            else:
                raise AssertionError(f"unexpected INT 60h AX={a:#x}")
        else:
            raise AssertionError(f"unexpected INT {n:#x}")

    def invoke(self, addr, ax, interrupt=True, segment=None, flags=0x0202):
        self.reg("CS", segment if segment is not None else self.base >> 4)
        self.reg("SS", 0x5000)
        self.reg("AX", ax)
        frame = pack("<HH", 0x100, 0x6000) + (pack("<H", flags) if interrupt else b"")
        self.reg("ESP", 0x0100 - len(frame))
        self.u.mem_write(0x50100 - len(frame), frame)
        self.u.emu_start(self.reg("CS") * 16 + addr, 0x60100, count=2000000)
        assert self.reg("SS") == 0x5000 and self.reg("SP") == 0x0100
        return self.reg("AX")

    def inject(self, f):
        self.reg("BX", 1)
        self.reg("CX", len(f))
        self.reg("DS", 0x6300)
        self.invoke(self.receiver, 0, interrupt=False, segment=self.callback_seg)
        addr = self.ptr("ES", "DI")
        assert addr != 0, "RX ring full"
        self.u.mem_write(addr, f)
        self.reg("DS", self.reg("ES"))
        self.reg("SI", self.reg("DI"))
        self.invoke(self.receiver, 1, interrupt=False, segment=self.callback_seg)

    def poll(self):
        return self.invoke(self.mux, 0xD7F1, True)

    def api(self, op, bx=0, cx=0, si=0x100, ds=0x6300):
        self.reg("DS", ds)
        self.reg("SI", si)
        self.reg("BX", bx)
        self.reg("CX", cx)
        return self.invoke(self.mux, 0xD700 + op, True)

    def get_config(self):
        self.u.mem_write(0x63100, pack("<H", 36) + bytes(34))
        assert self.api(0x05) == 0
        raw = bytes(self.u.mem_read(0x63100, 36))
        return {
            "flags": unpack("<H", raw[2:4])[0],
            "local": raw[4:8],
            "mask": raw[8:12],
            "gw": raw[12:16],
            "dns1": raw[16:20],
            "dns2": raw[20:24],
            "peer": raw[24:28],
            "mac": raw[28:34],
            "mtu": unpack("<H", raw[34:36])[0],
        }

    def set_config(self, local, mask, gw, dns1, dns2, peer, garp=False):
        buf = pack("<HH", 36, 1 if garp else 0) + local + mask + gw + dns1 + dns2 + peer + bytes(8)
        self.u.mem_write(0x63100, buf)
        assert self.api(0x06) == 0

    def get_stats(self):
        self.u.mem_write(0x63100, pack("<H", 32) + bytes(30))
        assert self.api(0x07) == 0
        return unpack("<HH7I", bytes(self.u.mem_read(0x63100, 32)))

    def ath_count(self):
        return unpack("<H", bytes(self.u.mem_read(0x70010, 2)))[0]

    def run_tool(self, image, tail, respond, max_steps=600):
        self.stdout.clear()
        self.out.clear()
        self.exit_code = None
        self.launching = True
        self.step_on_pump = True
        self.clock_step = 1
        guest = 0x40000
        self.u.mem_write(guest + 256, Path(image).read_bytes())
        self.u.mem_write(guest + 128, bytes([len(tail)]) + tail + b"\r")
        for n in ("CS", "DS", "ES", "SS"):
            self.reg(n, guest >> 4)
        self.reg("ESP", 0xFFFE)
        self.u.emu_start(guest + 256, 0, count=2000000)
        rx_queue = []
        for _ in range(max_steps):
            if self.exit_code is not None:
                break
            assert self.reg("CS") * 16 + self.reg("IP") == self.base + self.mux
            rx_queue.extend(respond(list(self.out)))
            self.out.clear()
            if rx_queue:
                p = rx_queue.pop(0)
                saved = self.u.context_save()
                self.inject(p)
                self.u.context_restore(saved)
            self.u.emu_start(self.base + self.mux, 0, count=2000000)
        if self.out:
            respond(list(self.out))
            self.out.clear()
        self.launching = False
        self.clock_step = 0
        return self.exit_code, bytes(self.stdout)


def test_1_dhcp():
    e = DosEmu("FNSTACK.COM", tail=b" /D")
    assert b"DHCP mode" in e.stdout
    assert e.api(0x00) == 0xD7FF and e.reg("DX") == 0x0100
    assert e.api(0x01) == 0 and e.reg("BX") == 0x03FF
    c0 = e.get_config()
    assert c0["local"] == bytes(4) and (c0["flags"] & 2) != 0 and c0["peer"] == PEER_IP

    offered = [False]
    acked = [False]
    garp_seen = [False]

    def dhcp_reply(mtype, xid, yiaddr):
        b = bytearray(300)
        b[0], b[1], b[2] = 2, 1, 6
        b[4:8] = xid
        b[16:20] = yiaddr
        b[28:34] = MAC
        b[236:240] = bytes([99, 130, 83, 99])
        opts = bytes([
            53, 1, mtype,
            1, 4, 255, 255, 255, 0,
            3, 4, 10, 10, 0, 1,
            6, 8, 8, 8, 8, 8, 1, 1, 1, 1,
            54, 4, 10, 10, 0, 1,
            255,
        ])
        b[240 : 240 + len(opts)] = opts
        return udp_pkt(PEER_MAC, b"\xff" * 6, bytes([10, 10, 0, 1]), b"\xff" * 4, 67, 68, bytes(b))

    def respond(frames):
        out = []
        for f in frames:
            if f[12:14] == b"\x08\x06" and f[20:22] == b"\x00\x01" and f[28:32] == f[38:42] == bytes([10, 10, 0, 42]):
                garp_seen[0] = True
            elif f[12:14] == b"\x08\x00" and f[23] == 17 and unpack("!HH", f[34:38]) == (68, 67):
                assert f[:6] == b"\xff" * 6 and f[26:30] == bytes(4) and f[30:34] == b"\xff" * 4
                dhcp = f[42:]
                xid = dhcp[4:8]
                mtype = dhcp[242]
                if mtype == 1 and not offered[0]:
                    offered[0] = True
                    out.append(dhcp_reply(2, xid, bytes([10, 10, 0, 42])))
                elif mtype == 3 and not acked[0]:
                    acked[0] = True
                    out.append(dhcp_reply(5, xid, bytes([10, 10, 0, 42])))
        return out

    code, out_txt = e.run_tool("FNDHCP.COM", b" MTCP.CFG", respond)
    assert code == 0, (code, out_txt)
    assert b"DHCP OK ip=10.10.0.42" in out_txt, out_txt
    assert garp_seen[0], "gratuitous ARP not emitted"
    c1 = e.get_config()
    assert c1["local"] == bytes([10, 10, 0, 42])
    assert c1["mask"] == bytes([255, 255, 255, 0])
    assert c1["gw"] == bytes([10, 10, 0, 1])
    assert c1["dns1"] == bytes([8, 8, 8, 8])
    assert c1["dns2"] == bytes([1, 1, 1, 1])
    assert c1["peer"] == PEER_IP
    cfg_file = bytes(e.files["MTCP.CFG"])
    assert b"IPADDR 10.10.0.42" in cfg_file and b"NAMESERVER 8.8.8.8" in cfg_file
    print("PASS 1: FNSTACK /D + FNDHCP.COM (DISCOVER/OFFER/REQUEST/ACK + D706 GARP + MTCP.CFG)")


def test_2_ping():
    e = DosEmu("FNSTACK.COM")
    # Unsolicited inbound Echo Request -> auto Echo Reply
    e.inject(icmp_pkt(PEER_MAC, MAC, PEER_IP, LOCAL_IP, 8, 0, 0x2222, 9, b"hello-dos!"))
    e.poll()
    assert e.out and e.out[-1][23] == 1 and e.out[-1][34] == 0
    assert e.out[-1][38:42] == pack("!HH", 0x2222, 9) and e.out[-1][42:52] == b"hello-dos!"

    def respond(frames):
        out = []
        for f in frames:
            if f[12:14] == b"\x08\x06" and f[20:22] == b"\x00\x01":
                out.append(arp_pkt(2, PEER_MAC, PEER_IP, MAC, LOCAL_IP))
            elif f[12:14] == b"\x08\x00" and f[23] == 1 and f[34] == 8:
                ident, seq = unpack("!HH", f[38:42])
                n = unpack("!H", f[16:18])[0] - 28
                out.append(icmp_pkt(PEER_MAC, MAC, PEER_IP, LOCAL_IP, 0, 0, ident, seq, f[42 : 42 + n]))
        return out

    code, txt = e.run_tool("FNPING.COM", b" 192.0.2.1 2", respond)
    assert code == 0 and b"Sent=2 Received=2" in txt, (code, txt)

    # Also verify `FNPING gw 1` resolves the configured gateway via D705.
    e.set_config(LOCAL_IP, bytes([255, 255, 255, 0]), GW_IP, bytes(4), bytes(4), PEER_IP)

    def respond_gw(frames):
        out = []
        for f in frames:
            if f[12:14] == b"\x08\x06" and f[20:22] == b"\x00\x01" and f[38:42] == GW_IP:
                out.append(arp_pkt(2, GW_MAC, GW_IP, MAC, LOCAL_IP))
            elif f[12:14] == b"\x08\x00" and f[23] == 1 and f[34] == 8 and f[30:34] == GW_IP:
                ident, seq = unpack("!HH", f[38:42])
                n = unpack("!H", f[16:18])[0] - 28
                out.append(icmp_pkt(GW_MAC, MAC, GW_IP, LOCAL_IP, 0, 0, ident, seq, f[42 : 42 + n]))
        return out

    code, txt = e.run_tool("FNPING.COM", b" gw 1", respond_gw)
    assert code == 0 and b"Reply from 192.0.2.254" in txt and b"Sent=1 Received=1" in txt, (code, txt)
    print("PASS 2: FNPING.COM (2 Echo Request/Reply + gw 1) + unsolicited Echo Reply responder")


def test_3_dns():
    e = DosEmu("FNSTACK.COM")
    e.set_config(LOCAL_IP, bytes([255, 255, 255, 0]), GW_IP, bytes([8, 8, 8, 8]), bytes(4), PEER_IP)
    saw_gw_arp = [False]

    def respond(frames):
        out = []
        for f in frames:
            if f[12:14] == b"\x08\x06" and f[20:22] == b"\x00\x01":
                assert f[38:42] == GW_IP, f"expected gateway ARP, got {f[38:42]!r}"
                saw_gw_arp[0] = True
                out.append(arp_pkt(2, GW_MAC, GW_IP, MAC, LOCAL_IP))
            elif f[12:14] == b"\x08\x00" and f[23] == 17 and unpack("!H", f[36:38])[0] == 53:
                assert f[:6] == GW_MAC and f[30:34] == bytes([8, 8, 8, 8])
                sport = unpack("!H", f[34:36])[0]
                qlen = unpack("!H", f[38:40])[0] - 8
                q = f[42 : 42 + qlen]
                # Compressed pointer answer -> 93.184.216.34
                resp = bytearray(q)
                resp[2], resp[3], resp[7] = 0x81, 0x80, 1
                resp += bytes([0xC0, 0x0C, 0, 1, 0, 1, 0, 0, 0, 60, 0, 4, 93, 184, 216, 34])
                out.append(udp_pkt(GW_MAC, MAC, bytes([8, 8, 8, 8]), LOCAL_IP, 53, sport, bytes(resp)))
        return out

    code, txt = e.run_tool("FNDNS.COM", b" example.com", respond)
    assert code == 0 and saw_gw_arp[0] and b"example.com -> 93.184.216.34" in txt, (code, txt)
    print("PASS 3: FNDNS.COM (off-subnet gateway ARP + compressed A-record reply)")


def test_4_udp_multi():
    e = DosEmu("FNSTACK.COM")
    assert e.api(0x02, 0, 1) == 0 and e.reg("BX") == 1
    assert e.api(0x02, 0, 2) == 0 and e.reg("BX") == 2
    assert e.api(0x02, 0, 0) == 0 and e.reg("BX") == 3
    assert e.api(0x04) == 0 and e.reg("BX") == 7

    def req(lport=0, pport=0, ip=b"\0\0\0\0", cap=1472):
        e.u.mem_write(0x63100, pack("<HHHH4sHHHHI", 24, 0, lport, pport, ip, 0x300, 0x6300, cap, 0, 0))

    handles = []
    for tok, lp in ((1, 0), (1, 213), (2, 5353), (3, 9000)):
        req(lport=lp)
        assert e.api(0x10, tok) == 0
        handles.append(e.reg("CX"))
    req(lport=9001)
    assert e.api(0x10, 3) == 0xFF05

    # Broadcast and multicast MACs without ARP
    e.u.mem_write(0x63300, b"bcast!")
    req(pport=9999, ip=bytes([255, 255, 255, 255]), cap=6)
    assert e.api(0x12, 1, handles[0]) == 0
    assert e.out[-1][:6] == b"\xff" * 6 and unpack("!H", e.out[-1][34:36])[0] >= 49152

    req(pport=5353, ip=bytes([224, 0, 0, 1]), cap=6)
    assert e.api(0x12, 2, handles[2]) == 0
    assert e.out[-1][:6] == bytes.fromhex("01005e000001")

    # True sender IP/port & per-socket 2-datagram cap
    for tag, sip, sp in ((b"m1", bytes([10, 20, 30, 40]), 7777), (b"m2", bytes([172, 16, 0, 9]), 8888), (b"m3", bytes([10, 0, 0, 3]), 9999)):
        e.inject(udp_pkt(PEER_MAC, MAC, sip, LOCAL_IP, sp, 213, tag))
        e.poll()
    e.inject(udp_pkt(PEER_MAC, MAC, bytes([10, 0, 0, 7]), LOCAL_IP, 4444, 9000, b"ok"))
    e.poll()
    req()
    assert e.api(0x13, 1, handles[1]) == 0
    assert bytes(e.u.mem_read(0x63106, 6)) == pack("<H", 7777) + bytes([10, 20, 30, 40])
    req()
    assert e.api(0x13, 1, handles[1]) == 0
    assert bytes(e.u.mem_read(0x63106, 6)) == pack("<H", 8888) + bytes([172, 16, 0, 9])
    req()
    assert e.api(0x13, 1, handles[1]) == 0xFF06
    req()
    assert e.api(0x13, 3, handles[3]) == 0 and bytes(e.u.mem_read(0x63300, 2)) == b"ok"
    assert e.get_stats()[5] >= 1  # udp_drops
    print("PASS 4: 4 UDP sockets, ephemeral port, bcast/mcast MAC, true sender IP/port, drop cap")


def test_5_tcp_server():
    e = DosEmu("FNSTACK.COM")
    assert e.api(0x02, 0, 2) == 0
    e.u.mem_write(0x63100, pack("<HHHH4sHHHHI", 24, 0, 8023, 0, bytes(4), 0x300, 0x6300, 64, 0, 0))
    assert e.api(0x24, 2) == 0
    lh = e.reg("CX")
    assert lh & 0x8000
    assert e.api(0x25, 2, lh) == 0xFF06

    e.inject(tcp_pkt(PEER_MAC, MAC, PEER_IP, LOCAL_IP, 41234, 8023, 1000, 0, 0x02))
    e.poll()
    assert e.out[-1][47] == 0x12
    srv_seq = unpack("!I", e.out[-1][38:42])[0]
    assert e.api(0x25, 2, lh) == 0xFF06

    e.inject(tcp_pkt(PEER_MAC, MAC, PEER_IP, LOCAL_IP, 41234, 8023, 1001, srv_seq + 1, 0x10))
    assert e.api(0x25, 2, lh) == 0
    sh = e.reg("CX")
    assert bytes(e.u.mem_read(0x63106, 6)) == pack("<H", 41234) + PEER_IP

    e.inject(tcp_pkt(PEER_MAC, MAC, PEER_IP, LOCAL_IP, 41234, 8023, 1001, srv_seq + 1, 0x18, data=b"PING"))
    e.poll()
    assert e.api(0x27, 2, sh) == 0
    st = unpack("<H", e.u.mem_read(0x63104, 2))[0]
    rx_av, tx_fr = unpack("<HH", e.u.mem_read(0x63110, 4))
    # tx_fr is the slot-0 TX tier: 4096 under the symmetric (4380, 4096) split.
    assert (st, rx_av, tx_fr) == (1, 4, 4096), (st, rx_av, tx_fr)

    assert e.api(0x26, 2, sh) == 0
    assert e.out[-1][47] & 0x04
    assert e.api(0x27, 2, sh) == 0xFF04
    assert e.api(0x26, 2, lh) == 0
    print("PASS 5: Passive TCP server D724 LISTEN / D725 ACCEPT / D727 INFO / D726 RST ABORT")


def test_6_ftp_and_4streams():
    e = DosEmu("FNSTACK.COM")
    payload = b"Hello from FNSTACK v2 PASV FTP server!\r\n" * 60
    ctrl_port = [0]
    ctrl_seq = [100]
    ctrl_cmd = [b""]
    ctrl_pending = [b"220 Test FTP ready\r\n"]
    data_port = [0]
    data_seq = [500]
    data_sent = [False]
    data_fin = [False]
    ctrl_est = [False]

    ctrl_ack = [0]
    data_ack = [0]
    sent_226 = [False]

    data_off = [0]
    data_in_flight = [0]
    data_fin_sent = [False]
    retr_seen = [False]

    def respond(frames):
        out = []
        for f in frames:
            if f[12:14] == b"\x08\x06" and f[20:22] == b"\x00\x01":
                out.append(arp_pkt(2, PEER_MAC, PEER_IP, MAC, LOCAL_IP))
                continue
            if f[12:14] != b"\x08\x00" or f[23] != 6:
                continue
            sport, dport, seq, ack = unpack("!HHII", f[34:46])
            hlen = (f[46] >> 4) * 4
            flags = f[47]
            ip_len = unpack("!H", f[16:18])[0]
            body = f[34 + hlen : 14 + ip_len]
            if dport == 21:
                ctrl_port[0] = sport
                if flags & 2:
                    ctrl_ack[0] = seq + 1
                    out.append(tcp_pkt(PEER_MAC, MAC, PEER_IP, LOCAL_IP, 21, sport, ctrl_seq[0], ctrl_ack[0], 0x12))
                    ctrl_seq[0] += 1
                    ctrl_est[0] = True
                elif flags & 1:
                    ctrl_ack[0] = seq + 1
                    out.append(tcp_pkt(PEER_MAC, MAC, PEER_IP, LOCAL_IP, 21, sport, ctrl_seq[0], ctrl_ack[0], 0x11))
                    ctrl_seq[0] += 1
                else:
                    if body:
                        ctrl_ack[0] = seq + len(body)
                        ctrl_cmd[0] += body
                        while b"\r\n" in ctrl_cmd[0]:
                            line, ctrl_cmd[0] = ctrl_cmd[0].split(b"\r\n", 1)
                            if line.startswith(b"USER"):
                                ctrl_pending[0] += b"331 Password\r\n"
                            elif line.startswith(b"PASS"):
                                ctrl_pending[0] += b"230 Logged in\r\n"
                            elif line.startswith(b"TYPE"):
                                ctrl_pending[0] += b"200 Binary\r\n"
                            elif line.startswith(b"PASV"):
                                ctrl_pending[0] += b"227 Entering Passive Mode (192,0,2,1,195,149)\r\n"
                            elif line.startswith(b"RETR"):
                                ctrl_pending[0] += b"150 Opening data\r\n"
                                retr_seen[0] = True
                            elif line.startswith(b"QUIT"):
                                ctrl_pending[0] += b"221 Bye\r\n"
                    if ctrl_pending[0]:
                        send = ctrl_pending[0]
                        ctrl_pending[0] = b""
                        out.append(tcp_pkt(PEER_MAC, MAC, PEER_IP, LOCAL_IP, 21, sport, ctrl_seq[0], ctrl_ack[0], 0x18, data=send))
                        ctrl_seq[0] += len(send)
                    elif body:
                        out.append(tcp_pkt(PEER_MAC, MAC, PEER_IP, LOCAL_IP, 21, sport, ctrl_seq[0], ctrl_ack[0], 0x10))
            elif dport == 50069:
                data_port[0] = sport
                win = unpack("!H", f[48:50])[0]
                if flags & 2:
                    data_ack[0] = seq + 1
                    out.append(tcp_pkt(PEER_MAC, MAC, PEER_IP, LOCAL_IP, 50069, sport, data_seq[0], data_ack[0], 0x12))
                    data_seq[0] += 1
                elif flags & 1:
                    data_ack[0] = seq + 1
                    out.append(tcp_pkt(PEER_MAC, MAC, PEER_IP, LOCAL_IP, 50069, sport, data_seq[0], data_ack[0], 0x11))
                    if not sent_226[0]:
                        sent_226[0] = True
                        ctrl_pending[0] += b"226 Transfer complete\r\n"
                elif retr_seen[0] and not data_fin_sent[0]:
                    # Wait until previous chunk is acked and window allows next chunk.
                    if ack == data_seq[0] and win >= min(1000, len(payload) - data_off[0]):
                        if data_off[0] < len(payload):
                            chunk = payload[data_off[0] : data_off[0] + min(1000, win)]
                            data_off[0] += len(chunk)
                            fl = 0x19 if data_off[0] == len(payload) else 0x18
                            out.append(tcp_pkt(PEER_MAC, MAC, PEER_IP, LOCAL_IP, 50069, sport, data_seq[0], data_ack[0], fl, data=chunk))
                            data_seq[0] += len(chunk) + (1 if fl & 1 else 0)
                            if fl & 1:
                                data_fin_sent[0] = True
        if ctrl_est[0] and ctrl_pending[0]:
            send = ctrl_pending[0]
            ctrl_pending[0] = b""
            out.append(tcp_pkt(PEER_MAC, MAC, PEER_IP, LOCAL_IP, 21, ctrl_port[0], ctrl_seq[0], ctrl_ack[0], 0x18, data=send))
            ctrl_seq[0] += len(send)
        return out

    code, txt = e.run_tool("FNFTP.COM", b" 192.0.2.1 GET hello.txt out.bin", respond, max_steps=1200)
    assert code == 0 and b"FTP GET OK" in txt, (code, txt)
    assert bytes(e.files["out.bin"]) == payload

    # 4 concurrent active TCP streams; 5th returns 0xFF05
    assert e.api(0x02, 0, 2) == 0
    for p in (9001, 9002, 9003, 9004):
        e.u.mem_write(0x63100, pack("<HHHH4sHHHHI", 24, 0, 0, p, PEER_IP, 0x300, 0x6300, 64, 0, 0))
        assert e.api(0x20, 2) == 0xFF06
    e.u.mem_write(0x63100, pack("<HHHH4sHHHHI", 24, 0, 0, 9005, PEER_IP, 0x300, 0x6300, 64, 0, 0))
    assert e.api(0x20, 2) == 0xFF05
    print("PASS 6: FNFTP.COM GET (control + concurrent PASV data + file write) + 4 concurrent TCP streams")


def test_7_tcp_pipeline():
    e = DosEmu("FNUPPER.COM", upper=True)
    assert e.api(0x02, 0, 2) == 0
    e.u.mem_write(0x63100, pack("<HHHH4sHHHHI", 24, 0, 0, 8022, PEER_IP, 0x300, 0x6300, 2920, 0, 0))
    assert e.api(0x20, 2) == 0xFF06
    e.inject(arp_pkt(2, PEER_MAC, PEER_IP, MAC, LOCAL_IP))
    assert e.api(0x20, 2) == 0xFF06
    syn = e.out[-1]
    assert syn[47] == 0x02 and syn[46] == 0x60
    cport, _, iss = unpack("!HHI", syn[34:42])
    e.inject(tcp_pkt(PEER_MAC, MAC, PEER_IP, LOCAL_IP, 8022, cport, 500, iss + 1, 0x12, win=8192, opts=bytes([2, 4, 5, 0xB4])))
    assert e.api(0x20, 2) == 0
    conn = e.reg("CX")

    total = bytes((i * 37 + 13) & 255 for i in range(6 * 1460))
    received = bytearray()
    off = 0
    rtx_tested = False
    max_in_flight = 0
    base_seq = iss + 1

    while off < len(total):
        e.out.clear()
        chunk = total[off : off + 2920]
        e.u.mem_write(0x63300, chunk)
        e.u.mem_write(0x63100, pack("<HHHH4sHHHHI", 24, 0, 0, 8022, PEER_IP, 0x300, 0x6300, len(chunk), 0, 0))
        assert e.api(0x21, 2, conn) == 0
        sent = unpack("<H", e.u.mem_read(0x63112, 2))[0]
        assert sent > 0
        segs = [f for f in e.out if f[12:14] == b"\x08\x00" and f[23] == 6 and unpack("!H", f[16:18])[0] > 40]
        max_in_flight = max(max_in_flight, len(segs))
        assert len(segs) >= 2 or off + sent == len(total), f"expected >=2 segs in flight, got {len(segs)}"
        first_seq = unpack("!I", segs[0][38:42])[0]
        if not rtx_tested:
            # Drop seg 0, inject 3 dup ACKs -> fast retransmit WITHOUT advancing ticks!
            rtx_tested = True
            t_before = e.tick
            for _ in range(3):
                e.inject(tcp_pkt(PEER_MAC, MAC, PEER_IP, LOCAL_IP, 8022, cport, 501, first_seq, 0x10, win=8192))
                e.poll()
            assert e.tick == t_before
            assert unpack("!I", e.out[-1][38:42])[0] == first_seq
            assert e.get_stats()[6] >= 1  # tcp_retrans
        for seg in segs:
            ip_len = unpack("!H", seg[16:18])[0]
            received += seg[54 : 14 + ip_len]
        off += sent
        e.inject(tcp_pkt(PEER_MAC, MAC, PEER_IP, LOCAL_IP, 8022, cport, 501, base_seq + off, 0x10, win=8192))
        e.poll()

    assert max_in_flight >= 2
    assert hashlib.sha256(bytes(received)).digest() == hashlib.sha256(total).digest()
    print(f"PASS 7: FNUPPER pipelined {len(total)} B transfer (max_in_flight={max_in_flight}, 3-dup-ACK fast rtx, exact SHA-256)")


def _open_stream(e, sport=8022, win=8192):
    assert e.api(0x02, 0, 2) == 0
    e.u.mem_write(0x63100, pack("<HHHH4sHHHHI", 24, 0, 0, sport, PEER_IP, 0x300, 0x6300, 2920, 0, 0))
    assert e.api(0x20, 2) == 0xFF06
    e.inject(arp_pkt(2, PEER_MAC, PEER_IP, MAC, LOCAL_IP))
    assert e.api(0x20, 2) == 0xFF06
    syn = e.out[-1]
    cport, _, iss = unpack("!HHI", syn[34:42])
    e.inject(tcp_pkt(PEER_MAC, MAC, PEER_IP, LOCAL_IP, sport, cport, 500, iss + 1, 0x12, win=win, opts=bytes([2, 4, 5, 0xB4])))
    assert e.api(0x20, 2) == 0
    return cport, iss + 1, e.reg("CX")


def _send(e, conn, data, sport=8022):
    e.u.mem_write(0x63300, data)
    e.u.mem_write(0x63100, pack("<HHHH4sHHHHI", 24, 0, 0, sport, PEER_IP, 0x300, 0x6300, len(data), 0, 0))
    assert e.api(0x21, 2, conn) == 0
    return unpack("<H", e.u.mem_read(0x63112, 2))[0]


def _data_segs(e):
    return [f for f in e.out if f[12:14] == b"\x08\x00" and f[23] == 6 and unpack("!H", f[16:18])[0] > 40]


def test_9_partial_ack_no_instant_rtx():
    # Regression (external review 2026-12-22, Finding 1): an ACK for the
    # first of two pipelined segments must re-arm the RTO, not retransmit
    # the remaining segment immediately and uncounted.
    e = DosEmu("FNUPPER.COM", upper=True)
    cport, base, conn = _open_stream(e)
    data = bytes((i * 31 + 7) & 255 for i in range(2920))
    e.out.clear()
    assert _send(e, conn, data) == 2920
    assert len(_data_segs(e)) == 2
    rtx0 = e.get_stats()[6]
    e.out.clear()
    e.inject(tcp_pkt(PEER_MAC, MAC, PEER_IP, LOCAL_IP, 8022, cport, 501, base + 1460, 0x10, win=8192))
    e.poll()
    assert e.tick == 100, "test premise broken: ticks advanced during the partial-ACK step"
    assert _data_segs(e) == [], "partial ACK triggered an immediate retransmission"
    assert e.get_stats()[6] == rtx0, "an uncounted spurious retransmit occurred"
    # The remaining segment must still retransmit once the RTO lapses.
    # (clock_step only advances time for guest INT 2Fh calls, so write
    # the BIOS tick directly, as the interop suite does.)
    e.tick = (e.tick + 25) % 0x1800B0
    e.u.mem_write(0x46C, pack("<I", e.tick))
    e.poll()
    e.poll()
    rtx_segs = [f for f in _data_segs(e) if unpack("!I", f[38:42])[0] == base + 1460]
    assert rtx_segs, "no RTO retransmission after the deadline lapsed"
    assert e.get_stats()[6] == rtx0 + 1
    print("PASS 9: partial ACK of a pipelined flight re-arms the RTO (no instant uncounted retransmit)")


def test_10_window_update_not_dup_ack():
    # Regression (external review 2026-12-22, Finding 2): ACKs that only
    # grow the advertised window are not duplicates (RFC 5681) and must
    # not accumulate toward fast retransmit; true duplicates still must.
    e = DosEmu("FNUPPER.COM", upper=True)
    cport, base, conn = _open_stream(e)
    data = bytes((i * 17 + 3) & 255 for i in range(2920))
    e.out.clear()
    assert _send(e, conn, data) == 2920
    assert len(_data_segs(e)) == 2
    rtx0 = e.get_stats()[6]
    e.out.clear()
    for w in (8193, 8194, 8195):
        e.inject(tcp_pkt(PEER_MAC, MAC, PEER_IP, LOCAL_IP, 8022, cport, 501, base, 0x10, win=w))
        e.poll()
    assert _data_segs(e) == [], "window-update ACKs triggered fast retransmit"
    assert e.get_stats()[6] == rtx0
    for _ in range(3):
        e.inject(tcp_pkt(PEER_MAC, MAC, PEER_IP, LOCAL_IP, 8022, cport, 501, base, 0x10, win=8195))
        e.poll()
    rtx_segs = [f for f in _data_segs(e) if unpack("!I", f[38:42])[0] == base]
    assert rtx_segs, "true duplicate ACKs no longer fast-retransmit"
    assert e.get_stats()[6] == rtx0 + 1
    print("PASS 10: window-update ACKs excluded from dup-ACK counting; true dups still fast-retransmit")


def test_11_fnstats_tool():
    # FNSTATS.COM prints the resident D707 counters; run it against a
    # live stack and check the labels and a nonzero frame count.
    e = DosEmu("FNUPPER.COM", upper=True)
    assert e.api(0x02, 0, 2) == 0
    code, txt = e.run_tool("FNSTATS.COM", b"", lambda out: [], max_steps=60)
    assert code == 0, (code, txt)
    for label in (b"rx_frames=", b"tx_frames=", b"rx_drops=", b"udp_drops=", b"tcp_retrans=", b"arp_hits=", b"arp_misses="):
        assert label in txt, (label, txt)
    print("PASS 11: FNSTATS.COM prints the D707 counters")


def test_14_fnftp_put():
    # FNFTP PUT in the documented shape: PUT [remote] [local], the
    # same order GET uses. The PUT branch originally opened args[2]
    # as the local file and sent args[3] as the STOR name — the
    # transposition survived because only GET had coverage; the
    # first live leg (2026-12-23) caught it against a real server.
    # This test is the red/green guard: on the transposed build the
    # local open targets the remote name and the run dies silently.
    e = DosEmu("FNSTACK.COM")
    payload = b"FNSTACK v2 PUT payload 0123456789\r\n" * 50
    e.files["up.bin"] = bytearray(payload)
    ctrl_port = [0]
    ctrl_seq = [100]
    ctrl_cmd = [b""]
    ctrl_pending = [b"220 Test FTP ready\r\n"]
    ctrl_est = [False]
    ctrl_ack = [0]
    data_seq = [500]
    data_ack = [0]
    stor_line = [b""]
    received = [b""]
    sent_226 = [False]

    def respond(frames):
        out = []
        for f in frames:
            if f[12:14] == b"\x08\x06" and f[20:22] == b"\x00\x01":
                out.append(arp_pkt(2, PEER_MAC, PEER_IP, MAC, LOCAL_IP))
                continue
            if f[12:14] != b"\x08\x00" or f[23] != 6:
                continue
            sport, dport, seq, ack = unpack("!HHII", f[34:46])
            hlen = (f[46] >> 4) * 4
            flags = f[47]
            ip_len = unpack("!H", f[16:18])[0]
            body = f[34 + hlen : 14 + ip_len]
            if dport == 21:
                ctrl_port[0] = sport
                if flags & 2:
                    ctrl_ack[0] = seq + 1
                    out.append(tcp_pkt(PEER_MAC, MAC, PEER_IP, LOCAL_IP, 21, sport, ctrl_seq[0], ctrl_ack[0], 0x12))
                    ctrl_seq[0] += 1
                    ctrl_est[0] = True
                elif flags & 1:
                    ctrl_ack[0] = seq + 1
                    out.append(tcp_pkt(PEER_MAC, MAC, PEER_IP, LOCAL_IP, 21, sport, ctrl_seq[0], ctrl_ack[0], 0x11))
                    ctrl_seq[0] += 1
                else:
                    if body:
                        ctrl_ack[0] = seq + len(body)
                        ctrl_cmd[0] += body
                        while b"\r\n" in ctrl_cmd[0]:
                            line, ctrl_cmd[0] = ctrl_cmd[0].split(b"\r\n", 1)
                            if line.startswith(b"USER"):
                                ctrl_pending[0] += b"331 Password\r\n"
                            elif line.startswith(b"PASS"):
                                ctrl_pending[0] += b"230 Logged in\r\n"
                            elif line.startswith(b"TYPE"):
                                ctrl_pending[0] += b"200 Binary\r\n"
                            elif line.startswith(b"PASV"):
                                ctrl_pending[0] += b"227 Entering Passive Mode (192,0,2,1,195,149)\r\n"
                            elif line.startswith(b"STOR"):
                                stor_line[0] = line
                                ctrl_pending[0] += b"150 Opening data\r\n"
                            elif line.startswith(b"QUIT"):
                                ctrl_pending[0] += b"221 Bye\r\n"
                    if ctrl_pending[0]:
                        send = ctrl_pending[0]
                        ctrl_pending[0] = b""
                        out.append(tcp_pkt(PEER_MAC, MAC, PEER_IP, LOCAL_IP, 21, sport, ctrl_seq[0], ctrl_ack[0], 0x18, data=send))
                        ctrl_seq[0] += len(send)
                    elif body:
                        out.append(tcp_pkt(PEER_MAC, MAC, PEER_IP, LOCAL_IP, 21, sport, ctrl_seq[0], ctrl_ack[0], 0x10))
            elif dport == 50069:
                if flags & 2:
                    data_ack[0] = seq + 1
                    out.append(tcp_pkt(PEER_MAC, MAC, PEER_IP, LOCAL_IP, 50069, sport, data_seq[0], data_ack[0], 0x12))
                    data_seq[0] += 1
                elif flags & 1:
                    data_ack[0] = seq + 1 + len(body)
                    out.append(tcp_pkt(PEER_MAC, MAC, PEER_IP, LOCAL_IP, 50069, sport, data_seq[0], data_ack[0], 0x11))
                    data_seq[0] += 1
                    if not sent_226[0]:
                        sent_226[0] = True
                        ctrl_pending[0] += b"226 Transfer complete\r\n"
                elif body:
                    received[0] += body
                    data_ack[0] = seq + len(body)
                    out.append(tcp_pkt(PEER_MAC, MAC, PEER_IP, LOCAL_IP, 50069, sport, data_seq[0], data_ack[0], 0x10))
        if ctrl_est[0] and ctrl_pending[0]:
            send = ctrl_pending[0]
            ctrl_pending[0] = b""
            out.append(tcp_pkt(PEER_MAC, MAC, PEER_IP, LOCAL_IP, 21, ctrl_port[0], ctrl_seq[0], ctrl_ack[0], 0x18, data=send))
            ctrl_seq[0] += len(send)
        return out

    code, txt = e.run_tool("FNFTP.COM", b" 192.0.2.1 PUT remote.bin up.bin", respond, max_steps=1200)
    assert code == 0 and b"FTP PUT OK" in txt, (code, txt)
    assert stor_line[0] == b"STOR remote.bin", stor_line[0]
    assert received[0] == payload, (len(received[0]), len(payload))
    print("PASS 14: FNFTP.COM PUT (documented [remote] [local] order; STOR name and bytes exact)")


def test_13_fndhcp_bat_invocation():
    # The RUNFN2.BAT shape: FNUPPER in /D mode and FNDHCP called
    # with a lease-file argument. The full flow must land — config
    # applied, lease armed, lease file written with the granted
    # terms. (The set_config readback hardening rides this path:
    # its anomaly branch triggers only on the applied-despite-error
    # condition it guards, which the real stack does not produce
    # on demand; the predicate it decides on is field equality,
    # exercised here through the matching readback values.)
    e = DosEmu("FNUPPER.COM", tail=b" /D", upper=True)
    SRV = bytes([10, 10, 0, 1])
    US = bytes([10, 10, 0, 42])

    def dhcp_reply(mtype, xid, yiaddr):
        b = bytearray(300)
        b[0], b[1], b[2] = 2, 1, 6
        b[4:8] = xid
        b[16:20] = yiaddr
        b[28:34] = MAC
        b[236:240] = bytes([99, 130, 83, 99])
        opts = bytes([
            53, 1, mtype,
            1, 4, 255, 255, 255, 0,
            3, 4, 10, 10, 0, 1,
            6, 8, 8, 8, 8, 8, 1, 1, 1, 1,
            54, 4, 10, 10, 0, 1,
            51, 4, 0, 0, 0, 120,
            255,
        ])
        b[240 : 240 + len(opts)] = opts
        return udp_pkt(PEER_MAC, b"\xff" * 6, SRV, b"\xff" * 4, 67, 68, bytes(b))

    offered = [False]
    acked = [False]

    def respond(frames):
        out = []
        for f in frames:
            if f[12:14] == b"\x08\x00" and f[23] == 17 and unpack("!HH", f[34:38]) == (68, 67):
                dhcp = f[42:]
                xid = dhcp[4:8]
                mtype = dhcp[242]
                if mtype == 1 and not offered[0]:
                    offered[0] = True
                    out.append(dhcp_reply(2, xid, US))
                elif mtype == 3 and not acked[0]:
                    acked[0] = True
                    out.append(dhcp_reply(5, xid, US))
        return out

    code, out_txt = e.run_tool("FNDHCP.COM", b" FN2LEASE.CFG", respond)
    assert code == 0, (code, out_txt)
    assert b"DHCP OK ip=10.10.0.42" in out_txt and b"lease=120s" in out_txt, out_txt
    assert b"SET_CONFIG" not in out_txt, out_txt
    assert "FN2LEASE.CFG" in e.files, list(e.files)
    body = bytes(e.files["FN2LEASE.CFG"])
    assert b"IPADDR 10.10.0.42" in body and b"NETMASK 255.255.255.0" in body, body
    e.u.mem_write(0x63100, pack("<H", 20) + bytes(18))
    assert e.api(0x29) == 0
    raw = bytes(e.u.mem_read(0x63100, 20))
    assert raw[2] == 1 and unpack("<I", raw[4:8])[0] == 120, raw.hex()
    print("PASS 13: FNDHCP in the RUNFN2.BAT shape (FNUPPER /D + lease file) configures, arms, and writes the lease file")


def test_8_configure_compat():
    lease = "PACKETINT 0x60\nIPADDR 192.168.10.50\nNETMASK 255.255.255.0\nGATEWAY 192.168.10.1\n"
    for name in ("FNSTACK.COM", "FNUPPER.COM"):
        orig = Path(name).read_bytes()
        patched = cfg_mod.configure(orig, lease, "192.168.10.10")
        idx = patched.index(b"FNCONFIG") + 8
        assert patched[idx : idx + 16] == bytes([192, 168, 10, 50, 192, 168, 10, 10, 255, 255, 255, 0, 192, 168, 10, 1])
    print("PASS 8: configure.py patches v2 FNSTACK.COM and FNUPPER.COM cleanly")


def test_12_dhcp_renewal():
    # Resident renewal engine (F3): FNDHCP arms the granted lease in
    # the stack (D728); the stack renews at T1 (unicast), rebinds at
    # T2 (broadcast), fails open at expiry, and stops at a NAK.
    e = DosEmu("FNSTACK.COM", tail=b" /D")
    SRV = bytes([10, 10, 0, 1])
    US = bytes([10, 10, 0, 42])

    def get_lease():
        e.u.mem_write(0x63100, pack("<H", 20) + bytes(18))
        assert e.api(0x29) == 0
        raw = bytes(e.u.mem_read(0x63100, 20))
        return {
            "state": raw[2],
            "pending": raw[3],
            "secs": unpack("<I", raw[4:8])[0],
            "server": raw[8:12],
            "next": unpack("<I", raw[12:16])[0],
            "left": unpack("<I", raw[16:20])[0],
        }

    def advance(secs):
        e.tick = (e.tick + secs * 19) % 0x1800B0
        e.u.mem_write(0x46C, pack("<I", e.tick))

    def dhcp_reply(mtype, xid, yiaddr, lease_secs=120, dst_mac=None, dst_ip=None):
        b = bytearray(300)
        b[0], b[1], b[2] = 2, 1, 6
        b[4:8] = xid
        b[16:20] = yiaddr
        b[28:34] = MAC
        b[236:240] = bytes([99, 130, 83, 99])
        opts = bytes([
            53, 1, mtype,
            1, 4, 255, 255, 255, 0,
            3, 4, 10, 10, 0, 1,
            6, 8, 8, 8, 8, 8, 1, 1, 1, 1,
            54, 4, 10, 10, 0, 1,
            51, 4, 0, 0, 0, lease_secs,
            255,
        ])
        b[240 : 240 + len(opts)] = opts
        return udp_pkt(PEER_MAC, dst_mac or b"\xff" * 6, SRV, dst_ip or b"\xff" * 4, 67, 68, bytes(b))

    offered = [False]
    acked = [False]

    def respond(frames):
        out = []
        for f in frames:
            if f[12:14] == b"\x08\x00" and f[23] == 17 and unpack("!HH", f[34:38]) == (68, 67):
                dhcp = f[42:]
                xid = dhcp[4:8]
                mtype = dhcp[242]
                if mtype == 1 and not offered[0]:
                    offered[0] = True
                    out.append(dhcp_reply(2, xid, US))
                elif mtype == 3 and not acked[0]:
                    acked[0] = True
                    out.append(dhcp_reply(5, xid, US))
        return out

    code, out_txt = e.run_tool("FNDHCP.COM", b"", respond)
    assert code == 0, (code, out_txt)
    assert b"DHCP OK ip=10.10.0.42" in out_txt and b"lease=120s" in out_txt, out_txt
    st = get_lease()
    assert st["state"] == 1 and st["secs"] == 120 and st["server"] == SRV, st
    assert 100 <= st["left"] <= 120, st

    def bootp_requests():
        reqs = []
        for f in e.out:
            if f[12:14] == b"\x08\x00" and f[23] == 17 and unpack("!HH", f[34:38]) == (68, 67):
                reqs.append(f)
        return reqs

    def drive_until_request():
        # A renewal whose next hop fell out of the ARP cache (entries
        # age out in ~30 s; a T1 hours into a lease always finds it
        # cold) starts with an ARP request instead. Answer it, step a
        # second, and the REQUEST follows.
        e.poll()
        for f in list(e.out):
            if f[12:14] == b"\x08\x06" and f[20:22] == b"\x00\x01" and f[38:42] == SRV:
                e.inject(arp_pkt(2, PEER_MAC, SRV, MAC, US))
        if bootp_requests():
            return
        advance(2)
        e.poll()

    # Before T1: silence. At T1: a unicast renewal REQUEST with
    # ciaddr set and option 54 naming the granting server.
    e.out.clear()
    advance(st["left"] - 65)
    e.poll()
    assert bootp_requests() == [], "renewal fired before T1"
    advance(10)
    e.out.clear()
    drive_until_request()
    reqs = bootp_requests()
    assert len(reqs) == 1, f"expected one T1 renewal, got {len(reqs)}"
    rq = reqs[0]
    assert rq[:6] == PEER_MAC and rq[30:34] == SRV, "T1 renewal not unicast to the server"
    assert rq[42] == 1 and rq[42 + 242] == 3, "not a DHCPREQUEST"
    assert rq[42 + 12 : 42 + 16] == US, "ciaddr must carry our address"
    assert bytes([54, 4]) in rq[42:] and SRV in rq[42:], "option 54 missing"
    xid1 = rq[42 + 4 : 42 + 8]
    st = get_lease()
    assert st["state"] == 2 and st["pending"] == 1, st

    # ACK the renewal: re-armed to a fresh full lease.
    e.out.clear()
    e.inject(dhcp_reply(5, xid1, US, dst_mac=MAC, dst_ip=US))
    e.poll()
    st = get_lease()
    assert st["state"] == 1 and st["pending"] == 0 and st["left"] >= 115, st

    # This time let T1 pass unanswered; at T2 the request must be a
    # broadcast rebind with the BROADCAST flag set.
    advance(st["left"] - 55)
    e.out.clear()
    drive_until_request()
    reqs = bootp_requests()
    assert len(reqs) == 1 and reqs[0][:6] == PEER_MAC, "second T1 attempt missing"
    xid2 = reqs[0][42 + 4 : 42 + 8]
    advance(50)
    e.out.clear()
    e.poll()
    reqs = bootp_requests()
    assert len(reqs) == 1, f"expected one T2 rebind, got {len(reqs)}"
    rb = reqs[0]
    assert rb[:6] == b"\xff" * 6 and rb[30:34] == b"\xff" * 4, "T2 rebind not broadcast"
    assert rb[42 + 10] == 0x80, "rebind must set the BROADCAST flag"
    xid3 = rb[42 + 4 : 42 + 8]
    assert xid3 != xid2, "each attempt needs a fresh xid"

    # Silence through expiry: state EXPIRED, the address is kept
    # (fail-open), and broadcast retries continue.
    advance(30)
    e.out.clear()
    e.poll()
    st = get_lease()
    assert st["state"] == 4 and st["left"] == 0, st
    assert e.get_config()["local"] == US, "expiry must not drop the address"

    # The tool surface: STATUS reports the state, RENEW nudges an
    # immediate attempt even in Expired.
    code, out_txt = e.run_tool("FNDHCP.COM", b" STATUS", lambda frames: [])
    assert code == 0 and b"state=EXPIRED" in out_txt, out_txt
    code, out_txt = e.run_tool("FNDHCP.COM", b" RENEW", lambda frames: [])
    assert code == 0 and b"Renewal requested." in out_txt, out_txt
    e.out.clear()
    e.poll()
    reqs = bootp_requests()
    assert len(reqs) == 1, "RENEW did not trigger an immediate attempt"
    xid4 = reqs[0][42 + 4 : 42 + 8]

    # A NAK is the hard stop: address cleared, engine Lost.
    e.inject(dhcp_reply(6, xid4, US, dst_mac=MAC, dst_ip=US))
    e.poll()
    st = get_lease()
    assert st["state"] == 5, st
    assert e.get_config()["local"] == bytes(4), "NAK must clear the address"
    print("PASS 12: DHCP renewal (T1 unicast, ACK re-arm, T2 broadcast rebind, fail-open expiry, RENEW/STATUS, NAK stop)")


def test_15_ath_demand_poll():
    # The ATH5K demand-poll hook: install must find the verb via
    # the FD0Ah entry query and verify it with one call, and
    # foreground waits must call it (throttled) while they spin.
    # The fake JLM counts calls. With no JLM present every other
    # test in this file proves the absent path changes nothing.
    e = DosEmu("FNUPPER.COM", tail=b" /D", upper=True, fake_ath=True)
    assert e.ath_count() == 1, f"install probe should verify the verb once, got {e.ath_count()}"
    SRV = bytes([10, 10, 0, 1])
    US = bytes([10, 10, 0, 42])

    def dhcp_reply(mtype, xid, yiaddr):
        b = bytearray(300)
        b[0], b[1], b[2] = 2, 1, 6
        b[4:8] = xid
        b[16:20] = yiaddr
        b[28:34] = MAC
        b[236:240] = bytes([99, 130, 83, 99])
        opts = bytes([
            53, 1, mtype,
            1, 4, 255, 255, 255, 0,
            3, 4, 10, 10, 0, 1,
            6, 8, 8, 8, 8, 8, 1, 1, 1, 1,
            54, 4, 10, 10, 0, 1,
            255,
        ])
        b[240 : 240 + len(opts)] = opts
        return udp_pkt(PEER_MAC, b"\xff" * 6, SRV, b"\xff" * 4, 67, 68, bytes(b))

    seen = []

    def respond(frames):
        out = []
        for f in frames:
            if f[12:14] == b"\x08\x00" and f[23] == 17 and unpack("!HH", f[34:38]) == (68, 67):
                xid = f[42:][4:8]
                if not seen:
                    seen.append(1)
                    out.append(dhcp_reply(2, xid, US))
                elif len(seen) == 1:
                    seen.append(2)
                    out.append(dhcp_reply(5, xid, US))
        return out

    rc, out = e.run_tool("FNDHCP.COM", b"", respond)
    assert rc == 0 and b"DHCP OK ip=10.10.0.42" in out, (rc, out)

    # A bare recv wait against a divided clock: ~500 attempts per
    # tick is the hardware shape (the tick is wall time), so the
    # wait spins stationary attempts and the hook must fire on its
    # 1-in-64 divider before the 3-tick timeout lands.
    assert e.api(0x02, 0, 1) == 0
    tok = e.reg("BX")
    e.u.mem_write(0x63100, pack("<HHHH4sHHHHI", 24, 3, 9999, 0, b"\0\0\0\0", 0x300, 0x6300, 64, 0, 0))
    assert e.api(0x10, tok) == 0
    handle = e.reg("CX")
    before = e.ath_count()
    e.clock_step = 1
    e.clock_div = 500
    rc = e.api(0x13, tok, handle)
    e.clock_step = 0
    e.clock_div = 1
    assert rc == 0xFF07, hex(rc)
    n = e.ath_count() - before
    assert n > 10, f"foreground waits should demand-poll while spinning, got {n}"
    print(f"PASS 15: ATH demand-poll (probe verified at install; {n} verb calls in one 3-tick wait)")


def test_16_fnftp_hostname():
    # FNFTP by hostname (dns-resolve-clients): the tool must resolve
    # through the shared resolver — config dns1, one UDP exchange —
    # and only then open the control connection to the resolved
    # address. One emulator host plays both roles at PEER_IP: DNS
    # server (UDP 53) and FTP server (TCP 21 + PASV data), so the
    # A record it hands out is its own address.
    e = DosEmu("FNSTACK.COM")
    e.set_config(LOCAL_IP, bytes([255, 255, 255, 0]), GW_IP, PEER_IP, bytes(4), PEER_IP)
    payload = b"Hello from a hostname-resolved FTP server!\r\n" * 40
    events = []
    ctrl_port = [0]
    ctrl_seq = [100]
    ctrl_cmd = [b""]
    ctrl_pending = [b"220 Test FTP ready\r\n"]
    data_port = [0]
    data_seq = [500]
    ctrl_est = [False]
    ctrl_ack = [0]
    data_ack = [0]
    sent_226 = [False]
    data_off = [0]
    data_fin_sent = [False]
    retr_seen = [False]

    def respond(frames):
        out = []
        for f in frames:
            if f[12:14] == b"\x08\x06" and f[20:22] == b"\x00\x01":
                out.append(arp_pkt(2, PEER_MAC, PEER_IP, MAC, LOCAL_IP))
                continue
            if f[12:14] != b"\x08\x00":
                continue
            if f[23] == 17 and unpack("!H", f[36:38])[0] == 53:
                assert f[30:34] == PEER_IP, f"DNS query went to {f[30:34]!r}, not config dns1"
                sport = unpack("!H", f[34:36])[0]
                qlen = unpack("!H", f[38:40])[0] - 8
                q = f[42 : 42 + qlen]
                assert b"\x05files\x03lan\x00" in q, f"unexpected query name: {q!r}"
                events.append("dns")
                resp = bytearray(q)
                resp[2], resp[3], resp[7] = 0x81, 0x80, 1
                resp += bytes([0xC0, 0x0C, 0, 1, 0, 1, 0, 0, 0, 60, 0, 4]) + PEER_IP
                out.append(udp_pkt(PEER_MAC, MAC, PEER_IP, LOCAL_IP, 53, sport, bytes(resp)))
                continue
            if f[23] != 6:
                continue
            sport, dport, seq, ack = unpack("!HHII", f[34:46])
            hlen = (f[46] >> 4) * 4
            flags = f[47]
            ip_len = unpack("!H", f[16:18])[0]
            body = f[34 + hlen : 14 + ip_len]
            if dport == 21:
                ctrl_port[0] = sport
                if flags & 2:
                    events.append("syn")
                    ctrl_ack[0] = seq + 1
                    out.append(tcp_pkt(PEER_MAC, MAC, PEER_IP, LOCAL_IP, 21, sport, ctrl_seq[0], ctrl_ack[0], 0x12))
                    ctrl_seq[0] += 1
                    ctrl_est[0] = True
                elif flags & 1:
                    ctrl_ack[0] = seq + 1
                    out.append(tcp_pkt(PEER_MAC, MAC, PEER_IP, LOCAL_IP, 21, sport, ctrl_seq[0], ctrl_ack[0], 0x11))
                    ctrl_seq[0] += 1
                else:
                    if body:
                        ctrl_ack[0] = seq + len(body)
                        ctrl_cmd[0] += body
                        while b"\r\n" in ctrl_cmd[0]:
                            line, ctrl_cmd[0] = ctrl_cmd[0].split(b"\r\n", 1)
                            if line.startswith(b"USER"):
                                ctrl_pending[0] += b"331 Password\r\n"
                            elif line.startswith(b"PASS"):
                                ctrl_pending[0] += b"230 Logged in\r\n"
                            elif line.startswith(b"TYPE"):
                                ctrl_pending[0] += b"200 Binary\r\n"
                            elif line.startswith(b"PASV"):
                                ctrl_pending[0] += b"227 Entering Passive Mode (192,0,2,1,195,149)\r\n"
                            elif line.startswith(b"RETR"):
                                ctrl_pending[0] += b"150 Opening data\r\n"
                                retr_seen[0] = True
                            elif line.startswith(b"QUIT"):
                                ctrl_pending[0] += b"221 Bye\r\n"
                    if ctrl_pending[0]:
                        send = ctrl_pending[0]
                        ctrl_pending[0] = b""
                        out.append(tcp_pkt(PEER_MAC, MAC, PEER_IP, LOCAL_IP, 21, sport, ctrl_seq[0], ctrl_ack[0], 0x18, data=send))
                        ctrl_seq[0] += len(send)
                    elif body:
                        out.append(tcp_pkt(PEER_MAC, MAC, PEER_IP, LOCAL_IP, 21, sport, ctrl_seq[0], ctrl_ack[0], 0x10))
            elif dport == 50069:
                data_port[0] = sport
                win = unpack("!H", f[48:50])[0]
                if flags & 2:
                    data_ack[0] = seq + 1
                    out.append(tcp_pkt(PEER_MAC, MAC, PEER_IP, LOCAL_IP, 50069, sport, data_seq[0], data_ack[0], 0x12))
                    data_seq[0] += 1
                elif flags & 1:
                    data_ack[0] = seq + 1
                    out.append(tcp_pkt(PEER_MAC, MAC, PEER_IP, LOCAL_IP, 50069, sport, data_seq[0], data_ack[0], 0x11))
                    if not sent_226[0]:
                        sent_226[0] = True
                        ctrl_pending[0] += b"226 Transfer complete\r\n"
                elif retr_seen[0] and not data_fin_sent[0]:
                    if ack == data_seq[0] and win >= min(1000, len(payload) - data_off[0]):
                        if data_off[0] < len(payload):
                            chunk = payload[data_off[0] : data_off[0] + min(1000, win)]
                            data_off[0] += len(chunk)
                            fl = 0x19 if data_off[0] == len(payload) else 0x18
                            out.append(tcp_pkt(PEER_MAC, MAC, PEER_IP, LOCAL_IP, 50069, sport, data_seq[0], data_ack[0], fl, data=chunk))
                            data_seq[0] += len(chunk) + (1 if fl & 1 else 0)
                            if fl & 1:
                                data_fin_sent[0] = True
        if ctrl_est[0] and ctrl_pending[0]:
            send = ctrl_pending[0]
            ctrl_pending[0] = b""
            out.append(tcp_pkt(PEER_MAC, MAC, PEER_IP, LOCAL_IP, 21, ctrl_port[0], ctrl_seq[0], ctrl_ack[0], 0x18, data=send))
            ctrl_seq[0] += len(send)
        return out

    code, txt = e.run_tool("FNFTP.COM", b" files.lan GET hello.txt out.bin", respond, max_steps=1200)
    assert code == 0 and b"FTP GET OK" in txt, (code, txt)
    assert bytes(e.files["out.bin"]) == payload
    assert events.index("dns") < events.index("syn"), f"resolution must precede connect: {events}"
    print("PASS 16: FNFTP.COM by hostname (config-dns1 resolution, then GET from the resolved address)")


if __name__ == "__main__":
    test_1_dhcp()
    test_2_ping()
    test_3_dns()
    test_4_udp_multi()
    test_5_tcp_server()
    test_6_ftp_and_4streams()
    test_7_tcp_pipeline()
    test_8_configure_compat()
    test_9_partial_ack_no_instant_rtx()
    test_10_window_update_not_dup_ack()
    test_11_fnstats_tool()
    test_12_dhcp_renewal()
    test_13_fndhcp_bat_invocation()
    test_14_fnftp_put()
    test_15_ath_demand_poll()
    test_16_fnftp_hostname()
    print("ALL 16 FNSTACK v2.0 END-TO-END TESTS PASSED")
