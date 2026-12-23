"""Run J2-A and J2-S.4 on disposable native owners. Never persist bind proofs or page tokens."""

import argparse
from contextlib import closing
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import socket
import sqlite3
import subprocess
import sys
import time

if not __debug__:
    raise SystemExit("Audit journey assertions require Python without -O")

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tests"))
from lab.host import Channel, Problem, Trial, encode, now

GRANTS = ("catalog", "history.query")
TOKEN = re.compile("[a-f0-9]{32}")
PIN = "pin:mill"
LOCATION = "location:ford"
TARGET = {"target": PIN}
ERROR = dict(groups=[], count=0, incompleteHistory=True)
MOVE = dict(origin="cli", actor="agent", changes=[
    dict(id=PIN, fields=[dict(name="x", before=2, after=5), dict(name="y", before=3, after=5)])
])
CAPTION = dict(id=PIN, fields=[dict(name="caption", after="Ford")])
RENAME = dict(id=LOCATION, fields=[dict(name="name", before="Crossing", after="Mill")])
EVENTS = []


def record(check, **observed):
    event = dict(check=check, **observed)
    EVENTS.append(event)
    print(encode(event), flush=True)


def cli(t, *args, proof="", grants=GRANTS, error=None):
    # Pass proofs only on stdin, outside Trial's retained subprocess observations.
    argv = [t.campaign, "--package", t.package]
    for grant in grants:
        argv.extend(["--capability", grant])
    if proof:
        argv.append("--proof-stdin")
    result = subprocess.run([*argv, *args, "--json"], input=proof.encode(), cwd=t.root,
                            env=t.env, capture_output=True, timeout=30)
    assert bool(result.returncode) == bool(error), (args[0], result.returncode)
    assert not result.stderr and result.stdout.count(b"\n") == 1 and result.stdout.endswith(b"\n")
    body = json.loads(result.stdout)
    if error:
        assert set(body) == {"error"} and body["error"]["data"]["kind"] == error
        assert body["error"]["data"] == dict(kind=error, affected=[], current={}, retry="stop")
    return body


def scope(t):
    auth = cli(t, "hello")
    assert set(auth["capabilities"]) == set(GRANTS) and TOKEN.fullmatch(auth["proof"])
    assert all(auth[key] == t.binding[key] for key in ("campaign", "epoch"))
    return auth["proof"]


def history(t, proof, target=PIN, *, related=False, error=None, **anchors):
    args = ["history", "--target", target]
    if related:
        args.append("--related")
    for name, value in anchors.items():
        args.extend(["--" + name, str(value)])
    result = cli(t, *args, proof=proof, error=error)
    if t.receiver is not None:
        quiet(t)
    return result


def refused(channel, method, params, kind="access.denied"):
    try:
        channel.call(method, params)
    except Problem as problem:
        assert problem.data == dict(kind=kind, affected=[], current={}, retry="stop")
        return problem.code, problem.data
    raise AssertionError(f"{method} unexpectedly succeeded")


def scoped(t, proof):
    peer = Channel(t.ordinary_socket(), "history", t.record)
    t.session.callback(peer.close)
    hello = peer.call("hello", dict(t.binding, capabilities=list(GRANTS), proof=proof))
    assert hello["proof"] == proof and set(hello["capabilities"]) == set(GRANTS)
    return peer


def page(actual, groups, more=False):
    token = "next" if more else "checkpoint"
    assert TOKEN.fullmatch(actual[token])
    expected = dict(groups=groups, count=len(groups), incompleteHistory=False)
    expected[token] = actual[token]
    assert json.dumps(actual, sort_keys=True) == json.dumps(expected, sort_keys=True)
    return actual[token]


def edit(t, key, expected, rows, **attrs):
    return t.mutation(key, expected, rows=[dict(id=k, body=v) for k, v in rows.items()], **attrs)


def fill(t, count):
    version = "0"
    for n in range(count):
        request = edit(t, f"fill-{n}", {"npc:pad": version}, {"npc:pad": {"name": f"Pad {n}"}})
        version = t.rpc("campaign.edit", request)["revision"]


