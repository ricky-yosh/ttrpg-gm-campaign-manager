"""J1.3 and J1-S.6. Limits and signals apply only to a child started here."""

import json
import signal
import subprocess
import time

from host import DB, TIMEOUT, compact, digest, image, inventory, seed

LIMIT = 131072


def replacement(peer, asset, size=2):
    return peer.mutation("replace", {"map:tile": "1"}, id="map:tile",
                         oldDigest=asset, **image([9, 8, 7], size))


def original(state):
    return state["rows"]["map:tile"]["body"]["image"]


def verify_old(t, prior, params):
    assert t.check() == prior
    asset = original(prior)
    assert digest((t.path / "assets" / asset).read_bytes()) == asset
    with t.live() as peer:
        assert peer.head["revision"] == prior["head"]
        assert peer.call("receipt.get", {"key": params["key"]}) == {"receipt": None}
        assert peer.call("record.get", {"id": "map:tile"})["body"]["image"] == asset
        assert peer.call("history.status") == {"undo": [], "redo": []}
        assert peer.call("activity.list")["groups"] == list(prior["journal"].values())


def media_failure(t, fatal):
    # A single media file exceeds this child's cap. All DB and recovery files
    # fit. The kernel either returns EFBIG or terminates this owner with SIGXFSZ.
    prior = seed(t, size=256)
    before = inventory(t.path / "assets")
    with t.live(limit=LIMIT, terminate=fatal) as peer:
        params = replacement(peer, original(prior), 256)
        if fatal:
            peer.send("map.replaceImage", params)
            peer.killed(signal.SIGXFSZ)
        else:
            peer.call("map.replaceImage", params, error="media.write_failed")
            assert peer.call("state.head") == peer.head
            assert peer.call("receipt.get", {"key": "replace"}) == {"receipt": None}
    after = inventory(t.path / "assets")
    old = original(prior)
    assert before[old] == after[old]
    partial = set(after) - set(before)
    if fatal:
        assert len(partial) == 1
        temp, = partial
        assert temp.startswith(".pending-") and after[temp]["size"] == LIMIT
    else:
        assert not partial
    verify_old(t, prior, params)


def wal_failure(t):
    # The replacement records cannot fit within the bounded WAL. A nonempty
    # partial WAL and the kernel signal establish interruption during publish.
    prior = seed(t)
    wal = t.path / (DB + "-wal")
    with t.live(limit=LIMIT, terminate=True) as peer:
        old_size = wal.stat().st_size if wal.exists() else 0
        edit = peer.mutation("large", {"npc:hero": "1", "npc:sage": "1"}, rows=[
            dict(id="npc:hero", body=dict(name="Revised", text="x" * 196608)),
            dict(id="npc:sage", body=dict(name="Also revised")),
        ])
        peer.send("campaign.edit", edit)
        peer.killed(signal.SIGXFSZ)
    size = wal.stat().st_size
    t.record("interrupted-wal", initial=old_size, final=size, limit=LIMIT)
    assert old_size < size <= LIMIT
    verify_old(t, prior, edit)
    with t.live() as peer:
        receipt = peer.call("campaign.edit", edit)
        assert receipt["revision"] == "2"
        assert peer.call("campaign.edit", edit) == receipt
    state = t.check()
    assert state["head"] == "2" and state["receipts"] == prior["receipts"] | {"large": receipt}
    for row in edit["rows"]:
        saved = state["rows"][row["id"]]
        assert saved["version"] == "2" and saved["body"]["name"] == row["body"]["name"]


def orphan(t):
    # Leave room for the complete small media file but less than one new WAL
    # frame. Recording the WAL growth disambiguates this from an upload failure.
    prior = seed(t)
    wal = t.path / (DB + "-wal")
    size = wal.stat().st_size
    limit = size + 1024
    with t.live(limit=limit, terminate=True) as peer:
        params = replacement(peer, original(prior))
        peer.send("map.replaceImage", params)
        peer.killed(signal.SIGXFSZ)
    t.record("interrupted-wal", initial=size, final=wal.stat().st_size, limit=limit)
    assert wal.stat().st_size == limit
    asset = t.path / "assets" / params["digest"]
    assert asset.read_bytes() == bytes.fromhex(params["hex"])
    installed = inventory(asset)
    verify_old(t, prior, params)
    with t.live() as peer:
        receipt = peer.call("map.replaceImage", params)
        assert receipt["revision"] == "2" and peer.call("map.replaceImage", params) == receipt
    assert inventory(asset) == installed
    state = t.check()
    assert state["head"] == "2" and original(state) == params["digest"]


