"""Exercise the local input hook in an empty network namespace."""

import socket
import subprocess
import sys

enforce = sys.argv[1] == "enforce"


def receive_count(server):
    server.settimeout(0.05)
    count = 0
    try:
        while True:
            server.recv(32)
            count += 1
    except TimeoutError:
        return count


with (
    socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as v4,
    socket.socket(socket.AF_INET6, socket.SOCK_DGRAM) as v6,
):
    v4.bind(("127.0.0.1", 9999))
    v6.bind(("::1", 9999))
    for server in (v4, v6):
        for _ in range(4):
            server.sendto(b"test", server.getsockname())
    assert receive_count(v4) == (2 if enforce else 4)
    assert receive_count(v6) == (2 if enforce else 4)

rules = subprocess.check_output(
    ["nft", "list", "chain", "inet", "portweir", "udp_9999"], text=True
)
for label in ("total", "ip"):
    line = next(row for row in rules.splitlines() if f'comment "{label}"' in row)
    assert "counter packets 2 " in line, rules

with socket.create_server(("127.0.0.1", 8443)) as listener:
    for _ in range(2):
        with socket.create_connection(listener.getsockname(), timeout=1) as client:
            conn, _ = listener.accept()
            with conn:
                client.sendall(b"ok")
                assert conn.recv(2) == b"ok"
    try:
        socket.create_connection(listener.getsockname(), timeout=0.15).close()
        assert not enforce
    except TimeoutError:
        assert enforce
print(sys.argv[1], "passed")
