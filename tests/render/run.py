"""Run headless J3-M checks from the repository root with the real lab owner."""
import argparse
import gzip
import hashlib
import json
import platform
import sys
import tempfile
import traceback
from pathlib import Path
from time import monotonic_ns

if not __debug__:
    raise SystemExit("Render checks need Python assertions enabled")

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tests"))

from lab import host
from lab.host import Problem, Trial
from reveal import sink
import fixtures


def sha(data):
    return hashlib.sha256(data).hexdigest()


def denied(kind, call, *args):
    try:
        call(*args)
    except Problem as problem:
        assert problem.kind == kind, problem.kind
        return
    raise AssertionError(f"expected {kind}")


def write(t, key, **fields):
    return dict(campaign=t.binding["campaign"], epoch=t.binding["epoch"], key=key, **fields)


def seed(t, records):
    rows = [dict(id=key, body=value) for key, value in records.items()]
    saved = t.cli("campaign.edit", t.mutation("seed", dict.fromkeys(records, "0"), rows=rows))
    assert saved["revision"] == "1"


def apply(t, key, version, ops):
    request = dict(map="map:m", version="1", sceneVersion=version, operations=ops)
    offer = t.cli("map.propose", request)
    ref = dict(id=offer["id"], version=offer["version"])
    review = t.gm("map.review", ref)
    assert review["offer"] == offer and review["expected"]["scene:m"] == version
    receipt = t.gm("map.apply", write(t, key, **ref, digest=offer["digest"]))
    scene = t.gm_data("record.get", {"id": "scene:m"})
    assert receipt["undoable"] and receipt["versions"]["scene:m"] == scene["version"]
    assert scene["body"] == next(r["body"] for r in review["after"] if r["id"] == "scene:m")
    return scene