def pin(caption=None, shared=True, label=""):
    names = ["x", "y", "caption"] if shared else ["x", "y"]
    return dict(map="map:m", x=5, y=5, caption=caption, visibility="shared", shared=names, label=label)


def location(name):
    return dict(name=name, visibility="shared", shared=["name"])


def mill(t, mixed, start=1):
    # Only a trusted editor can see the numeric baseline. Clear Activity lets a
    # history-only client request exactly the visible suffix without learning it.
    fill(t, start - 1)
    rows = {"map:m": dict(name="River", width=10, height=10),
            PIN: dict(pin(shared=False), x=2, y=3),
            LOCATION: location("Crossing"), "session:one": {"name": "Day"},
            "note:hidden": dict(session="session:one", text="private")}
    seeded = t.rpc("campaign.edit", edit(t, "seed", dict.fromkeys(rows, "0"), rows))
    base = seeded["revision"]
    assert base == str(start)
    t.gm("history.clearActivity")
    head = t.rpc("state.head")
    assert head["revision"] == head["cutoff"] == base
    moved = t.mutation("move", {PIN: base, "map:m": base}, id=PIN, map="map:m", x=5, y=5, actor="agent")
    first = t.cli("pin.move", moved)
    version = first["revision"]
    if mixed:
        private = edit(t, "secret", {PIN: version, "map:m": base}, {PIN: pin("SECRET-7", False)})
        version = t.rpc("campaign.edit", private)["revision"]
    expected = {PIN: version, "map:m": base, LOCATION: base}
    changes = {PIN: pin("Ford"), LOCATION: location("Mill")}
    if mixed:
        expected.update({"note:hidden": base, "session:one": base})
        changes["note:hidden"] = dict(session="session:one", text="forbidden")
    last = t.cli("campaign.edit", edit(t, "rename", expected, changes))["revision"]
    groups = t.rpc("activity.list")["groups"]
    assert [g["key"] for g in groups] == (["move", "secret", "rename"] if mixed else ["move", "rename"])
    assert last == str(start + len(groups))
    return base, last, moved, first


def paired_pages(t, proof, peer, related):
    second = dict(origin="cli", actor="unknown", changes=[CAPTION, RENAME] if related else [CAPTION])
    params = dict(TARGET, related=related, limit=1)
    cursor = page(history(t, proof, **params), [MOVE], more=True)
    token = page(history(t, proof, cursor=cursor, **params), [second])
    direct = page(peer.call("history.query", params), [MOVE], more=True)
    page(peer.call("history.query", dict(params, cursor=direct)), [second])
    page(peer.call("history.query", dict(params, checkpoint=token)), [])
    assert not peer.events
    return cursor, token


def quiet(t):
    # Renew between subprocess launches as well as after the direct queries.
    barrier = t.drain()
    assert len(barrier) == 1 and barrier[0]["kind"] == "wire"
    assert set(barrier[0]["value"]) == {"generation", "deadline"}


