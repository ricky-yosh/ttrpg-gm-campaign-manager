"""Exercise owner-session history through the ordinary CLI and the inherited GM channel."""
import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import platform
import sys

if not __debug__:
    raise SystemExit("Run without -O. This trial requires assertions.")

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tests"))
from lab import host

EMPTY = {"undo": [], "redo": []}


def refused(kind, send, method, params):
    try:
        send(method, params)
    except host.Problem as error:
        assert error.kind == kind, (method, error.kind, kind)
        return error.data
    raise AssertionError(f"{method} accepted a request expected to fail with {kind}")


def reversal(t, key, target):
    return dict(campaign=t.binding["campaign"], epoch=t.binding["epoch"], key=key, target=target)


def move(t, key="move", version="1", y=0):
    return t.mutation(key, {"map:a": "1", "token:a": version},
                      id="token:a", map="map:a", x=0, y=y, actor="agent")


def activity(t):
    page = t.rpc("activity.list")
    assert page["more"] is False  # Every fixture here fits in one page.
    return page


def snapshot(t, keys):
    rows = t.snapshot()
    asset = rows["map:a"]["body"]["image"]
    media = t.rpc("media.get", {"digest": asset})
    assert hashlib.sha256(bytes.fromhex(media["hex"])).hexdigest() == asset
    return dict(rows=rows, head=t.rpc("state.head"), media=media, activity=activity(t),
                receipts=[t.rpc("receipt.get", {"key": key})["receipt"] for key in keys],
                stacks=t.rpc("history.status"), presenter=t.gm("presenter.status"))


def replay(t, method, params, receipt):
    head = t.rpc("state.head")
    assert t.rpc("receipt.get", {"key": params["key"]}) == {"receipt": receipt}
    assert t.cli(method, params) == receipt
    refused("conflict.key", t.rpc, method, dict(params, actor="human"))
    assert t.rpc("state.head") == head


def independent(t):
    t.clue()
    first = move(t)
    before = t.rpc("record.get", {"id": "token:a"})["body"]
    saved = t.cli("token.move", first)
    assert saved["revision"] == "2" and saved["undoable"] is True
    # Each one-shot CLI call exits. The same owner must retain the entry.
    assert t.cli("history.status") == {"undo": ["clue-v1", "move"], "redo": []}
    changed = t.rpc("record.get", {"id": "token:a"})["body"]
    assert changed == dict(before, x=0, y=0)
    note = t.mutation("note", {"note:one": "1", "session:one": "1"},
                      rows=[dict(id="note:one", body=dict(session="session:one", text="Keep"))])
    assert t.cli("campaign.edit", note)["revision"] == "3"
    expected = t.snapshot()
    assert expected["note:one"]["body"]["text"] == "Keep"
    for method, key, target, rev, body, stacks in [
        ("history.undo", "undo", "move", "4", before, dict(undo=["clue-v1", "note"], redo=["undo"])),
        ("history.redo", "redo", "undo", "5", changed, dict(undo=["clue-v1", "note", "redo"], redo=[])),
    ]:
        params = reversal(t, key, target)
        receipt = t.cli(method, params)
        assert receipt == dict(key=key, revision=rev, versions={"token:a": rev}, undoable=True)
        replay(t, method, params, receipt)
        assert t.rpc("history.status") == stacks
        expected["token:a"] = dict(id="token:a", version=rev, body=body)
        assert t.snapshot() == expected
    groups = activity(t)["groups"]
    assert [g["key"] for g in groups] == ["clue-v1", "move", "note", "undo", "redo"]
    return dict(revisions=[g["revision"] for g in groups], exactRetries=2, changedKeysRejected=2)


def overlapping(t, redo):
    t.clue()
    t.rpc("token.move", move(t))
    if redo:
        t.rpc("history.undo", reversal(t, "undo", "move"))
    prior = "3" if redo else "2"
    overlap = t.rpc("token.move", move(t, "overlap", prior, 1))
    method = "history.redo" if redo else "history.undo"
    params = reversal(t, "refused", "undo" if redo else "move")
    keys = ["move", "undo", "overlap", "refused"]
    before = snapshot(t, keys)
    assert before["receipts"][-1] is None
    error = refused("conflict.version", t.cli, method, params)
    assert error["current"] == {"token:a": overlap["revision"]}
    assert snapshot(t, keys) == before
    return dict(refused=method, revision=overlap["revision"], unchanged=True)


