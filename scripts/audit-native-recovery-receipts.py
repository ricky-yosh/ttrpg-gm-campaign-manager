#!/usr/bin/env python3
"""Audit private automatic-recovery receipts in completed synthetic GUI cases.

Run against a verify-native-regressions evidence directory, or its parent
containing independently pinned shards. Historical proxy logs sometimes redact
requests/responses: those are counted explicitly as acknowledgement-only
evidence, never silently treated as fully verified. Temporary X11 fixture
directories may already have been cleaned by their verifier.
"""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path


RECOVERY_METHOD = "recovery.autoCheckpoint"
RECOVERY_ROOT = "ttrpg-gm-campaign-manager-recovery-v1"
TEMP_PREFIXES = ("campaign-a11y-", "campaign-native-", "native-", "campaign-candidate-")


def canonical_digest(fields: list) -> str:
    return hashlib.sha256(
        json.dumps(fields, ensure_ascii=False, separators=(",", ":")).encode("utf-8")
    ).hexdigest()


def under(path: Path, root: Path) -> bool:
    return root.resolve() in path.resolve().parents


def check_receipt(request: dict, response: dict, case: Path) -> bool:
    """Verify complete receipt metadata and, if still present, its private file."""
    fields = request.get("draftFields", [])
    assert isinstance(fields, list) and len(fields) <= 512, "invalid draft field array"
    assert all(isinstance(field, list) and len(field) == 2
               and all(isinstance(part, str) for part in field)
               and 0 < len(field[0].encode("utf-8")) <= 512 for field in fields), "invalid draft field shape"
    assert len(json.dumps(fields, ensure_ascii=False, separators=(",", ":")).encode("utf-8")) <= 4 * 1024 * 1024, "draft budget"
    integrity = response["integritySha256"]
    assert isinstance(integrity, str) and len(integrity) == 64 and all(c in "0123456789abcdef" for c in integrity), "invalid snapshot digest"
    assert type(response["bytes"]) is int and 0 < response["bytes"] <= 112 * 1024 * 1024, "invalid snapshot byte count"
    assert response["capturedRevision"] == request["expectedRevision"], "captured revision"
    assert response.get("draftFieldCount", 0) == len(fields), "draft field count"
    if fields:
        assert response["draftFieldsSha256"] == canonical_digest(fields), "draft digest"
    else:
        assert "draftFieldsSha256" not in response, "unexpected digest for empty fields"
    path = Path(response["path"])
    assert path.is_absolute() and not any(p.endswith(".campaign") for p in (*path.parts, *path.resolve().parts)), "snapshot inside package"
    assert path.parent.name == RECOVERY_ROOT and path.name.startswith("auto-") and path.name.endswith(".campaign-recovery.json"), "unexpected recovery store"
    source = response.get("source")
    if source is not None:
        assert under(Path(source["packagePath"]), case), "source is outside synthetic case"
    if not under(path, case):
        # Some private X11/AT-SPI verifiers own a separate temporary HOME/state
        # directory, and remove it before the runner returns. Do not inspect an
        # arbitrary external path: require the expected fixture root shape and
        # source package in this exact case.
        assert path.parts[:2] == ("/", "tmp") and path.parts[2].startswith(TEMP_PREFIXES), "unexpected temporary state"
        assert source is not None, "detached external temporary state"
        assert not path.exists(), "external temporary fixture not removed"
        return False
    if not path.exists():
        # The bounded recovery store may prune older receipts.
        return False
    assert not path.is_symlink() and path.is_file(), "unexpected receipt file"
    assert path.stat().st_size == response["bytes"], "snapshot size"
    raw = path.read_bytes()
    record = json.loads(raw)
    assert record["integritySha256"] == response["integritySha256"], "snapshot digest receipt"
    # The core writes a compact RecoveryFileRef envelope around the already
    # canonical data Value. Hash the exact stored byte slice, avoiding any
    # Python-versus-Rust number-format or JSON object ordering ambiguity.
    prefix = b'{"integritySha256":' + json.dumps(response["integritySha256"]).encode("utf-8") + b',"data":'
    assert raw.startswith(prefix) and raw.endswith(b"}"), "canonical snapshot envelope"
    assert hashlib.sha256(raw[len(prefix):-1]).hexdigest() == response["integritySha256"], "stored data integrity"
    assert record["data"]["capturedRevision"] == request["expectedRevision"], "stored revision"
    assert record["data"]["campaign"]["id"] == response["campaignId"], "stored campaign identity"
    assert record["data"].get("draftFields", []) == fields, "stored exact private fields"
    return True


