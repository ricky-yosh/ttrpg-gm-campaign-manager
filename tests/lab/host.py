"""Headless process controls shared by fixed trials and the Presenter driver."""
from contextlib import ExitStack
import hashlib
import json
import os
from pathlib import Path
import socket
import struct
import subprocess
import sys
import tempfile
import time

ROOT = Path(__file__).resolve().parents[2]
TIMEOUT = 30
MAX_FRAME = 1048576
HELLO = dict(major=1, minor=0, packageId="", nonce="", campaign="", epoch="", capabilities=[], proof="")
# Map only the named socketpairs into the child, without preexec_fn or altering
# the test runner's descriptors. Duplicate above all destinations first.
EXEC = """
import fcntl, os, sys
fds = [fcntl.fcntl(int(s), fcntl.F_DUPFD_CLOEXEC, 32) for s in sys.argv[1].split(",")]
for s in sys.argv[1].split(","): os.close(int(s))
for i, fd in enumerate(fds): os.dup2(fd, 3+i)
os.execv(sys.argv[2], sys.argv[2:])
"""


def encode(value):
    return json.dumps(value, separators=(",", ":"), allow_nan=False)


def now():
    return time.clock_gettime_ns(time.CLOCK_MONOTONIC) // 1_000_000


def clue_sources():
    """Return fresh clue-v1 recipe inputs for the owner and the replay manifest."""
    rows = {
        "session:one": {"name": "Game"},
        "note:one": {"session": "session:one", "text": "SECRET-7"},
        "npc:one": {"name": "Hidden", "publicLabel": "Sentry"},
    }
    media = []
    for name, rgb in (("a", "0000ff"), ("b", "ffffff")):
        image = b"P6\n2 2\n255\n" + bytes.fromhex(rgb + "0000ff" * 3)
        digest = hashlib.sha256(image).hexdigest()
        media.append((digest, image.hex()))
        source = "map:" + name
        rows[source] = dict(name="PRIVATE-MAP-" + name, width=2, height=2,
                            fogWidth=2, fogHeight=2, image=digest, publicImage=True)
        rows["fog:" + name] = dict(map=source, cells="e")
        rows["token:" + name] = dict(map=source, x=1, y=1, hidden=True)
    return rows, media


class Problem(Exception):
    def __init__(self, error):
        self.data = error["data"]
        self.kind = self.data["kind"]
        self.code = error["code"]
        super().__init__(self.kind)


class Channel:
    def __init__(self, sock, role, record):
        self.sock, self.role, self.record = sock, role, record
        sock.settimeout(TIMEOUT)
        self.reader = sock.makefile("rb")
        self.events = []
        self.serial = 0

    def close(self):
        self.reader.close()
        self.sock.close()

    def read(self):
        raw = self.reader.readline(MAX_FRAME + 2)
        if not raw.endswith(b"\n") or len(raw) > MAX_FRAME + 1:
            raise AssertionError(f"{self.role} truncated or oversized frame ({len(raw)} bytes)")
        return json.loads(raw)

    def call(self, method, params=None, *, request_id=None):
        self.serial += 1
        ident = request_id or str(self.serial)
        req = dict(jsonrpc="2.0", id=ident, method=method, params=params or {})
        if method == "hello":
            self.record(self.role, "request", dict(req, params=dict(req["params"], proof="")))
        else:
            self.record(self.role, "request", req)
        self.sock.sendall((encode(req) + "\n").encode())
        while True:
            reply = self.read()
            if method == "hello" and "result" in reply:
                self.record(self.role, "result", dict(reply["result"], proof=""))
            else:
                self.record(self.role, "reply", reply)
            if reply["jsonrpc"] != "2.0":
                raise AssertionError(reply)
            if "id" not in reply:
                if reply.get("method") != "state.changed":
                    raise AssertionError(reply)
                self.events.append(reply)
                continue
            if reply["id"] != ident:
                raise AssertionError(reply)
            if "error" in reply:
                raise Problem(reply["error"])
            return reply["result"]


