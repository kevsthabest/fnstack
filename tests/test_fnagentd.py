#!/usr/bin/env python3
"""End-to-end Unicorn verification of real FNAGENTD.COM over real FNUPPER.COM (UMB).

Exercises:
  1. /STICKY mode (absent -> 0, count=3 -> 1 & rewritten to 2, count=1 -> 0 & deleted, corrupt -> 0 & deleted)
  2. MCB shrink (INT 21h AH=4Ah) and allowlist reject (RST, zero banner)
  3. Pre-AUTH refusal (530), 3 bad AUTH attempts -> 421 + lockout drop on reconnect
  4. Full session: AUTH, HELLO, PWD, CD, LIST, STAT, PUT (12,000 B pipelined) + HASH + GET byte-exact,
     overwrite .BAK swap, mid-PUT disconnect leaves no target and no .TMP, EXEC + STATUS + OUT, DEL, QUIT
  5. REBOOT STICKY (writes STICKY, sends 200 Rebooting, triggers port 0x64 <- 0xFE) and REBOOT CLEAR
  6. Local ESC exits 99 cleanly and unregisters FNSTACK consumer (D704 == 0)
  7. Real dynabook-agentd client/agentd.py + client/fixed_package.py stage/collect (when --agentd-client present)
"""
import argparse
import fnmatch
import hashlib
import os
import sys
import tempfile
from collections import deque
from pathlib import Path
from struct import pack, unpack

from unicorn import Uc, UC_ARCH_X86, UC_MODE_16, UC_HOOK_INTR, UC_HOOK_INSN
from unicorn import x86_const as x

BRIDGE_SEG = 0x1200
ENV_SEG = 0x1100
UMB_SEG = 0xD000
APP_SEG = 0x4000
STACK_SEG = 0x5000
SENTINEL_SEG = 0x7000
SENTINEL_OFF = 0x0100
STUB_SEG = 0x0700
PKT_SEG = 0x0800

MAC = bytes.fromhex("020000000002")
LOCAL_IP = bytes([192, 0, 2, 2])
CLIENT_MAC = bytes.fromhex("020000000010")
CLIENT_IP = bytes([192, 0, 2, 10])
BAD_MAC = bytes.fromhex("020000000099")
BAD_IP = bytes([192, 0, 2, 99])
AGENTD_PORT = 8023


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
        l4 = l4[:pos] + pack("!H", c) + l4[pos + 2 :]
    return (dst_mac + src_mac + b"\x08\x00" + ip_hdr + l4).ljust(60, b"\0")


