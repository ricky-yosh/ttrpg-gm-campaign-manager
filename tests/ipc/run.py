"""Build the native Blood gate B probe, then drive disposable Unix sockets."""

import concurrent.futures
import contextlib
import fcntl
import hashlib
import json
import os
from pathlib import Path
import platform
import select
import shutil
import signal
import socket
import subprocess
import sys
import tempfile
import time

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
TMP = Path("/tmp").resolve()
RUNTIME = TMP / f"cgm-{os.geteuid()}"
TIMEOUT = 10


def evidence(event, **data):
    print(json.dumps(dict(at=time.monotonic_ns(), event=event, **data)), flush=True)


def build(work):
    # No probe or test entry point is a member of the shipped workspace.
    (work / "workspace.blood").write_text('Workspace { members: ["pkg/*"] }\n')
    for package in ("contract", "vault", "ipc"):
        shutil.copytree(ROOT / "pkg" / package, work / "pkg" / package)
    shutil.copytree(HERE / "probe", work / "pkg" / "probe")
    blood = ROOT / "scripts" / "blood"
    env = dict(os.environ, BLOOD_NO_VERDICT_CACHE="1", BLOOD_JOBS="2")
    env.pop("BLOOD_DB", None)
    for args in (["--version"], ["test", "--release", "--engine", "native", "pkg/ipc"],
                 ["check"], ["lint"], ["build", "probe.main", "-o", "ipc-probe"]):
        subprocess.run([blood, *args], cwd=work, env=env, check=True)
    return work / "ipc-probe"


def line(process):
    assert select.select([process.stdout], [], [], TIMEOUT)[0], "owner stalled"
    return process.stdout.readline().decode().strip()


@contextlib.contextmanager
def start(exe, path, mode="owner", pass_fds=()):
    with subprocess.Popen([exe, mode, path], stdout=subprocess.PIPE, stdin=subprocess.PIPE,
                          pass_fds=pass_fds, bufsize=0) as owner:
        try:
            yield owner
        except BaseException:
            if owner.poll() is not None:
                evidence("owner-exit", code=owner.returncode, tail=owner.stdout.read().decode())
            raise
        finally:
            if owner.poll() is None:
                owner.kill()
            owner.wait(timeout=TIMEOUT)


def ready(owner, path):
    status, key, nonce = line(owner).split()
    assert status == "ready" and key == f"{path.stat().st_dev}-{path.stat().st_ino}"
    endpoint = RUNTIME / f"{key}.sock"
    gate = RUNTIME / f"{key}.lock"
    for item, mode in [(endpoint, 0o600), (gate, 0o600), (RUNTIME, 0o700)]:
        assert item.stat().st_uid == os.geteuid()
        assert item.stat().st_mode & 0o7777 == mode
    evidence("ready", pid=owner.pid, key=key, nonce=nonce)
    return nonce, endpoint, gate


@contextlib.contextmanager
def stream(endpoint):
    with socket.socket(socket.AF_UNIX) as sock:
        sock.settimeout(TIMEOUT)
        sock.connect(str(endpoint))
        yield sock


def request(exe, path, body, mode="client", expected=0):
    started = time.monotonic_ns()
    result = subprocess.run([exe, mode, path, body], timeout=TIMEOUT, capture_output=True)
    output = result.stdout.decode().strip()
    evidence("call", mode=mode, start=started, request=body, reply=output, code=result.returncode)
    assert result.returncode == expected, result
    return output