def audit_case(case: Path) -> dict:
    result = dict(case=case.name, pairs=0, fullReceipts=0, redactedReceipts=0,
                  filesPresent=0, failures=[])
    for wire in sorted(case.rglob("*.jsonl")):
        # Only read synthetic logs under this case; never follow a symlink.
        if wire.is_symlink() or not under(wire, case):
            continue
        try:
            raw = wire.read_text(encoding="utf-8")
        except (OSError, UnicodeError) as error:
            if "wire" in wire.name:
                result["failures"].append(f"{wire.name}: unreadable wire log: {error}")
            continue
        try:
            rows = [json.loads(line) for line in raw.splitlines() if line]
        except json.JSONDecodeError as error:
            if "wire" in wire.name or RECOVERY_METHOD in raw:
                result["failures"].append(f"{wire.name}: malformed wire log: {error}")
            continue
        pending = None
        for row in rows:
            if not isinstance(row, dict) or row.get("method") != RECOVERY_METHOD:
                continue
            if row.get("phase") == "sent":
                if pending is not None:
                    result["failures"].append(f"{wire.name}: overlapping recovery requests")
                pending = row
            elif row.get("phase") == "ack":
                if pending is None:
                    result["failures"].append(f"{wire.name}: unpaired recovery acknowledgement")
                    continue
                result["pairs"] += 1
                if not row.get("ok", False):
                    result["failures"].append(f"{wire.name}: rejected recovery checkpoint")
                params, receipt = pending.get("params"), row.get("result")
                if isinstance(params, dict) and "expectedRevision" in params and isinstance(receipt, dict):
                    result["fullReceipts"] += 1
                    try:
                        result["filesPresent"] += int(check_receipt(params, receipt, case))
                    except (AssertionError, KeyError, ValueError, TypeError, OSError) as error:
                        result["failures"].append(f"{wire.name}: invalid receipt: {error}")
                else:
                    result["redactedReceipts"] += 1
                pending = None
        if pending is not None:
            result["failures"].append(f"{wire.name}: missing final recovery acknowledgement")
    return result


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("evidence", type=Path, help="synthetic regression evidence or shard parent")
    parser.add_argument("--report", type=Path, help="optional new output JSON file")
    args = parser.parse_args()
    if not __debug__:
        parser.error("assertions must remain enabled")
    root = args.evidence.resolve(strict=True)
    if any(p.endswith(".campaign") for p in root.parts):
        parser.error("Evidence must not be within a campaign package")
    manifests = [root / "report.json"] if (root / "report.json").is_file() else sorted(root.glob("shard-*/report.json"))
    if not manifests:
        parser.error("No regression runner manifests")
    results = []
    for manifest in manifests:
        report = json.loads(manifest.read_text(encoding="utf-8"))
        for row in report["results"]:
            case = manifest.parent / row["case"]
            if not case.is_dir() or not under(case, root):
                audited = dict(case=row["case"], pairs=0, fullReceipts=0,
                               redactedReceipts=0, filesPresent=0,
                               failures=["completed case evidence directory missing or outside the run"])
            else:
                audited = audit_case(case)
            audited["verifierPassed"] = row["passed"]
            results.append(audited)
    summary = dict(cases=len(results), **{
        key: sum(row[key] for row in results)
        for key in ("pairs", "fullReceipts", "redactedReceipts", "filesPresent")
    }, casesWithFailures=[r for r in results if r["failures"]], results=results)
    data = json.dumps(summary, indent=2) + "\n"
    if args.report:
        with args.report.open("x", encoding="utf-8") as stream:
            stream.write(data)
    print(data, end="")
    return int(bool(summary["casesWithFailures"]))


if __name__ == "__main__":
    raise SystemExit(main())
