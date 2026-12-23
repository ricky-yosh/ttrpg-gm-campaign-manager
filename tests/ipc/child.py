"""Independent descriptor inventory observed after trusted exec."""

import os
import socket
import sys

with socket.socket(fileno=3) as control:
    inherited = []
    for fd in range(4, 256):
        try:
            os.fstat(fd)
        except OSError:
            continue
        inherited.append(fd)
    control.sendall(f"args={len(sys.argv) - 1} extra={inherited}\n".encode())
    control.settimeout(10)
    control.recv(1)
