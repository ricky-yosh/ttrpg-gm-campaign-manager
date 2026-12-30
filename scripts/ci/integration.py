"""Check native run evidence and run the pending Mac comparisons for trial.sh."""

from contextlib import suppress
import hashlib
import json
import os
from pathlib import Path
import shlex
import signal
import subprocess
import sys
import tempfile


def digest(path):
    result = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1 << 20), b""):
            result.update(chunk)
    return result.hexdigest()


def verify():
    # Only inspect the current supervisor's private output. Keep traces out of CI logs.
    folder = Path(os.environ["TRIAL_LOG"])
    suite = os.environ["TRIAL_SUITE"]
    inputs = json.loads((folder / "inputs.json").read_bytes())
    report = json.loads((folder / "manifest.json").read_bytes())
    cases = inputs["cases"]
    events = folder / "events.jsonl"
    if (inputs["suite"] != suite or not cases or inputs["complete"] is not False
            or report["complete"] is not True
            or report != dict(inputs, complete=True, passed=cases, traceSha256=digest(events))):
        raise SystemExit(f"Incomplete or inconsistent native evidence for {suite}")
    if suite in {"reveal", "generated", "puzzle"}:
        name = "puzzles" if suite == "puzzle" else "reveal"
        contract = Path(__file__).resolve().parents[2] / "tests/native" / f"{name}.blood"
        blob = subprocess.check_output(["git", "hash-object", contract], text=True).strip()
        if (inputs.get("specification") != name or inputs.get("specificationBlob") != blob
                or inputs.get("specificationSha256") != digest(contract)):
            raise SystemExit(f"Wrong replay contract for {suite}")
    if suite == "render":
        pending = {"west", "east", "fog", "cards"}
        pending.update({"portraits", "offer-label"}.intersection(cases))
        with events.open("rb") as stream:
            for line in stream:
                event = json.loads(line)
                if event["kind"] == "render-complete":
                    capture = event["value"]
                    label = capture["fixture"]
                    if label not in pending or capture["captureSha256"] != digest(folder / f"{label}.jsonl.gz"):
                        raise SystemExit("Unexpected or inconsistent render capture")
                    pending.remove(label)
        if pending:
            raise SystemExit("Missing render captures")
    print(f"Verified {suite} evidence for {len(cases)} case{'s' if len(cases) != 1 else ''}.")


def reference(*args, timeout=600):
    label = shlex.join(args)
    print(f"+ python3 -B {label}", flush=True)
    with subprocess.Popen([sys.executable, "-B", *args], start_new_session=True) as child:
        try:
            status = child.wait(timeout)
        except subprocess.TimeoutExpired:
            raise SystemExit(f"Timed out after {timeout}s: {label}") from None
        finally:
            if child.returncode != 0:
                with suppress(ProcessLookupError):
                    os.killpg(child.pid, signal.SIGKILL)
        if status:
            raise SystemExit(f"Exit {status}: {label}")


def mac_references(device):
    # tests/native/mac-comparison.md pairs the bundle assertion separately in CI.
    # gate-h has already built the helper and preview used by check-puzzle.
    reference("tests/diagnostics/test_offline.py")
    reference("tests/diagnostics/trial.py")
    reference("tests/render/run.py")
    reference("tests/render/run.py", "--large")
    reference("tests/reveal/run.py", "--case", "J3-P.2")
    reference("scripts/check-puzzle.py")
    if device == "no-metal":
        print("UNSUPPORTED: no default Metal device. Native and reference GM, player and gate-r did not run.")
        return
    reference("-I", "tests/gm/run.py", "build/dev", "build/release")
    reference("tests/player/run.py")
    reference("scripts/check-ui.py", timeout=1200)


def terminate(signum, _frame):
    raise SystemExit(128 + signum)


if __name__ == "__main__":
    if sys.argv[1:] == ["--verify"]:
        verify()
    elif sys.platform == "darwin" and sys.argv[1:] == ["--metal"]:
        from smoke import has_metal

        print("metal" if has_metal() else "no-metal")
    elif sys.platform == "darwin" and sys.argv[1:] in (["--references", "metal"], ["--references", "no-metal"]):
        signal.signal(signal.SIGTERM, terminate)
        with tempfile.TemporaryDirectory(prefix="cgm-", dir="/private/tmp") as scratch:
            os.environ["TMPDIR"] = scratch
            mac_references(sys.argv[2])
    else:
        raise SystemExit("Use scripts/test.sh --integration")
