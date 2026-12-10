#!/usr/bin/env python3
"""Validate and summarize complete shards of a frozen native GUI suite.

This is a read-only evidence consumer. It never opens campaign packages or
starts GUI cases. A successful suite summary requires every case listed by
the clean frozen runner exactly once across the supplied reports.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
from typing import Any


FIXTURE_MARKER = "[development-fixture]"
MODE_MARKERS = {
    "[mode=release]": "release",
    "[mode=debug-replay]": "debug-replay",
    "[mode=development-fixture]": "development-fixture",
    "[mode=development-fixture,replay]": "development-fixture,replay",
}


def explicit_profile(mode: str) -> str:
    return mode.split(",", 1)[0]


def explicit_replay(mode: str) -> bool:
    return mode == "debug-replay" or mode.endswith(",replay")



def sha256(path: Path) -> str:
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def git(root: Path, *args: str) -> str:
    return subprocess.check_output(["git", "-C", str(root), *args], text=True).strip()


def is_executable(path: Path) -> Path:
    resolved = path.expanduser().resolve(strict=True)
    if not resolved.is_file() or not os.access(resolved, os.X_OK):
        raise ValueError(f"Expected executable file: {resolved}")
    return resolved


def source_identity(root_arg: Path) -> tuple[Path, str, dict[str, str], Path, list[tuple[str, str, bool | str]]]:
    root = root_arg.expanduser().resolve(strict=True)
    if not root.is_dir():
        raise ValueError("Frozen source root must be a directory")
    if git(root, "status", "--porcelain"):
        raise ValueError("Source checkout is dirty; use a frozen clean checkout")
    commit = git(root, "rev-parse", "HEAD")
    runner = root / "scripts/verify-native-regressions.py"
    if not runner.is_file():
        raise ValueError("Frozen checkout is missing scripts/verify-native-regressions.py")
    tracked = git(root, "ls-files", "--", "apps/campaign-native/scripts").splitlines()
    verifiers: dict[str, str] = {}
    for name in tracked:
        path = root / name
        if path.is_file():
            verifiers[name] = sha256(path)
    if not verifiers:
        raise ValueError("Frozen checkout contains no tracked native verifier files")
    listed = subprocess.check_output([sys.executable, str(runner), "--list"], cwd=root, text=True)
    cases: list[tuple[str, str, bool | str]] = []
    lines = listed.splitlines()
    explicit = any("[mode=" in line for line in lines)
    for line in lines:
        fields = line.split()
        if len(fields) not in (3, 4):
            raise ValueError(f"Malformed runner --list row: {line!r}")
        name, script = fields[1], fields[2]
        if explicit:
            if len(fields) != 4 or fields[-1] not in MODE_MARKERS:
                raise ValueError(f"Unknown or missing explicit mode: {line!r}")
            mode = MODE_MARKERS[fields[-1]]
        else:
            if len(fields) == 4 and fields[-1] != FIXTURE_MARKER:
                raise ValueError(f"Unknown historical mode marker: {line!r}")
            mode = len(fields) == 4
        cases.append((name, script, mode))
    names = [name for name, _, _ in cases]
    if not cases or len(names) != len(set(names)):
        raise ValueError("Runner --list is empty or contains duplicate case names")
    scripts = [script for _, script, _ in cases]
    if not all(scripts):
        raise ValueError("Runner --list contains an empty verifier name")
    return root, commit, verifiers, runner, cases


def safe_report(path: Path) -> tuple[dict[str, Any], str]:
    report_path = path.expanduser().resolve(strict=True)
    if not report_path.is_file():
        raise ValueError(f"Not a report file: {report_path}")
    for parent in (report_path.parent, *report_path.parents):
        if parent.suffix.lower() == ".campaign" or (parent / "campaign.sqlite").exists():
            raise ValueError("Reports must not be read from inside a campaign package")
    try:
        # The runner may atomically publish a newer report during progress.
        # Bind the digest to the exact bytes parsed, never reopen the path.
        raw = report_path.read_bytes()
        value = json.loads(raw.decode("utf-8"))
    except (OSError, UnicodeError, json.JSONDecodeError) as error:
        raise ValueError(f"Cannot read JSON report {report_path}: {error}") from error
    if not isinstance(value, dict):
        raise ValueError(f"Report root must be an object: {report_path}")
    return value, hashlib.sha256(raw).hexdigest()


def _require(report: dict[str, Any], key: str, typ: type, label: str) -> Any:
    value = report.get(key)
    if not isinstance(value, typ) or (typ is bool and type(value) is not bool):
        raise ValueError(f"{label}: expected {key} to be {typ.__name__}")
    return value


def validate_result(row: Any, selected: set[str], expected_scripts: dict[str, str], label: str) -> tuple[str, bool]:
    if not isinstance(row, dict):
        raise ValueError(f"{label}: result row must be an object")
    case = _require(row, "case", str, label)
    if case not in selected:
        raise ValueError(f"{label}: result for unselected case {case!r}")
    script = _require(row, "script", str, label)
    if script != expected_scripts[case]:
        raise ValueError(f"{label}/{case}: script does not match frozen runner --list")
    exit_code = row.get("exitCode")
    timed_out = row.get("timedOut")
    passed = row.get("passed")
    if type(exit_code) is not int:
        raise ValueError(f"{label}/{case}: exitCode must be an integer")
    if type(timed_out) is not bool or type(passed) is not bool:
        raise ValueError(f"{label}/{case}: timedOut and passed must be booleans")
    expected_pass = exit_code == 0 and not timed_out
    if passed != expected_pass:
        raise ValueError(f"{label}/{case}: passed conflicts with exitCode/timedOut")
    if row.get("sourceChanged") is True:
        raise ValueError(f"{label}/{case}: source changed during execution")
    if any(row.get(flag) is True for flag in ("binaryChanged", "verifierChanged")):
        raise ValueError(f"{label}/{case}: binary/verifier changed during execution")
    return case, passed


def summarize(root_arg: Path, host_arg: Path, native_arg: Path, fixture_native_arg: Path,
              report_paths: list[Path], replay_native_arg: Path | None = None) -> dict[str, Any]:
    if not report_paths:
        raise ValueError("Supply one or more shard --report paths")
    root, commit, verifier_hashes, runner, cases = source_identity(root_arg)
    host = is_executable(host_arg)
    native = is_executable(native_arg)
    fixture_native = is_executable(fixture_native_arg)
    host_hash = sha256(host)
    native_hash = sha256(native)
    fixture_native_hash = sha256(fixture_native)
    if native_hash == fixture_native_hash:
        raise ValueError("Pinned fixture and non-fixture native binaries must be distinct")
    explicit = isinstance(cases[0][2], str)
    replay_hash = sha256(is_executable(replay_native_arg)) if replay_native_arg is not None else None
    if explicit:
        if any(mode == "debug-replay" for _, _, mode in cases) and replay_hash is None:
            raise ValueError("Explicit mode registry requires --replay-native")
        if replay_hash is not None and replay_hash in (native_hash, fixture_native_hash):
            raise ValueError("Pinned release, debug replay and development fixture binaries must be distinct")
    elif replay_hash is not None:
        raise ValueError("Historical runner has no explicit replay partition")
    expected = {name: mode for name, _, mode in cases}
    expected_scripts = {name: script for name, script, _ in cases}
    runner_hash = sha256(runner)
    expected_order = [name for name, _, _ in cases]
    if explicit:
        expected_counts = {
            "release": sum(mode == "release" for _, _, mode in cases),
            "debugReplay": sum(mode == "debug-replay" for _, _, mode in cases),
            "developmentFixture": sum(explicit_profile(mode) == "development-fixture" for _, _, mode in cases),
        }
    else:
        expected_counts = {"nonFixture": sum(not fixture for _, _, fixture in cases),
                           "developmentFixture": sum(fixture for _, _, fixture in cases)}

    selected_seen: set[str] = set()
    result_seen: dict[str, bool] = {}
    report_summaries: list[dict[str, Any]] = []

    for path in report_paths:
        label = str(path)
        report, report_hash = safe_report(path)
        source_commit = _require(report, "sourceCommit", str, label)
        source_dirty = _require(report, "sourceDirty", bool, label)
        if report.get("sourceChanged") is True:
            raise ValueError(f"{label}: source changed during regression execution")
        if source_dirty:
            raise ValueError(f"{label}: runner report was produced from a dirty checkout")
        if source_commit != commit:
            raise ValueError(f"{label}: source commit does not match frozen checkout")
        if report.get("runnerSha256") != runner_hash:
            raise ValueError(f"{label}: runner SHA-256 does not match frozen checkout")
        if report.get("verifierSha256") != verifier_hashes:
            raise ValueError(f"{label}: tracked verifier hashes do not exactly match frozen checkout")
        selected_list = _require(report, "selected", list, label)
        if not all(isinstance(item, str) for item in selected_list):
            raise ValueError(f"{label}: selected must contain case names")
        if len(selected_list) != len(set(selected_list)):
            raise ValueError(f"{label}: selected list contains duplicate cases")
        if not selected_list:
            raise ValueError(f"{label}: report selected no cases")
        unknown = set(selected_list) - expected.keys()
        if unknown:
            raise ValueError(f"{label}: unknown selected cases: {sorted(unknown)}")
        selected_order = [name for name in expected_order if name in set(selected_list)]
        if selected_list != selected_order:
            raise ValueError(f"{label}: selected cases are not in frozen runner order")
        overlap = selected_seen.intersection(selected_list)
        if overlap:
            raise ValueError(f"Duplicate cases across reports: {sorted(overlap)}")
        selected_seen.update(selected_list)
        if explicit:
            modes = {explicit_profile(expected[name]) for name in selected_list}
            if len(modes) != 1:
                raise ValueError(f"{label}: binary modes must use separate reports")
            mode = next(iter(modes))
            if _require(report, "binaryMode", str, label) != mode:
                raise ValueError(f"{label}: binaryMode does not match selected cases")
            uses_fixture = mode == "development-fixture"
            uses_replay = any(explicit_replay(expected[name]) for name in selected_list)
            if _require(report, "requiresReplay", bool, label) != uses_replay:
                raise ValueError(f"{label}: requiresReplay does not match selected cases")
            wanted_native_hash = {"release": native_hash, "debug-replay": replay_hash,
                                  "development-fixture": fixture_native_hash}[mode]
        else:
            if "binaryMode" in report or "requiresReplay" in report:
                raise ValueError(f"{label}: explicit mode metadata cannot be attached to a historical runner")
            uses_fixture = any(expected[name] for name in selected_list)
            mixes_modes = any(expected[name] != uses_fixture for name in selected_list)
            if mixes_modes:
                raise ValueError(f"{label}: fixture and non-fixture cases must use separate reports")
            mode = "fixture" if uses_fixture else "non-fixture"
            wanted_native_hash = fixture_native_hash if uses_fixture else native_hash
        requires_fixture = _require(report, "requiresDevelopmentFixture", bool, label)
        if requires_fixture != uses_fixture:
            raise ValueError(f"{label}: requiresDevelopmentFixture does not match selected case modes")
        if report.get("hostSha256") != host_hash:
            raise ValueError(f"{label}: host binary identity does not match pinned host")
        if report.get("nativeSha256") != wanted_native_hash:
            raise ValueError(f"{label}: native binary identity does not match pinned {mode} binary")
        results = _require(report, "results", list, label)
        local_results: set[str] = set()
        result_order: list[str] = []
        local_passes = 0
        for row in results:
            case, passed = validate_result(row, set(selected_list), expected_scripts, label)
            if explicit:
                case_mode = expected[case]
                if (_require(row, "binaryMode", str, label) != explicit_profile(case_mode) or
                    _require(row, "requiresReplay", bool, label) != explicit_replay(case_mode) or
                    _require(row, "requiresDevelopmentFixture", bool, label) !=
                    (explicit_profile(case_mode) == "development-fixture")):
                    raise ValueError(f"{label}: result mode/capabilities do not match case {case}")
            if case in local_results:
                raise ValueError(f"{label}: duplicate result for {case}")
            local_results.add(case)
            result_order.append(case)
            result_seen[case] = passed
            local_passes += passed
        if result_order != selected_list[:len(result_order)]:
            raise ValueError(f"{label}: results are not a prefix of selected frozen cases")
        complete = _require(report, "complete", bool, label)
        if complete and local_results != set(selected_list):
            raise ValueError(f"{label}: marked complete without exactly one result per selected case")
        report_summaries.append({"path": str(path.expanduser().resolve()),
                                 "reportSha256": report_hash,
                                 "selected": len(selected_list), "results": len(results),
                                 "runnerComplete": complete, "passedResults": local_passes,
                                 "failedResults": len(results) - local_passes,
                                 "failedCases": [case for case in result_order if not result_seen[case]],
                                 "fixtureShard": uses_fixture,
                                 **({"binaryMode": mode, "requiresReplay": uses_replay} if explicit else {})})

    missing_cases = [name for name in expected_order if name not in selected_seen]
    missing_results = [name for name in expected_order if name in selected_seen and name not in result_seen]
    complete_suite = not missing_cases and not missing_results and all(
        report["runnerComplete"] for report in report_summaries)
    passed_count = sum(result_seen.values())
    failed_count = len(result_seen) - passed_count
    all_observed_passed = failed_count == 0
    suite_passed = complete_suite and all_observed_passed and len(result_seen) == len(expected)
    return {
        "schema": "native-gui-shard-summary-v2" if explicit else "native-gui-shard-summary-v1",
        "modePartition": "explicit" if explicit else "historical (replay not separately classified)",
        "sourceCommit": commit,
        "sourceDirty": False,
        "runnerSha256": runner_hash,
        "trackedVerifierCount": len(verifier_hashes),
        "pinnedHostSha256": host_hash,
        "pinnedNativeSha256": native_hash,
        "pinnedFixtureNativeSha256": fixture_native_hash,
        **({"pinnedReplayNativeSha256": replay_hash} if explicit else {}),
        "expected": {"total": len(expected), **expected_counts},
        "selectedCases": len(selected_seen),
        "observedResults": len(result_seen),
        "passedResults": passed_count,
        "failedResults": failed_count,
        "failedCases": [name for name in expected_order if name in result_seen and not result_seen[name]],
        "allObservedPassed": all_observed_passed,
        "complete": complete_suite,
        "passed": suite_passed,
        "missingCases": missing_cases,
        "missingResults": missing_results,
        "scope": "synthetic GUI regression evidence; not physical monitor, owner-package, or release qualification",
        "reports": report_summaries,
    }


def write_new_output(path: Path, summary: dict[str, Any]) -> Path:
    target = path.expanduser().absolute()
    if target.suffix.lower() == ".campaign":
        raise ValueError("Output must not be a .campaign package")
    parent = target.parent.resolve(strict=True)
    if any(candidate.suffix.lower() == ".campaign" or (candidate / "campaign.sqlite").exists()
           for candidate in (parent, *parent.parents)):
        raise ValueError("Output parent is a campaign package")
    output = parent / target.name
    flags = os.O_WRONLY | os.O_CREAT | os.O_EXCL
    fd = os.open(output, flags, 0o600)
    with os.fdopen(fd, "w", encoding="utf-8") as stream:
        json.dump(summary, stream, indent=2, ensure_ascii=False)
        stream.write("\n")
    return output


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--source", type=Path, required=True, help="frozen clean source checkout")
    parser.add_argument("--host", type=Path, required=True, help="pinned general campaign host")
    parser.add_argument("--native", type=Path, required=True, help="pinned release campaign-native (historical reports: non-fixture)")
    parser.add_argument("--replay-native", type=Path, help="pinned nonshipping debug replay campaign-native (required for explicit mode registry)")
    parser.add_argument("--fixture-native", type=Path, required=True, help="pinned development-fixture campaign-native")
    parser.add_argument("--report", type=Path, action="append", required=True, help="shard report.json (repeatable)")
    parser.add_argument("--output", type=Path, required=True, help="new summary JSON path outside campaign data")
    args = parser.parse_args()
    try:
        summary = summarize(args.source, args.host, args.native, args.fixture_native, args.report, args.replay_native)
        output = write_new_output(args.output, summary)
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        print(f"native regression summary rejected: {error}", file=sys.stderr)
        return 2
    print(f"summary: {output}")
    print(f"cases: {summary['observedResults']}/{summary['expected']['total']} results; "
          f"complete={summary['complete']} passed={summary['passed']} "
          f"(observed pass={summary['passedResults']} fail={summary['failedResults']})")
    return 0 if summary["passed"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
