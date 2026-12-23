"""Run from the repository root after python3 tests/service/build.py."""

import argparse
import json
from pathlib import Path
import platform
import subprocess
import sys
import traceback

from run import ROOT, Service, check_contract, malformed, sha
from streams import cutoff, expired, faults, fog_pages, invalid_tokens, uncertain, watch
from lab import host

CASES = {"contract": check_contract, "malformed": malformed, "watch": watch, "faults": faults,
         "tokens": invalid_tokens, "uncertain": uncertain, "cutoff": cutoff, "expired": expired,
         "fog-pages": fog_pages}


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--dev", type=Path, default=ROOT / "build/dev")
    parser.add_argument("--release", type=Path, default=ROOT / "build/release")
    parser.add_argument("--subscriber", type=Path, default=ROOT / "build/dev/campaign-subscriber")
    parser.add_argument("--case", choices=CASES, action="append")
    args = parser.parse_args()
    evidence = ROOT / "build/evidence/service"
    evidence.mkdir(parents=True, exist_ok=True)
    binaries = [args.release / "campaign", args.dev / "campaign-lab-owner", args.subscriber]
    compiler = subprocess.check_output([ROOT / "scripts/blood", "--version"], text=True).strip()
    source = [p for p in (ROOT / "tests/service").iterdir() if p.suffix in (".py", ".blood")]
    source.extend([ROOT / "scripts/blood", ROOT / "pkg/engine/stream_tests.blood"])
    hashes = {str(p.relative_to(ROOT)): sha(p.read_bytes()) for p in source}
    hashes["tests/lab/host.py"] = sha(Path(host.__file__).read_bytes())
    revision = subprocess.run(["git", "rev-parse", "HEAD"], cwd=ROOT, capture_output=True, text=True)
    manifest = args.release / "manifest.json"
    if not manifest.is_file():
        manifest = args.release / "runtime-manifest.json"
    metadata = dict(system=platform.system(), machine=platform.machine(), python=sys.version, blood=compiler,
                    revision=revision.stdout.strip() or None, sourceSha256=hashes,
                    releaseManifest=manifest.name if manifest.is_file() else None,
                    releaseManifestSha256=sha(manifest.read_bytes()) if manifest.is_file() else None,
                    sha256={p.name: sha(p.read_bytes()) for p in binaries})
    for name in args.case or CASES:
        trial = Service(args.dev, args.release)
        trial.subscriber = args.subscriber.resolve(strict=True)
        failure = None
        try:
            with trial:
                CASES[name](trial)
        except BaseException as exc:
            # Preserve the failing assertions without exception text or private paths.
            failure = dict(kind=type(exc).__name__, stack=[
                [Path(f.filename).name, f.name, f.lineno] for f in traceback.extract_tb(exc.__traceback__)])
            raise
        finally:
            result = dict(metadata, trial=name, passed=failure is None, failure=failure,
                          events=len(trial.trace), history=trial.trace)
            (evidence / f"{name}.json").write_text(json.dumps(result, separators=(",", ":")) + "\n")
        print(f"PASS {name} ({len(trial.trace)} events)", flush=True)


if __name__ == "__main__":
    main()