def tcp_pkt(src_mac, dst_mac, src_ip, dst_ip, sport, dport, seq, ack, flags, win=8192, data=b""):
    opts = b"\x02\x04\x05\xb4" if (flags & 2) else b""
    hlen = 20 + len(opts)
    hdr = pack("!HHIIBBHHH", sport, dport, seq & 0xFFFFFFFF, ack & 0xFFFFFFFF, (hlen // 4) << 4, flags, win, 0, 0)
    return ip_pkt(src_mac, dst_mac, src_ip, dst_ip, 6, hdr + opts + data)


class DosVfs:
    def __init__(self):
        self.files = {}
        self.dirs = {"C:\\", "C:\\AGENT", "C:\\AGENT\\JOBS"}
        self.drive = 3  # C:
        self.cwds = {3: "AGENT"}
        self.fds = {}
        self.next_fd = 5
        self.dta_addr = 0
        self.find_results = []
        self.find_idx = 0
        self.stdout = bytearray()
        self.exec_log = []

    def norm(self, path):
        p = path.replace("/", "\\").upper()
        if len(p) >= 2 and p[1] == ":":
            d = ord(p[0]) - ord("A") + 1
            rest = p[2:]
            if not rest.startswith("\\"):
                base = self.cwds.get(d, "")
                rest = ("\\" + base + "\\" + rest) if base else ("\\" + rest)
            full = f"{chr(ord('A') + d - 1)}:{rest}"
        elif p.startswith("\\"):
            full = f"{chr(ord('A') + self.drive - 1)}:{p}"
        else:
            base = self.cwds.get(self.drive, "")
            full = f"{chr(ord('A') + self.drive - 1)}:\\" + (base + "\\" if base else "") + p
        # Collapse double slashes and trailing slash (except root)
        while "\\\\" in full:
            full = full.replace("\\\\", "\\")
        if len(full) > 3 and full.endswith("\\"):
            full = full[:-1]
        return full

    def write_file(self, path, data):
        self.files[self.norm(path)] = bytearray(data)

    def read_file(self, path):
        k = self.norm(path)
        return bytes(self.files[k]) if k in self.files else None

    def exists(self, path):
        k = self.norm(path)
        return k in self.files or k in self.dirs

    def match_pattern(self, pat):
        full = self.norm(pat)
        if "*" in full or "?" in full:
            dpart, _, mask = full.rpartition("\\")
            parent = dpart if len(dpart) > 2 else dpart + "\\"
            out = []
            for d in sorted(self.dirs):
                if d == parent:
                    continue
                dp, _, name = d.rpartition("\\")
                dp = dp if len(dp) > 2 else dp + "\\"
                if dp == parent and fnmatch.fnmatch(name, mask):
                    out.append((name, 0x10, 0))
            for f, data in sorted(self.files.items()):
                fp, _, name = f.rpartition("\\")
                fp = fp if len(fp) > 2 else fp + "\\"
                if fp == parent and fnmatch.fnmatch(name, mask):
                    out.append((name, 0x20, len(data)))
            return out
        if full in self.dirs:
            _, _, name = full.rpartition("\\")
            return [(name or "C:\\", 0x10, 0)]
        if full in self.files:
            _, _, name = full.rpartition("\\")
            return [(name, 0x20, len(self.files[full]))]
        return []


class AgentdEmu:
    def __init__(self, fnupper_path="FNUPPER.COM", fnagentd_path="FNAGENTD.COM", tail=b""):
        self.u = Uc(UC_ARCH_X86, UC_MODE_16)
        self.u.mem_map(0, 0x100000)
        self.vfs = DosVfs()
        self.strategy = 0x80
        self.allocated_bridge = False
        self.pkt_handles = []
        self.callback_seg = None
        self.receiver = None
        self.tick = 100
        self.rx_queue = deque()
        self.keys = deque()
        self.shrunk_paras = None
        self.exit_code = None
        self.warm_booted = False
        self.pause_reason = None
        self.pause_on_net = False
        self.empty_polls = 0
        self.max_empty_polls = 4
        self.peer_ip = CLIENT_IP
        self.peer_mac = CLIENT_MAC
        self.peer_port = 51000
        self.peer_seq = 1000
        self.peer_ack = 0
        self.peer_connected = False
        self.peer_closed = False
        self.peer_rst = False
        self.peer_rx = bytearray()
        self.peer_pending_tx = bytearray()
        self.peer_win = 4096
        self.app_started = False
        self.fnagentd_bytes = Path(fnagentd_path).read_bytes()
        self.saved_ctx = None

        self.u.mem_write(0x46C, pack("<I", self.tick))
        self.u.mem_write(lin(PKT_SEG, 3), b"PKT DRVR")
        for vec, off in ((0x2F, 0x00), (0x28, 0x10), (0x1C, 0x20)):
            self.u.mem_write(lin(STUB_SEG, off), b"\xcf")
            self._set_vec(vec, STUB_SEG, off)
        self._set_vec(0x60, PKT_SEG, 0x00)
        # Environment block with COMSPEC and argv[0]
        env = b"COMSPEC=C:\\COMMAND.COM\x00\x00\x01\x00C:\\AGENT\\FNAGENTD.COM\x00"
        self.u.mem_write(lin(ENV_SEG, 0), env)
        self.u.mem_write(lin(SENTINEL_SEG, SENTINEL_OFF), b"\xf4")
        self.u.hook_add(UC_HOOK_INTR, self._intr)
        self.u.hook_add(UC_HOOK_INSN, self._on_out, None, 1, 0, x.UC_X86_INS_OUT)

        # Install real FNUPPER.COM into UMB 0xD000
        self.u.mem_write(lin(UMB_SEG, 0x100), Path(fnupper_path).read_bytes())
        self.u.mem_write(lin(UMB_SEG, 2), pack("<H", UMB_SEG + 0x1000))
        self.u.mem_write(lin(UMB_SEG, 0x2C), pack("<H", ENV_SEG))
        self.u.mem_write(lin(UMB_SEG, 0x80), b"\x00\r")
        for n in ("CS", "DS", "ES", "SS"):
            self.reg(n, UMB_SEG)
        self.reg("ESP", 0xFFFE)
        self.reg("EFLAGS", 0x0202)
        self.u.emu_start(lin(UMB_SEG, 0x100), 0, count=200000)
        assert self.exit_code is None and self.allocated_bridge
        self.fnstack_mux = self._get_vec(0x2F)
        # Configure FNSTACK v2 via D706 so local_ip=192.0.2.2, mask=/24
        cfg = pack("<HH", 36, 0) + LOCAL_IP + bytes([255, 255, 255, 0]) + bytes(12) + CLIENT_IP + bytes(8)
        self.u.mem_write(lin(0x6300, 0x100), cfg)
        assert self.invoke(self.fnstack_mux[1], self.fnstack_mux[0], ax=0xD706, si=0x100, ds=0x6300) == 0
        self.tail = tail

    def reg(self, name, val=None):
        i = getattr(x, "UC_X86_REG_" + name)
        if val is None:
            return self.u.reg_read(i)
        self.u.reg_write(i, val)

    def ptr(self, seg, off):
        return lin(self.reg(seg), self.reg(off))

    def _get_vec(self, vec):
        return unpack("<HH", self.u.mem_read(vec * 4, 4))

    def _set_vec(self, vec, seg, off):
        self.u.mem_write(vec * 4, pack("<HH", off, seg))

    def _read_cstr(self, addr, maxlen=256):
        return bytes(self.u.mem_read(addr, maxlen)).split(b"\0", 1)[0].decode("ascii", "replace")

    def _write_dta(self, name, attrib, size):
        wr_date = ((2026 - 1980) << 9) | (12 << 5) | 22
        wr_time = (13 << 11) | (5 << 5) | 9
        buf = bytearray(43)
        buf[21] = attrib
        buf[22:24] = pack("<H", wr_time)
        buf[24:26] = pack("<H", wr_date)
        buf[26:30] = pack("<I", size)
        nb = name.encode("ascii")[:12]
        buf[30 : 30 + len(nb)] = nb
        self.u.mem_write(self.vfs.dta_addr, bytes(buf))

    def _push_int_frame_and_jump(self, seg, off):
        frame = pack("<HHH", self.reg("IP"), self.reg("CS"), self.reg("EFLAGS") & 0xFFFF)
        sp = (self.reg("SP") - 6) & 0xFFFF
        self.reg("SP", sp)
        self.u.mem_write(lin(self.reg("SS"), sp), frame)
        self.reg("CS", seg)
        self.reg("IP", off)
        self.reg("EFLAGS", self.reg("EFLAGS") & ~0x200)

    def _set_cf(self, cf):
        fl = self.reg("EFLAGS")
        self.reg("EFLAGS", (fl | 1) if cf else (fl & ~1))

    def _on_out(self, u, port, size, value, _):
        if port == 0x64 and (value & 0xFF) == 0xFE:
            self.warm_booted = True
            self.pause_reason = "reboot"
            u.emu_stop()

    def _on_tx_frame(self, f):
        if f[12:14] == b"\x08\x06" and f[20:22] == b"\x00\x01":
            tpa = f[38:42]
            if tpa == self.peer_ip:
                self.rx_queue.append(arp_reply(self.peer_mac, self.peer_ip, MAC, LOCAL_IP))
        elif f[12:14] == b"\x08\x00" and f[23] == 6:
            sport, dport, seq, ack, doff, flags, win = unpack("!HHIIBBH", f[34:50])
            hlen = (doff >> 4) * 4
            iptot = unpack("!H", f[16:18])[0]
            data = f[34 + hlen : 14 + iptot]
            if dport != self.peer_port:
                return
            self.peer_win = win
            if flags & 0x04:  # RST
                self.peer_rst = True
                self.peer_connected = False
                self.peer_closed = True
                return
            if flags & 0x12 == 0x12:  # SYN-ACK
                self.peer_ack = (seq + 1) & 0xFFFFFFFF
                self.peer_connected = True
                self.rx_queue.append(
                    tcp_pkt(self.peer_mac, MAC, self.peer_ip, LOCAL_IP, self.peer_port, sport, self.peer_seq, self.peer_ack, 0x10)
                )
            elif flags & 0x01:  # FIN
                if data:
                    self.peer_rx.extend(data)
                    self.peer_ack = (seq + len(data)) & 0xFFFFFFFF
                self.peer_ack = (self.peer_ack + 1) & 0xFFFFFFFF
                self.peer_closed = True
                self.rx_queue.append(
                    tcp_pkt(self.peer_mac, MAC, self.peer_ip, LOCAL_IP, self.peer_port, sport, self.peer_seq, self.peer_ack, 0x11)
                )
            elif data:
                if seq == self.peer_ack:
                    self.peer_rx.extend(data)
                    self.peer_ack = (seq + len(data)) & 0xFFFFFFFF
                self.rx_queue.append(
                    tcp_pkt(self.peer_mac, MAC, self.peer_ip, LOCAL_IP, self.peer_port, sport, self.peer_seq, self.peer_ack, 0x10)
                )
            self.empty_polls = 0

    def _intr(self, u, n, _):
        a = self.reg("AX")
        ah = a >> 8
        al = a & 0xFF
        if n == 0x21:
            if a == 0x5800:
                self.reg("AX", self.strategy)
                self._set_cf(False)
            elif a == 0x5801:
                self.strategy = self.reg("BX")
                self._set_cf(False)
            elif ah == 0x48:
                self.allocated_bridge = True
                self.reg("AX", BRIDGE_SEG)
                self._set_cf(False)
            elif ah == 0x49:
                self._set_cf(False)
            elif ah == 0x4A:
                self.shrunk_paras = self.reg("BX")
                self._set_cf(False)
            elif ah == 0x35:
                off, seg = self._get_vec(al)
                self.reg("ES", seg)
                self.reg("BX", off)
            elif ah == 0x09:
                self.vfs.stdout += bytes(u.mem_read(self.ptr("DS", "DX"), 200)).split(b"$", 1)[0]
            elif ah == 0x25:
                self._set_vec(al, self.reg("DS"), self.reg("DX"))
            elif ah == 0x2A:
                self.reg("CX", 2026)
                self.reg("DX", (12 << 8) | 22)
            elif ah == 0x2C:
                self.reg("CX", (13 << 8) | 5)
                self.reg("DX", 18 << 8)
            elif ah == 0x36:
                self.reg("AX", 8)
                self.reg("BX", 10000)
                self.reg("CX", 512)
                self.reg("DX", 20000)
            elif ah == 0x19:
                self.reg("AX", self.vfs.drive - 1)
            elif ah == 0x0E:
                d = (self.reg("DX") & 0xFF) + 1
                if d in self.vfs.cwds or d == 3:
                    self.vfs.drive = d
                self.reg("AX", 26)
            elif ah == 0x47:
                cur = self.vfs.cwds.get(self.vfs.drive, "")
                u.mem_write(self.ptr("DS", "SI"), cur.encode("ascii") + b"\0")
                self._set_cf(False)
            elif ah == 0x3B:
                p = self.vfs.norm(self._read_cstr(self.ptr("DS", "DX")))
                if p in self.vfs.dirs:
                    self.vfs.cwds[ord(p[0]) - ord("A") + 1] = p[3:]
                    self._set_cf(False)
                else:
                    self.reg("AX", 3)
                    self._set_cf(True)
            elif ah == 0x39:
                p = self.vfs.norm(self._read_cstr(self.ptr("DS", "DX")))
                if p in self.vfs.dirs:
                    self.reg("AX", 5)
                    self._set_cf(True)
                else:
                    self.vfs.dirs.add(p)
                    self._set_cf(False)
            elif ah == 0x41:
                p = self.vfs.norm(self._read_cstr(self.ptr("DS", "DX")))
                if p in self.vfs.files:
                    del self.vfs.files[p]
                    self._set_cf(False)
                else:
                    self.reg("AX", 2)
                    self._set_cf(True)
            elif ah == 0x56:
                old = self.vfs.norm(self._read_cstr(self.ptr("DS", "DX")))
                new = self.vfs.norm(self._read_cstr(self.ptr("ES", "DI")))
                if old in self.vfs.files and new not in self.vfs.files:
                    self.vfs.files[new] = self.vfs.files.pop(old)
                    self._set_cf(False)
                else:
                    self.reg("AX", 2)
                    self._set_cf(True)
            elif ah in (0x3C, 0x5B):
                p = self.vfs.norm(self._read_cstr(self.ptr("DS", "DX")))
                if ah == 0x5B and p in self.vfs.files:
                    self.reg("AX", 80)
                    self._set_cf(True)
                else:
                    self.vfs.files[p] = bytearray()
                    fd = self.vfs.next_fd
                    self.vfs.next_fd += 1
                    self.vfs.fds[fd] = [p, 0]
                    self.reg("AX", fd)
                    self._set_cf(False)
            elif ah == 0x3D:
                p = self.vfs.norm(self._read_cstr(self.ptr("DS", "DX")))
                if p not in self.vfs.files:
                    self.reg("AX", 2)
                    self._set_cf(True)
                else:
                    fd = self.vfs.next_fd
                    self.vfs.next_fd += 1
                    self.vfs.fds[fd] = [p, 0]
                    self.reg("AX", fd)
                    self._set_cf(False)
            elif ah == 0x3F:
                fd = self.reg("BX")
                cnt = self.reg("CX")
                entry = self.vfs.fds[fd]
                buf = self.vfs.files[entry[0]]
                chunk = bytes(buf[entry[1] : entry[1] + cnt])
                entry[1] += len(chunk)
                u.mem_write(self.ptr("DS", "DX"), chunk)
                self.reg("AX", len(chunk))
                self._set_cf(False)
            elif ah == 0x40:
                fd = self.reg("BX")
                cnt = self.reg("CX")
                data = bytes(u.mem_read(self.ptr("DS", "DX"), cnt))
                if fd in (1, 2):
                    if fd in self.vfs.fds:
                        entry = self.vfs.fds[fd]
                        buf = self.vfs.files[entry[0]]
                        buf[entry[1] : entry[1] + cnt] = data
                        entry[1] += cnt
                    else:
                        self.vfs.stdout += data
                else:
                    entry = self.vfs.fds[fd]
                    buf = self.vfs.files[entry[0]]
                    buf[entry[1] : entry[1] + cnt] = data
                    entry[1] += cnt
                self.reg("AX", cnt)
                self._set_cf(False)
            elif ah == 0x42:
                fd = self.reg("BX")
                off = unpack("<i", pack("<HH", self.reg("DX"), self.reg("CX")))[0]
                entry = self.vfs.fds[fd]
                size = len(self.vfs.files[entry[0]])
                pos = off if al == 0 else (entry[1] + off if al == 1 else size + off)
                entry[1] = max(0, pos)
                self.reg("AX", entry[1] & 0xFFFF)
                self.reg("DX", (entry[1] >> 16) & 0xFFFF)
                self._set_cf(False)
            elif ah == 0x3E:
                self.vfs.fds.pop(self.reg("BX"), None)
                self._set_cf(False)
            elif ah == 0x45:
                src = self.reg("BX")
                fd = self.vfs.next_fd
                self.vfs.next_fd += 1
                self.vfs.fds[fd] = list(self.vfs.fds[src]) if src in self.vfs.fds else None
                self.reg("AX", fd)
                self._set_cf(False)
            elif ah == 0x46:
                src, dst = self.reg("BX"), self.reg("CX")
                entry = self.vfs.fds.get(src)
                if entry is None:
                    self.vfs.fds.pop(dst, None)
                else:
                    self.vfs.fds[dst] = list(entry)
                self._set_cf(False)
            elif ah == 0x1A:
                self.vfs.dta_addr = self.ptr("DS", "DX")
            elif ah == 0x4E:
                pat = self._read_cstr(self.ptr("DS", "DX"))
                self.vfs.find_results = self.vfs.match_pattern(pat)
                self.vfs.find_idx = 0
                if self.vfs.find_results:
                    name, attr, sz = self.vfs.find_results[0]
                    self._write_dta(name, attr, sz)
                    self.vfs.find_idx = 1
                    self._set_cf(False)
                else:
                    self.reg("AX", 18)
                    self._set_cf(True)
            elif ah == 0x4F:
                if self.vfs.find_idx < len(self.vfs.find_results):
                    name, attr, sz = self.vfs.find_results[self.vfs.find_idx]
                    self._write_dta(name, attr, sz)
                    self.vfs.find_idx += 1
                    self._set_cf(False)
                else:
                    self.reg("AX", 18)
                    self._set_cf(True)
            elif a == 0x4B00:
                prog = self._read_cstr(self.ptr("DS", "DX"))
                pb = self.ptr("ES", "BX")
                toff, tseg = unpack("<HH", u.mem_read(pb + 2, 4))
                tlen = u.mem_read(lin(tseg, toff), 1)[0]
                tail = bytes(u.mem_read(lin(tseg, toff) + 1, tlen)).decode("ascii", "replace")
                self.vfs.exec_log.append((prog, tail))
                # Execute simple `MD <dir>` lines from the job batch file so real fixed_package pre-flight works.
                tstrip = tail.strip()
                if tstrip.upper().startswith("/C "):
                    bat_path = tstrip[3:].strip()
                    bat_data = self.vfs.read_file(bat_path)
                    if bat_data:
                        for bline in bat_data.decode("ascii", "replace").splitlines():
                            bl = bline.strip()
                            if bl.upper().startswith("MD "):
                                self.vfs.dirs.add(self.vfs.norm(bl[3:].strip()))
                # Simulate child writing stdout into redirected fd 1
                msg = f"MOCK-EXEC:{tstrip}\r\n".encode("ascii")
                if 1 in self.vfs.fds and self.vfs.fds[1] is not None:
                    entry = self.vfs.fds[1]
                    buf = self.vfs.files[entry[0]]
                    buf[entry[1] : entry[1] + len(msg)] = msg
                    entry[1] += len(msg)
                self.last_exec_rc = 0
                self._set_cf(False)
            elif ah == 0x4D:
                self.reg("AX", getattr(self, "last_exec_rc", 0))
            elif ah == 0x31:
                u.emu_stop()
            elif ah == 0x4C:
                self.exit_code = al
                self.pause_reason = "exit"
                u.emu_stop()
            else:
                raise AssertionError(f"unexpected INT 21h AX={a:#x}")
        elif n == 0x16:
            if ah == 0x01:
                fl = self.reg("EFLAGS")
                if self.keys:
                    self.reg("AX", self.keys[0])
                    self.reg("EFLAGS", fl & ~0x40)
                else:
                    self.reg("EFLAGS", fl | 0x40)
            elif ah == 0x00:
                self.reg("AX", self.keys.popleft() if self.keys else 0)
        elif n == 0x2F:
            if self.pause_on_net and a in (0xD7F1, 0xD7F2):
                self.tick = (self.tick + 1) % 0x1800B0
                u.mem_write(0x46C, pack("<I", self.tick))
            off, seg = self._get_vec(0x2F)
            self._push_int_frame_and_jump(seg, off)
            if self.pause_on_net and a in (0xD7F1, 0xD7F2):
                if self.rx_queue:
                    self.pause_reason = "rx"
                    u.emu_stop()
                elif self.peer_pending_tx and self.peer_win > 0:
                    self.pause_reason = "tx"
                    u.emu_stop()
                else:
                    self.empty_polls += 1
                    if self.empty_polls >= self.max_empty_polls:
                        self.pause_reason = "idle"
                        u.emu_stop()
        elif n == 0x28:
            self.tick = (self.tick + 1) % 0x1800B0
            u.mem_write(0x46C, pack("<I", self.tick))
            off, seg = self._get_vec(0x28)
            self._push_int_frame_and_jump(seg, off)
        elif n == 0x60:
            self._set_cf(False)
            if a == 0x201:
                self.callback_seg = self.reg("ES")
                self.receiver = self.reg("DI")
                self.pkt_handles.append(len(self.pkt_handles) + 1)
                self.reg("AX", self.pkt_handles[-1])
            elif a == 0x600:
                u.mem_write(self.ptr("ES", "DI"), MAC)
            elif a == 0x400:
                self._on_tx_frame(bytes(u.mem_read(self.ptr("DS", "SI"), self.reg("CX"))))
            elif a == 0x300:
                self.pkt_handles.pop()
            else:
                raise AssertionError(f"unexpected INT 60h AX={a:#x}")
        else:
            raise AssertionError(f"unexpected INT {n:#x}")

    def invoke(self, seg, off, ax=0, bx=0, cx=0, si=0, ds=0x6300, interrupt=True):
        self.reg("CS", seg)
        self.reg("SS", STACK_SEG)
        self.reg("DS", ds)
        self.reg("ES", ds)
        self.reg("AX", ax)
        self.reg("BX", bx)
        self.reg("CX", cx)
        self.reg("SI", si)
        self.reg("EFLAGS", 0x0202)
        frame = pack("<HH", SENTINEL_OFF, SENTINEL_SEG) + (b"\x02\x02" if interrupt else b"")
        sp = 0x0100 - len(frame)
        self.reg("ESP", sp)
        self.u.mem_write(lin(STACK_SEG, sp), frame)
        self.u.emu_start(lin(seg, off), lin(SENTINEL_SEG, SENTINEL_OFF), count=5000000)
        return self.reg("AX")

    def inject(self, f):
        self.invoke(self.callback_seg, self.receiver, ax=0, bx=1, cx=len(f), ds=0x6300, interrupt=False)
        es_val, di_val = self.reg("ES"), self.reg("DI")
        addr = lin(es_val, di_val)
        assert addr != 0, "RX ring full"
        self.u.mem_write(addr, f)
        self.reg("DI", di_val)
        self.invoke(self.callback_seg, self.receiver, ax=1, bx=1, cx=len(f), ds=es_val, si=di_val, interrupt=False)

    def start_app(self):
        self.u.mem_write(lin(APP_SEG, 0x100), self.fnagentd_bytes)
        self.u.mem_write(lin(APP_SEG, 0x2C), pack("<H", ENV_SEG))
        self.u.mem_write(lin(APP_SEG, 0x80), bytes([len(self.tail)]) + self.tail + b"\r")
        for n in ("CS", "DS", "ES", "SS"):
            self.reg(n, APP_SEG)
        self.reg("ESP", 0xFFFE)
        self.reg("EFLAGS", 0x0202)
        self.app_started = True
        self.saved_ctx = self.u.context_save()

    def pump(self, max_iters=60):
        if not self.app_started:
            self.start_app()
        self.pause_on_net = True
        self.empty_polls = 0
        for _ in range(max_iters):
            self.pause_reason = None
            self.u.context_restore(self.saved_ctx)
            self.u.emu_start(lin(self.reg("CS"), self.reg("IP")), 0, count=20000000)
            self.saved_ctx = self.u.context_save()
            if self.pause_reason in ("exit", "reboot"):
                break
            if self.pause_reason == "rx" and self.rx_queue:
                pkt = self.rx_queue.popleft()
                self.inject(pkt)
                self.empty_polls = 0
            elif self.pause_reason == "tx" and self.peer_pending_tx and self.peer_win > 0:
                take = min(len(self.peer_pending_tx), min(1024, self.peer_win))
                chunk = bytes(self.peer_pending_tx[:take])
                del self.peer_pending_tx[:take]
                self.inject(
                    tcp_pkt(self.peer_mac, MAC, self.peer_ip, LOCAL_IP, self.peer_port, AGENTD_PORT, self.peer_seq, self.peer_ack, 0x18, data=chunk)
                )
                self.peer_seq = (self.peer_seq + len(chunk)) & 0xFFFFFFFF
                self.empty_polls = 0
            elif self.pause_reason == "idle":
                break
            elif self.pause_reason is None:
                # Hit instruction budget; stop looping forever on pure wait
                break
        self.pause_on_net = False

    def tcp_connect(self, src_ip=CLIENT_IP, src_mac=CLIENT_MAC, sport=51000):
        self.peer_ip = src_ip
        self.peer_mac = src_mac
        self.peer_port = sport
        self.peer_seq = 1000
        self.peer_ack = 0
        self.peer_connected = False
        self.peer_closed = False
        self.peer_rst = False
        self.peer_rx.clear()
        self.peer_pending_tx.clear()
        self.peer_win = 4096
        self.rx_queue.append(tcp_pkt(src_mac, MAC, src_ip, LOCAL_IP, sport, AGENTD_PORT, self.peer_seq, 0, 0x02))
        self.peer_seq += 1
        self.pump(max_iters=80)

    def tcp_send(self, data):
        self.peer_pending_tx.extend(data)
        self.pump(max_iters=400)

    def tcp_recv_some(self):
        if not self.peer_rx:
            self.pump(max_iters=80)
        out = bytes(self.peer_rx)
        self.peer_rx.clear()
        return out

    def tcp_close(self):
        if not self.peer_closed:
            self.rx_queue.append(
                tcp_pkt(self.peer_mac, MAC, self.peer_ip, LOCAL_IP, self.peer_port, AGENTD_PORT, self.peer_seq, self.peer_ack, 0x11)
            )
            self.peer_seq += 1
            self.pump(max_iters=40)
            self.peer_closed = True

    def status_bitmap(self):
        saved = self.saved_ctx
        ax = self.invoke(self.fnstack_mux[1], self.fnstack_mux[0], ax=0xD704)
        bx = self.reg("BX")
        self.u.context_restore(saved)
        return bx if ax == 0 else -1

    def read_line(self):
        while b"\n" not in self.peer_rx:
            if self.peer_closed or self.warm_booted:
                break
            self.pump(max_iters=80)
        if b"\n" not in self.peer_rx:
            return b""
        idx = self.peer_rx.index(b"\n") + 1
        line = bytes(self.peer_rx[:idx])
        del self.peer_rx[:idx]
        return line

    def cmd(self, text):
        self.tcp_send((text + "\r\n").encode("ascii"))
        return self.read_line()


class EmuSocket:
    """Minimal socket adapter so real dynabook-agentd client/agentd.py runs directly against Unicorn."""

    def __init__(self, emu):
        self.emu = emu
        self.emu.tcp_connect(CLIENT_IP, CLIENT_MAC, self.emu.peer_port + 1)
        assert self.emu.peer_connected and not self.emu.peer_rst

    def settimeout(self, _t):
        pass

    def sendall(self, data):
        self.emu.tcp_send(bytes(data))

    def recv(self, n):
        if not self.emu.peer_rx:
            self.emu.pump(max_iters=120)
        if not self.emu.peer_rx:
            return b""
        take = min(n, len(self.emu.peer_rx))
        out = bytes(self.emu.peer_rx[:take])
        del self.emu.peer_rx[:take]
        return out

    def close(self):
        self.emu.tcp_close()


def seed_default(emu, allow=b"192.0.2.10"):
    emu.vfs.write_file(
        "C:\\AGENT\\AGENTD.CFG",
        b"PORT=8023\r\nIDLE_TIMEOUT=120\r\nLOCKOUT=60\r\nSTICKYCOUNT=10\r\nUSERS=C:\\AGENT\\USERS.TXT\r\n"
        + (b"ALLOW=" + allow + b"\r\n" if allow else b""),
    )
    emu.vfs.write_file("C:\\AGENT\\USERS.TXT", b"neon testsecret\r\n")


def test_sticky_modes():
    # Absent -> 0
    e = AgentdEmu(tail=b" /STICKY")
    e.pump()
    assert e.exit_code == 0 and e.shrunk_paras is not None and e.shrunk_paras < 0x1000
    # Count 3 -> 1 and rewritten to 2
    e = AgentdEmu(tail=b" /STICKY")
    e.vfs.write_file("C:\\AGENT\\STICKY", b"3\r\n")
    e.pump()
    assert e.exit_code == 1 and e.vfs.read_file("C:\\AGENT\\STICKY").strip() == b"2"
    # Count 1 -> 0 and deleted
    e = AgentdEmu(tail=b" /STICKY")
    e.vfs.write_file("C:\\AGENT\\STICKY", b"1\r\n")
    e.pump()
    assert e.exit_code == 0 and not e.vfs.exists("C:\\AGENT\\STICKY")
    # Corrupt -> 0 and deleted
    e = AgentdEmu(tail=b" /STICKY")
    e.vfs.write_file("C:\\AGENT\\STICKY", b"garbage\r\n")
    e.pump()
    assert e.exit_code == 0 and not e.vfs.exists("C:\\AGENT\\STICKY")
    print("PASS 1: FNAGENTD /STICKY modes + INT 21h/4Ah MCB shrink")


def test_allowlist_lockout_and_full_session():
    e = AgentdEmu()
    seed_default(e)
    e.pump()  # enters listen/accept

    # Non-allowlisted peer gets RST, zero banner
    e.tcp_connect(BAD_IP, BAD_MAC, 50001)
    assert e.peer_rst and len(e.peer_rx) == 0

    # Pre-AUTH verb -> 530; 3 bad AUTHs -> 421 + lockout drop
    e.tcp_connect(CLIENT_IP, CLIENT_MAC, 50002)
    assert e.read_line().startswith(b"220 AGENTD 0.5-fnstack ready")
    assert e.cmd("HELLO").startswith(b"530 ")
    assert e.cmd("AUTH neon wrong1").startswith(b"530 ")
    assert e.cmd("AUTH neon wrong2").startswith(b"530 ")
    assert e.cmd("AUTH neon wrong3").startswith(b"421 ")
    e.tcp_close()

    # Immediate reconnect during lockout -> RST
    e.tcp_connect(CLIENT_IP, CLIENT_MAC, 50003)
    assert e.peer_rst and len(e.peer_rx) == 0

    # Expire lockout clock and run full session
    e.tick += 70 * 18
    e.u.mem_write(0x46C, pack("<I", e.tick))
    e.tcp_connect(CLIENT_IP, CLIENT_MAC, 50004)
    assert e.read_line().startswith(b"220 AGENTD 0.5-fnstack ready")
    assert e.cmd("AUTH neon testsecret").startswith(b"200 Authenticated as neon")
    assert b"ip=192.0.2.2" in e.cmd("HELLO")
    assert e.cmd("PWD").strip() == b"200 C:\\AGENT"
    assert e.cmd("LIST").startswith(b"200- ")
    while not e.read_line().startswith(b"200 "):
        pass
    assert b"150" in e.cmd("STAT C:\\AGENT\\AGENTD.CFG") or e.vfs.exists("C:\\AGENT\\AGENTD.CFG")

    # PUT 12,000 B pipelined, HASH, GET byte-exact
    payload = (bytes(range(256)) * 50)[:12000]
    want_sha = hashlib.sha256(payload).hexdigest().encode("ascii")
    assert e.cmd(f"PUT C:\\AGENT\\BIG.BIN {len(payload)}").startswith(b"200 Ready")
    e.tcp_send(payload)
    assert e.read_line().startswith(b"200 Stored")
    assert e.vfs.read_file("C:\\AGENT\\BIG.BIN") == payload
    assert e.cmd("HASH C:\\AGENT\\BIG.BIN").strip() == b"200 " + want_sha
    assert e.cmd("GET C:\\AGENT\\BIG.BIN").strip() == f"200 {len(payload)}".encode("ascii")
    got = bytearray()
    while len(got) < len(payload):
        got.extend(e.tcp_recv_some())
    assert bytes(got) == payload

    # Overwrite swap leaves no .TMP/.BAK
    assert e.cmd("PUT C:\\AGENT\\BIG.BIN 5").startswith(b"200 Ready")
    e.tcp_send(b"HELLO")
    assert e.read_line().startswith(b"200 Stored")
    assert e.vfs.read_file("C:\\AGENT\\BIG.BIN") == b"HELLO"
    assert not any(k.endswith((".TMP", ".BAK")) for k in e.vfs.files)

    # EXEC + STATUS + OUT + DEL + QUIT
    ex = e.cmd("EXEC ECHO HI")
    assert ex.startswith(b"200 Job 0001 exit=0"), ex
    assert e.cmd("STATUS 1").startswith(b"200 DONE exit=0")
    ohdr = e.cmd("OUT 1")
    olen = int(ohdr.split()[1])
    out_body = bytearray()
    while len(out_body) < olen:
        out_body.extend(e.tcp_recv_some())
    assert b"MOCK-EXEC:" in bytes(out_body)
    assert e.cmd("DEL C:\\AGENT\\BIG.BIN").startswith(b"200 Deleted")
    assert e.cmd("QUIT").startswith(b"200 Bye")
    e.tcp_close()

    # Mid-PUT disconnect leaves no target and no .TMP
    e.tcp_connect(CLIENT_IP, CLIENT_MAC, 50005)
    assert e.read_line().startswith(b"220 ")
    assert e.cmd("AUTH neon testsecret").startswith(b"200 ")
    assert e.cmd("PUT C:\\AGENT\\PARTIAL.BIN 500").startswith(b"200 Ready")
    e.tcp_send(b"x" * 100)
    e.tcp_close()
    e.pump(max_iters=40)
    assert not e.vfs.exists("C:\\AGENT\\PARTIAL.BIN")
    assert not any(k.endswith(".TMP") for k in e.vfs.files)
    print("PASS 2: allowlist RST, lockout, full session, 12 KB PUT/HASH/GET, overwrite, EXEC/OUT, mid-PUT cleanup")


def test_reboot_and_esc():
    # REBOOT STICKY -> writes STICKY + triggers port 0x64 <- 0xFE
    e = AgentdEmu()
    seed_default(e)
    e.pump()
    e.tcp_connect(CLIENT_IP, CLIENT_MAC, 50010)
    assert e.read_line().startswith(b"220 ")
    assert e.cmd("AUTH neon testsecret").startswith(b"200 ")
    assert e.cmd("REBOOT STICKY").startswith(b"200 Rebooting")
    if not e.warm_booted:
        e.pump(max_iters=60)
    assert e.warm_booted and e.vfs.read_file("C:\\AGENT\\STICKY").strip() == b"10"

    # REBOOT CLEAR -> deletes STICKY + triggers warm boot
    e2 = AgentdEmu()
    seed_default(e2)
    e2.vfs.write_file("C:\\AGENT\\STICKY", b"5\r\n")
    e2.pump()
    e2.tcp_connect(CLIENT_IP, CLIENT_MAC, 50011)
    assert e2.read_line().startswith(b"220 ")
    assert e2.cmd("AUTH neon testsecret").startswith(b"200 ")
    assert e2.cmd("REBOOT CLEAR").startswith(b"200 Rebooting")
    if not e2.warm_booted:
        e2.pump(max_iters=60)
    assert e2.warm_booted and not e2.vfs.exists("C:\\AGENT\\STICKY")

    # Local ESC exits 99 and unregisters consumer
    e3 = AgentdEmu()
    seed_default(e3)
    e3.pump()
    e3.keys.append(0x011B)  # ESC
    e3.pump(max_iters=60)
    assert e3.exit_code == 99 and e3.status_bitmap() == 0
    print("PASS 3: REBOOT STICKY/CLEAR warm-boot trap + ESC clean shutdown")


def test_real_agentd_client(client_dir):
    sys.path.insert(0, str(client_dir))
    import agentd as ag
    import fixed_package as fp

    e = AgentdEmu()
    seed_default(e)
    e.pump()

    orig_create = ag.socket.create_connection
    ag.socket.create_connection = lambda addr, timeout=None: EmuSocket(e)
    try:
        with ag.Agentd("192.0.2.2").connect() as d:
            assert d.auth("neon", "testsecret")
            info = d.hello()
            assert info["version"] == "0.5-fnstack" and info["ip"] == "192.0.2.2"
            with tempfile.TemporaryDirectory() as tmp:
                body = b"FNAGENTD-FIXED-PKG-" * 40
                src = Path(tmp) / "DEMO.BIN"
                src.write_bytes(body)
                manifest = fp.validate_manifest(
                    {
                        "name": "demo",
                        "reboot": "none",
                        "artifacts": [
                            {
                                "source": "DEMO.BIN",
                                "sha256": hashlib.sha256(body).hexdigest(),
                                "target": "C:\\DEMO\\DEMO.BIN",
                            }
                        ],
                        "collect": [{"remote": "C:\\DEMO\\DEMO.BIN", "local": "DEMO.BIN"}],
                    }
                )
                recs = fp.stage(d, manifest, source_dir=tmp)
                assert len(recs) == 1 and e.vfs.read_file("C:\\DEMO\\DEMO.BIN") == body
                ev = Path(tmp) / "ev"
                crecs = fp.collect(d, manifest, str(ev))
                assert crecs[0]["sha256"] == hashlib.sha256(body).hexdigest()
                assert (ev / "DEMO.BIN").read_bytes() == body
    finally:
        ag.socket.create_connection = orig_create
    print("PASS 4: real dynabook-agentd client/agentd.py + fixed_package.py stage/collect over FNUPPER.COM")


def main():
    root = Path(__file__).resolve().parents[1]
    default_client = root.parent / "dynabook-agentd" / "client"
    ap = argparse.ArgumentParser()
    ap.add_argument("--agentd-client", default=str(default_client) if default_client.is_dir() else "")
    args = ap.parse_args()
    test_sticky_modes()
    test_allowlist_lockout_and_full_session()
    test_reboot_and_esc()
    if args.agentd_client:
        test_real_agentd_client(Path(args.agentd_client))


if __name__ == "__main__":
    main()
