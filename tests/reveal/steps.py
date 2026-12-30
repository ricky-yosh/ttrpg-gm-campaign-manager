"""Mac J3-P.2 comparison. Fixture pixels and expected command outcomes are hand-authored."""
import time

from lab.host import Problem
from reveal.sink import A, CHUNK, digest, drain


def reject(kind, call, *args):
    try:
        call(*args)
    except Problem as error:
        assert error.kind == kind, (args[0], error.kind, kind)
        return
    raise AssertionError(f"accepted {args[0]}, expected {kind}")


def status(t):
    return t.gm("presenter.status")


def control(t):
    return {"generation": t.generation}


def start(t):
    old = getattr(t, "generation", None)
    fresh = t.start()
    assert fresh == dict(generation=t.generation, mode="blank", frame=0, live="", pending=False,
                         sequence=0, pendingFrame=0, pendingDigest="", action="", liveKind="", nextKind="",
                         canReturn=False, canContinue=False, gesture=0, scope="", scopeDigest="",
                         liveScope="", exposedDigest="",
                         stage="", digest="", width=0, height=0, reviewed=False, stale=False)
    assert t.generation != old
    drain(t, start=True)


def stage(t, source, pixels, width=2, height=2):
    before = status(t)
    staged = t.gm("presenter.stage", dict(control(t), source=source))
    key = staged["stage"]
    assert key and key != before["stage"]
    proof = dict(control(t), stage=key, digest=digest(pixels, width, height))
    assert staged == dict(before, **proof, width=width, height=height, reviewed=False, stale=False,
                           sequence=before["sequence"] + 1, nextKind="map" if source.startswith("map:") else "still")
    for offset in range(0, len(pixels), CHUNK):
        preview = t.gm("presenter.preview", dict(control(t), stage=key, offset=offset))
        assert preview == dict(proof, width=width, height=height, offset=offset,
                               pixels=pixels[offset:offset + CHUNK])
    drain(t)
    reviewed = t.gm("presenter.review", proof)
    assert reviewed == dict(staged, reviewed=True, sequence=staged["sequence"] + 1)
    drain(t)
    return proof


def reveal(t, action, proof, pixels, number, redraw=True):
    before = status(t)
    expected = dict(before, mode="pending", action=action, pendingDigest=digest(pixels), pendingFrame=number,
                    pending=True, sequence=before["sequence"] + 1, nextKind="", canContinue=False,
                    stage="", digest="", width=0, height=0, reviewed=False, stale=False)
    assert t.gm("presenter." + action, proof) == expected
    events = drain(t, pixels, number, redraw)
    assert status(t) == dict(expected, mode="running", action="", pending=False, pendingFrame=0, pendingDigest="",
                             live=digest(pixels), frame=number, liveKind=before["nextKind"])
    return events


def publish(t):
    return reveal(t, "publish", stage(t, "map:a", A), A, 1)


def pause(t):
    before = status(t)
    expected = dict(before, mode="pending", action="pause", pending=True, sequence=before["sequence"] + 1)
    assert t.gm("presenter.pause", control(t)) == expected
    t.fence += 1
    drain(t, hold=(t.fence, before["frame"], before["live"]))
    assert status(t) == dict(expected, mode="paused", pending=False, canContinue=True, action="")


def baseline(t):
    start(t)
    events = publish(t)
    pause(t)
    return events


def lanterns(t):
    """Real GM channel and confined helper, with a headless audience sink."""
    baseline(t)
    head = t.rpc("state.head")
    reject("access.denied", t.rpc, "puzzle.start")
    # The first press on the middle cell lights an amber cross.
    dark = "121d30" + "314664" * 6 + "121d30"
    lit = "121d30" + "ffd681" * 6 + "121d30"
    edge = "121d30" * 24
    side = edge + (dark + lit + dark) * 6 + edge
    cross = side + edge + (lit * 3) * 6 + edge + side
    for finish_first in (True, False):
        game = t.gm("puzzle.start")
        session = game["session"]
        assert session and game["turn"] == 0
        deadline = time.monotonic() + 6
        while game.get("starting"):
            assert time.monotonic() < deadline
            time.sleep(0.1)
            drain(t)
            game = t.gm("puzzle.status")
            assert game["session"] == session and game["turn"] == 0
        played = t.gm("puzzle.press", dict(session=session, turn=0, cell=4))
        assert played["turn"] == 1 and played["lights"] == 186
        proof = stage(t, f"puzzle:{session}_1", cross, 24, 24)
        frozen = status(t)
        t.gm("puzzle.press", dict(session=session, turn=1, cell=0))
        assert status(t) == frozen
        drain(t)
        if finish_first:
            t.gm("puzzle.finish", dict(session=session))
            assert not status(t)["stage"] and status(t)["live"] == digest(A)
            reject("presenter.state", t.gm, "presenter.resume", proof)
            drain(t)
        else:
            promoted = t.gm("presenter.resume", proof)
            assert promoted["pendingDigest"] == digest(cross, 24, 24)
            drain(t, cross, 2, width=24, height=24)
            t.gm("puzzle.finish", dict(session=session))
            assert status(t)["live"] == promoted["pendingDigest"]
            drain(t)
    assert t.rpc("state.head") == head
    edit(t, "save-result", {"note:result": {"session": "session:one", "text": "Revealed the lantern clue"}},
         {"note:result": "0", "session:one": "1"}, gm=True)
    assert t.rpc("state.head")["revision"] == "2"
    drain(t)


def edit(t, key, bodies, guards, *, gm=False):
    request = t.mutation(key, guards, rows=[dict(id=k, body=b) for k, b in bodies.items()])
    receipt = (t.gm_data if gm else t.cli)("campaign.edit", request)
    assert receipt["key"] == key and all(receipt["versions"][i] == receipt["revision"] for i in bodies)
    t.record("journey", "commit", dict(key=key, revision=receipt["revision"], gm=gm))
    return receipt