def compare(t, mixed):
    base, last, moved, receipt = mill(t, mixed, 120)
    proof = scope(t)
    peer = scoped(t, proof)
    before = t.rpc("state.head")
    t.start()
    t.drain()
    for related in (False, True):
        cursor, token = paired_pages(t, proof, peer, related)
    quiet(t)
    t.gm("presenter.stop", {"generation": t.generation})
    assert t.blank() == [{"kind": "blank"}]
    assert t.rpc("state.head") == before
    assert history(t, "", related=True, cursor=cursor) == ERROR
    assert history(t, "", related=True, checkpoint=token) == ERROR
    cli(t, "hello", grants=("history.query",), proof=proof, error="access.denied")
    denied = history(t, proof, since=base, error="invalid.params")
    assert denied == history(t, proof, since="999999", error="invalid.params")
    assert t.rpc("history.query", dict(TARGET, since=base))["count"] == int(last) - int(base)
    record("J2-A.1", mixed=mixed, start=int(base), committed=int(last) - int(base))
    record("J2-A.2", mixed=mixed, transports=["cli", "rpc"], related=[False, True],
           groupCounts=[1, 1], playerFrames=0)
    if not mixed:
        return

    # A permitted sibling never makes a private target change visible.
    for expand in (False, True):
        changes = {PIN: pin("Ford", label="private-" + str(expand))}
        expected = {PIN: last, "map:m": base}
        if expand:
            changes[LOCATION] = location("Unrelated")
            expected[LOCATION] = str(int(base) + 3)
        last = t.rpc("campaign.edit", edit(t, "tail-" + str(expand), expected, changes))["revision"]
        page(peer.call("history.query", dict(TARGET, related=True, checkpoint=token)), [])
        paired_pages(t, proof, peer, True)

    # Invalidate outstanding tokens even when the previous grant is restored.
    for shared in (False, True):
        change = edit(t, "grant-" + str(shared), {PIN: last, "map:m": base}, {PIN: pin("Ford", shared)})
        last = t.rpc("campaign.edit", change)["revision"]
        assert history(t, proof, related=True, cursor=cursor) == ERROR
        assert history(t, proof, related=True, checkpoint=token) == ERROR
        if not shared:
            narrow = page(history(t, proof, related=True), [MOVE])
        else:
            assert history(t, proof, related=True, checkpoint=narrow) == ERROR
    fresh = history(t, proof, limit=1)
    checkpoint = history(t, proof)["checkpoint"]
    t.gm("history.clearActivity")
    assert history(t, proof, cursor=fresh["next"]) == ERROR
    assert history(t, proof, checkpoint=checkpoint) == ERROR
    page(history(t, proof), [])
    assert t.cli("pin.move", moved) == receipt
    assert t.rpc("state.head")["revision"] == last
    suffix = t.rpc("state.changesSince", dict(epoch=t.binding["epoch"], after=base))
    assert not suffix["resyncRequired"] and suffix["cutoff"] == last
    assert json.loads(suffix["data"])["groups"][0]["key"] == "move"
    record("J2-A.3", narrow=True, widen=True, clear=True, originalReceipt=True, retainedSync=True)


def retention(t):
    _, last, moved, receipt = mill(t, False)
    proof = scope(t)
    cursor, token = paired_pages(t, proof, scoped(t, proof), False)
    fill(t, 501)
    head = t.rpc("state.head")
    assert int(head["revision"]) == int(last) + 501
    assert history(t, proof, cursor=cursor) == ERROR
    assert history(t, proof, checkpoint=token) == ERROR
    page(history(t, proof), [])
    assert t.cli("pin.move", moved) == receipt
    assert t.rpc("state.head") == head
    suffix = t.rpc("state.changesSince", dict(epoch=t.binding["epoch"], after=last))
    assert not suffix["resyncRequired"] and suffix["revision"] == head["revision"]
    record("J2-A.3 retention", commits=501, expired=["cursor", "checkpoint"], retainedSync=True)


def discovery(t, proof, peer):
    usage = cli(t, "--help", proof=proof)
    assert usage["source"] == "owner" and any("--checkpoint" in s for s in usage["usage"])
    assert set(usage["methods"]) == {"catalog.methods", "catalog.describe", "history.query"}
    assert set(peer.call("catalog.methods")) == set(usage["methods"])
    spec = cli(t, "describe", "history.query", proof=proof)
    assert spec == peer.call("catalog.describe", {"method": "history.query"})
    assert spec["readOnly"] is True and spec["authority"] == "history.query"
    assert spec["capabilities"] == ["history.query"] and "524288" in spec["limits"]
    assert {"invalid.params", "access.denied", "limit.exceeded"} <= set(spec["errors"])
    fields = spec["params"]["properties"]
    assert spec["params"]["required"] == ["target"] and not spec["params"]["additionalProperties"]
    assert set(fields) == {"target", "related", "limit", "since", "cursor", "checkpoint"}
    assert fields["limit"] == dict(type="integer", minimum=1, maximum=50, default=20)
    assert fields["related"] == dict(type="boolean", default=False)
    assert {frozenset(item["required"]) for item in spec["params"]["not"]["anyOf"]} == {
        frozenset(pair) for pair in (("since", "cursor"), ("since", "checkpoint"), ("cursor", "checkpoint"))}
    assert set(spec["result"]["properties"]) == {"groups", "count", "incompleteHistory", "next", "checkpoint"}
    assert set(spec["result"]["required"]) == {"groups", "count", "incompleteHistory"}


