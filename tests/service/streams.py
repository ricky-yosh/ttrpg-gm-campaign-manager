"""Watch and replay through the ordinary owner, using a real GM cache as subscriber."""

import time

from lab.host import MAX_FRAME, encode, transfer_pages
from run import frame, rejects, subscriber
from schema import valid


def anchor(t, after):
    return dict(epoch=t.binding["epoch"], after=str(after))


def large(t, number, previous=0):
    target = f"npc:large{number}"
    key = f"write-{number}-{previous}"
    body = dict(name=key, text="x" * 620000 + "🌲\n")
    return t.rpc("campaign.edit", t.mutation(key, {target: str(previous)}, rows=[dict(id=target, body=body)]))


def more(part):
    assert part["continuation"]
    return {"continuation": part["continuation"]}


def collect(peer, first):
    return [part for page in transfer_pages(peer, first) for part in page]


def apply(send, pages, expected, revisions, quiet):
    for i, part in enumerate(pages):
        last = i + 1 == len(pages)
        result = send("part", part, inspect=last)
        assert result["done"] == last
        if not last:
            assert not result["applied"]
    assert result["rows"] == expected and not result["stale"]
    assert result["revision"] == int(pages[0]["revision"]) and result["quiet"] == quiet
    assert result["applied"] == revisions
    return result


def watch(t):
    t.seed()
    large(t, 1)
    large(t, 2)
    expected = t.snapshot()
    spec = {m: t.rpc("catalog.describe", {"method": m}) for m in
            ("state.watch", "state.changesSince", "state.continue")}
    with subscriber(t) as send, t.peer() as peer:
        cursor = send("attach")["cursor"]
        assert valid(spec["state.watch"]["params"], cursor)
        first = peer.call("state.watch", cursor)
        assert first["revision"] == "3" and first["count"] >= 3 and first["resyncRequired"]
        assert t.cli("npc.update", t.rename("race", 1))["revision"] == "4"
        pages = collect(peer, first)
        for i, part in enumerate(pages):
            method = "state.continue" if i else "state.watch"
            assert valid(spec[method]["result"], part)
            if i:
                assert valid(spec[method]["params"], more(pages[i - 1]))
            assert len(encode(part).encode()) + 300 <= MAX_FRAME
        assert len(peer.events) == 1
        hint = peer.events.pop()["params"]
        assert hint["revision"] == "4"
        assert send("head", hint)["stale"]
        assert apply(send, pages, expected, [], True)["pull"]
        live = peer.call("state.changesSince", anchor(t, 3))
        assert apply(send, collect(peer, live), t.snapshot(), ["4"], False)["ready"]
        assert not send("head", hint)["pull"]
        # Race the next edit after the first part of a large before/after group.
        assert large(t, 1, 2)["revision"] == "5"
        expected = t.snapshot()
        first = peer.call("state.changesSince", anchor(t, 4))
        assert not first["resyncRequired"] and first["count"] >= 3
        assert valid(spec["state.changesSince"]["result"], first)
        assert t.cli("npc.update", t.rename("after", 4, "Beech"))["revision"] == "6"
        pages = collect(peer, first)
        assert [e["params"]["revision"] for e in peer.events] == ["5", "6"]
        # Deliberately discard the final hint. The next head check must recover it.
        assert apply(send, pages, expected, ["5"], False)["ready"]
        status = peer.call("state.head")
        assert send("head", dict(status, future=True))["pull"]
        pull = peer.call("state.changesSince", anchor(t, 5))
        assert apply(send, collect(peer, pull), t.snapshot(), ["6"], False)["ready"]
        assert not send("part", pull)["applied"]
        assert not send("head", status)["pull"]


