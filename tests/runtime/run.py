"""Exercise campaign-owner and campaign using disposable packages and real sockets.

Run after building both binaries. The trusted launch test puts a GM client
and a lease observer beside an isolated copy of the owner. Neither renders.
"""

import contextlib
import hashlib
import json
import os
from pathlib import Path
import platform
import shutil
import socket
import subprocess
import sys
import tempfile
import time


TIMEOUT = 15
TMP = Path("/tmp").resolve()
RUNTIME = TMP / f"cgm-{os.geteuid()}"


def trace(event, **fields):
    print(json.dumps(dict(event=event, at=time.monotonic_ns(), **fields)), flush=True)


def clock_ms():
    return time.clock_gettime_ns(time.CLOCK_MONOTONIC) // 1_000_000


def offer(package=None, **overrides):
    identity = nonce = ""
    if package:
        stat = package.stat()
        identity = f"{stat.st_dev}-{stat.st_ino}"
        nonce = (RUNTIME / f"{identity}.lock").read_text().split()[0]
    return dict(major=1, minor=0, packageId=identity, nonce=nonce,
                campaign="", epoch="", capabilities=[], proof="") | overrides


class Peer:
    def __init__(self, sock):
        self.sock = sock
        sock.settimeout(TIMEOUT)
        self.reader = sock.makefile("rb")
        self.n = 0

    def read(self):
        line = self.reader.readline(1048578)
        assert line.endswith(b"\n") and len(line) <= 1048577, "incomplete or oversized RPC"
        return json.loads(line)

    def call(self, method, params=None, *, error=None):
        self.n += 1
        msg = dict(jsonrpc="2.0", id=str(self.n), method=method, params=params or {})
        start = time.monotonic_ns()
        self.sock.sendall(json.dumps(msg).encode() + b"\n")
        reply = self.read()
        if method != "hello":
            trace("rpc", start=start, request=msg, reply=reply)
        assert reply["jsonrpc"] == "2.0" and reply["id"] == msg["id"], method
        if error:
            assert reply["error"]["data"]["kind"] == error, method
            return
        assert "result" in reply, (method, reply.get("error"))
        return reply["result"]

    def hint(self, revision, cutoff):
        reply = self.read()
        trace("hint", message=reply)
        assert "id" not in reply and reply["method"] == "state.changed"
        params = reply["params"]
        assert (params["revision"], params["cutoff"]) == (revision, cutoff)

    def detach(self):
        # Wait for the owner to process EOF before checking remaining clients.
        self.sock.shutdown(socket.SHUT_WR)
        assert not self.reader.read(1)


@contextlib.contextmanager
def data(package):
    with socket.socket(socket.AF_UNIX) as sock:
        sock.connect(str(RUNTIME / (offer(package)["packageId"] + ".sock")))
        peer = Peer(sock)
        with peer.reader:
            yield peer


@contextlib.contextmanager
def owner(binary, package):
    stat = package.stat()
    identity = f"{stat.st_dev}-{stat.st_ino}"
    gate = RUNTIME / f"{identity}.lock"
    endpoint = RUNTIME / f"{identity}.sock"
    with subprocess.Popen([binary, package]) as process:
        try:
            deadline = time.monotonic() + TIMEOUT
            while True:
                assert process.poll() is None, "owner exited during admission"
                if gate.exists() and endpoint.exists():
                    info = gate.read_text().split()
                    if len(info) == 4 and info[1] == str(process.pid):
                        break
                assert time.monotonic() < deadline, "no owner advertisement"
                time.sleep(0.01)
            trace("ready", pid=process.pid)
            yield process
        finally:
            if process.poll() is None:
                process.terminate()
            try:
                process.wait(timeout=TIMEOUT)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait()
                raise


def edit(binding, name, version="0"):
    return dict(campaign=binding["campaign"], epoch=binding["epoch"], key=name,
                expected={"npc:one": version}, rows=[dict(id="npc:one", body=dict(
                    name=name, text="PRIVATE", visibility="shared", shared=["name"]))])


