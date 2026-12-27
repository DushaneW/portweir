"""Check both sides of the temporary veth pair created by xdp.sh."""

import socket
import subprocess
import sys
import time


def client(address, mode):
    family = socket.AF_INET6 if ":" in address else socket.AF_INET
    with socket.socket(family, socket.SOCK_DGRAM) as sender:
        # Keep each small batch in its own fixed accounting window.
        time.sleep(1.05 - time.monotonic() % 1)
        for _ in range(4):
            sender.sendto(b"ok", (address, 9999))
        with socket.create_connection((address, 8443), timeout=0.4) as first:
            first.sendall(b"ok")
        try:
            socket.create_connection((address, 8443), timeout=0.2).close()
            assert mode == "observe"
        except TimeoutError:
            assert mode == "enforce"


def verify(peer, address, mode):
    family = socket.AF_INET6 if ":" in address else socket.AF_INET
    with (
        socket.socket(family, socket.SOCK_DGRAM) as udp,
        socket.create_server((address, 8443), family=family) as listener,
    ):
        udp.bind((address, 9999))
        udp.settimeout(0.1)
        listener.settimeout(0.3)
        subprocess.run(
            ["nsenter", "-t", peer, "-n", "python3", __file__, "client", address, mode],
            check=True,
            timeout=4,
        )
        conn, _ = listener.accept()
        with conn:
            assert conn.recv(2) == b"ok"
        count = 0
        try:
            while True:
                assert udp.recv(2) == b"ok"
                count += 1
        except TimeoutError:
            assert count == (4 if mode == "observe" else 2), count
        print(address, mode, "passed")


if sys.argv[1] == "client":
    client(sys.argv[2], sys.argv[3])
else:
    for host in ("192.0.2.1", "2001:db8::1"):
        verify(sys.argv[1], host, sys.argv[2])