def fog_pages(t):
    """One cell on each of eight maximum grids crosses the single-page limit."""
    rows = []
    for i in range(8):
        board = dict(name=f"Board{i}", width=4096, height=4096, fogWidth=4096, fogHeight=4096)
        rows.extend([dict(id=f"map:m{i}", body=board), dict(id=f"fog:f{i}", body=dict(map=f"map:m{i}"))])
    seed = t.cli("campaign.edit", t.mutation("initial", {r["id"]: "0" for r in rows}, rows=rows))
    versions = dict(seed["versions"])  # Includes the generated collection guards.
    for i in range(8):
        board, layer = f"map:m{i}", f"fog:f{i}"
        stroke = t.mutation(f"stroke{i}", {layer: "1", board: "1"}, id=layer, map=board, value=1, runs=[[0, 0, 1]])
        receipt = t.cli("fog.edit", stroke)
        assert receipt["revision"] == str(i + 2) and receipt["undoable"]
        versions.update(receipt["versions"])
        if i >= 6:
            listing = t.machine("list", "--type", "map")
            assert len(listing["records"]) == 8 and listing["revision"] == receipt["revision"]
    t.restart()
    expected = t.snapshot()
    assert {key: row["version"] for key, row in expected.items()} == versions
    for i in range(8):
        assert expected[f"map:m{i}"]["body"]["name"] == f"Board{i}"
        row = expected[f"fog:f{i}"]
        assert row["version"] == str(i + 2) and row["body"]["cells"] == "8" + "0" * (4194304 - 1)
    assert t.cli("record.get", {"id": "fog:f7"}) == expected["fog:f7"]
    assert t.cli("activity.list", {})["groups"][0]["changes"][0]["after"] == expected["fog:f7"]
    with subscriber(t) as send, t.peer() as peer:
        first = peer.call("state.watch", send("attach")["cursor"])
        assert first["resyncRequired"] and first["pages"] == 2 and first["revision"] == "9"
        assert apply(send, collect(peer, first), expected, [], True)["ready"]


def faults(t):
    t.seed()
    original = t.snapshot()
    small = t.rpc("state.changesSince")
    large(t, 1)
    large(t, 2)
    latest = t.snapshot()
    for fault in ("dropped", "reordered", "crossed", "limit", "gap"):
        t.record("schedule", "fault", fault)
        with subscriber(t) as send:
            send("attach")
            apply(send, [small], original, [], True)
            with t.peer() as peer:
                if fault == "gap":
                    # Omit revision 2. The client must explicitly request a snapshot.
                    part = peer.call("state.watch", anchor(t, 2))
                    pages = collect(peer, part)
                    for page in pages[:-1]:
                        assert not send("part", page)["done"]
                    failed = send("part", pages[-1], error="conflict.version", inspect=True)
                else:
                    after = anchor(t, 99) if fault != "crossed" else {"epoch": "older", "after": "1"}
                    first = peer.call("state.watch", after)
                    assert first["resyncRequired"] and first["count"] >= 3
                    if fault == "limit":
                        failed = send("part", first, assembled=first["bytes"] - 1,
                                      error="limit.exceeded", inspect=True)
                    else:
                        partial = send("part", first, inspect=True)
                        assert not partial["done"] and partial["rows"] == original and partial["revision"] == 1
                        if fault == "dropped":
                            failed = send("disconnect", inspect=True)
                        elif fault == "reordered":
                            second = peer.call("state.continue", more(first))
                            third = peer.call("state.continue", more(second))
                            failed = send("part", third, error="invalid.params", inspect=True)
                        else:
                            with t.peer() as other:
                                crossed = other.call("state.watch")
                                next_part = other.call("state.continue", more(crossed))
                                assert next_part["transfer"] != first["transfer"]
                                failed = send("part", next_part, error="invalid.params", inspect=True)
            assert failed["stale"] and not failed["ready"] and not failed["pull"]
            assert failed["rows"] == original and failed["revision"] == 1
            assert failed["blocked"] == (fault == "limit")
            # Explicit reattach after the limit is raised. No automatic retry.
            with t.peer() as fresh:
                cursor = send("attach")["cursor"]
                assert cursor["after"] == ("" if fault == "gap" else "1")
                replacement = fresh.call("state.watch", cursor)
                assert replacement["resyncRequired"] == (fault == "gap")
                groups = [] if fault == "gap" else ["2", "3"]
                assert apply(send, collect(fresh, replacement), latest, groups, True)["ready"]


def invalid_tokens(t):
    t.seed()
    large(t, 1)
    with t.peer() as peer, t.peer() as other:
        p = peer.call("state.watch")
        q = other.call("state.watch")
        assert p["transfer"] != q["transfer"]
        with rejects("invalid.params"):
            other.call("state.continue", more(p))
        token = more(peer.call("state.watch"))
    with t.peer() as fresh:
        with rejects("invalid.params"):
            fresh.call("state.continue", token)
        before_restart = more(fresh.call("state.watch"))
    t.restart()
    with t.peer() as fresh:
        with rejects("invalid.params"):
            fresh.call("state.continue", before_restart)
        assert fresh.call("state.watch", anchor(t, 1))["revision"] == "2"
    # Loss of the inherited GM channel revokes its separate ordinary data connection.
    first = t.gm_data("state.watch")
    t.control.close()
    assert t.rpc("state.head")["revision"] == "2"
    try:
        t.editor.sock.sendall(frame("state.continue", more(first), "revoked") + b"\n")
        assert t.editor.reader.read(1) == b""
    except (BrokenPipeError, ConnectionResetError):
        pass
    t.record("gm-data", "revoked", {"method": "state.continue", "bytesReceived": 0})
    with t.peer() as peer:
        with rejects("invalid.params"):
            peer.call("state.continue", more(first))
        assert collect(peer, peer.call("state.watch"))[-1]["revision"] == "2"


