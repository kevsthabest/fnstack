"""Send a bounded 10 Hz measurement train to the configured FNTIME bench."""
import argparse
from ipaddress import IPv4Interface, IPv4Address
import socket
import struct
import time


def train(send, count, clock=time.monotonic, sleep=time.sleep):
    start = previous = clock()
    longest = 0
    for i in range(1, count + 1):
        if i > 1:
            sleep(max(0, previous + 0.1 - clock()))
        now = clock()
        longest = max(longest, now - previous)
        previous = now
        if send(struct.pack('<4sI', b'FNT1', i)) != 8:
            raise OSError('Short UDP send')
    return previous - start, longest


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('interface', type=IPv4Interface, help='peer address with prefix, e.g. 192.0.2.1/24')
    parser.add_argument('client', type=IPv4Address)
    parser.add_argument('--count', type=int, default=600)
    args = parser.parse_args()
    net = args.interface.network
    local = args.interface.ip
    if (not 1 <= args.count <= 12000 or not 1 <= net.prefixlen <= 30
            or args.client == local or args.client not in net
            or any(a in (net.network_address,net.broadcast_address) or a.is_multicast
                   or a.is_unspecified or a.is_reserved for a in (local,args.client))):
        parser.error('Use two distinct LAN hosts and a count from 1 to 12000')
    with socket.socket(type=socket.SOCK_DGRAM) as sock:
        sock.bind((str(local), 8025))
        dest = (str(args.client), 8025)
        elapsed, peak = train(lambda data: sock.sendto(data, dest), args.count)
        print(f'Sent {args.count} in {elapsed:.3f}s, longest host interval {peak:.3f}s')
