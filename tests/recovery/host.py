"""Lifecycle and independent oracle for isolated production recovery trials."""

from contextlib import closing, contextmanager
import hashlib
import json
import os
from pathlib import Path
import resource
import select
import shutil
import signal
import sqlite3
import stat
import subprocess
import sys
import tempfile
import time

ROOT = Path(__file__).resolve().parents[2]
TMP = Path("/private/tmp") if sys.platform == "darwin" else ROOT / "build"
RUNTIME = Path("/tmp").resolve() / f"cgm-{os.geteuid()}"
TIMEOUT = 30
DB = "campaign.db"
SIDECARS = ("-wal", "-shm", "-journal")


def compact(value):
    return json.dumps(value, separators=(",", ":"), ensure_ascii=False)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def image(color, size=2):
    data = f"P6\n{size} {size}\n255\n".encode() + bytes(color) * (size * size)
    return dict(digest=digest(data), hex=data.hex())


def inventory(folder):
    """Record names, contents and identities, without following any links."""
    result = {}

    def visit(path):
        info = path.lstat()
        entry = dict(mode=info.st_mode, inode=info.st_ino, modified=info.st_mtime_ns)
        result[str(path.relative_to(folder))] = entry
        if stat.S_ISDIR(info.st_mode):
            for child in sorted(path.iterdir()):
                visit(child)
        elif stat.S_ISLNK(info.st_mode):
            entry.update(link=digest(os.fsencode(os.readlink(path))))
        else:
            assert stat.S_ISREG(info.st_mode)
            entry.update(size=info.st_size, sha256=digest(path.read_bytes()))

    visit(folder)
    return result


def snapshot(package):
    # Even a reader may create or rebuild SHM. Only open a detached copy.
    with tempfile.TemporaryDirectory(dir=package.parent) as tmp:
        for suffix in ("", *SIDECARS):
            source = package / (DB + suffix)
            if source.exists():
                assert not source.is_symlink()
                shutil.copyfile(source, Path(tmp) / source.name)
        with closing(sqlite3.connect(Path(tmp) / DB)) as db:
            assert db.execute("PRAGMA integrity_check").fetchall() == [("ok",)]
            assert db.execute("PRAGMA user_version").fetchall() == [(1,)]
            db.row_factory = sqlite3.Row
            state, = db.execute("SELECT * FROM campaign")
            rows = {r["id"]: dict(version=r["version"], body=json.loads(r["body"]))
                    for r in db.execute("SELECT * FROM records")}
            receipts, digests = {}, {}
            for row in db.execute("SELECT * FROM receipts"):
                receipts[row["op"]] = json.loads(row["result"])
                digests[row["op"]] = row["digest"].decode("ascii")
            journal = {r["revision"]: json.loads(r["entry"])
                       for r in db.execute("SELECT * FROM journal")}
            return dict(state) | dict(rows=rows, receipts=receipts, digests=digests, journal=journal)