def transfer_pages(peer, first):
    """Collect complete pages from one fixed-head state transfer."""
    fixed = ("campaign", "epoch", "revision", "cutoff", "transfer", "resyncRequired")
    total = first.get("pages", 1)
    if not 1 <= total <= (2 if first["resyncRequired"] else 1):
        raise AssertionError("invalid page count")
    part = first
    for page in range(total):
        pieces = []
        if page:
            part = peer.call("state.continue", {"continuation": part["continuation"]})
        count, size = part["count"], part["bytes"]
        if not 1 <= count <= 65536 or not 1 <= size <= (32 << 20):
            raise AssertionError("invalid page bounds")
        for index in range(count):
            if index:
                part = peer.call("state.continue", {"continuation": part["continuation"]})
            last = index + 1 == count and page + 1 == total
            if (any(part[k] != first[k] for k in fixed) or part.get("pages", 1) != total
                    or part.get("page", 0) != page or part["index"] != index
                    or part["count"] != count or part["bytes"] != size or not part["data"]
                    or bool(part["continuation"]) == last):
                raise AssertionError("inconsistent transfer")
            pieces.append(part)
        if sum(len(piece["data"].encode()) for piece in pieces) != size:
            raise AssertionError("incomplete page")
        yield pieces


class Trial:
    def __init__(self, dev=ROOT / "build/dev", release=ROOT / "build/release", *,
                 distribution=False, gm=None, debug=True):
        self.dev, self.release = Path(dev).resolve(), Path(release).resolve()
        self.campaign = self.release / "campaign"
        self.lab = self.dev / "campaign-lab-owner"
        self.distribution = distribution
        self.gm_binary = Path(gm).resolve() if gm else None
        self.debug_channel = debug
        self.trace = []
        self.binding = None
        self.owner = self.receiver = self.data = None

    def record(self, channel, kind, value):
        self.trace.append(dict(timeNs=time.monotonic_ns(), channel=channel, kind=kind, value=value))

    def __enter__(self):
        self.resources = ExitStack()
        try:
            directory = self.resources.enter_context(tempfile.TemporaryDirectory(prefix="cgm-lab-"))
            self.root = Path(directory).resolve()
            self.package = self.root / "fixture.campaign"
            state = self.root / "state"
            state.mkdir(mode=0o700)
            self.env = dict(HOME=str(self.root), TMPDIR=str(self.root), PATH="/usr/bin:/bin",
                            LC_ALL="C", CGM_STATE_DIR=str(state), CGM_DIAGNOSTICS="1")
            self.run(self.campaign, "create", self.package, "--json")
            self.identity = self._identity()
            self.resources.callback(self.stop)
            self.launch()
            return self
        except BaseException:
            self.resources.close()
            raise

    def __exit__(self, *exc):
        return self.resources.__exit__(*exc)

    def _identity(self):
        stat = self.package.lstat()
        if self.package.is_symlink() or not self.package.is_dir():
            raise ValueError("unsafe trial package")
        return f"{stat.st_dev}-{stat.st_ino}"

    def spawn(self, *argv, sockets=(), **kwargs):
        fds = tuple(sock.fileno() for sock in sockets)
        prefix = [sys.executable, "-I", "-S", "-c", EXEC, ",".join(map(str, fds))] if fds else []
        self.record("process", "start", list(map(str, argv)))
        return subprocess.Popen([*prefix, *argv], cwd=self.root, env=self.env, pass_fds=fds,
                                stderr=subprocess.PIPE, **kwargs)

    def run(self, *argv, sockets=(), stdin=b"", check=True, timeout=TIMEOUT):
        process = self.spawn(*argv, sockets=sockets, stdin=subprocess.PIPE, stdout=subprocess.PIPE)
        try:
            out, err = process.communicate(stdin, timeout=timeout)
        except BaseException:
            process.kill()
            process.communicate()
            raise
        self.record("process", "exit", dict(code=process.returncode, stdout=out.decode(), stderr=err.decode()))
        if process.returncode and check:
            if out.startswith(b'{"error":'):
                raise Problem(json.loads(out)["error"])
            raise AssertionError((argv, process.returncode, err))
        return subprocess.CompletedProcess(argv, process.returncode, out, err)

    def _bridge(self):
        client, child = socket.socketpair()
        with child:
            process = self.spawn(self.campaign, "--package", self.package, "stdio", stdin=child, stdout=child)
        self.ordinary = self.session.enter_context(ExitStack())
        self.ordinary.callback(self._reap, process)
        self.ordinary.callback(client.close)
        return client

    @staticmethod
    def _reap(process):
        try:
            _, stderr = process.communicate(timeout=TIMEOUT)
        except subprocess.TimeoutExpired:
            process.kill()
            process.communicate()
            raise
        if process.returncode:
            raise AssertionError((process.args, process.returncode, stderr))

    def _control(self, trusted):
        if self.gm_binary is None:
            return Channel(trusted, "gm", self.record)
        # Only the native GM receives the trusted endpoint. Drive the
        # hidden-window test adapter over its separate socket on FD 4.
        client, child = socket.socketpair()
        with trusted, child:
            process = self.spawn(self.gm_binary, self.package, sockets=(trusted, child),
                                 stdin=subprocess.DEVNULL)
        self.session.callback(self._reap, process)
        return Channel(client, "window", self.record)

    def launch(self):
        if self.data is not None or self._identity() != self.identity:
            raise ValueError("live owner or replaced trial package")
        self.session = ExitStack()
        try:
            if not self.distribution:
                pairs = [socket.socketpair() for _ in range(19)]
                ours, children = zip(*pairs)
                for sock in ours:
                    self.session.callback(sock.close)
                try:
                    self.owner = self.spawn(self.lab, sockets=children, stdin=subprocess.DEVNULL)
                finally:
                    for sock in children:
                        sock.close()
                ours[-1].sendall((self.identity + "\n").encode())
                self.routes = list(ours[2:-1])
                self.control = self._control(ours[0])
                self.test = Channel(ours[1], "lab", self.record)
                self.session.callback(self.control.close)
                self.session.callback(self.test.close)
                fresh = self.control.call("hello", HELLO)
                # Darwin can reject getpeername on an inherited stream if
                # its peer closes before ipc.channel validates it.
                ours[-1].close()
                if fresh["capabilities"] != ["gm.control"] or fresh["packageId"] != self.identity:
                    raise AssertionError("wrong trusted GM binding")
                if self.gm_binary and fresh.get("proof"):
                    raise AssertionError("native GM disclosed its data proof")
                if self.binding:
                    for key in ("campaign", "epoch", "packageId"):
                        if fresh[key] != self.binding[key]:
                            raise AssertionError("restart changed package")
                    if fresh["nonce"] == self.binding["nonce"]:
                        raise AssertionError("owner nonce reused")
                    if self.debug_channel:
                        self._reject_binding(self.binding)
                self.binding = fresh
                self.editor = None
                if self.debug_channel:
                    self.test.call("hello", self.test_binding())
                else:
                    self.test.close()
            self.data = Channel(self._bridge(), "data", self.record)
            self.ordinary.callback(self.data.close)
            head = self.rpc("state.head")
            if self.distribution:
                self.binding = head
            if any(head[k] != self.binding[k] for k in ("campaign", "epoch")):
                raise AssertionError("wrong CLI binding")
        except BaseException:
            self.stop()
            raise

    def test_binding(self):
        return dict(self.binding, capabilities=[], proof="")

    def _reject_binding(self, binding):
        try:
            self.test.call("hello", dict(binding, capabilities=[], proof=""))
        except Problem as error:
            if error.kind != "binding.mismatch":
                raise
        else:
            raise AssertionError("stale test binding accepted")

    def stop(self):
        try:
            self.session.close()
        finally:
            self.data = None
            if self.owner is not None:
                process, self.owner = self.owner, None
                self._reap(process)
            if self.receiver is not None:
                self.blank()

    def restart(self):
        self.stop()
        self.launch()

    def kill(self):
        self.ordinary.close()
        process, self.owner = self.owner, None
        process.kill()
        process.communicate(timeout=TIMEOUT)
        self.record("owner", "kill", process.returncode)
        self.stop()

    def cli(self, method, params=None):
        result = self.run(self.campaign, "--package", self.package, "rpc", method, encode(params or {}))
        return json.loads(result.stdout)

    def rpc(self, method, params=None):
        return self.data.call(method, params)

    def ordinary_socket(self):
        if self._identity() != self.identity or self.owner.poll() is not None:
            raise ValueError("replaced trial package or owner")
        runtime = Path("/private/tmp" if sys.platform == "darwin" else "/tmp")
        endpoint = runtime / f"cgm-{os.geteuid()}" / f"{self.identity}.sock"
        sock = socket.socket(socket.AF_UNIX)
        try:
            sock.settimeout(TIMEOUT)
            sock.connect(str(endpoint))
            if sys.platform == "darwin":
                pid = sock.getsockopt(0, 2)  # SOL_LOCAL, LOCAL_PEERPID
            else:
                cred = sock.getsockopt(socket.SOL_SOCKET, socket.SO_PEERCRED, 12)
                pid = struct.unpack("iII", cred)[0]
            if pid != self.owner.pid:
                raise ValueError("wrong trial peer")
            return sock
        except BaseException:
            sock.close()
            raise

    def gm_data(self, method, params=None):
        if self.distribution or self.gm_binary:
            raise RuntimeError("GM data access requires the headless GM adapter")
        if self.editor is None:
            sock = self.ordinary_socket()
            channel = Channel(sock, "gm-data", self.record)
            self.session.callback(channel.close)
            login = channel.call("hello", dict(self.binding, capabilities=[]))
            for key in ("packageId", "nonce", "campaign", "epoch", "proof"):
                if login[key] != self.binding[key]:
                    raise AssertionError("GM data binding mismatch")
            self.editor = channel
        return self.editor.call(method, params)

    def mutation(self, key, expected, **kwargs):
        return dict(campaign=self.binding["campaign"], epoch=self.binding["epoch"],
                    key=key, expected=expected, **kwargs)

    def snapshot(self):
        first = self.rpc("state.changesSince")
        if not first["resyncRequired"]:
            raise AssertionError("expected snapshot")
        rows = []
        for page in transfer_pages(self.data, first):
            rows.extend(json.loads("".join(part["data"] for part in page))["rows"])
        result = {row["id"]: row for row in rows}
        if len(result) != len(rows):
            raise AssertionError("duplicate snapshot row")
        return result

    def clue(self):
        rows, media = clue_sources()
        for digest, data in media:
            self.rpc("media.put", dict(hex=data, digest=digest))
        return self.rpc("campaign.edit", self.mutation("clue-v1", dict.fromkeys(rows, "0"),
                        rows=[dict(id=k, body=v) for k, v in rows.items()]))

    def gm(self, method, params=None):
        status = self.control.call(method, params)
        if method == "presenter.start":
            if self.receiver is not None:
                self.blank()
            self.generation = status["generation"]
            self.deadline = params["deadline"]
            route = self.routes.pop(0)
            sink, child = socket.socketpair()
            with route, child:
                self.receiver = self.spawn(self.lab, "--receiver", sockets=(route, child),
                                           stdin=subprocess.DEVNULL)
            self.sink = Channel(sink, "player", self.record)
            # A slow process launch must not consume the first delivery's
            # short ACK interval. Wait for the validated Start lease, then
            # include it in the first observed interval.
            self.started = []
            self.parts = []
            self.started = self._capture(dict(generation=self.generation, deadline=self.deadline))
        if method == "presenter.renew":
            self.deadline = params["deadline"]
        return status

    def start(self):
        return self.gm("presenter.start", {"deadline": now() + 4500})

    def _capture(self, barrier=None):
        events, self.started = self.started, []
        matched = False
        while True:
            event = self.sink.read()
            kind = event["kind"]
            if kind == "done":
                if matched:
                    return events
                continue
            if kind == "wire":
                event["value"] = json.loads(event["raw"])
                matched = event["value"] == barrier
                if "pixels" in event["value"] and event["value"].get("generation") == self.generation:
                    self.parts.append(event["value"]["pixels"])
            if kind == "swap":
                if "rgbHash" in event:
                    self.record("receiver", "swap", event.copy())
                    pixels = "".join(self.parts)
                    if len(pixels) != event["width"] * event["height"] * 6:
                        raise AssertionError("incomplete player capture")
                    if hashlib.sha256(bytes.fromhex(pixels)).hexdigest() != event.pop("rgbHash"):
                        raise AssertionError("wire pixels differ from the decoded receiver plane")
                    event["pixels"] = pixels
                self.parts.clear()
            events.append(event)
            self.record("player", "receive", event)
            if kind == "blank":
                if barrier is not None:
                    process, self.receiver = self.receiver, None
                    self.sink.close()
                    self._reap(process)
                    raise AssertionError("player blanked before the ordered barrier")
                return events

    def drain(self):
        # An ordered lease is a content-free barrier on the real player
        # stream. Receiver completion and owner ACK consumption are separate.
        lease = dict(generation=self.generation, deadline=max(now() + 4500, self.deadline + 1))
        self.gm("presenter.renew", lease)
        events = self._capture(lease)
        while self.gm("presenter.status")["pending"]:
            if now() >= self.deadline:
                raise AssertionError("owner did not consume the player ACK")
        return events

    def blank(self):
        process, self.receiver = self.receiver, None
        try:
            return self._capture()
        finally:
            self.sink.close()
            self._reap(process)

    def debug(self, *args, check=True):
        with self.ordinary_socket() as client:
            result = self.run(self.dev / "campaign-debug", *args, sockets=(self.test.sock, client),
                              check=check, timeout=600)
        return json.loads(result.stdout) if check else result

    def arm(self, key):
        return self.debug("arm", "save.before_commit", "--key", key)

    def fault(self):
        return self.test.call("debug.status")

    def disconnect_debug(self):
        self.test.sock.shutdown(socket.SHUT_WR)
        if self.test.reader.read(1):
            raise AssertionError("unread Debug response")
        self.test.close()
