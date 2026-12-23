"""Fixed J3 trials. Fixture pixels and expected command outcomes are hand-authored."""
import hashlib
import time

from lab.host import Problem, now
from reveal.sink import A, B, CHUNK, digest, drain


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
    assert fresh == dict(generation=t.generation, mode="running", frame=0, live="", pending=False,
                         stage="", digest="", width=0, height=0, reviewed=False, stale=False)
    assert t.generation != old
    drain(t, start=True)


def stage(t, source, pixels, width=2, height=2):
    before = status(t)
    staged = t.gm("presenter.stage", dict(control(t), source=source))
    key = staged["stage"]
    assert key and key != before["stage"]
    proof = dict(control(t), stage=key, digest=digest(pixels, width, height))
    assert staged == dict(before, **proof, width=width, height=height, reviewed=False, stale=False)
    for offset in range(0, len(pixels), CHUNK):
        preview = t.gm("presenter.preview", dict(control(t), stage=key, offset=offset))
        assert preview == dict(proof, width=width, height=height, offset=offset,
                               pixels=pixels[offset:offset + CHUNK])
    drain(t)
    reviewed = t.gm("presenter.review", proof)
    assert reviewed == dict(staged, reviewed=True)
    drain(t)
    return proof


def reveal(t, action, proof, pixels, number, redraw=True):
    expected = dict(control(t), mode="running", live=digest(pixels), frame=number, pending=True,
                    stage="", digest="", width=0, height=0, reviewed=False, stale=False)
    assert t.gm("presenter." + action, proof) == expected
    events = drain(t, pixels, number, redraw)
    assert status(t) == dict(expected, pending=False)
    return events


def publish(t):
    return reveal(t, "publish", stage(t, "map:a", A), A, 1)


def pause(t):
    expected = dict(status(t), mode="paused")
    assert t.gm("presenter.pause", control(t)) == expected
    drain(t)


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
            assert promoted["live"] == digest(cross, 24, 24)
            drain(t, cross, 2, width=24, height=24)
            t.gm("puzzle.finish", dict(session=session))
            assert status(t)["live"] == promoted["live"]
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


def body(t, name):
    return t.rpc("record.get", dict(id=name))["body"]


def conceal(t):
    request = t.mutation("conceal", {"map:b": "1", "fog:b": "1"},
                         id="fog:b", map="map:b", value=0, runs=[[0, 0, 1]])
    receipt = t.cli("fog.edit", request)
    assert receipt["versions"]["fog:b"] == receipt["revision"] == "2"
    t.record("journey", "commit", dict(key="conceal", revision="2"))


def stale(t, proof):
    assert status(t) == dict(proof, mode="paused", live=digest(A), frame=1, width=2, height=2,
                             pending=False, stale=True, reviewed=False)
    reject("conflict.version", t.gm, "presenter.resume", proof)
    assert status(t)["mode"] == "paused"
    drain(t)


def controls(t):
    # A visible pin linked to a private target must not draw even a dot.
    private = dict(body(t, "map:a"), publicImage=False)
    pin = dict(map="map:a", x=0, y=0, hidden=False, target="session:one", publicLabel="Public pin")
    edit(t, "private", {"pin:private": pin, "map:unsafe": private},
         {"pin:private": "0", "map:unsafe": "0", "map:a": "1", "session:one": "1"})
    start(t)
    malformed = b"P6\n2 2\n255\n" + bytes.fromhex(A) + b"trailer"
    reject("invalid.params", t.rpc, "media.put",
           dict(hex=malformed.hex(), digest=hashlib.sha256(malformed).hexdigest()))
    reject("access.denied", t.gm, "presenter.stage", dict(control(t), source="map:unsafe"))
    reject("invalid.params", t.gm, "presenter.stage", dict(control(t), source="map:a", private="extra"))
    unknown = dict(body(t, "map:a"), futureOverlay="extra")
    reject("invalid.params", t.rpc, "campaign.edit",
           t.mutation("unknown", {"map:a": "1"}, rows=[dict(id="map:a", body=unknown)]))
    assert not status(t)["stage"]
    drain(t)
    publish(t)
    pause(t)
    pause(t)
    assert t.gm_data("record.get", {"id": "note:one"})["body"]["text"] == "SECRET-7"
    clue = stage(t, "map:b", B)
    held = status(t)
    edit(t, "unrelated", {"note:one": {"session": "session:one", "text": "Private edit"}},
         {"note:one": "1", "session:one": "1"})
    drain(t)
    assert not any(m.startswith("presenter.") for m in t.rpc("catalog.methods"))
    calls = dict(start=dict(deadline=now() + 4500), status={}, stop=control(t), pause=control(t),
                 renew=dict(control(t), deadline=now() + 4500), stage=dict(control(t), source="map:a"),
                 preview=dict(control(t), stage=clue["stage"], offset=0), review=clue, resume=clue, publish=clue)
    calls["continue"] = dict(control(t), digest=digest(A))
    for name, params in calls.items():
        method = "presenter." + name
        reject("access.denied", t.rpc, method, params)
        reject("method.not_found", t.rpc, "catalog.describe", {"method": method})
        assert status(t) == held
        drain(t)
    reject("access.denied", t.gm_data, "presenter.resume", clue)
    reject("access.denied", t.rpc, "presenter.resume", dict(clue, role="gm"))
    reject("method.not_found", t.cli, "presenter.resume", dict(clue, role="gm"))
    assert status(t) == held
    drain(t)
    reveal(t, "resume", clue, B, 2)