def boundaries(t):
    base, last, _, _ = mill(t, True)
    proof = scope(t)
    peer = scoped(t, proof)
    discovery(t, proof, peer)
    cursor, token = paired_pages(t, proof, peer, False)
    for invalid in (dict(limit=0), dict(limit=51), dict(cursor=cursor, checkpoint=token),
                    dict(since=base, checkpoint=token), dict(since=base, cursor=cursor)):
        history(t, proof, error="invalid.params", **invalid)
        refused(peer, "history.query", dict(TARGET, **invalid), "invalid.params")
    full = history(t, proof, limit=50)
    page(full, [MOVE, dict(actor="unknown", origin="cli", changes=[CAPTION])])
    errors = [refused(peer, "history.query", dict(TARGET, since=s), "invalid.params")
              for s in (base, last, "999999")]
    assert errors[0] == errors[1] == errors[2]
    for name, swapped, value in (("cursor", "checkpoint", cursor), ("checkpoint", "cursor", token)):
        modified = ("1" if value[0] == "0" else "0") + value[1:]
        for wrong in ({swapped: value}, {name: modified}, {name: value, "target": LOCATION},
                      {name: value, "related": True}):
            assert peer.call("history.query", dict(TARGET, **wrong)) == ERROR

    # Same stable ID through rename and deletion. A write between pages
    # cannot move the original head, and the newly deleted ID remains readable.
    first = history(t, proof, target=LOCATION, limit=1)
    page(first, [dict(actor="unknown", origin="cli", changes=[RENAME])])
    rename = edit(t, "dock", {LOCATION: last}, {LOCATION: location("Dock")})
    position = t.rpc("campaign.edit", rename)["revision"]
    pos = history(t, proof, target=LOCATION, limit=1)["next"]
    delete = edit(t, "remove", {LOCATION: position, "linkslocation:ford": "0"}, {LOCATION: None})
    deleted = t.rpc("campaign.edit", delete)["revision"]
    renamed = dict(id=LOCATION, fields=[dict(name="name", before="Mill", after="Dock")])
    removed = dict(id=LOCATION, fields=[dict(name="name", before="Dock")])
    end = page(history(t, proof, target=LOCATION, cursor=pos),
               [dict(actor="unknown", origin="cli", changes=[renamed])])
    page(history(t, proof, target=LOCATION, checkpoint=end),
         [dict(actor="unknown", origin="cli", changes=[removed])])
    trusted = t.rpc("history.query", {"target": LOCATION, "since": base})
    assert [g["revision"] for g in trusted["groups"]] == [last, position, deleted]
    later = t.cli("history.query", {"target": LOCATION, "since": position})
    assert [g["revision"] for g in later["groups"]] == [deleted]
    record("J2-A.4", limits=[0, 1, 50, 51], rejectedAnchors=3, rejectedTokens=8,
           stableIdRevisions=[last, position, deleted])

    # Reusing a deleted ID can change policy without two adjacent live rows.
    fresh = edit(t, "private", {LOCATION: deleted}, {LOCATION: {"name": "Private"}})
    hidden = t.rpc("campaign.edit", fresh)["revision"]
    assert history(t, proof, target=LOCATION, cursor=pos) == ERROR
    assert history(t, proof, target=LOCATION, checkpoint=end) == ERROR
    restricted = page(history(t, proof, target=LOCATION), [])
    remove = edit(t, "remove-again", {LOCATION: hidden, "linkslocation:ford": "0"}, {LOCATION: None})
    erased = t.rpc("campaign.edit", remove)["revision"]
    restore = edit(t, "shared", {LOCATION: erased}, {LOCATION: location("Port")})
    t.rpc("campaign.edit", restore)
    for stale in (end, restricted):
        assert history(t, proof, target=LOCATION, checkpoint=stale) == ERROR
    record("J2-A.3 recreation", narrowed=True, widened=True)