class Trial:
    def __init__(self, binaries, folder, record):
        self.cli = binaries / "campaign"
        self.owner = binaries / "campaign-owner"
        self.folder = folder
        self.path = folder / "table.campaign"
        state = folder / "state"
        state.mkdir(mode=0o700)
        self.env = dict(os.environ, HOME=str(folder), CGM_STATE_DIR=str(state), CGM_DIAGNOSTICS="0")
        self.record = record

    def offline(self, command, *paths, error=None):
        before = time.monotonic_ns()
        result = subprocess.run([self.cli, "--json", command, *paths], env=self.env,
                                capture_output=True, timeout=TIMEOUT)
        payload = json.loads(result.stdout)
        self.record("offline", start=before, command=command, names=[p.name for p in paths],
                    code=result.returncode, output=payload)
        if error:
            assert result.returncode != 0 and payload["error"]["data"]["kind"] in error, payload
        else:
            assert result.returncode == 0 and payload == {"ok": True}, payload

    def reject(self, path, kind, command="backup"):
        # The owner reports its exact admission error before advertising. The
        # ordinary CLI independently enforces this check on backup or restore.
        before = inventory(path)
        self.record("before", inventory=before)
        info = path.stat()
        endpoint = RUNTIME / f"{info.st_dev}-{info.st_ino}.sock"
        result = subprocess.run([self.owner, path], capture_output=True, env=self.env,
                                timeout=TIMEOUT, text=True)
        failure = result.stderr.strip()
        self.record("refused", code=result.returncode, kind=failure)
        codes = {"package.invalid": 65, "storage.corrupt": 66, "ipc.identity": 76}
        assert result.returncode == codes[kind] and failure == kind, (failure, result.returncode, kind)
        assert not endpoint.exists()
        assert inventory(path) == before
        dest = self.folder / "rejected.campaign"
        self.offline(command, path, dest, error=(kind,))
        after = inventory(path)
        self.record("after", inventory=after)
        assert after == before and not dest.exists()

    def check(self, path=None):
        state = snapshot(path or self.path)
        self.record("independent", state=state, inventory=inventory(path or self.path))
        return state

    @contextmanager
    def live(self, path=None, limit=None, terminate=False):
        path = path or self.path
        info = path.stat()
        identity = f"{info.st_dev}-{info.st_ino}"
        endpoint = RUNTIME / f"{identity}.sock"
        gate = RUNTIME / f"{identity}.lock"

        def constrain():
            # Affects only this disposable owner, never the host or the CLI.
            resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
            resource.setrlimit(resource.RLIMIT_FSIZE, (limit, limit))
            signal.signal(signal.SIGXFSZ, signal.SIG_DFL if terminate else signal.SIG_IGN)

        owner = subprocess.Popen([self.owner, path], env=self.env, stderr=subprocess.PIPE,
                                 preexec_fn=constrain if limit else None)
        client = None
        try:
            deadline = time.monotonic() + TIMEOUT
            while True:
                if owner.poll() is not None:
                    raise AssertionError(("owner startup", owner.returncode, owner.stderr.read()))
                if endpoint.exists() and gate.exists():
                    fields = gate.read_text().split()
                    if len(fields) == 4 and fields[1] == str(owner.pid):
                        break
                assert time.monotonic() < deadline, "owner did not advertise"
                time.sleep(0.01)
            self.record("ready", owner=owner.pid, file_limit=limit)
            client = subprocess.Popen([self.cli, "--package", path, "stdio"], env=self.env,
                                      stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                      stderr=subprocess.PIPE)
            peer = Peer(self.record, owner, client)
            peer.head = peer.call("state.head")
            yield peer
            client.stdin.close()
            client.wait(timeout=TIMEOUT)
            owner.wait(timeout=TIMEOUT)
            self.record("exit", cli=client.returncode, owner=owner.returncode)
            if not peer.interrupted:
                assert client.returncode == 0, client.stderr.read()
                assert owner.returncode == 0, owner.stderr.read()
                assert not endpoint.exists()
        finally:
            for child in (client, owner):
                if child is not None:
                    if child.poll() is None:
                        child.kill()
                    child.wait(timeout=TIMEOUT)
                    for pipe in (child.stdin, child.stdout, child.stderr):
                        if pipe:
                            pipe.close()


class Peer:
    def __init__(self, record, owner, client):
        self.record = record
        self.owner = owner
        self.client = client
        self.number = 0
        self.interrupted = False

    def send(self, method, params):
        self.number += 1
        request = dict(jsonrpc="2.0", id=str(self.number), method=method, params=params)
        self.record("request", frame=request)
        self.client.stdin.write(compact(request).encode() + b"\n")
        self.client.stdin.flush()

    def call(self, method, params=None, *, error=None):
        self.send(method, params or {})
        assert select.select([self.client.stdout], [], [], TIMEOUT)[0], method
        data = self.client.stdout.readline(1048578)
        assert data.endswith(b"\n") and len(data) <= 1048577, (method, self.owner.poll())
        reply = json.loads(data)
        self.record("reply", frame=reply)
        assert reply["jsonrpc"] == "2.0" and reply["id"] == str(self.number)
        if error:
            assert reply["error"]["data"]["kind"] == error and "result" not in reply, reply
            return
        assert "result" in reply and "error" not in reply, reply
        return reply["result"]

    def killed(self, signum):
        self.interrupted = True
        code = self.owner.wait(timeout=TIMEOUT)
        self.record("interrupted", signal=signum, status=code)
        assert code == -signum, (code, self.owner.stderr.read())

    def mutation(self, key, expected, **fields):
        return dict(campaign=self.head["campaign"], epoch=self.head["epoch"],
                    key=key, expected=expected, **fields)


def seed(trial, size=2):
    trial.offline("create", trial.path)
    original = image([42, 41, 40], size)
    with trial.live() as peer:
        assert peer.head["revision"] == "0"
        assert peer.call("media.put", original) == {"digest": original["digest"]}
        body = {
            "map:tile": dict(name="Tile", width=size, height=size, image=original["digest"]),
            "npc:hero": dict(name="Hero"),
            "npc:sage": dict(name="Sage"),
            "session:one": dict(name="First"),
            "note:prep": dict(session="session:one", text="Clue", links=["npc:hero"]),
        }
        edit = peer.mutation("seed", dict.fromkeys(body, "0"),
                             rows=[dict(id=key, body=value) for key, value in body.items()])
        receipt = peer.call("campaign.edit", edit)
        assert receipt["revision"] == "1" and receipt["key"] == "seed"
    state = trial.check()
    assert state["head"] == "1" and state["receipts"] == {"seed": receipt}
    assert state["rows"]["map:tile"]["body"]["image"] == original["digest"]
    return state
