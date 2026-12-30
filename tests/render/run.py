"""Mac CoreText comparator for 960×540 cards, with optional delivery."""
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


def sha(data):
    return hashlib.sha256(data).hexdigest()


def denied(kind, call, *args):
    try:
        call(*args)
    except Problem as problem:
        assert problem.kind == kind, problem.kind
        return
    raise AssertionError(f"expected {kind}")


def seed(t, records):
    rows = [dict(id=key, body=value) for key, value in records.items()]
    saved = t.cli("campaign.edit", t.mutation("seed", dict.fromkeys(records, "0"), rows=rows))
    assert saved["revision"] == "1"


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
        hold = None
        if phase == "pause":
            self.t.fence += 1
            hold = (self.t.fence, self.frame, self.live)
        events = sink.drain(self.t, pixels, frame, redraw, start=start, hold=hold, **self.size)
        finished = monotonic_ns()
        leases = [e for e in events if e["kind"] == "wire" and "frame" not in e["value"] and "fence" not in e["value"]]
        chunks = [e for e in events if e["kind"] == "wire" and "frame" in e["value"]]
        acks = [e for e in events if e["kind"] == "ack" and "fence" not in json.loads(e["raw"])]
        entry = dict(phase=phase, barrierNs=finished - boundary, leaseCount=len(leases),
                     leaseBytes=sum(len(e["raw"]) for e in leases),
                     frameBytes=sum(len(e["raw"]) for e in chunks),
                     ackBytes=sum(len(e["raw"]) for e in acks))
        if began is not None:
            ack = next(r["timeNs"] for r in self.t.trace if r["channel"] == "player"
                       and r["value"]["kind"] == "ack" and "fence" not in json.loads(r["value"]["raw"]))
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
    parser.add_argument("--large", action="store_true", help="Also deliver the two 960×540 cards")
    args = parser.parse_args()
    if sys.platform != "darwin":
        parser.error("CoreText requires macOS")
    paths = [Path(__file__), Path(host.__file__), Path(sink.__file__),
             args.release / "campaign", args.dev / "campaign-lab-owner"]
    evidence = dict(cases=["CoreText cards"], os=platform.platform(), arch=platform.machine(),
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