def references(t):
    # Even an explicitly shared field cannot disclose one private member of its list.
    npc = "npc:guide"
    private = "item:hidden"
    rows = {LOCATION: location("Crossing"), private: {"name": "Secret"},
            npc: dict(name="Guide", links=[LOCATION, private], visibility="shared", shared=["name", "links"])}
    request = edit(t, "links", dict.fromkeys(rows, "0"), rows)
    first = t.rpc("campaign.edit", request)["revision"]
    proof = scope(t)
    expected = dict(origin="cli", actor="unknown", changes=[
        dict(id=npc, fields=[dict(name="name", after="Guide")])])
    page(history(t, proof, target=npc), [expected])
    grant = edit(t, "share", {private: first}, {private: location("Secret")})
    t.rpc("campaign.edit", grant)
    page(history(t, proof, target=npc), [expected])
    record("J2-A.5 references", mixedFieldWithheld=True, historicalGrantRequired=True)


def byte_cap(t):
    base, last, _, _ = mill(t, False)
    proof = scope(t)
    t.gm("history.clearActivity")
    request = edit(t, "large", {LOCATION: last, PIN: last, "map:m": base},
                   {PIN: pin("Bridge"), LOCATION: location("x" * 524288)})
    t.rpc("campaign.edit", request)
    expected = dict(id=PIN, fields=[dict(name="caption", before="Ford", after="Bridge")])
    page(history(t, proof), [dict(actor="unknown", origin="cli", changes=[expected])])
    assert history(t, proof, related=True) == ERROR
    record("J2-A.4 bytes", siblingBytes=524288, unexpandedCount=1, expandedIncomplete=True)


def reopen(t):
    _, _, _, first = mill(t, True)
    proof = scope(t)
    cursor, checkpoint = paired_pages(t, proof, scoped(t, proof), True)
    t.restart()
    history(t, proof, related=True, cursor=cursor, error="access.denied")
    fresh = scope(t)
    assert history(t, fresh, related=True, cursor=cursor) == ERROR
    assert history(t, fresh, related=True, checkpoint=checkpoint) == ERROR
    paired_pages(t, fresh, scoped(t, fresh), True)
    groups = t.rpc("activity.list")["groups"]
    hidden, changed = (next(c for c in g["changes"] if c["after"]["id"] == PIN) for g in groups[1:])
    assert hidden["newAccess"] == changed["oldAccess"]
    assert changed["oldAccess"]["fields"]["caption"] == "private"
    assert changed["newAccess"]["fields"]["caption"] == "shared"
    assert changed["before"]["body"]["caption"] == "SECRET-7"
    assert changed["after"]["body"]["caption"] == "Ford"

    # Modify only this stopped, disposable fixture. Leave the readable destination intact.
    t.stop()
    path = t.package / "campaign.db"
    assert path.is_file() and path.resolve().parent == t.package and t.package.parent == t.root
    with closing(sqlite3.connect(path.as_uri() + "?mode=rw", uri=True)) as db:
        revision = first["revision"]
        row = db.execute("SELECT entry FROM journal WHERE revision=?", (revision,)).fetchone()
        group = json.loads(row[0])
        assert group["key"] == "move" and len(group["changes"]) == 1
        group["changes"][0]["oldAccess"] = dict(policy="", object="", fields={}, references={}, links={})
        with db:
            assert db.execute("UPDATE journal SET entry=? WHERE revision=?", (encode(group), revision)).rowcount == 1
    t.launch()
    masked = dict(id=PIN, fields=[dict(name="x", after=5), dict(name="y", after=5)])
    page(history(t, scope(t), limit=1), [dict(MOVE, changes=[masked])], more=True)
    record("J2-A.5 reopen", oldProofDenied=True, accessSides=["private", "shared"], missingSource="withheld")


