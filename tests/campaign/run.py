"""Run J1.1, J1.2, J1-S.3 and J1-S.4 using only the release CLI and owner.

Run `python3 tests/campaign/run.py [build/release]` from the repository root.
This uses the shared tests/lab/host.py harness. For an isolated branch without
that package, set PYTHONPATH to the tests directory of the checkout providing lab/.
All package paths are freshly created, including the foreign-reference fixture.
"""
import argparse
from contextlib import ExitStack
import hashlib
import json
import os
from pathlib import Path
import platform
import subprocess
import sys
import tempfile
import time

if not __debug__:
    raise SystemExit("Campaign journey assertions require Python without -O")

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tests"))
from lab import host

EMPTY = {"undo": [], "redo": []}
IMAGE = b"P6\n4 4\n255\n" + bytes(range(48))
DIGEST = hashlib.sha256(IMAGE).hexdigest()


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def inventory(package):
    files = {}
    for path in sorted(package.rglob("*")):
        assert not path.is_symlink()
        if path.is_file():
            files[str(path.relative_to(package))] = dict(bytes=path.stat().st_size, sha256=digest(path))
    assert {"campaign.db", "manifest.json", "owner.lock"} <= files.keys()
    return files


class Campaign(host.Trial):
    """Hold an explicit release owner so closure can be proved before rename."""

    def __init__(self, release):
        super().__init__(distribution=True, release=release)

    def launch(self):
        assert self.owner is None and self._identity() == self.identity
        self.record("closed", "before", inventory(self.package))
        self.session = ExitStack()
        self.owner = self.spawn(self.release / "campaign-owner", self.package, stdin=subprocess.DEVNULL)
        runtime = Path("/tmp").resolve() / f"cgm-{os.geteuid()}"
        self.endpoint = runtime / (self.identity + ".sock")
        gate = runtime / (self.identity + ".lock")
        deadline = time.monotonic() + host.TIMEOUT
        while self.owner.poll() is None:
            if self.endpoint.exists() and gate.exists():
                fields = gate.read_text().split()
                if len(fields) == 4 and fields[1] == str(self.owner.pid):
                    break
            assert time.monotonic() < deadline, "owner failed to advertise"
            time.sleep(0.01)
        else:
            raise AssertionError("owner exited during admission")
        self.record("owner", "ready", dict(pid=self.owner.pid, identity=self.identity))
        super().launch()

    def stop(self):
        process = self.owner
        super().stop()
        if process is not None:
            assert process.returncode == 0 and not self.endpoint.exists()
            self.record("owner", "exited", dict(pid=process.pid, code=process.returncode))
            self.record("closed", "after", inventory(self.package))

    def state(self):
        return dict(head=self.rpc("state.head"), rows=self.snapshot(),
                    activity=self.rpc("activity.list"), stacks=self.rpc("history.status"))

    def reopen(self, before, *, move=False):
        assert before["stacks"] != EMPTY
        self.stop()
        if move:
            closed = inventory(self.package)
            self.package = self.package.rename(self.root / "Moved game Ω.campaign")
            assert inventory(self.package) == closed
            self.record("closed", "moved", dict(name=self.package.name, inventory=closed))
        self.launch()
        saved = self.state()
        assert saved == dict(before, stacks=EMPTY)
        self.record("check", "reopened", saved["head"])
        return saved

    def edit(self, key, bodies, **versions):
        return self.mutation(key, versions, rows=[dict(id=k, body=v) for k, v in bodies.items()])

    def commit(self, before, request, delta, method="campaign.edit"):
        key = request["key"]
        revision = str(int(before["head"]["revision"]) + 1)
        assert self.rpc("receipt.get", dict(key=key)) == {"receipt": None}
        receipt = self.cli(method, request)
        assert receipt == dict(key=key, revision=revision, versions=dict.fromkeys(delta, revision), undoable=True)
        assert self.rpc("receipt.get", dict(key=key)) == dict(receipt=receipt)
        after = self.state()
        assert after["head"] == dict(before["head"], revision=revision)
        changed = {k: dict(id=k, version=revision, body=v) for k, v in delta.items()}
        assert after["rows"] == before["rows"] | changed
        activity = after["activity"]
        assert activity["cutoff"] == "0" and activity["more"] is False
        assert activity["groups"][:-1] == before["activity"]["groups"]
        group = activity["groups"][-1]
        assert (group["campaign"], group["epoch"]) == (request["campaign"], request["epoch"])
        assert (group["revision"], group["key"], group["method"], group["origin"]) == (revision, key, method, "cli")
        assert len(group["changes"]) == len(delta)
        assert {c["after"]["id"] for c in group["changes"]} == delta.keys()
        for change in group["changes"]:
            row_id = change["after"]["id"]
            assert change["before"] == before["rows"].get(row_id, dict(id=row_id, version="0", body=None))
            assert change["after"] == changed[row_id]
        self.record("check", "commit", dict(receipt=receipt, head=after["head"]))
        return after, receipt

    def reject(self, before, request, kind, *, affected=None, current=None):
        try:
            self.rpc("campaign.edit", request)
        except host.Problem as exc:
            assert exc.kind == kind, (request["key"], exc.kind)
            if affected is not None:
                assert exc.data["affected"] == sorted(affected)
            if current is not None:
                assert exc.data["current"] == current
        else:
            raise AssertionError("accepted " + request["key"])
        assert self.state() == before
        assert self.rpc("receipt.get", dict(key=request["key"])) == {"receipt": None}
        self.record("check", "rejected", dict(key=request["key"], kind=kind))


