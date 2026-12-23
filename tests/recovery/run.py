"""Production CLI and owner recovery trials, using only fresh synthetic packages.

Run python3 tests/recovery/run.py [directory-containing-campaign-and-campaign-owner].
SQLite is an independent fixture writer and oracle, never a live package client.
"""

import argparse
import gzip
import json
from pathlib import Path
import platform
import sqlite3
import tempfile
import time

import admission
import interruptions
from host import ROOT, TMP, Trial, compact, digest


def main():
    if not __debug__:
        raise SystemExit("Recovery assertions require Python without -O")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binaries", type=Path, nargs="?", default=ROOT / "build/release")
    cases = admission.CASES | interruptions.CASES
    parser.add_argument("--case", action="append", choices=cases)
    args = parser.parse_args()
    binaries = args.binaries.resolve()
    selected = args.case or list(cases)
    hashes = {name: digest((binaries / name).read_bytes()) for name in ("campaign", "campaign-owner")}
    output = ROOT / "build/evidence/recovery" / str(time.time_ns())
    output.mkdir(parents=True, mode=0o700)
    report = dict(binaries=hashes, system=platform.system(), machine=platform.machine(),
                  os_release=platform.release(), trace="events.jsonl.gz",
                  scope="Selected synthetic CLI and owner trials only",
                  separate_vault_checks={
                      "command": "python3 tests/vault/run.py",
                      "faults": "tests/vault/faults.c",
                      "J1-S.5": "Interruption immediately before and after package rename",
                      "J1.3": "Separate media write, file flush, rename and directory flush errors",
                  },
                  unmeasured=[
                      "These separate vault faults inside the production owner",
                      "Server interruption between durable commit and sending its reply",
                      "Automatic owner launch errors other than a missing receipt",
                      "Physical storage exhaustion and power loss",
                  ],
                  sqlite=sqlite3.sqlite_version, python=platform.python_version(),
                  sources={p.name: digest(p.read_bytes()) for p in Path(__file__).parent.glob("*.py")},
                  selected=selected, passed=[], status="failed")
    print(output, flush=True)
    try:
        with gzip.open(output / "events.jsonl.gz", "wt", encoding="utf-8") as events:
            for name in selected:
                def record(event, **fields):
                    item = dict(trial=name, at=time.monotonic_ns(), event=event, **fields)
                    events.write(compact(item) + "\n")

                with tempfile.TemporaryDirectory(prefix="cgm-recovery-", dir=TMP) as folder:
                    record("begin")
                    cases[name](Trial(binaries, Path(folder).resolve(), record))
                    record("complete")
                report["passed"].append(name)
                print("ok", name, flush=True)
            report["status"] = "passed"
    finally:
        report["count"] = len(report["passed"])
        report["trace_sha256"] = digest((output / "events.jsonl.gz").read_bytes())
        (output / "summary.json").write_text(json.dumps(report, indent=2) + "\n")


if __name__ == "__main__":
    main()