def cli(binary, package, method, params, *, limited=False, proof=""):
    args = [binary, "--package", package]
    if limited:
        args.extend(["--capability", "catalog", "--capability", "history.query"])
    if proof:
        args.append("--proof-stdin")
    start = time.monotonic_ns()
    proc = subprocess.run([*args, "rpc", method, json.dumps(params)], input=proof.encode(),
                          check=True, capture_output=True, timeout=TIMEOUT)
    result = json.loads(proc.stdout)
    if method != "hello":
        trace("cli", start=start, method=method, params=params, result=result, code=proc.returncode)
    return result


def scopes(binary, package):
    options = offer(package, capabilities=["catalog", "history.query"])
    query = dict(target="npc:one", limit=1)
    proof = cli(binary, package, "hello", {}, limited=True)["proof"]
    assert proof
    options["proof"] = proof
    with data(package) as peer:
        peer.call("hello", options)
        assert set(peer.call("catalog.methods")) == {"catalog.methods", "catalog.describe", "history.query"}
        for method in ("state.head", "state.watch", "receipt.get", "history.clearActivity", "campaign.edit"):
            peer.call(method, error="access.denied")
    with data(package) as peer:
        peer.call("hello", options | {"capabilities": []}, error="access.denied")
    page = cli(binary, package, "history.query", query, limited=True, proof=proof)
    assert page["count"] == 1 and "PRIVATE" not in json.dumps(page)
    query["cursor"] = page["next"]
    page = cli(binary, package, "history.query", query, limited=True)
    assert page["incompleteHistory"] and not page["groups"]
    page = cli(binary, package, "history.query", query, limited=True, proof=proof)
    assert page["count"] == 1 and "checkpoint" in page
    return proof


def gm_client(package):
    # This child only exercises the production launch contract. It does not
    # accept commands from the harness or forward a proof outside its sockets.
    with socket.socket(fileno=3) as control, socket.socket(socket.AF_UNIX) as witness:
        witness.settimeout(TIMEOUT)
        witness.connect(str(package.parent / "observations"))
        gm = Peer(control)
        binding = gm.call("hello", offer())
        assert binding["capabilities"] == ["gm.control"]
        gm.call("history.clearActivity")
        gm.call("history.clearUndo")
        assert gm.call("media.collect") == {"removed": 0}
        with data(package) as ordinary:
            ordinary.call("hello", offer(package, proof=binding["proof"]))
            ordinary.call("history.clearActivity", error="access.denied")
            ordinary.call("media.collect", error="access.denied")
            ordinary.call("campaign.edit", edit(binding, "Third", "2"))
            ordinary.detach()
        witness.sendall(b"R")
        assert witness.recv(1) == b"X"
        # The owner must outlive the last data client while GM control exists.
        assert gm.call("presenter.status")["mode"] == "stopped"
        first = gm.call("presenter.start", {"deadline": clock_ms() + 4500})
        assert first["mode"] == "running"
        assert witness.recv(1) == b"S"
        assert gm.call("presenter.status")["mode"] == "stopped"
        fresh = gm.call("presenter.start", {"deadline": clock_ms() + 4000})
        assert fresh["generation"] != first["generation"]
        assert witness.recv(1) == b"N"
        renewal = dict(generation=fresh["generation"], deadline=clock_ms() + 4500)
        assert gm.call("presenter.renew", renewal) == fresh
        assert witness.recv(1) == b"Y"
        with data(package) as bound:
            bound.call("hello", offer(package, proof=binding["proof"]))
            control.shutdown(socket.SHUT_RDWR)
            assert not bound.reader.read(1), "lost control retained its data binding"
        witness.sendall(b"D")