def private(**fields):
    return dict(visibility="private", shared=[], **fields)


def prep(name, *links, text=""):
    return private(name=name, text=text, links=list(links), publicLabel="", publicDescription="")


def edge(slug, relation):
    return private(npc="npc:" + slug, faction="faction:watch", kind=relation, role="Captain")


def encounter(turn, condition, board="map:gate"):
    return private(name="Ambush", turn=turn, map=board, participants=[
        dict(actor="npc:river", token="token:guard", conditions=[condition], stats="HP 8"),
        dict(actor="npc:ash", token="", conditions=[], stats="HP 12"),
    ])


def scene():
    grid = private(name="Gate", width=4, height=4, image=DIGEST, publicImage=False,
                   originX=0, originY=0, gridSize=2, snap=False, fogWidth=4, fogHeight=4,
                   publicLabel="", publicDescription="")
    marker = private(map="map:gate", x=1, y=1, label="", publicLabel="", publicDescription="", hidden=True)
    return {
        "npc:river": prep("River"), "npc:ash": prep("Ash"),
        "map:gate": grid, "map:other": dict(grid, name="Court", image=""),
        "location:dock": prep("Dock"),
        "pin:dock": dict(marker, target="location:dock", x=2, caption="Ferry"),
        "token:guard": dict(marker, target="npc:river"),
        "fog:gate": private(map="map:gate", cells="8201"),
        "encounter:gate": encounter(1, "Prone"),
    }


def seed(t, rows, guards):
    empty = t.state()
    assert empty["head"]["revision"] == "0" and empty["rows"] == {} and empty["stacks"] == EMPTY
    assert empty["activity"] == dict(groups=[], cutoff="0", more=False)
    required = dict.fromkeys(rows, "0")
    if "members:watch" in guards:
        required["members:watch"] = "0"
    request = t.edit("seed", rows, **required)
    after, receipt = t.commit(empty, request, rows | {k: {} for k in guards})
    assert after["stacks"] == dict(undo=["seed"], redo=[])
    return after, request, receipt


SCENE_GUARDS = {"linksmap:gate", "linksnpc:river", "linksnpc:ash",
                "linkslocation:dock", "linkstoken:guard"}


