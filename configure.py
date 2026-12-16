"""Make a separate per-lease bench image, leaving the build unchanged."""
import argparse
import hashlib
from ipaddress import IPv4Address, IPv4Interface
from pathlib import Path


def configure(image, lease, peer):
    fields = {}
    for line in lease.splitlines():
        pair = line.split("#", 1)[0].split()
        if len(pair) >= 2:
            fields[pair[0].upper()] = pair[1]
    if int(fields["PACKETINT"], 0) != 96:
        raise ValueError("Expected INT 60h")
    local = IPv4Interface(fields["IPADDR"] + "/" + fields["NETMASK"])
    net = local.network
    other = IPv4Address(peer)
    gateway = IPv4Address(fields.get("GATEWAY", "0.0.0.0"))
    if local.ip == other or not 1 <= net.prefixlen <= 30:
        raise ValueError("Expected two distinct hosts on a LAN")
    for addr in (local.ip, other):
        if (addr not in net or addr in (net.network_address, net.broadcast_address)
                or addr.is_loopback or addr.packed[0] in (0, 127) or addr.packed[0] >= 224):
            raise ValueError("Invalid LAN host")
    marker = b"FNCONFIG"
    if image.count(marker) != 1:
        raise ValueError("Unexpected image")
    start = image.index(marker) + len(marker)
    return (image[:start] + local.ip.packed + other.packed + net.netmask.packed
            + gateway.packed + image[start + 16:])


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    p.add_argument("lease", type=Path)
    p.add_argument("peer")
    args = p.parse_args()
    data = configure(Path("FNSTACK.COM").read_bytes(), args.lease.read_text(), args.peer)
    Path("FNBENCH.COM").write_bytes(data)
    print("FNBENCH.COM", hashlib.sha256(data).hexdigest())