def expired(t):
    large(t, 1)
    with t.peer() as peer:
        token = more(peer.call("state.watch"))
        # Exercise the actual owner deadline without replacing its clock.
        start = time.monotonic_ns()
        time.sleep(30.1)
        with rejects("invalid.params"):
            peer.call("state.continue", token)
        t.record("schedule", "expiredAfterNs", time.monotonic_ns() - start)
        assert collect(peer, peer.call("state.watch"))[-1]["revision"] == "1"


def uncertain(t):
    t.seed()
    with subscriber(t) as send:
        send("attach")
        apply(send, [t.rpc("state.watch")], t.snapshot(), [], True)
        edit = t.mutation("lost", {"npc:n7": "1"}, rows=[dict(id="npc:n7", body=dict(name="Birch"))])
        assert send("submit", edit)["pending"] == "lost"
        with t.peer() as writer:
            writer.sock.sendall(frame("campaign.edit", edit, "lost") + b"\n")
            # The hint proves commit but is withheld from the client under test.
            assert t.data.read()["params"]["revision"] == "2"
        t.kill()
        lost = send("disconnect")
        assert lost["pending"] == "lost" and lost["stale"] and not lost["ready"]
        t.launch()
        cursor = send("attach")["cursor"]
        replay = t.rpc("state.watch", cursor)
        waiting = apply(send, [replay], t.snapshot(), ["2"], True)
        assert not waiting["ready"] and waiting["pending"] == "lost"
        receipt = t.cli("receipt.get", {"key": "lost"})["receipt"]
        assert send("receipt", receipt)["ready"]
        assert t.cli("campaign.edit", edit) == receipt
        assert t.rpc("state.head")["revision"] == "2"


def cutoff(t):
    t.seed()
    with subscriber(t) as send, t.peer() as peer:
        first = peer.call("state.watch", send("attach")["cursor"])
        prior = t.snapshot()
        apply(send, [first], prior, [], True)
        assert t.cli("npc.update", t.rename("move", 1))["revision"] == "2"
        before = peer.call("state.head")
        delayed = peer.call("state.changesSince", anchor(t, 1))
        assert before["cutoff"] == "0" and delayed["cutoff"] == "0"
        assert t.rpc("history.query", {"target": "npc:n7"})["count"] == 2
        assert t.gm("history.clearActivity") == {}
        head = peer.call("state.head")
        assert head == dict(before, cutoff="2")
        assert [event["params"] for event in peer.events] == [before, head]
        # Suppress the clear hint, then deliver the head and two older replies.
        assert send("head", head)["cutoff"] == 2
        assert send("head", before)["cutoff"] == 2
        installed = apply(send, [delayed], t.snapshot(), ["2"], False)
        assert installed["entries"] == [] and installed["cutoff"] == 2 and not installed["feedback"]
    with subscriber(t) as send, t.peer() as peer:
        send("attach")
        apply(send, [first], prior, [], True)
        send("disconnect")
        replay = peer.call("state.watch", send("attach")["cursor"])
        assert replay["cutoff"] == "2" and not replay["resyncRequired"]
        caught = apply(send, [replay], t.snapshot(), ["2"], True)
        assert caught["entries"] == [] and caught["summary"] == "Up to date" and not caught["feedback"]
        assert t.rpc("history.query", {"target": "npc:n7"})["groups"] == []
        assert t.rpc("activity.list")["groups"] == [] and t.rpc("state.head") == head
        # A fresh, uncovered edit must still be capable of producing feedback.
        assert t.cli("npc.update", t.rename("new", 2, "Chestnut"))["revision"] == "3"
        live = peer.call("state.changesSince", anchor(t, 2))
        current = apply(send, [live], t.snapshot(), ["3"], False)
        assert current["entries"] == [3] and current["feedback"]