def witness(t, key):
    # A separate ordinary client observes the committed key. The stdio caller
    # discards its reply unread. This does not locate a server-side pre-reply point.
    deadline = time.monotonic() + TIMEOUT
    params = compact({"key": key})
    while time.monotonic() < deadline:
        result = subprocess.run([t.cli, "--package", t.path, "rpc", "receipt.get", params],
                                env=t.env, capture_output=True, check=True, timeout=TIMEOUT)
        receipt = json.loads(result.stdout)["receipt"]
        t.record("witness", key=key, receipt=receipt)
        if receipt:
            return receipt
        time.sleep(0.02)
    raise AssertionError("second client did not observe the committed receipt")


def committed(t, unread):
    prior = seed(t)
    with t.live() as peer:
        params = replacement(peer, original(prior))
        if unread:
            peer.send("map.replaceImage", params)
            receipt = witness(t, "replace")
            # Keep the original client attached until the owner is interrupted.
            # Detaching the last client here could trigger orderly shutdown.
            assert peer.client.poll() is None
        else:
            receipt = peer.call("map.replaceImage", params)
        assert receipt["revision"] == "2" and receipt["versions"] == {"map:tile": "2"}
        peer.owner.kill()
        peer.killed(signal.SIGKILL)
    recovered = t.check()
    assert recovered["head"] == "2"
    assert recovered["receipts"] == prior["receipts"] | {"replace": receipt}
    assert set(recovered["journal"]) == {"1", "2"}
    assert original(recovered) == params["digest"]
    with t.live() as peer:
        assert peer.head["revision"] == "2"
        assert peer.call("receipt.get", {"key": "replace"}) == {"receipt": receipt}
        assert peer.call("map.replaceImage", params) == receipt
        assert peer.call("state.head") == peer.head
        assert peer.call("history.status") == {"undo": [], "redo": []}
        assert peer.call("media.get", {"digest": params["digest"]}) == image([9, 8, 7])
    assert t.check() == recovered


def replay_only(t):
    prior = seed(t)
    old = original(prior)
    with t.live() as peer:
        params = replacement(peer, old)
        receipt = peer.call("map.replaceImage", params)
    (t.path / "assets" / old).unlink()
    with t.live() as peer:
        assert peer.head["revision"] == receipt["revision"] == "2"
        assert peer.call("record.get", {"id": "map:tile"})["body"]["image"] == params["digest"]
        activity = peer.call("activity.list")["groups"]
        assert [group["revision"] for group in activity] == ["1", "2"]
        assert activity[1]["changes"][0]["before"]["body"]["image"] == old
        assert peer.call("history.status") == {"undo": [], "redo": []}
    assert not (t.path / "assets" / old).exists()
    assert original(t.check()) == params["digest"]


def invalid_media(t):
    prior = seed(t)
    with t.live() as peer:
        params = replacement(peer, original(prior))
        before = inventory(t.path / "assets")
        for fields, error in (
            ({"digest": "0" * 64}, "invalid.params"),
            ({"hex": "not-hex"}, "invalid.params"),
            (image([9, 8, 7], 1), "invalid.params"),
            ({"oldDigest": "0" * 64}, "conflict.version"),
        ):
            peer.call("map.replaceImage", params | fields, error=error)
            assert peer.call("state.head") == peer.head
        assert inventory(t.path / "assets") == before
    verify_old(t, prior, params)


CASES = {
    "J1-S.6-replay-only": replay_only,
    "J1.3-invalid-media": invalid_media,
    "J1.3-media-write": lambda t: media_failure(t, False),
    "J1.3-precommit-signal": lambda t: media_failure(t, True),
    "J1.3-commit-signal": wal_failure,
    "J1.3-installed-orphan": orphan,
    "J1.3-acknowledged": lambda t: committed(t, False),
    "J1.3-unread-reply": lambda t: committed(t, True),
}
