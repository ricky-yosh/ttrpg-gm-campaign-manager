#!/usr/bin/env python3
"""Run Gate R's hidden-window probe on macOS after scripts/blood pkg fetch.

Only the disposable workspace contains this test authority. Its two synthetic
publications exercise IPC, wire, Presenter and native Blood UI. It cannot
qualify a production subscription, physical display placement or hardware IME.
"""

import hashlib
import os
from pathlib import Path
import platform
import signal
import socket
import subprocess
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]


def launch(binary, role, *channels):
    # All six socket FDs are still reserved. Duplicate above the 3..5 range
    # before mapping, so no role overwrites a descriptor it still needs.
    copies = [os.dup(channel.fileno()) for channel in channels]
    try:
        actions = [(os.POSIX_SPAWN_DUP2, fd, i) for i, fd in enumerate(copies, 3)]
        return os.posix_spawn(binary, [binary, role], os.environ, file_actions=actions)
    finally:
        for fd in copies:
            os.close(fd)


def exercise(binary):
    children = {}
    try:
        player, frames = socket.socketpair()
        gm, control = socket.socketpair()
        data, notices = socket.socketpair()
        with player, frames, gm, control, data, notices:
            children[launch(binary, "player", player)] = "player"
            children[launch(binary, "gm", gm, data)] = "gm"
            children[launch(binary, "owner", frames, control, notices)] = "owner"
        deadline = time.monotonic() + 20
        while children:
            for pid, role in list(children.items()):
                done, status = os.waitpid(pid, os.WNOHANG)
                if done:
                    del children[pid]
                    if status:
                        raise SystemExit(f"R probe {role} exited {os.waitstatus_to_exitcode(status)}")
            if time.monotonic() >= deadline:
                raise SystemExit(f"R probe timed out waiting for {list(children.values())}")
            time.sleep(0.02)
    finally:
        for pid in children:
            os.kill(pid, signal.SIGKILL)
            os.waitpid(pid, 0)
    print("Passed 3 in-order hints during composition, 2 ACKs, 1 redraw and blank on loss.")


def check(work):
    subprocess.run([ROOT / "scripts/blood", "--version"], cwd=work, check=True)
    subprocess.run([ROOT / "scripts/trial-probe.sh", "gate-r"],
                   check=True, env=dict(os.environ, TRIAL_BIN=str(work)))
    for mode in ("--dev", "--release"):
        binary = work / f"gate-r-{mode[2:]}"
        print(mode, hashlib.sha256(binary.read_bytes()).hexdigest(), flush=True)
        exercise(str(binary))


if __name__ == "__main__":
    if platform.system() != "Darwin":
        raise SystemExit("Gate R requires macOS with a Metal device.")
    os.environ.pop("BLOOD_DB", None)
    os.environ["BLOOD_NO_VERDICT_CACHE"] = "1"
    print(platform.platform(), flush=True)
    with tempfile.TemporaryDirectory(prefix="campaign-ui-") as temp:
        check(Path(temp))
