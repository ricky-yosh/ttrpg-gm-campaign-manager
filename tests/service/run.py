"""Real CLI, JSON-RPC owner, inherited GM and native Blood client trials."""

from contextlib import closing, contextmanager
import hashlib
import json
from pathlib import Path
import socket
import sys

from schema import valid

if not __debug__:
    raise SystemExit("The service tests require assertions")

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tests"))
from lab.host import Channel, MAX_FRAME, Problem, Trial, encode, now  # noqa: E402


def sha(data):
    return hashlib.sha256(data).hexdigest()


def unique(pairs):
    result = dict(pairs)
    assert len(result) == len(pairs), "duplicate RPC field"
    return result


def decode(line, cap=MAX_FRAME):
    assert line.endswith(b"\n") and line.count(b"\n") == 1 and b"\r" not in line
    assert len(line) <= cap + 1
    return json.loads(line.decode("utf-8"), object_pairs_hook=unique)


def capture(value):
    # No paths, socket capabilities, continuation handles or raw large fixture bodies.
    if isinstance(value, dict):
        private = {"nonce", "proof", "packageId", "continuation", "transfer", "next", "checkpoint", "cursor"}
        return {k: capture(v) for k, v in value.items() if k not in private}
    if isinstance(value, list):
        return [capture(v) for v in value]
    if isinstance(value, str) and len(value) > 1024:
        return {"bytes": len(value.encode()), "sha256": sha(value.encode())}
    return value


class Rpc(Channel):
    def read(self):
        reply = decode(self.reader.readline(MAX_FRAME + 2))
        assert reply["jsonrpc"] == "2.0"
        if "id" in reply:
            assert ("result" in reply) != ("error" in reply)
        else:
            assert reply["method"] == "state.changed" and "params" in reply
        return reply


class Service(Trial):
    def record(self, channel, kind, value):
        if channel == "process":
            if kind == "start":
                value = {"program": Path(value[0]).name}
            else:
                value = {"code": value["code"], "stdoutSha256": sha(value["stdout"].encode())}
        super().record(channel, kind, capture(value))

    def machine(self, *args, error=None):
        p = self.run(self.campaign, "--package", self.package, *args, "--json", check=False)
        assert (p.returncode == 0) == (error is None)
        body = decode(p.stdout)
        self.record("cli", args[0], body)
        if error:
            assert body["error"]["data"]["kind"] == error
        return body

    @contextmanager
    def peer(self):
        with closing(Rpc(self.ordinary_socket(), "subscriber", self.record)) as peer:
            hello = peer.call("hello", self.test_binding())
            assert all(hello[k] == self.binding[k] for k in ("campaign", "epoch", "packageId", "nonce"))
            assert "state.read" in hello["capabilities"]
            yield peer

    def seed(self):
        return self.cli("campaign.edit", self.mutation("seed", {"npc:n7": "0"}, rows=[
            {"id": "npc:n7", "body": {"name": "Oak", "text": "行 one\nline two"}}
        ]))

    def rename(self, key, version, name="Willow"):
        return self.mutation(key, {"npc:n7": str(version)}, patch={"id": "npc:n7", "name": name})

    def state(self):
        return dict(head=self.rpc("state.head"), rows=self.snapshot(), stacks=self.rpc("history.status"),
                    activity=self.rpc("activity.list"), receipt=self.rpc("receipt.get", {"key": "seed"}))


@contextmanager
def rejects(kind):
    try:
        yield
    except Problem as error:
        assert error.kind == kind, (error.kind, kind)
    else:
        raise AssertionError(f"expected {kind}")


@contextmanager
def subscriber(t):
    # A separate process runs pkg/client. Only delivery and fault scheduling live here.
    client, child = socket.socketpair()
    with child:
        process = t.spawn(t.subscriber, stdin=child, stdout=child)
    client.settimeout(30)
    generation = 0
    try:
        with client, client.makefile("rb") as reader:
            def send(kind, value=None, *, error="", **extra):
                nonlocal generation
                if kind == "attach":
                    generation += 1
                    value = dict(identity=t.identity, connection=generation,
                                 **{k: t.binding[k] for k in ("nonce", "campaign", "epoch")})
                line = json.dumps(dict(kind=kind, value=value or {}, now=now(), **extra),
                                  ensure_ascii=False, separators=(",", ":"))
                client.sendall(line.encode() + b"\n")
                seen = decode(reader.readline(40 << 20), 40 << 20)
                assert seen["error"] == error, (kind, seen["error"], error)
                t.record("native-client", kind, seen)
                return seen
            yield send
    finally:
        t._reap(process)