def save_move(t):
    rows = scene() | {
        "item:key": prep("Brass key", "npc:river"),
        "faction:watch": prep("Watch"),
        "affiliation:river": edge("river", "membership"),
        "thread:debt": prep("Debt"),
        "session:dawn": prep("Dawn", "npc:river", "faction:watch", "location:dock", "item:key",
                             "thread:debt", text="  夜明け\nSecond line\t🗝️  "),
        "note:wake": private(session="session:dawn", text="\r\nDon't drop “quotes” or é.\n", links=["item:key"]),
    }
    media = dict(digest=DIGEST, hex=IMAGE.hex())
    assert t.cli("media.put", media) == dict(digest=DIGEST)
    guards = SCENE_GUARDS | {"members:watch", "linksfaction:watch", "linksitem:key",
                             "linksthread:debt", "linkssession:dawn"}
    saved, request, receipt = seed(t, rows, guards)
    assert t.rpc("roster.get", dict(id="faction:watch")) == dict(members=["npc:river"])
    assert t.rpc("media.get", dict(digest=DIGEST)) == media
    restored = t.reopen(saved, move=True)
    assert t.cli("roster.get", dict(id="faction:watch")) == dict(members=["npc:river"])
    assert t.cli("media.get", dict(digest=DIGEST)) == media
    assert t.cli("receipt.get", dict(key="seed")) == dict(receipt=receipt)
    assert t.cli("campaign.edit", request) == receipt
    assert t.state() == restored
    t.stop()
    assets = inventory(t.package)
    assert {k: v["sha256"] for k, v in assets.items() if k.startswith("assets/")} == {"assets/" + DIGEST: DIGEST}
    t.record("check", "exact-retry", dict(receipt=receipt, inventory=assets))


def reversal(t, key, target):
    return dict(campaign=t.binding["campaign"], epoch=t.binding["epoch"], key=key, target=target)


def close_redo(t):
    saved, _, _ = seed(t, {"npc:river": prep("River")}, set())
    reversed_state, _ = t.commit(saved, reversal(t, "reverse", "seed"), {"npc:river": None}, "history.undo")
    assert reversed_state["stacks"] == dict(undo=[], redo=["reverse"])
    t.reopen(reversed_state)