def dependency(t, variant):
    if variant in ("reference", "membership"):
        pin = dict(map="map:b", x=1, y=1, hidden=False, target="npc:one")
        records = {"pin:p": pin}
        guards = {"map:b": "1", "pin:p": "0"}
        if variant == "membership":
            pin["target"] = "faction:f"
            records["faction:f"] = dict(name="Private", publicLabel="Public")
            guards["faction:f"] = "0"
        else:
            guards["npc:one"] = "1"
        edit(t, "link", records, guards)
    baseline(t)
    proof = stage(t, "map:b", B)
    if variant in ("private", "transform"):
        change = dict(name="Secret map name") if variant == "private" else dict(originX=1)
        edit(t, "metadata", {"map:b": dict(body(t, "map:b"), **change)}, {"map:b": "1"}, gm=True)
    elif variant == "reference":
        t.cli("npc.update", t.mutation("npc-name", {"npc:one": "1"}, patch=dict(id="npc:one", name="New name")))
    elif variant == "visibility":
        edit(t, "visibility", {"token:b": dict(body(t, "token:b"), hidden=False)},
             {"token:b": "1", "map:b": "1"})
    elif variant == "membership":
        edge = dict(npc="npc:one", faction="faction:f", kind="membership")
        edit(t, "membership", {"affiliation:m": edge},
             {"affiliation:m": "0", "members:f": "0", "npc:one": "1", "faction:f": "2"})
    elif variant == "collection":
        edit(t, "new-pin", {"pin:new": dict(map="map:b", x=1, y=0)}, {"pin:new": "0", "map:b": "1"})
    elif variant == "fog":
        conceal(t)
    else:
        raise ValueError(variant)
    stale(t, proof)
    after = A if variant == "fog" else B
    reveal(t, "resume", stage(t, "map:b", after), after, 2, after != A)


def media(t):
    # Only unlinked private maps permit replacement. Remove eligibility and
    # references before a real replacement, then authorize the new image.
    baseline(t)
    proof = stage(t, "map:b", B)
    source = dict(body(t, "map:b"), publicImage=False)
    fog = body(t, "fog:b")
    token = body(t, "token:b")
    edit(t, "unlink", {"map:b": source, "fog:b": None, "token:b": None},
         {"map:b": "1", "fog:b": "1", "token:b": "1", "linksfog:b": "0", "linkstoken:b": "0"})
    stale(t, proof)
    image = b"P6\n2 2\n255\n" + bytes.fromhex(A)
    replacement = t.mutation("image", {"map:b": "2"}, id="map:b", oldDigest=source["image"],
                             digest=hashlib.sha256(image).hexdigest(), hex=image.hex())
    assert t.cli("map.replaceImage", replacement)["revision"] == "3"
    stale(t, proof)
    assert body(t, "map:b")["image"] == replacement["digest"]
    edit(t, "relink", {"map:b": dict(body(t, "map:b"), publicImage=True), "fog:b": fog, "token:b": token},
         {"map:b": "3", "fog:b": "2", "token:b": "2"})
    stale(t, proof)
    reveal(t, "resume", stage(t, "map:b", A), A, 2, False)


def rejection(t):
    start(t)
    first = stage(t, "map:a", A)
    reject("presenter.state", t.gm, "presenter.resume", first)
    drain(t)
    reveal(t, "publish", first, A, 1)
    pause(t)
    reject("presenter.state", t.gm, "presenter.resume", first)
    clue = stage(t, "map:b", B)
    fresh = stage(t, "map:b", B)
    assert fresh["stage"] != clue["stage"] and fresh["digest"] == clue["digest"]
    held = status(t)
    confirm = dict(control(t), digest=digest(A))
    for method, params, error in (
        ("publish", fresh, "presenter.state"),
        ("resume", dict(fresh, digest=digest(A)), "conflict.version"),
        ("resume", dict(fresh, generation="0" * 32), "conflict.version"),
        ("resume", clue, "conflict.version"),
        ("resume", control(t), "invalid.params"),
        ("continue", dict(confirm, digest=digest(B)), "conflict.version"),
    ):
        reject(error, t.gm, "presenter." + method, params)
        assert status(t) == held
        drain(t)
    reject("method.not_found", t.cli, "presenter.continue", confirm)
    assert status(t) == held
    continued = t.gm("presenter.continue", confirm)
    assert continued == dict(held, mode="running", stage="", digest="", width=0, height=0, reviewed=False)
    drain(t)


def identical(t, action):
    start(t)
    publish(t)
    if action == "resume":
        pause(t)
    reveal(t, action, stage(t, "map:a", A), A, 2, False)