def observe_lease():
    # Both Starts arm blank. Replay the first unexpected ACK on the new
    # channel. Only the current generation should be stopped by that ACK.
    with socket.socket(fileno=3) as player, socket.socket(socket.AF_UNIX) as witness:
        witness.settimeout(TIMEOUT)
        witness.connect(str(Path(__file__).parent / "observations"))
        peer = Peer(player)
        lease = peer.read()
        assert set(lease) == {"generation", "deadline"}
        assert len(lease["generation"]) == 32
        witness.sendall(lease["generation"].encode())
        with witness.makefile("rb") as stream:
            generation = stream.read(32).decode()
        ack = dict(generation=generation, frame=1, digest="0" * 64)
        player.sendall(json.dumps(ack, separators=(",", ":")).encode() + b"\n")
        if generation != lease["generation"]:
            witness.sendall(b"L")
            renewed = peer.read()
            assert set(renewed) == set(lease) and renewed["generation"] == lease["generation"]
            assert renewed["deadline"] > lease["deadline"]
            lease = renewed
            witness.sendall(b"R")
        assert not peer.reader.read(1)
        assert clock_ms() < lease["deadline"]
        witness.sendall(b"D")


def exercise(binary, campaign, package):
    with owner(binary, package) as process, socket.socket(socket.AF_UNIX) as monitor:
        monitor.settimeout(TIMEOUT)
        monitor.bind(str(package.parent / "observations"))
        monitor.listen(1)
        with data(package) as watch:
            watch.call("state.head", error="access.denied")
            watch.call("hello", offer(package, nonce="incorrect"), error="binding.mismatch")
            watch.call("hello", offer(), error="binding.mismatch")
            watch.call("hello", offer(package, capabilities=["gm.control"]), error="capability.unsupported")
            binding = watch.call("hello", offer(package))
            watch.call("hello", offer(package), error="access.denied")
            watch.call("gm.launch", {"role": "gm"}, error="invalid.params")
            watch.call("presenter.start", error="access.denied")
            watch.call("media.collect", error="access.denied")
            assert "media.collect" not in watch.call("catalog.methods")
            watch.call("catalog.describe", {"method": "media.collect"}, error="method.not_found")
            assert watch.call("state.watch")["revision"] == "0"
            first = edit(binding, "First")
            duplicate = dict(jsonrpc="2.0", method="campaign.edit", params=first)
            watch.sock.sendall(json.dumps(duplicate).encode() + b"\n")
            assert watch.call("state.head")["revision"] == "0"
            receipt = cli(campaign, package, "campaign.edit", first)
            watch.hint("1", "0")
            assert cli(campaign, package, "campaign.edit", first) == receipt
            # The next message must be the response, never a duplicate hint.
            assert watch.call("state.head")["revision"] == "1"
            cli(campaign, package, "campaign.edit", edit(binding, "Second", "1"))
            watch.hint("2", "0")
            proof = scopes(campaign, package)
            trace("scoped-resume", revision="2")
            assert watch.call("gm.launch") == {"launched": True}
            witness, _ = monitor.accept()
            with contextlib.closing(witness) as child:
                child.settimeout(TIMEOUT)
                assert child.recv(1) == b"R", "trusted client failed"
                watch.hint("2", "2")
                watch.hint("3", "2")
                assert watch.call("activity.list")["groups"][-1]["origin"] == "gm"
                assert watch.call("gm.launch") == {"launched": False}
                watch.detach()
                child.sendall(b"X")
                with monitor.accept()[0] as player, player.makefile("rb") as events:
                    player.settimeout(TIMEOUT)
                    old = events.read(32)
                    assert len(old) == 32
                    player.sendall(old)
                    assert events.read(1) == b"D"
                    trace("unexpected-current-ack-stopped")
                child.sendall(b"S")
                with monitor.accept()[0] as player, player.makefile("rb") as events:
                    player.settimeout(TIMEOUT)
                    current = events.read(32)
                    assert len(current) == 32 and current != old
                    player.sendall(old)
                    assert events.read(1) == b"L"
                    child.sendall(b"N")
                    assert events.read(1) == b"R"
                    trace("stale-ack-ignored")
                    child.sendall(b"Y")
                    assert events.read(1) == b"D"
                    trace("player-closed-on-control-loss")
                assert child.recv(1) == b"D"
        assert process.wait(timeout=TIMEOUT) == 0
        trace("last-client-exit")
    with owner(binary, package) as process, data(package) as peer:
        peer.call("hello", offer(package, capabilities=["catalog", "history.query"], proof=proof),
                  error="access.denied")
        assert peer.call("hello", offer(package))["nonce"] != binding["nonce"]
        assert peer.call("history.status") == {"undo": [], "redo": []}
        assert peer.call("campaign.edit", first) == receipt
        assert peer.call("state.head")["revision"] == "3"
        lock = package / "owner.lock"
        lock.rename(package.parent / "original-lock")
        lock.touch(mode=0o600)
        forbidden = dict(jsonrpc="2.0", id="lost", method="campaign.edit",
                         params=edit(binding, "Forbidden", "3"))
        with contextlib.suppress(BrokenPipeError, ConnectionResetError):
            peer.sock.sendall(json.dumps(forbidden).encode() + b"\n")
            reply = peer.reader.readline()
            if reply:
                assert json.loads(reply)["error"]["data"]["kind"] == "ipc.identity"
        assert process.wait(timeout=TIMEOUT) == 76, "lost identity must end ownership"
        trace("lock-replacement")
    with owner(binary, package) as process, data(package) as peer:
        peer.call("hello", offer(package))
        assert peer.call("state.head")["revision"] == "3"
        process.kill()
        process.wait(timeout=TIMEOUT)
    with owner(binary, package) as process:
        with data(package) as peer:
            peer.call("hello", offer(package))
            assert peer.call("campaign.edit", first) == receipt
            assert peer.call("state.head")["revision"] == "3"
        assert process.wait(timeout=TIMEOUT) == 0
        trace("crash-recovery")
    with owner(binary, package) as process, data(package) as idle:
        assert not idle.reader.read(1), "unbound connection held the owner open"
        assert process.wait(timeout=TIMEOUT) == 0
        trace("handshake-expiry")