class Screen:
    """Measure only the ordered player channel. A redraw is receiver intent."""

    def __init__(self, trial, evidence, width, height, capture):
        self.t = trial
        self.log = evidence
        self.capture = capture
        self.size = dict(width=width, height=height)
        self.log.update(self.size, phases=[], deliveries=[])
        self.generation = ""
        self.previous_stage = ""

    def record(self, phase, events):
        # Retain only validated player traffic. Never save GM or agent transcripts.
        rows = [r for r in self.t.trace if r["channel"] == "player"]
        assert [r["value"] for r in rows] == events
        for row in rows:
            event = row["value"]
            if event["kind"] == "wire":
                event = dict(kind="wire", raw=event["raw"])
            entry = dict(phase=phase, timeNs=row["timeNs"], **event)
            self.capture.write(json.dumps(entry, separators=(",", ":")) + "\n")
        self.t.trace.clear()

    def start(self):
        status = self.t.start()
        assert status["generation"] != self.generation
        self.generation = status["generation"]
        self.frame = 0
        self.live = self.previous_stage = ""
        self.observe("start", start=True)

    def observe(self, phase, *, pixels=None, start=False, began=None, digest=""):
        frame = self.frame + 1 if pixels is not None else 0
        redraw = digest != self.live
        boundary = monotonic_ns()
        events = sink.drain(self.t, pixels, frame, redraw, start=start, **self.size)
        finished = monotonic_ns()
        leases = [e for e in events if e["kind"] == "wire" and "frame" not in e["value"]]
        chunks = [e for e in events if e["kind"] == "wire" and "frame" in e["value"]]
        acks = [e for e in events if e["kind"] == "ack"]
        entry = dict(phase=phase, barrierNs=finished - boundary, leaseCount=len(leases),
                     leaseBytes=sum(len(e["raw"]) for e in leases),
                     frameBytes=sum(len(e["raw"]) for e in chunks),
                     ackBytes=sum(len(e["raw"]) for e in acks))
        if began is not None:
            ack = next(r["timeNs"] for r in self.t.trace if r["channel"] == "player"
                       and r["value"]["kind"] == "ack")
            entry["ackCaptureNs"] = ack - began
        if pixels is not None:
            self.live, self.frame = digest, frame
            self.log["deliveries"].append(dict(phase=phase, frame=frame, digest=digest,
                                                chunks=len(chunks), redraw=redraw))
        self.record(phase, events)
        status = self.t.gm("presenter.status")
        assert not status["pending"] and status["generation"] == self.generation
        assert status["frame"] == self.frame and status["live"] == self.live
        self.log["phases"].append(entry)
        return status

    def preview(self, source, expected=None):
        began = monotonic_ns()
        status = self.t.gm("presenter.stage", dict(generation=self.generation, source=source))
        stage = status["stage"]
        assert stage and stage != self.previous_stage and not status["stale"] and not status["reviewed"]
        self.previous_stage = stage
        proof = dict(generation=self.generation, stage=stage, digest=status["digest"])
        parts = []
        length = self.size["width"] * self.size["height"] * 6
        for offset in range(0, length, sink.CHUNK):
            if self.t.deadline - host.now() < 2000:
                self.observe("preview-renewal")
            request = dict(generation=self.generation, stage=stage, offset=offset)
            preview = self.t.gm("presenter.preview", request)
            part = preview.pop("pixels")
            assert preview == dict(**proof, **self.size, offset=offset)
            assert len(part) == min(length - offset, sink.CHUNK)
            if expected is None:
                parts.append(part)
            else:
                assert part == expected[offset:offset + sink.CHUNK]
            self.t.trace.clear()
        ready = monotonic_ns() - began
        pixels = "".join(parts) if expected is None else expected
        assert sink.digest(pixels, **self.size) == proof["digest"]
        assert not self.observe("preview")["reviewed"]
        self.log["phases"][-1].update(previewNs=ready, previewDigest=proof["digest"])
        return proof, pixels

    def stage(self, source, pixels):
        proof, _ = self.preview(source, pixels)
        assert self.t.gm("presenter.review", proof)["reviewed"]
        assert self.observe("review")["reviewed"]
        return proof

    def promote(self, method, proof, pixels):
        began = monotonic_ns()
        result = self.t.gm("presenter." + method, proof)
        assert result["pending"] and result["stage"] == ""
        assert self.observe(method, pixels=pixels, began=began, digest=proof["digest"])["mode"] == "running"

    def pause(self):
        self.t.gm("presenter.pause", dict(generation=self.generation))
        assert self.observe("pause")["mode"] == "paused"

    def stop(self):
        began = monotonic_ns()
        status = self.t.gm("presenter.stop", dict(generation=self.generation))
        assert status["mode"] == "stopped" and not status["live"] and not status["stage"]
        blank = self.t.blank()
        assert blank == [dict(kind="blank")]
        self.log["phases"].append(dict(phase="stop", blankNs=monotonic_ns() - began))
        self.record("stop", blank)


def private_edit(screen, client, key, version):
    t = screen.t
    request = t.mutation(key, {"note:n": version, "session:s": "1"},
                         rows=[dict(id="note:n", body=dict(session="session:s", text=key))])
    result = client("campaign.edit", request)
    row = t.rpc("record.get", dict(id="note:n"))
    assert row["body"]["text"] == key and row["version"] == result["revision"]
    screen.observe(key)
    return result["revision"]