def affiliations(t, race=False):
    ties = {"river": "membership", "ash": "friendly", "pine": "enemy", "reed": "unclassified"}
    rows = {
        "faction:watch": prep("Watch"),
        "item:key": prep("Iron key"),
        "session:dawn": prep("Dawn", "item:key"),
        "note:wake": private(session="session:dawn", text="Lock", links=["item:key"]),
    }
    for slug, relation in ties.items():
        rows["npc:" + slug] = prep(slug)
        rows["affiliation:" + slug] = edge(slug, relation)
    guards = {"members:watch", "linksfaction:watch", "linksitem:key", "linkssession:dawn"}
    guards.update("linksnpc:" + slug for slug in ties)
    saved, _, _ = seed(t, rows, guards)
    faction = dict(id="faction:watch")
    assert t.rpc("roster.get", faction) == dict(members=["npc:river"])
    if not race:
        duplicate = t.edit("duplicate", {"affiliation:duplicate": edge("river", "membership")},
                           **{"affiliation:duplicate": "0", "npc:river": "1",
                              "faction:watch": "1", "members:watch": "1"})
        t.reject(saved, duplicate, "invalid.params", affected=["affiliation:duplicate", "affiliation:river"])
        new_pair = {"affiliation:new": edge("new", "membership"), "npc:new": prep("New")}
        t.reject(saved, t.edit("unguarded-pair", new_pair,
                              **{"affiliation:new": "0", "npc:new": "0", "faction:watch": "1"}), "invalid.params")
        dangling = t.edit("missing", {"thread:new": prep("Rumor", "npc:missing")},
                          **{"thread:new": "0", "npc:missing": "0"})
        t.reject(saved, dangling, "invalid.params", affected=["npc:missing", "thread:new"])
        with Campaign(t.release) as foreign:
            away, _, _ = seed(foreign, {"npc:away": prep("Away")}, set())
            assert foreign.binding["campaign"] != t.binding["campaign"]
            assert foreign.binding["epoch"] != t.binding["epoch"]
            incoming = t.edit("foreign", {"thread:new": prep("Rumor", "npc:away")},
                              **{"thread:new": "0", "npc:away": "0"})
            t.reject(saved, incoming, "invalid.params", affected=["npc:away", "thread:new"])
            valid = t.edit("bound", {"npc:river": prep("Crossed")}, **{"npc:river": "1"})
            for field in ("campaign", "epoch"):
                t.reject(saved, dict(valid, key="wrong-" + field, **{field: foreign.binding[field]}),
                         "access.denied")
            assert foreign.state() == away
        t.record("foreign", "fixture", foreign.trace)

    change = {"item:key": prep("Silver key"), "affiliation:river": None}
    request = t.edit("rename", change, **{"item:key": "1", "affiliation:river": "1", "npc:river": "1",
                                         "faction:watch": "1", "members:watch": "1", "linksaffiliation:river": "0"})
    renamed, _ = t.commit(saved, request, change | {"members:watch": {}, "linksfaction:watch": {}, "linksnpc:river": {}})
    base = t.reopen(renamed)
    assert t.rpc("roster.get", faction) == dict(members=[])
    assert t.rpc("record.get", dict(id="item:key"))["body"] == prep("Silver key")
    for slug in ("ash", "pine", "reed"):
        assert t.rpc("record.get", dict(id="affiliation:" + slug))["body"] == edge(slug, ties[slug])
    delete = {"item:key": None}
    versions = {"item:key": "2", "linksitem:key": "1"}
    t.reject(base, t.edit("cascade", delete, **versions), "invalid.params",
             affected=["item:key", "session:dawn", "note:wake"])
    unlink = delete | {"session:dawn": prep("Dawn"), "note:wake": dict(rows["note:wake"], links=[])}
    versions.update({"session:dawn": "1", "note:wake": "1"})
    without_guard = versions.copy()
    del without_guard["linksitem:key"]
    t.reject(base, t.edit("unguarded-delete", unlink, **without_guard), "invalid.params")
    prepared = t.edit("unlink", unlink, **versions)
    if race:
        # Keep A's read and guards frozen. B adds a new reference through
        # a separate CLI connection before A sends its prepared command.
        t.record("client-A", "prepared", prepared)
        extra = {"thread:race": prep("Intrigue", "item:key")}
        other = t.edit("new-link", extra, **{"thread:race": "0", "item:key": "2"})
        base, _ = t.commit(base, other, extra | {"linksitem:key": {}})
        t.reject(base, prepared, "conflict.version", current={"linksitem:key": "3"})
        return
    unlinked, _ = t.commit(base, prepared, unlink | {"linksitem:key": {}})
    assert unlinked["rows"]["item:key"]["body"] is None
    t.reopen(unlinked)