def main(directory):
    campaign = directory / "campaign"
    source = directory / "campaign-owner"
    trace("binaries", os=platform.platform(), machine=platform.machine(),
          sha256={p.name: hashlib.sha256(p.read_bytes()).hexdigest()
                  for p in (campaign, source, Path(__file__))})
    with tempfile.TemporaryDirectory(dir=TMP, prefix="owner-trial-") as scratch:
        root = Path(scratch)
        os.environ["CGM_STATE_DIR"] = scratch
        os.environ.pop("CGM_DIAGNOSTICS", None)
        package = root / "tiny.campaign"
        subprocess.run([campaign, "create", package], check=True, capture_output=True, timeout=TIMEOUT)
        binary = root / "campaign-owner"
        shutil.copy(source, binary)
        for name in ("campaign-gm", "campaign-player"):
            child = root / name
            child.write_text(f"#!{sys.executable}\n" + Path(__file__).read_text())
            child.chmod(0o700)
        exercise(binary, campaign, package)
    trace("pass")


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Runtime checks require Python assertions")
    if Path(sys.argv[0]).name == "campaign-gm":
        root = Path(__file__).resolve().parent
        assert root.parent == TMP and root.name.startswith("owner-trial-")
        assert len(sys.argv) == 2 and Path(sys.argv[1]) == root / "tiny.campaign"
        assert os.environ.get("CGM_STATE_DIR") == str(root) and "HOME" not in os.environ
        gm_client(root / "tiny.campaign")
    elif Path(sys.argv[0]).name == "campaign-player":
        assert len(sys.argv) == 1
        assert not {"CGM_STATE_DIR", "CGM_DIAGNOSTICS", "HOME"}.intersection(os.environ)
        observe_lease()
    else:
        main(Path(sys.argv[1] if len(sys.argv) > 1 else "build/release").resolve())
