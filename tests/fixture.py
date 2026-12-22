import socket
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from configure import configure, configure_probe
from peer import HEALTH

image = Path("FNSTACK.COM").read_bytes()
lease = "PACKETINT 0x60\nIPADDR 10.0.1.2\nNETMASK 255.255.255.0\nGATEWAY 10.0.1.1"
patched = configure(image, lease, "10.0.1.3")
upper = configure(Path("FNUPPER.COM").read_bytes(), lease, "10.0.1.3")
assert b"FNUPPER PSP=" in upper and b"FNUPPER PSP=" not in patched
assert b"FNCONFIG" + bytes([10,0,1,2,10,0,1,3,255,255,255,0,10,0,1,1]) in upper
probe = configure_probe(Path("FNPROBE.COM").read_bytes(), "10.0.1.3")
assert b"FNPROBE1" + bytes.fromhex("1800b4000000571f0a000103") in probe
assert b"FNCONFIG" + bytes([10,0,1,2,10,0,1,3,255,255,255,0,10,0,1,1]) in patched
for peer in ["10.0.1.2", "10.0.1.255", "10.0.2.1", "224.1.1.1"]:
    try:
        configure(image, lease, peer)
    except ValueError:
        continue
    raise AssertionError(peer)
print("Lease validation PASS")
host, client = "127.0.0.1", "127.0.0.2"
if "--loopback" not in sys.argv:
    from unittest.mock import MagicMock, patch
    from io import BytesIO
    from peer import serve

    listener, udp, connection = MagicMock(), MagicMock(), MagicMock()
    listener.__enter__.return_value = listener
    udp.__enter__.return_value = udp
    listener.accept.return_value = connection, (client, 49152)
    connection.makefile.return_value = BytesIO(b"HEALTH\r\n")
    connection.recv.return_value = b""
    udp.recvfrom.side_effect = lambda _: udp.sendto.call_args.args
    with patch("socket.socket", side_effect=[listener, udp]):
        serve(host, client)
    connection.sendall.assert_called_once_with(HEALTH)
    print("Simulated sockets only")
    sys.exit(0)

with subprocess.Popen([sys.executable, "peer.py", host, client], stdout=subprocess.PIPE) as p:
    try:
        assert p.stdout.readline().startswith(b"Ready")
        with socket.socket(type=socket.SOCK_DGRAM) as udp:
            udp.bind((client, 8024))
            udp.settimeout(3)
            with socket.create_connection((host,8023), 3, (client,0)) as tcp:
                tcp.sendall(b"HEALTH\r\n")
                assert tcp.makefile("rb").read() == HEALTH
            data, source = udp.recvfrom(2048)
            udp.sendto(data, source)
            assert p.wait(3) == 0
            print(p.stdout.read().decode())
    finally:
        if p.poll() is None:
            p.kill()


