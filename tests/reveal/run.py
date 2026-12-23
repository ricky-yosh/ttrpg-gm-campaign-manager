"""Run fixed J3 trials against build/dev and build/release, with no Debug channel."""
import argparse
from collections import Counter
from contextlib import contextmanager
from functools import partial
import hashlib
import json
import os
from pathlib import Path
import platform
import shutil
import subprocess
import sys
import tempfile
import traceback

if not __debug__:
    raise RuntimeError("J3 tests require assertions enabled")

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tests"))

from lab import host
from reveal import loss, steps


def cases():
    yield "J3.1-controls", steps.controls
    for name in ("private", "reference", "visibility", "membership", "collection", "transform", "fog"):
        yield "J3.2-" + name, partial(steps.dependency, variant=name)
    yield "J3.2-media", steps.media
    for name in ("edit", "resume"):
        yield "J3.3-" + name, partial(loss.race, winner=name)
    yield "J3.4-rejections", steps.rejection
    for name in ("publish", "resume"):
        yield "J3.4-identical-" + name, partial(steps.identical, action=name)
    for name in ("stop", "restart"):
        yield "J3.5-" + name, partial(loss.stop_or_restart, kind=name)
    for name in ("duplicate", "partial"):
        yield "J3.5-" + name, partial(loss.damaged, kind=name)
    for name in ("timeout", "paused", "pending", "expiry"):
        yield "J3.5-" + name, partial(loss.lost, kind=name)
    for name in ("journal", "snapshot"):
        yield "J3.6-" + name, partial(loss.reconnect, mode=name)
    for name in ("running-stop", "paused-stop", "running-loss", "paused-loss"):
        yield "J3.7-" + name, partial(loss.idle, variant=name)


@contextmanager
def binaries(dev, name):
    if name not in {"J3.5-paused", "J3.5-pending", "J3.5-expiry"}:
        yield dev
        return
    # Only this private copy can launch the test GM. Its sole job is passing
    # the newly inherited socket to the headless controller in this same trial.
    with tempfile.TemporaryDirectory(prefix="cgm-rearm-") as directory:
        private = Path(directory)
        shutil.copy2(dev / "campaign-lab-owner", private)
        gm = private / "campaign-gm"
        gm.write_text(f"#!{sys.executable} -I\n" + """
from pathlib import Path
import socket, sys
with socket.socket(socket.AF_UNIX) as channel:
    channel.settimeout(10)
    channel.connect(str(Path(sys.argv[1]).parent / "reattach"))
    socket.send_fds(channel, [b"G"], [3])
""")
        gm.chmod(0o700)
        yield private


def evidence(t):
    # Only retain player bytes, approvals, queue order and receipt identity.
    # Session proofs, private campaign reads and process environments stay out.
    for event in t.trace:
        role, kind, value = (event[key] for key in ("channel", "kind", "value"))
        if role in ("player", "journey", "receiver"):
            yield event
        elif kind == "request" and value["method"] != "hello":
            yield dict(event, value=value if role == "gm" else dict(method=value["method"], id=value["id"]))
        elif kind == "reply":
            if role == "gm":
                yield event
            elif "id" in value:
                error = value.get("error", {}).get("data", {}).get("kind")
                yield dict(event, value=dict(id=value["id"], error=error))
        elif role == "process" and kind == "start" and len(value) >= 5 and value[3] == "rpc":
            yield dict(event, value=dict(method=value[4]))
        elif role == "process" and kind == "exit":
            yield dict(event, value=dict(code=value["code"]))


def counts(trace):
    counters = Counter()
    for entry in trace:
        if entry["channel"] != "player":
            continue
        event = entry["value"]
        kind = event["kind"]
        if kind == "wire":
            kind = "chunk" if "pixels" in event["value"] else "lease"
            counters[kind + "Bytes"] += len(event["raw"].encode())
        if kind == "swap":
            counters["redraw"] += int(event["redraw"])
        counters[kind] += 1
    return dict(counters)