def combat(t, close_after):
    rows = scene()
    assert t.rpc("media.put", dict(digest=DIGEST, hex=IMAGE.hex())) == dict(digest=DIGEST)
    initial, _, _ = seed(t, rows, SCENE_GUARDS)
    # Advance the versions used by the two independent stale-read trials.
    updated = {"npc:river": prep("Reed"), "map:gate": dict(rows["map:gate"], originX=1)}
    base, _ = t.commit(initial, t.edit("calibrate", updated, **dict.fromkeys(updated, "1")), updated)
    changes = {"pin:dock": dict(rows["pin:dock"], x=3, y=3), "encounter:gate": encounter(0, "Dazed")}
    versions = {"map:gate": "2", "npc:river": "2", "npc:ash": "1", "pin:dock": "1",
                "location:dock": "1", "encounter:gate": "1", "token:guard": "1"}
    for row_id in ("npc:river", "map:gate"):
        missing = versions.copy()
        del missing[row_id]
        t.reject(base, t.edit("unguarded-" + row_id, changes, **missing), "invalid.params")
        stale = t.edit("stale-" + row_id, changes, **(versions | {row_id: "1"}))
        t.reject(base, stale, "conflict.version", current={row_id: "2"})
    wrong_map = changes | {"encounter:gate": encounter(0, "Dazed", "map:other")}
    t.reject(base, t.edit("wrong-map", wrong_map, **(versions | {"map:other": "1"})),
             "invalid.params", affected=["encounter:gate", "token:guard"])
    wrong_pin = changes | {"pin:dock": dict(changes["pin:dock"], map="map:other")}
    t.reject(base, t.edit("wrong-pin", wrong_pin, **(versions | {"map:other": "1"})), "invalid.params")
    accepted, _ = t.commit(base, t.edit("turn", changes, **versions), changes)
    assert accepted["stacks"] == dict(undo=["seed", "calibrate", "turn"], redo=[])
    if close_after == "commit":
        t.reopen(accepted)
        return
    original = {k: rows[k] for k in changes}
    undone, _ = t.commit(accepted, reversal(t, "undo", "turn"), original, "history.undo")
    assert undone["stacks"] == dict(undo=["seed", "calibrate"], redo=["undo"])
    if close_after == "undo":
        t.reopen(undone)
        return
    redone, _ = t.commit(undone, reversal(t, "redo", "undo"), changes, "history.redo")
    assert redone["stacks"] == dict(undo=["seed", "calibrate", "redo"], redo=[])
    t.reopen(redone)


CASES = [
    ("J1.1-J1.2-move", save_move, ()),
    ("J1.2-close-redo", close_redo, ()),
    ("J1-S.3-affiliations", affiliations, ()),
    ("J1-S.3-concurrent-reference", affiliations, (True,)),
    *(("J1-S.4-" + step, combat, (step,)) for step in ("commit", "undo", "redo")),
]


def evidence(value):
    if isinstance(value, dict):
        return {k: evidence(v) for k, v in value.items() if k not in {"transfer", "continuation", "proof", "nonce"}}
    if isinstance(value, list):
        return [evidence(v) for v in value]
    return value


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("release", type=Path, nargs="?", default=ROOT / "build/release")
    release = parser.parse_args().release.resolve()
    output = ROOT / "build/evidence/campaign"
    output.mkdir(parents=True, exist_ok=True)
    run = Path(tempfile.mkdtemp(prefix=f"{time.time_ns()}-", dir=output))
    binaries = [release / name for name in ("campaign", "campaign-owner")]
    inputs = [*binaries, Path(__file__), Path(host.__file__)]
    hashes = {p.name: digest(p) for p in inputs}
    report = dict(os=platform.platform(), python=sys.version, sha256=hashes,
                  command=["python3", "tests/campaign/run.py", str(release)], cases={}, passed=False)
    build = release / "runtime-manifest.json"
    if build.is_file():
        manifest = json.loads(build.read_text(encoding="utf-8"))
        for binary in binaries:
            assert manifest["sha256"]["build/release/" + binary.name] == hashes[binary.name]
        report.update(buildManifest=digest(build), compiler=manifest["compiler"])
    print(run, flush=True)
    try:
        for name, action, args in CASES:
            campaign = Campaign(release)
            result = report["cases"][name] = dict(passed=False)
            try:
                with campaign as trial:
                    action(trial, *args)
                result["passed"] = True
            except Exception as exc:
                result["failure"] = type(exc).__name__
                if isinstance(exc, host.Problem):
                    result["kind"] = exc.kind
                raise
            finally:
                trace = run / (name + ".jsonl")
                with trace.open("w", encoding="utf-8") as stream:
                    for event in campaign.trace:
                        stream.write(host.encode(evidence(event)) + "\n")
                checks = [e["kind"] for e in campaign.trace if e["channel"] == "check"]
                result.update(trace=trace.name, sha256=digest(trace), events=len(campaign.trace),
                              commits=checks.count("commit"), rejected=checks.count("rejected"),
                              reopened=checks.count("reopened"))
            print(name, result, flush=True)
        assert hashes == {p.name: digest(p) for p in inputs}, "binary or harness changed during run"
        report["passed"] = True
    finally:
        (run / "manifest.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
