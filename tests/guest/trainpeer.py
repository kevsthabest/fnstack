#!/usr/bin/env python3
"""Frame-level FNT1 train sender for the QEMU guest dry run.
Listens for the guest's QEMU socket connection, waits for TRAIN-READY in
the guest serial log, then sends 600 FNT1 UDP frames at 100 ms spacing,
answering ARP for 192.0.2.1 if the guest asks."""
import socket, struct, sys, time

GUEST_MAC = bytes.fromhex('525400123456')
PEER_MAC  = bytes.fromhex('525400123457')
GUEST_IP  = socket.inet_aton('192.0.2.2')
PEER_IP   = socket.inet_aton('192.0.2.1')

def csum(data):
    if len(data) % 2: data += b'\0'
    s = sum(struct.unpack('>%dH' % (len(data)//2), data))
    s = (s >> 16) + (s & 0xffff); s += s >> 16
    return (~s) & 0xffff

def udp_frame(payload):
    udp_len = 8 + len(payload)
    ip_len = 20 + udp_len
    ip = struct.pack('>BBHHHBBH', 0x45, 0, ip_len, 1, 0, 64, 17, 0, ) + PEER_IP + GUEST_IP
    ip = ip[:10] + struct.pack('>H', csum(ip)) + ip[12:]
    udp = struct.pack('>HHHH', 8025, 8025, udp_len, 0)
    pseudo = PEER_IP + GUEST_IP + struct.pack('>BBH', 0, 17, udp_len)
    udp = udp[:6] + struct.pack('>H', csum(pseudo + udp + payload)) + udp[8:]
    return GUEST_MAC + PEER_MAC + struct.pack('>H', 0x0800) + ip + udp + payload

def arp_reply(req):
    # req: full ethernet frame of an ARP request for PEER_IP
    body = req[14:42]
    hw, proto, hlen, plen, oper = struct.unpack('>HHBBH', body[:8])
    sha, spa = body[8:14], body[14:18]
    rep = struct.pack('>HHBBH', hw, proto, hlen, plen, 2) + PEER_MAC + PEER_IP + sha + spa
    return sha + PEER_MAC + struct.pack('>H', 0x0806) + rep

def main():
    srv = socket.socket(); srv.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    srv.bind(('127.0.0.1', 10099)); srv.listen(1)
    print('trainpeer listening', flush=True)
    conn, _ = srv.accept(); conn.settimeout(0.05)
    buf = b''
    def pump(dur):
        nonlocal buf
        end = time.monotonic() + dur
        while time.monotonic() < end:
            try:
                data = conn.recv(65536)
                if data: buf += data
            except socket.timeout:
                pass
            while len(buf) >= 14:
                ln = struct.unpack('>H', buf[12:14])[0]
                frame, buf = buf, b''
                print(f'guest frame etype={ln:#06x} len={len(frame)}', flush=True)
                if ln == 0x0806 and len(frame) >= 42:
                    conn.sendall(struct.pack('>I', len(arp_reply(frame))) + arp_reply(frame))
                    print('ARP answered', flush=True)
                break
    # wait for TRAIN-READY in the guest serial log
    deadline = time.monotonic() + 120
    while time.monotonic() < deadline:
        try:
            if 'TRAIN-READY' in open('/tmp/fnguest/guest.log').read(): break
        except FileNotFoundError: pass
        pump(0.2)
    else:
        print('TRAINPEER RESULT: NO READY MARKER'); return 1
    garp_body = struct.pack('>HHBBH', 1, 0x0800, 6, 4, 2) + PEER_MAC + PEER_IP + PEER_MAC + PEER_IP
    garp = b'\xff'*6 + PEER_MAC + struct.pack('>H', 0x0806) + garp_body
    for _ in range(3):
        conn.sendall(struct.pack('>I', len(garp)) + garp); pump(0.3)
    print('gratuitous ARP sent x3', flush=True)
    start = time.monotonic(); prev = start
    for i in range(1, 601):
        if i > 1:
            delay = prev + 0.1 - time.monotonic()
            if delay > 0: pump(delay)
        prev = time.monotonic()
        fr = udp_frame(struct.pack('<4sI', b'FNT1', i)); conn.sendall(struct.pack('>I', len(fr)) + fr)
    elapsed = time.monotonic() - start
    print(f'Sent 600 in {elapsed:.3f}s', flush=True)
    pump(5)
    print('TRAINPEER RESULT: SENT 600', flush=True)
    return 0

if __name__ == '__main__':
    sys.exit(main())
