"""Run with python3 tests/player/run.py after scripts/blood pkg fetch on macOS."""
import hashlib
import json
import os
from pathlib import Path
import socket
import subprocess
import tempfile
import time

ROOT = Path(__file__).resolve().parents[2]
GEN = "a" * 32


def now():
    return time.clock_gettime_ns(time.CLOCK_MONOTONIC) // 1_000_000


def wire(**fields):
    return json.dumps(fields, separators=(",", ":")).encode() + b"\n"


def check(exe, loss):
    child, peer = socket.socketpair()
    with child, peer:
        assert child.fileno() == 3, "run with descriptor 3 free"
        peer.settimeout(6)
        with subprocess.Popen([exe, loss], pass_fds=(3,)) as proc:
            child.close()
            try:
                peer.sendall(wire(generation=GEN, deadline=now() + 4500))
                with peer.makefile("rb") as stream:
                    assert stream.readline() == wire(generation=GEN, fence="ready", sequence=0, frame=0, digest="")
                    # Reject an old generation, acknowledge an identical Publish
                    # without redrawing, then replace blue with green.
                    for gen, frame, pixel in (("c"*32, 1, "ff0000"), (GEN, 1, "0000ff"),
                                              (GEN, 2, "0000ff"), (GEN, 3, "00ff00")):
                        digest = hashlib.sha256(f"RGB8/1/1/{pixel}".encode()).hexdigest()
                        peer.sendall(wire(generation=gen, frame=frame, deadline=now() + 1900,
                                          digest=digest, width=1, height=1, offset=0, pixels=pixel))
                        if gen == GEN and not (frame == 3 and loss == "route"):
                            assert stream.readline() == wire(generation=GEN, frame=frame, digest=digest)
                    if loss == "owner":
                        peer.shutdown(socket.SHUT_WR)
                    if loss == "lease":
                        peer.sendall(wire(generation="b"*32, deadline=now() + 4800))
                    assert stream.readline() == b""
                assert proc.wait(timeout=6) == 0
            finally:
                if proc.poll() is None:
                    proc.kill()
        print(f"hidden player passed {loss} loss")


def main():
    with tempfile.TemporaryDirectory(prefix="player-test-") as directory:
        work = Path(directory)
        subprocess.run([ROOT / "scripts/trial-probe.sh", "player"],
                       check=True, env=dict(os.environ, TRIAL_BIN=str(work), BLOOD_JOBS="1"))
        exe = work / "player"
        for loss in ("owner", "lease", "route"):
            check(exe, loss)


if __name__ == "__main__":
    main()