def locked(path):
    with path.open("rb") as file:
        try:
            fcntl.flock(file, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            return True
    return False


def election(exe, path):
    with start(exe, path) as a, start(exe, str(path) + "/./") as b:
        assert select.select([a.stdout, b.stdout], [], [], TIMEOUT)[0]
        # The loser exits while the winner continues serving.
        until = time.monotonic() + TIMEOUT
        while a.poll() is None and b.poll() is None:
            assert time.monotonic() < until
            time.sleep(0.01)
        owner, loser = (a, b) if b.poll() is not None else (b, a)
        result = line(loser)
        assert result == "owner.busy", (result, loser.returncode, owner.poll())
        nonce, endpoint, gate = ready(owner, path)
        assert locked(gate) and locked(path / "owner.lock")
        with concurrent.futures.ThreadPoolExecutor(2) as pool:
            futures = [pool.submit(request, exe, str(path) + suffix, body)
                       for suffix, body in [("", '{"id":1}'), ("/./", '{"name":"樹"}')]]
            replies = [f.result().split(" ", 3) for f in futures]
        assert {row[0] for row in replies} == {nonce}
        assert {row[1] for row in replies} == {"1", "2"}
        assert [row[3] for row in replies] == ['{"id":1}', '{"name":"樹"}']
        alias = path.with_suffix(".link")
        alias.symlink_to(path)
        assert request(exe, alias, "unsafe", expected=1) == "ipc.identity"
        bridge = subprocess.run([exe, "stdio", path, ""], input=b"one\ntwo\n",
                                capture_output=True, check=True, timeout=TIMEOUT)
        assert bridge.stdout.decode() == f"{nonce} 3 data one\n{nonce} 4 data two\n"
        with stream(endpoint) as slow:
            slow.sendall(b"partial")
            assert request(exe, path, "live").endswith(" data live")
            slow.sendall(b"\n\xff\n")
            with slow.makefile("rb") as reader:
                assert reader.readline().endswith(b" data partial\n")
                assert reader.readline().endswith(b" data parse.error\n")
        with stream(endpoint) as slow:
            slow.sendall(b"flood\n")
            assert line(owner) == "bounded"
            assert request(exe, path, "other").endswith(" data other")
            while slow.recv(65536):
                pass
        assert request(exe, path, "launch").endswith(" gm args=1 extra=[]")
        assert request(exe, path, "player").endswith(" player args=0 extra=[]")
        owner.send_signal(signal.SIGINT)
        assert owner.wait(timeout=TIMEOUT) == 0
        assert gate.exists() and not locked(gate) and not endpoint.exists()


def before_listen(exe, path):
    # Deterministically expose the interval between bind and chmod. The
    # election winner has both locks, but no peer may connect to this fd.
    info = path.stat()
    key = f"{info.st_dev}-{info.st_ino}"
    endpoint = RUNTIME / f"{key}.sock"
    gate = RUNTIME / f"{key}.lock"
    with socket.socket(socket.AF_UNIX) as sock:
        sock.bind(str(endpoint))
        try:
            endpoint.chmod(0o755)
            with gate.open("rb") as election, (path / "owner.lock").open("rb") as lock:
                for handle in (election, lock):
                    fcntl.flock(handle, fcntl.LOCK_EX | fcntl.LOCK_NB)
                assert request(exe, path, "starting", expected=1) == "ipc.unavailable"
            assert request(exe, path, "unsafe", expected=1) == "ipc.identity"
        finally:
            endpoint.unlink()


def replacement(exe, path, what):
    lock = path / "owner.lock"
    with start(exe, path) as owner:
        _, endpoint, gate = ready(owner, path)
        with stream(endpoint) as client:
            client.sendall(b"hold\n")
            assert line(owner) == "accepted"
            if what == "lock":
                lock.unlink()
                lock.touch(mode=0o600)
            elif what == "socket":
                endpoint.unlink()
                endpoint.write_text("substitute")
            elif what == "peer":
                ad = gate.read_text().split()
                ad[1] = str(os.getpid())
                gate.write_text(" ".join(ad))
            assert locked(gate)
            with start(exe, path) as loser:
                assert line(loser) == "owner.busy"
            assert request(exe, path, "unsafe", expected=1) == "ipc.identity"
            client.sendall(b"never-accept\n")
            owner.stdin.write(b"drain")
            assert line(owner) == "drained"
            assert line(owner) == "ipc.identity"
            assert owner.wait(timeout=TIMEOUT) == 1
            if what == "socket":
                assert endpoint.read_text() == "substitute"
                endpoint.unlink()
        assert not locked(gate) and not locked(lock)
    evidence("replacement", target=what)


def recovery(exe, path):
    lock = path / "owner.lock"
    with start(exe, path, "hold") as owner:
        assert line(owner) == "held"
        lock.unlink()
        lock.touch(mode=0o600)
        owner.stdin.write(b"go")
        assert line(owner) == "ipc.identity"
    with start(exe, path) as owner:
        _, endpoint, gate = ready(owner, path)
        lock.unlink()
        assert line(owner) == "ipc.identity"
        assert owner.wait(timeout=TIMEOUT) == 1
        assert not endpoint.exists() and not locked(gate)
        with start(exe, path) as candidate:
            assert line(candidate) == "ipc.identity" and not lock.exists()
        lock.touch(mode=0o600)
    with start(exe, path) as owner:
        old, endpoint, gate = ready(owner, path)
        with stream(endpoint) as alive:
            alive.sendall(b"active\n")
            assert alive.recv(1024).endswith(b" data active\n")
            owner.kill()
            owner.wait(timeout=TIMEOUT)
            assert endpoint.exists() and not locked(gate) and not locked(lock)
            reply = request(exe, path, "restart", mode="attach").split(" ")
            assert reply[0] != old and reply[1:] == ["1", "data", "restart"]
        until = time.monotonic() + TIMEOUT
        while endpoint.exists() or locked(gate) or locked(lock):
            assert time.monotonic() < until
            time.sleep(0.01)


def trusted(exe, path):
    child, control = socket.socketpair()
    with child, control:
        assert child.fileno() == 3, "run with descriptor 3 free"
        control.settimeout(TIMEOUT)
        with start(exe, path, "trusted", (3,)) as owner:
            child.close()
            nonce, _, _ = ready(owner, path)
            control.sendall(b"first\n")
            assert control.recv(1024).decode() == f"{nonce} 1 gm first\n"
            assert request(exe, path, "gm") == f"{nonce} 2 data gm"
            control.sendall(b"hold\nqueued\n")
            assert line(owner) == "accepted"
            control.close()
            owner.stdin.write(b"drain")
            assert line(owner) == "drained"
            # Trusted close must preempt the queued frame.
            assert request(exe, path, "after") == f"{nonce} 4 data after"
            owner.terminate()
            assert owner.wait(timeout=TIMEOUT) == 0


def receiver(exe, path):
    child, control = socket.socketpair()
    with child, control:
        assert child.fileno() == 3, "run with descriptor 3 free"
        with start(exe, path, "receiver", (3,)) as client:
            child.close()
            control.sendall(b"first\nqueued\n")
            assert line(client) == "connected"
            control.shutdown(socket.SHUT_WR)
            client.stdin.write(b"check")
            assert line(client) == "disconnected"
            assert client.wait(timeout=TIMEOUT) == 0


def main():
    with tempfile.TemporaryDirectory(dir=TMP, prefix="ipc-trial-") as directory:
        work = Path(directory)
        exe = build(work)
        child = work / "ipc-child"
        child.write_text(f"#!{sys.executable}\n" + (HERE / "child.py").read_text())
        child.chmod(0o700)
        evidence("build", os=platform.platform(), machine=platform.machine(),
                 sha256=hashlib.sha256(exe.read_bytes()).hexdigest())
        path = work / "fixture.campaign"
        path.mkdir(mode=0o700)
        (path / "owner.lock").touch(mode=0o600)
        election(exe, path)
        before_listen(exe, path)
        trusted(exe, path)
        receiver(exe, path)
        for target in ("lock", "socket", "peer"):
            replacement(exe, path, target)
        recovery(exe, path)
        evidence("pass")


if __name__ == "__main__":
    main()