def players(t):
    # Use a fresh inherited player stream per attempt. Its only accepted input
    # is a frame acknowledgement. A JSON-RPC request must close it silently.
    for method, params in (("catalog.methods", {}), ("history.query", TARGET)):
        lease = {"deadline": now() + 4500}
        status = t.control.call("presenter.start", lease)
        with t.routes.pop(0) as player:
            player.settimeout(5)
            with player.makefile("rb") as incoming:
                assert json.loads(incoming.readline()) == dict(lease, generation=status["generation"])
                frame = dict(jsonrpc="2.0", id="q", method=method, params=params)
                player.sendall((encode(frame) + "\n").encode())
                assert incoming.read(1) == b""
                assert now() < lease["deadline"]
        assert t.gm("presenter.status")["mode"] == "stopped"


def restrictions(t):
    base, _, moved, _ = mill(t, True)
    before = t.rpc("state.head")
    with closing(Channel(t.ordinary_socket(), "anonymous", t.record)) as guest:
        refused(guest, "history.query", TARGET)
    players(t)
    peer = scoped(t, scope(t))
    denied = {
        "state.head": {}, "state.watch": {}, "state.changesSince": {},
        "state.continue": {"continuation": "unused"}, "record.get": {"id": PIN},
        "activity.list": {}, "history.status": {}, "receipt.get": {"key": "rename"},
        "history.clearActivity": {}, "history.clearUndo": {}, "presenter.status": {},
        "presenter.start": {"deadline": now() + 4500}, "pin.move": dict(moved, actor="human"),
    }
    for method, params in denied.items():
        refused(peer, method, params)
    # The scoped projection includes the current caption. Its private
    # predecessor disqualifies this connection from reading raw changes.
    visible = peer.call("history.query", TARGET)
    page(visible, [MOVE, dict(actor="unknown", origin="cli", changes=[CAPTION])])
    refused(peer, "state.changesSince", dict(epoch=t.binding["epoch"], after=base))
    refused(peer, "history.query", dict(TARGET, actor="human"), "invalid.params")
    assert t.gm("presenter.status")["mode"] == "stopped"
    assert t.rpc("state.head") == before and not peer.events
    record("J2-S.4 authority", rawAndControlDenials=len(denied)+1, anonymousDenied=True,
           playerMethodsRejected=2, campaignUnchanged=True)


def attribution(t):
    expected = []
    version = "0"
    for origin, sender in (("cli", t.cli), ("gm", t.gm_data)):
        for actor in ("human", "agent", "unknown"):
            key = f"{origin}-{actor}"
            value = {"name": key, "visibility": "shared", "shared": ["name"]}
            declaration = {} if actor == "unknown" else dict(actor=actor)
            request = edit(t, key, {"npc:guide": version}, {"npc:guide": value}, **declaration)
            receipt = sender("campaign.edit", request)
            version = receipt["revision"]
            expected.append((origin, actor))
    result = history(t, scope(t), target="npc:guide")
    assert [(g["origin"], g["actor"]) for g in result["groups"]] == expected

    # Loss of GM control revokes the bound editor and proof. An exact retry
    # must not reveal its receipt through stale or freshly limited authority.
    before = t.rpc("state.head")
    t.control.sock.shutdown(socket.SHUT_RDWR)
    assert t.editor.reader.read(1) == b""
    with closing(Channel(t.ordinary_socket(), "revoked", t.record)) as stale:
        refused(stale, "hello", dict(t.binding, capabilities=[]))
        refused(stale, "campaign.edit", request)
    limited = scoped(t, scope(t))
    refused(limited, "campaign.edit", request)
    refused(limited, "receipt.get", {"key": request["key"]})
    assert t.rpc("state.head") == before
    assert t.rpc("receipt.get", {"key": request["key"]}) == {"receipt": receipt}
    record("J2-S.4 retry", declarations=expected, revoked="GM control loss", duplicateCommits=0)