def watch(t, cursor):
    part = t.cli("state.watch", cursor)
    assert part["epoch"] == cursor["epoch"] and part["campaign"] == t.binding["campaign"]
    assert part["count"] == 1 and part["index"] == 0 and not part["continuation"]
    assert part["bytes"] == len(part["data"].encode()) and part["resyncRequired"] is False
    data = json.loads(part["data"])
    assert not data["rows"]
    return part["revision"], part["cutoff"], data["groups"]


def controls(t):
    seed = t.clue()
    cursor = dict(epoch=t.binding["epoch"], after="1")
    assert watch(t, cursor) == ("1", "0", [])
    params = move(t)
    saved = t.cli("token.move", params)
    keys = ["clue-v1", "move", "undo"]
    state = snapshot(t, keys)
    assert state["receipts"] == [seed, saved, None]
    hidden = state["activity"]["groups"][-1]
    assert hidden["key"] == "move"
    for method in ("history.clearActivity", "history.clearUndo"):
        refused("access.denied", t.rpc, method, {})
    assert snapshot(t, keys) == state
    assert t.gm("history.clearActivity") == {}
    state["head"]["cutoff"] = "2"
    state["activity"] = dict(groups=[], cutoff="2", more=False)
    assert snapshot(t, keys) == state
    assert watch(t, cursor) == ("2", "2", [hidden])
    assert t.rpc("history.query", {"target": "token:a"})["count"] == 0
    replay(t, "token.move", params, saved)
    assert snapshot(t, keys) == state

    undo = reversal(t, "undo", "move")
    receipt = t.cli("history.undo", undo)
    assert receipt["revision"] == "3"
    state = snapshot(t, keys)
    assert state["stacks"] == dict(undo=["clue-v1"], redo=["undo"])
    assert [g["key"] for g in state["activity"]["groups"]] == ["undo"]
    assert state["receipts"] == [seed, saved, receipt]
    assert state["rows"]["token:a"]["body"] == hidden["changes"][0]["before"]["body"]
    assert t.gm("history.clearUndo") == {}
    state["stacks"] = EMPTY
    assert snapshot(t, keys) == state
    refused("history.expired", t.rpc, "history.redo", reversal(t, "expired", "undo"))
    for restart in (False, True):
        if restart:
            t.restart()
        replay(t, "token.move", params, saved)
        replay(t, "history.undo", undo, receipt)
        assert snapshot(t, keys) == state
        assert [g["revision"] for g in t.rpc("history.query", {"target": "token:a"})["groups"]] == ["3"]
    return dict(cutoff="2", catchUp=["2"], visible=["3"], stacks=EMPTY, reopened=True)


def changes(t, after, head, snapshot_required):
    part = t.rpc("state.changesSince", dict(epoch=t.binding["epoch"], after=str(after)))
    assert part["revision"] == str(head) and part["resyncRequired"] is snapshot_required
    assert part["campaign"] == t.binding["campaign"] and part["epoch"] == t.binding["epoch"]
    fixed = ("revision", "campaign", "epoch", "cutoff", "count", "transfer", "bytes", "resyncRequired")
    header = {k: part[k] for k in fixed}
    chunks = []
    for index in range(header["count"]):
        if index:
            part = t.rpc("state.continue", {"continuation": part["continuation"]})
        assert part["index"] == index and {k: part[k] for k in fixed} == header
        chunks.append(part["data"])
    raw = "".join(chunks)
    assert not part["continuation"] and len(raw.encode()) == header["bytes"]
    data = json.loads(raw)
    if snapshot_required:
        rows = t.snapshot()
        assert not data["groups"] and len(data["rows"]) == len(rows)
        assert {row["id"]: row for row in data["rows"]} == rows
    else:
        assert not data["rows"]
    return data["groups"]