def failure(error):
    frame = traceback.extract_tb(error.__traceback__)[-1]
    return dict(type=type(error).__name__, file=Path(frame.filename).name,
                function=frame.name, line=frame.lineno,
                kind=error.kind if isinstance(error, host.Problem) else None)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--dev", type=Path, default=ROOT / "build/dev")
    parser.add_argument("--release", type=Path, default=ROOT / "build/release")
    parser.add_argument("--specification", type=Path)
    parser.add_argument("--case", action="append", help="step (J3.1) or exact case, repeatable")
    args = parser.parse_args()
    suite = dict(cases())
    if args.case and "J3-P.2" in args.case:
        if sys.platform != "darwin":
            parser.error("the confined TypeScript helper requires macOS")
        suite["J3-P.2"] = steps.lanterns
    for name in args.case or []:
        if not any(name in (c, c.split("-")[0]) for c in suite):
            parser.error(f"unknown case {name}")
    if args.case:
        suite = {k: v for k, v in suite.items() if k in args.case or k.split("-")[0] in args.case}
    if not args.specification:
        page = "puzzles.md" if set(suite) == {"J3-P.2"} else "presenter-checks.md"
        args.specification = ROOT / "docs/architecture" / page
    compiler = Path(os.environ.get("BLOOD_BIN", Path.home() / ".blood/toolchains/v0.0.19/blood"))
    version = subprocess.check_output([ROOT / "scripts/blood", "--version"], text=True).strip()
    spec = subprocess.check_output(["git", "hash-object", args.specification], text=True).strip()
    artifacts = [args.dev / "campaign-lab-owner", args.release / "campaign",
                 args.release / "campaign-owner", Path(sys.executable), compiler, args.specification,
                 Path(host.__file__), *Path(__file__).parent.glob("*.py")]
    release = args.release / "manifest.json"
    if "J3-P.2" in suite:
        artifacts.extend([args.dev / "campaign-puzzle", ROOT / "cmd/puzzle/lanterns.ts",
                          ROOT / "docs/architecture/puzzles.md"])
    if release.exists():
        artifacts.append(release)
    hashes = {p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in artifacts}
    # A development build may have no distribution manifest. Keep that
    # absence explicit and never infer release qualification from a folder.
    distribution = None
    if release in artifacts:
        manifest = json.loads(release.read_text())
        assert type(manifest["build"]) is int and 10_000 <= manifest["build"] < 100_000_000
        assert manifest["compiler"] == version
        assert all(manifest["files"][k] == hashes[k] for k in ("campaign", "campaign-owner"))
        distribution = dict(sha256=hashes["manifest.json"], revision=manifest["revision"])
    folder = ROOT / "build/evidence/reveal"
    folder.mkdir(mode=0o700, parents=True, exist_ok=True)
    output = Path(tempfile.mkdtemp(prefix="J3-", dir=folder))
    print(output, flush=True)
    recipe = json.dumps(host.clue_sources(), sort_keys=True, separators=(",", ":")).encode()
    report = dict(fixture="clue-v1", adapter="host-v1", protocol="1.0", display="headless",
                  owner="campaign-lab-owner", receiver="campaign-lab-owner --receiver",
                  compiler=version, compilerSha256=hashes[compiler.name], specificationBlob=spec,
                  releaseManifest=distribution,
                  recipeSha256=hashlib.sha256(recipe).hexdigest(), complete=False,
                  os=platform.platform(), arch=platform.machine(), python=sys.version,
                  command=sys.argv, sha256=hashes, requested=list(suite), cases={})
    (output / "inputs.json").write_text(json.dumps(report, indent=2))
    passed = 0
    for name, test in suite.items():
        outcome = {"passed": False}
        with binaries(args.dev, name) as dev:
            trial = host.Trial(debug=False, dev=dev, release=args.release)
            try:
                with trial as t:
                    assert t.clue()["revision"] == "1"
                    test(t)
                    if t.receiver is not None:
                        assert t.gm("presenter.stop", steps.control(t))["mode"] == "stopped"
                        assert t.blank() == [{"kind": "blank"}]
                outcome["passed"] = True
                passed += 1
            except Exception as exc:
                outcome["failure"] = failure(exc)
                traceback.print_exc()
            finally:
                trace = list(evidence(trial))
                result = output / (name + ".json")
                result.write_text(json.dumps(trace, separators=(",", ":")))
                outcome["sha256"] = hashlib.sha256(result.read_bytes()).hexdigest()
                outcome["events"] = counts(trace)
                report["cases"][name] = outcome
                (output / "manifest.json").write_text(json.dumps(report, indent=2))
                print(name, "PASS" if outcome["passed"] else "FAIL", outcome["events"], flush=True)
    assert hashes == {p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in artifacts}, "artifact drift"
    assert passed == len(suite) > 0, f"passed {passed}/{len(suite)}"
    report["complete"] = True
    (output / "manifest.json").write_text(json.dumps(report, indent=2))
    print(f"passed {passed}/{len(suite)}")


if __name__ == "__main__":
    main()
