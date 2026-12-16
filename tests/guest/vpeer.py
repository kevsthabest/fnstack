#!/usr/bin/env python3
"""Frame-level bench peer for the FNSTACK QEMU guest run.

QEMU's socket netdev (stream mode) exchanges raw ethernet frames prefixed
with a 4-byte big-endian length. This peer plays the 192.0.2.1 host at the
frame level: ARP, one TCP HEALTH exchange on 8023 (RC8 post-login format,
mirroring peer.py), then a UDP echo challenge on 8024. No privileges needed.
"""
import socket, struct, sys, time

MY_MAC = bytes.fromhex("525400120401")
MY_IP = socket.inet_aton("192.0.2.1")
GUEST_IP = socket.inet_aton("192.0.2.2")
SAMPLE = (123, 123, 81, 1, 0, 0, 6, 0, 0, 2, 1, 8976, 360000)
HEALTH = ("200 H1" + "".join(f" {v:08X}" for v in SAMPLE) + "\r\n").encode()

def csum(data):
    if len(data) % 2: data += b"\0"
    s = sum(struct.unpack(f">{len(data)//2}H", data))
    while s >> 16: s = (s & 0xFFFF) + (s >> 16)
    return (~s) & 0xFFFF

def ip_packet(src, dst, proto, payload, ident):
    hdr = struct.pack(">BBHHHBBH", 0x45, 0, 20 + len(payload), ident & 0xFFFF, 0x4000, 64, proto, 0) + src + dst
    hdr = hdr[:10] + struct.pack(">H", csum(hdr)) + hdr[12:]
    return hdr + payload

def eth(dst_mac, src_mac, etype, payload):
    return dst_mac + src_mac + struct.pack(">H", etype) + payload