def count_expiry(t):
    seed = t.clue()
    keys = ["clue-v1"]
    checkpoints = []
    # One persistent campaign stdio process drives all writes.
    for rev in range(2, 1002):
        params = t.mutation(f"note-{rev}", {"session:one": "1", "note:one": str(rev - 1)},
                            rows=[dict(id="note:one", body=dict(session="session:one", text=f"Turn {rev}"))])
        result = t.rpc("campaign.edit", params)
        assert result["revision"] == str(rev) and result["undoable"] is True
        keys.append(params["key"])
        if rev == 2:
            early, original = params, result
        if rev not in (100, 101, 500, 501, 1000, 1001):
            continue
        assert t.rpc("history.status") == dict(undo=keys[-100:], redo=[])
        visible = activity(t)["groups"]
        assert [g["key"] for g in visible] == keys[-500:]
        journal = changes(t, max(0, rev - 1000), rev, False)
        assert [g["key"] for g in journal] == keys[-1000:]
        assert journal[-500:] == visible
        for group in journal:
            n = int(group["revision"])
            if n > 1:
                change, = group["changes"]
                assert group["key"] == f"note-{n}"
                assert change["before"]["version"] == str(n - 1)
                assert change["after"]["version"] == str(n)
                assert change["after"]["body"]["text"] == f"Turn {n}"
        checkpoints.append(dict(revision=rev, undo=min(100, rev), activity=len(visible), journal=len(journal)))
    refused("history.expired", t.rpc, "history.undo", reversal(t, "expired", "clue-v1"))
    assert t.rpc("receipt.get", {"key": "expired"}) == {"receipt": None}
    for restart in (False, True):
        if restart:
            t.restart()
        assert t.rpc("receipt.get", {"key": "clue-v1"}) == {"receipt": seed}
        assert t.clue() == seed
        replay(t, "campaign.edit", early, original)
        assert t.rpc("history.status") == (EMPTY if restart else dict(undo=keys[-100:], redo=[]))
        assert activity(t)["groups"] == visible
        assert changes(t, 0, 1001, True) == []
        assert changes(t, 1, 1001, False) == journal
    return dict(limits=dict(undo=100, activity=500, journal=1000), checkpoints=checkpoints,
                journalBytes=[len(host.encode(g).encode()) for g in journal], reopened=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--dev", type=Path, default=ROOT / "build/dev")
    parser.add_argument("--release", type=Path, default=ROOT / "build/release")
    args = parser.parse_args()
    files = [Path(__file__), Path(host.__file__), args.release / "campaign", args.dev / "campaign-lab-owner"]
    evidence = dict(platform=platform.platform(), python=sys.version,
                    sha256={p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in files}, cases={})
    directory = ROOT / "build/evidence/history"
    directory.mkdir(parents=True, exist_ok=True, mode=0o700)
    output = directory / "cli.json"
    evidence["passed"] = False
    for name, trial in [
        ("J1-H.1 independent", independent),
        ("J1-H.1 overlapping undo", lambda t: overlapping(t, False)),
        ("J1-H.1 overlapping redo", lambda t: overlapping(t, True)),
        ("J1-H.2–3 controls", controls),
        ("J1-H.4 count limits", count_expiry),
    ]:
        evidence["running"] = name
        output.write_text(json.dumps(evidence, indent=2) + "\n")
        with host.Trial(dev=args.dev, release=args.release) as t:
            result = trial(t)
        # Keep counters and synthetic IDs only. Never retain raw GM bindings or traces.
        result["channelCalls"] = Counter(entry["value"]["method"] for entry in t.trace if entry["kind"] == "request")
        result["oneShotRPC"] = Counter(entry["value"][4] for entry in t.trace
                                       if entry["kind"] == "start" and entry["value"][3:4] == ["rpc"])
        result["processes"] = sum(entry["kind"] == "start" for entry in t.trace)
        evidence["cases"][name] = result
        print(name, "passed", flush=True)
    del evidence["running"]
    evidence["passed"] = True
    output.write_text(json.dumps(evidence, indent=2) + "\n")


if __name__ == "__main__":
    main()