def lane(display, x, end):
    t, log = display.t, display.log
    log["route"] = [x, end]
    seed(t, fixtures.town(t))
    first = apply(t, "lane", "0", fixtures.tracing(x, end))
    fixtures.private_geometry(first["body"], x, end)
    log["privateGeometry"] = sha(json.dumps(first["body"], sort_keys=True).encode())
    a, b = fixtures.expected(False), fixtures.expected(True)
    display.start()
    denied("access.denied", t.gm, "presenter.stage", dict(generation=t.generation, source="map:m"))
    assert not display.observe("scan-denied")["stage"]
    display.promote("publish", display.stage("scene:m", a), a)

    # Two independent fresh approvals of retained pixels still require ACKs.
    version = private_edit(display, t.cli, "cli-while-running", "1")
    display.promote("publish", display.stage("scene:m", a), a)
    display.pause()
    same = display.stage("scene:m", a)
    private_edit(display, t.gm_data, "gm-while-paused", version)
    display.promote("resume", same, a)
    display.pause()

    clue = apply(t, "admit", first["version"], [dict(reveal=dict(group="inn", part="clue", visible=True))])
    assert display.observe("admit")["mode"] == "paused"
    old = display.stage("scene:m", b)
    changed = apply(t, "move", clue["version"], [dict(move=dict(group="inn", x=1, y=1))])
    assert changed["body"] != clue["body"]
    assert display.observe("move")["stale"]
    denied("conflict.version", t.gm, "presenter.resume", old)
    assert display.observe("stale-after-apply")["mode"] == "paused"
    undo = t.gm("history.undo", write(t, "undo-move", target="move"))
    restored = t.gm_data("record.get", {"id": "scene:m"})
    assert restored["body"] == clue["body"] and restored["version"] == undo["revision"]
    assert int(restored["version"]) > int(changed["version"])
    assert display.observe("undo")["stale"]
    denied("conflict.version", t.gm, "presenter.resume", old)
    assert display.observe("stale-after-undo")["mode"] == "paused"
    log["sceneVersions"] = [r["version"] for r in (first, clue, changed, restored)]
    display.promote("resume", display.stage("scene:m", b), b)
    display.pause()
    display.stop()
    display.start()
    display.promote("publish", display.stage("scene:m", b), b)
    display.stop()