class Peer:
    def __init__(self, conn):
        self.conn = conn
        self.buf = b""
        self.guest_mac = None
        self.ident = 1
        # TCP state
        self.guest_port = 8023
        self.tcp_state = "LISTEN"
        self.my_seq = 1000
        self.guest_seq = None
        self.got_request = False
        self.replied = False
        self.tcp_pass = False
        # UDP state
        self.udp_payload = None
        self.udp_pass = False
        self.udp_tries = 0
        self.last_udp_send = 0.0

    def send_frame(self, frame):
        self.conn.sendall(struct.pack(">I", len(frame)) + frame)

    def send_ip(self, proto, payload):
        pkt = ip_packet(MY_IP, GUEST_IP, proto, payload, self.ident)
        self.ident += 1
        self.send_frame(eth(self.guest_mac, MY_MAC, 0x0800, pkt))

    def send_tcp(self, flags, payload=b"", ack=None):
        if ack is None: ack = self.guest_seq
        print(f"TCP out: flags={flags:02x} seq={self.my_seq} ack={ack} len={len(payload)}", flush=True)
        hdr = struct.pack(">HHIIBBHHH", 8023, self.guest_port, self.my_seq, ack, 5 << 4, flags, 4096, 0, 0)
        pseudo = MY_IP + GUEST_IP + struct.pack(">BBH", 0, 6, len(hdr) + len(payload))
        hdr = hdr[:16] + struct.pack(">H", csum(pseudo + hdr + payload)) + hdr[18:]
        self.send_ip(6, hdr + payload)
        if payload: self.my_seq += len(payload)
        if flags & 0x02: self.my_seq += 1  # SYN consumes a sequence number
        if flags & 0x01: self.my_seq += 1  # FIN consumes a sequence number

    def send_udp(self, payload):
        hdr = struct.pack(">HHHH", 8024, 8024, 8 + len(payload), 0)
        pseudo = MY_IP + GUEST_IP + struct.pack(">BBH", 0, 17, len(hdr) + len(payload))
        hdr = hdr[:6] + struct.pack(">H", csum(pseudo + hdr + payload)) + hdr[8:]
        self.send_ip(17, hdr + payload)

    def handle(self, frame):
        if len(frame) < 14: return
        dst, src, etype = frame[:6], frame[6:12], struct.unpack(">H", frame[12:14])[0]
        self.guest_mac = src
        body = frame[14:]
        if etype == 0x0806:  # ARP
            if len(body) >= 28 and body[6:8] == b"\x00\x01" and body[24:28] == MY_IP:
                reply = struct.pack(">HHBBH", 1, 0x0800, 6, 4, 2) + MY_MAC + MY_IP + src + body[14:18]
                self.send_frame(eth(src, MY_MAC, 0x0806, reply))
                print("ARP answered", flush=True)
            return
        if etype != 0x0800: return
        if len(body) < 20: return
        proto = body[9]
        src_ip, dst_ip = body[12:16], body[16:20]
        if dst_ip != MY_IP or src_ip != GUEST_IP: return
        ihl = (body[0] & 0x0F) * 4
        total = struct.unpack(">H", body[2:4])[0]
        seg = body[ihl:total] if 20 <= total <= len(body) else body[ihl:]
        if proto == 1:  # ICMP echo -> reply
            if seg and seg[0] == 8:
                reply = b"\x00\x00" + seg[2:]
                reply = reply[:2] + struct.pack(">H", csum(reply)) + reply[4:]
                self.send_ip(1, reply)
            return
        if proto == 17:  # UDP
            if len(seg) < 8: return
            sport, dport, ln = struct.unpack(">HHH", seg[:6])
            data = seg[8:8 + ln - 8]
            if dport == 8024 and self.udp_payload is not None and data == self.udp_payload:
                self.udp_pass = True
                print("UDP PASS", flush=True)
            return
        if proto != 6 or len(seg) < 20: return
        sport, dport, seq, ack = struct.unpack(">HHII", seg[:12])
        if dport != 8023: return
        flags = seg[13]
        print(f"TCP in: sport={sport} flags={flags:02x} seq={seq} ack={ack} len={len(seg) - (seg[12] >> 4) * 4}", flush=True)
        doff = (seg[12] >> 4) * 4
        data = seg[doff:]
        if flags & 0x02:  # SYN
            self.guest_port = sport
            self.guest_seq = seq + 1
            self.tcp_state = "SYNACK"
            self.send_tcp(0x12)  # SYN+ACK
            print("TCP SYN -> SYN-ACK", flush=True)
            return
        if self.tcp_state == "SYNACK" and (flags & 0x10):
            self.tcp_state = "ESTABLISHED"
        if data and seq == self.guest_seq:
            self.guest_seq += len(data)
            if data == b"HEALTH\r\n":
                self.got_request = True
                self.send_tcp(0x10)  # ACK
                self.send_tcp(0x18, HEALTH)  # PSH+ACK with reply
                self.send_tcp(0x11)  # FIN+ACK
                self.replied = True
                print("TCP HEALTH answered, FIN sent", flush=True)
            else:
                self.send_tcp(0x10)
                print("TCP unexpected data:", data, flush=True)
        elif data:
            self.send_tcp(0x10)  # duplicate segment: re-ACK expected seq
        if flags & 0x01:  # FIN from guest
            self.guest_seq = seq + len(data) + 1
            self.send_tcp(0x10)
            if self.got_request and self.replied:
                self.tcp_pass = True
                print("TCP PASS", flush=True)
            self.tcp_state = "CLOSED"

    def pump(self, timeout=0.2):
        self.conn.settimeout(timeout)
        try:
            chunk = self.conn.recv(65536)
            if not chunk: return False
            self.buf += chunk
        except socket.timeout:
            pass
        while len(self.buf) >= 4:
            n = struct.unpack(">I", self.buf[:4])[0]
            if len(self.buf) < 4 + n: break
            frame, self.buf = self.buf[4:4 + n], self.buf[4 + n:]
            try:
                self.handle(frame)
            except Exception as exc:
                print("frame handling error:", exc, flush=True)
        return True

def main():
    srv = socket.socket()
    srv.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    srv.bind(("127.0.0.1", 10099))
    srv.listen(1)
    print("vpeer listening", flush=True)
    conn, _ = srv.accept()
    peer = Peer(conn)
    deadline = time.time() + 240
    while time.time() < deadline:
        if not peer.pump():
            print("QEMU disconnected", flush=True)
            break
        if peer.tcp_pass and peer.udp_payload is None:
            peer.udp_payload = b"FNSTACK" + time.monotonic_ns().to_bytes(8, "big")
            peer.send_udp(peer.udp_payload)
            peer.last_udp_send = time.time()
            peer.udp_tries = 1
            print("UDP challenge sent", flush=True)
        if peer.tcp_pass and not peer.udp_pass and peer.udp_tries < 12 and time.time() - peer.last_udp_send > 0.5:
            peer.send_udp(peer.udp_payload)
            peer.last_udp_send = time.time()
            peer.udp_tries += 1
        if peer.tcp_pass and peer.udp_pass:
            print("VPEER RESULT: TCP PASS + UDP PASS", flush=True)
            peer.pump(1.0)
            return 0
    print(f"VPEER RESULT: tcp_pass={peer.tcp_pass} udp_pass={peer.udp_pass}", flush=True)
    return 1

if __name__ == "__main__":
    sys.exit(main())
