"""One-shot Phase 0 fixture. Bind only to the chosen bench interface."""
import argparse
import socket
import time


# Fixed synthetic counters following RC8's post-login DIAG format.
SAMPLE = (123, 123, 81, 1, 0, 0, 6, 0, 0, 2, 1, 8976, 360000)
HEALTH = ("200 H1" + "".join(f" {v:08X}" for v in SAMPLE) + "\r\n").encode("ascii")


def serve(host, client):
    with socket.socket() as tcp, socket.socket(type=socket.SOCK_DGRAM) as udp:
        tcp.bind((host, 8023))
        tcp.listen(1)
        udp.bind((host, 8024))
        tcp.settimeout(60)
        print("Ready for", client, flush=True)
        conn, addr = tcp.accept()
        with conn:
            if addr[0] != client:
                raise ValueError("Wrong TCP peer")
            conn.settimeout(10)
            if conn.makefile("rb").readline(9) != b"HEALTH\r\n":
                raise ValueError("Wrong request")
            conn.sendall(HEALTH)
            conn.shutdown(socket.SHUT_WR)
            if conn.recv(1):
                raise ValueError("Expected EOF")
        print("TCP PASS")
        udp.settimeout(0.5)
        payload = b"FNSTACK" + time.monotonic_ns().to_bytes(8, "big")
        for _ in range(12):
            udp.sendto(payload, (client, 8024))
            try:
                reply, source = udp.recvfrom(2048)
            except socket.timeout:
                continue
            if source == (client, 8024) and payload == reply:
                print("UDP PASS")
                return
        raise TimeoutError("Missing echo")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("bind")
    parser.add_argument("client")
    args = parser.parse_args()
    serve(args.bind, args.client)