def wait_detached(package):
    stat = package.stat()
    endpoint = Path("/tmp").resolve() / f"cgm-{os.geteuid()}" / f"{stat.st_dev}-{stat.st_ino}.sock"
    deadline = time.monotonic() + 30
    while endpoint.exists():
        assert time.monotonic() < deadline, "production owner did not release the test package"
        time.sleep(0.01)


def distribution(t, other):
    # A long-lived ordinary CLI bridge keeps the production owner alive while
    # each history command starts a different CLI process.
    version = "0"
    for name in ("First", "Second"):
        body = dict(name=name, text="private", visibility="shared", shared=["name"])
        req = edit(t, name, {"npc:guide": version}, {"npc:guide": body})
        version = t.cli("campaign.edit", req)["revision"]
    proof = scope(t)
    target = "npc:guide"
    first = dict(origin="cli", actor="unknown", changes=[
        dict(id=target, fields=[dict(name="name", after="First")])])
    second = dict(origin="cli", actor="unknown", changes=[
        dict(id=target, fields=[dict(name="name", before="First", after="Second")])])
    cursor = page(history(t, proof, target, limit=1), [first], more=True)
    assert history(t, "", target, cursor=cursor) == ERROR
    token = page(history(t, proof, target, cursor=cursor), [second])
    page(history(t, proof, target, checkpoint=token), [])
    assert other.binding["campaign"] != t.binding["campaign"]
    history(other, proof, target, cursor=cursor, error="access.denied")
    assert history(other, scope(other), target, cursor=cursor) == ERROR
    assert history(other, scope(other), target, checkpoint=token) == ERROR

    binding = t.binding
    editor_cursor = t.rpc("history.query", {"target": target, "limit": 1})["next"]
    editor_token = t.rpc("history.query", {"target": target})["checkpoint"]
    t.stop()
    wait_detached(t.package)
    restored = t.root / "restored.campaign"
    t.run(t.campaign, "restore", t.package, restored, "--json")
    head = json.loads(t.run(t.campaign, "--package", restored, "head", "--json").stdout)
    wait_detached(restored)
    assert head["campaign"] == binding["campaign"] and head["epoch"] != binding["epoch"]
    for option, value in (("--cursor", editor_cursor), ("--checkpoint", editor_token)):
        reply = t.run(t.campaign, "--package", restored, "history", "--target", target, option, value, "--json")
        wait_detached(restored)
        assert json.loads(reply.stdout) == ERROR
    record("J2-S.4 production", proofResumed=True, noProofDenied=True, campaignAndEpochBound=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--dev", type=Path, default=ROOT / "build/dev")
    parser.add_argument("--release", type=Path, default=ROOT / "build/release")
    args = parser.parse_args()
    artifacts = [Path(__file__), Path(sys.modules["lab.host"].__file__), args.release / "campaign",
                 args.release / "campaign-owner", args.dev / "campaign-lab-owner"]
    hashes = {p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in artifacts}
    directory = ROOT / "build/evidence/audit"
    directory.mkdir(mode=0o700, parents=True, exist_ok=True)
    path = directory / f"run-{time.time_ns()}.json"
    report = dict(platform=platform.system(), arch=platform.machine(), python=platform.python_version(),
                  sha256=hashes, passed=False, events=EVENTS)
    try:
        for mixed in (False, True):
            with Trial(**vars(args)) as t:
                compare(t, mixed)
        for check in (boundaries, references, byte_cap, retention, restrictions, attribution, reopen):
            with Trial(**vars(args)) as t:
                check(t)
        with Trial(**vars(args), distribution=True) as t, Trial(**vars(args), distribution=True) as other:
            try:
                distribution(t, other)
            finally:
                for trial in (t, other):
                    trial.stop()
                    wait_detached(trial.package)
        assert all(hashlib.sha256(p.read_bytes()).hexdigest() == hashes[p.name] for p in artifacts)
        report["passed"] = True
    finally:
        path.write_text(json.dumps(report, indent=2) + "\n")
        print(path)


if __name__ == "__main__":
    main()