def reveal(display):
    # Replay the committed result of a 128x128 brush travelling down the
    # right half. This exercises the owner, not gesture input or a GUI.
    t, log, side = display.t, display.log, display.size["width"]
    mask = ("f" * 32 + "0" * 32) * 256
    seed(t, {"map:m": dict(name="Plain", width=side, height=side, fogWidth=256, fogHeight=256),
             "fog:f": dict(map="map:m", cells=mask)})
    apply(t, "landscape", "0", fixtures.clue_floor(side))
    hidden = dict(map="map:m", x=side * 3 // 4, y=side // 2, hidden=True)
    t.cli("campaign.edit", t.mutation("token", {"map:m": "1", "token:t": "0"},
                                      rows=[dict(id="token:t", body=hidden)]))
    a, b = fixtures.halves(side)
    display.start()
    display.promote("publish", display.stage("map:m", a), a)
    display.pause()
    spans = [[row, 128, 256] for row in range(256)]
    request = t.mutation("fog", {"map:m": "1", "fog:f": "1"}, id="fog:f", map="map:m", value=1, runs=spans)
    before = monotonic_ns()
    receipt = t.cli("fog.edit", request)
    log["cliReceiptNs"] = monotonic_ns() - before
    after = t.gm_data("record.get", {"id": "fog:f"})
    assert receipt["undoable"] and receipt["revision"] == after["version"]
    assert after["body"]["cells"] == "f" * 16384
    log["changedCells"] = (int(mask, 16) ^ int(after["body"]["cells"], 16)).bit_count()
    assert log["changedCells"] == 32768
    assert display.observe("reveal-stroke")["mode"] == "paused"
    display.promote("resume", display.stage("map:m", b), b)
    display.stop()


def cards(screen, publish):
    # System text can vary by platform. Compare matched public content
    # with and without private names, notes, descriptions and links.
    t, log = screen.t, screen.log
    first = dict(publicLabel="Inn", publicDescription="Go east.")
    next_label = "橋" if sys.platform == "darwin" else "Bridge"
    second = dict(first, publicLabel=next_label)
    private = dict(name="Private ally", text="undisclosed", links=["note:n"])
    seed(t, {
        "session:s": dict(name="Private"),
        "note:n": dict(session="session:s", text="private note"),
        "npc:reference": dict(name="Reference", **first),
        "npc:other": dict(name="Reference", **second),
        "npc:target": dict(**private, **first),
        "npc:unsupported": dict(name="Missing glyph", publicLabel="\u0378"),
    })
    screen.start()
    denied("access.denied", t.gm, "presenter.stage", dict(generation=t.generation, source="npc:unsupported"))
    screen.observe("unsupported-glyph")
    a = screen.preview("npc:reference")[1]
    assert a != "111d24" * (960 * 540)
    proof = screen.stage("npc:target", a)
    if publish:
        screen.promote("publish", proof, a)
        screen.pause()
    b = screen.preview("npc:other")[1]
    assert b != a
    update = t.mutation("label", {"npc:target": "1", "note:n": "1"},
                        rows=[dict(id="npc:target", body=dict(**private, **second))])
    assert t.cli("campaign.edit", update)["revision"] == "2"
    screen.observe("new-label")
    proof = screen.stage("npc:target", b)
    if publish:
        screen.promote("resume", proof, b)
    screen.stop()
    log["renderer"] = "CoreText" if sys.platform == "darwin" else "ASCII fallback"
    log["checkedDelivery"] = publish


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--dev", type=Path, default=ROOT / "build/dev")
    parser.add_argument("--release", type=Path, default=ROOT / "build/release")
    parser.add_argument("--large", action="store_true", help="Check 2048² artwork and card deliveries with a large-frame receiver")
    args = parser.parse_args()
    paths = [Path(__file__), Path(fixtures.__file__), Path(host.__file__), Path(sink.__file__),
             args.release / "campaign", args.dev / "campaign-lab-owner"]
    evidence = dict(cases=["J3-M.1", "J3-M.2"], os=platform.platform(), arch=platform.machine(),
                    command=sys.argv, adapter="host-v1", protocol="1.0",
                    python=sys.version, sha256={p.name: sha(p.read_bytes()) for p in paths},
                    scope="headless receiver redraw intent, synthetic private details",
                    unmeasured=["GM pixels", "GPU/CPU", "physical display", "idle benchmark",
                                "real window exposure", "draws and presents", "energy", "other operating systems"],
                    passed=False)
    directory = ROOT / "build/evidence/render"
    directory.mkdir(parents=True, exist_ok=True)
    folder = Path(tempfile.mkdtemp(prefix="J3-M-", dir=directory))
    output = folder / "manifest.json"

    def exercise(name, width, height, test, *params):
        path = folder / f"{name}.jsonl.gz"
        log = evidence[name] = dict(capture=path.name)
        with gzip.open(path, "xt", compresslevel=1) as capture:
            with Trial(dev=args.dev, release=args.release, debug=False) as t:
                test(Screen(t, log, width, height, capture), *params)
        log["captureSha256"] = sha(path.read_bytes())
        return log

    try:
        left = exercise("west", 24, 12, lane, 5, 9)
        right = exercise("east", 24, 12, lane, 16, 11)
        assert left["privateGeometry"] != right["privateGeometry"]
        assert left["deliveries"] == right["deliveries"]
        assert [d["redraw"] for d in left["deliveries"]] == [True, False, False, True, True]
        side = 2048 if args.large else 256
        exercise("fog", side, side, reveal)
        exercise("cards", 960, 540, cards, args.large)
        assert evidence["sha256"] == {p.name: sha(p.read_bytes()) for p in paths}
        evidence["passed"] = True
    except Exception as error:
        evidence["failure"] = dict(error=type(error).__name__,
                                   locations=[f"{Path(f.filename).name}:{f.lineno}"
                                              for f in traceback.extract_tb(error.__traceback__)])
        if isinstance(error, Problem):
            evidence["failure"]["kind"] = error.kind
        raise SystemExit(evidence["failure"]) from None
    finally:
        with output.open("x") as report:
            json.dump(evidence, report, indent=2)
        print(output)


if __name__ == "__main__":
    main()