def check_contract(t):
    help_text = t.run(t.campaign, "--package", t.package, "--help").stdout.decode()
    methods = t.machine("--help")["methods"]
    assert methods == t.rpc("catalog.methods") == t.machine("methods")
    for hidden in ("history.clearActivity", "history.clearUndo"):
        assert hidden not in help_text and hidden not in methods
        with rejects("method.not_found"):
            t.rpc("catalog.describe", {"method": hidden})
    assert "npc update" in help_text
    specs = {}
    for method in ("npc.get", "npc.update", "campaign.edit", "state.head", "state.watch", "state.continue"):
        assert method in methods
        spec = t.machine("describe", method)
        assert spec == t.rpc("catalog.describe", {"method": method})
        assert spec["version"] == "1.0" and spec["method"] == method and spec["maxFrameBytes"] == MAX_FRAME
        for field in ("params", "result", "error"):
            assert spec[field]["$schema"] == "https://json-schema.org/draft/2020-12/schema"
        assert valid(spec["params"], spec["example"])
        assert not valid(spec["params"], dict(spec["example"], unadvertised=True))
        specs[method] = spec

    first = t.seed()
    assert valid(specs["campaign.edit"]["result"], first) and first["revision"] == "1"
    before = t.state()
    assert len(before["activity"]["groups"]) == 1
    with t.peer() as peer:
        for method in ("history.clearActivity", "history.clearUndo"):
            with rejects("access.denied"):
                peer.call(method, {})
            assert t.state() == before
    assert t.gm("history.clearActivity", {}) == {}
    cleared = t.state()
    assert cleared == dict(before, head=dict(before["head"], cutoff="1"),
                           activity=dict(groups=[], cutoff="1", more=False))
    assert t.seed() == first

    lookup = {"id": "npc:n7"}
    read = specs["npc.get"]
    assert valid(read["params"], lookup)
    row = t.machine("npc", "get", "n7")
    assert valid(read["result"], row) and valid(read["result"], dict(row, future=True))
    assert row["body"]["text"] == "行 one\nline two"
    for _ in range(2):
        with t.peer() as peer:
            reply = peer.call("npc.get", lookup)
            assert valid(read["result"], reply) and reply == row
    update = specs["npc.update"]
    params = t.rename("rename", 1)
    assert valid(update["params"], params)
    forged = dict(params, permission="gm")
    assert not valid(update["params"], forged)
    with rejects("invalid.params"):
        t.rpc("npc.update", forged)
    args = ("npc", "update", "n7", "--campaign", params["campaign"], "--epoch", params["epoch"],
            "--name", "Willow", "--expect", "1", "--key")
    receipt = t.machine(*args, "rename")
    assert valid(update["result"], receipt) and receipt["revision"] == "2"
    assert t.rpc("npc.update", params) == receipt == t.machine("receipt", "rename")["receipt"]
    conflict = t.machine(*args, "stale", error="conflict.version")["error"]
    assert valid(update["error"], conflict) and conflict["data"]["current"] == {"npc:n7": "2"}
    assert conflict["data"]["kind"] in update["errors"]
    assert t.machine("receipt", "stale")["receipt"] is None
    with closing(Rpc(t.ordinary_socket(), "negotiation", t.record)) as peer:
        for changes, kind in [
            ({"major": 2}, "contract.incompatible"),
            ({"capabilities": ["missing"]}, "capability.unsupported"),
            ({"packageId": "wrong"}, "binding.mismatch"),
            ({"campaign": "wrong"}, "binding.mismatch"),
            ({"epoch": "wrong"}, "binding.mismatch"),
        ]:
            with rejects(kind):
                peer.call("hello", t.test_binding() | changes)
            with rejects("access.denied"):
                peer.call("state.head")
    assert t.rpc("state.head")["revision"] == "2"


def frame(method, params, ident="test"):
    request = dict(jsonrpc="2.0", method=method, params=params)
    if ident is not None:
        request["id"] = ident
    return encode(request).encode()


def malformed(t):
    t.seed()
    baseline = t.state()
    edit = t.rename("bad", 1)
    raw = frame("npc.update", edit)
    duplicate = raw.replace(b'"npc:n7":"1"', br'"npc:n7":"2","\u006epc:n7":"1"')
    assert raw != duplicate
    cases = [
        (b'{"jsonrpc":"2.0",', "parse.error", -32700, None),
        (b"\x01\x00\x03{}", "parse.error", -32700, None),
        (b'{"bad":"\xff"}', "parse.error", -32700, None),
        (duplicate, "parse.error", -32700, None),
        (b"[" * 33 + b"0" + b"]" * 33, "limit.exceeded", -32000, None),
        (b"[" + raw + b"]", "invalid.request", -32600, None),
        (frame("no.such.method", {}), "method.not_found", -32601, "test"),
        (frame("npc.update", dict(edit, expected={"npc:n7": 1})), "invalid.params", -32602, "test"),
    ]
    with t.peer() as peer:
        for data, kind, code, ident in cases:
            peer.sock.sendall(data + b"\n")
            reply = decode(peer.reader.readline(MAX_FRAME + 2))
            t.record("malformed", kind, dict(frame=data.hex(), reply=reply))
            assert reply["jsonrpc"] == "2.0" and reply["id"] == ident and "result" not in reply
            assert reply["error"]["code"] == code and reply["error"]["data"]["kind"] == kind
        # The following ordered reply proves the preceding notification was silent.
        peer.sock.sendall(frame("npc.update", edit, None) + b"\n")
        assert peer.call("state.head") == baseline["head"]
        for size in (MAX_FRAME - 1, MAX_FRAME):
            payload = frame("state.head", {}, str(size)).ljust(size)
            peer.sock.sendall(payload + b"\n")
            response = peer.read()
            assert response["id"] == str(size) and response["result"] == baseline["head"]
            t.record("boundary", "accepted", size)
    with t.peer() as peer:
        try:
            peer.sock.sendall(raw.ljust(MAX_FRAME + 1) + b"\n")
            assert peer.reader.read(1) == b""
        except (BrokenPipeError, ConnectionResetError):
            pass
        t.record("boundary", "closed", MAX_FRAME + 1)
    assert t.state() == baseline and t.rpc("receipt.get", {"key": "bad"})["receipt"] is None
    with t.peer() as peer:
        peer.call("state.watch", {"epoch": t.binding["epoch"], "after": "1"})
        change = t.rename("saved", 1)
        receipt = t.rpc("npc.update", change)
        assert t.rpc("npc.update", change) == receipt
        for retry in [t.rename("saved", 0), t.rename("saved", 1, "Different")]:
            with rejects("conflict.key"):
                t.rpc("npc.update", retry)
        head = peer.call("state.head")
        assert head["revision"] == "2" and peer.events == [
            {"jsonrpc": "2.0", "method": "state.changed", "params": head}]
