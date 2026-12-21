"""Rebuild and validate the two bounded journey snapshots."""

import base64
import hashlib
import json
import re
import runpy
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
extractor = runpy.run_path(str(ROOT / ".github/projections/journey-contracts/extract.py"))
ID = re.compile(r"J[0-9]{1,8}(?:-[A-Z]{1,16})?(?:\.[0-9]{1,8})?")
PROJECTION = {"id": "journey-contracts", "title": "Campaign GM journey contracts", "renderer": "graph"}
VERSION = "0.10.0"


def require(ok):
    if not ok:
        raise ValueError("Invalid public journey comparison")


def snapshot(api, sha):
    """Read just two regular blobs by immutable commit. Never checkout PR files."""
    require(re.fullmatch("[0-9a-f]{40}", sha))
    docs = []
    for key in ("JOURNEYS", "MATRIX"):
        item = api.json(f"/contents/{extractor[key]}?ref={sha}")
        require(item["type"] == "file" and item["encoding"] == "base64"
                and 0 < item["size"] <= 256 * 1024)
        data = base64.b64decode(item["content"])
        require(len(data) == item["size"])
        docs.append(data.decode())
    cases = extractor["extract_cases"](docs[0])
    require(len(cases) <= 1000 and all(ID.fullmatch(i) for i in cases))
    mapped = extractor["mapped_requirements"](docs[1], cases)
    return {i: {"checks": steps, "matrix": mapped[i]} for i, steps in cases.items()}


def delta(before, after):
    return {i: {"before": before.get(i), "after": after.get(i)}
            for i in sorted(before.keys() | after.keys()) if before.get(i) != after.get(i)}


def kind(pair):
    if pair["before"] is None:
        return "added"
    return "removed" if pair["after"] is None else "modified"


def verify(document, base, before, after):
    """Check both whole snapshots, including entries hidden in Changes."""
    require(document["before"]["provenance"]["revision"]["commit"] == base)
    for side, expected in (("before", before), ("after", after)):
        entities = document[side]["extraction"]["entities"]
        require(isinstance(entities, list) and len(entities) == len(expected))
        require({e["id"]: e["data"] for e in entities} == expected)
    changes = delta(before, after)
    actual = document["comparison"]["changes"]
    require(len(changes) == len(actual))
    require({c["id"]: c["status"] for c in actual} ==
            {i: kind(pair) for i, pair in changes.items()})
    return changes


def check_text(value):
    require(isinstance(value, str) and 0 < len(value) <= 8192 and value.isprintable())


def canonical(value):
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode()


def saved_extraction(sha, cases):
    """Only reviewed data, from immutable Markdown blobs. No artifact fields or commands."""
    require(re.fullmatch("[a-f0-9]{40}", sha) and 0 < len(cases) <= 1000)
    entities = []
    for case, data in sorted(cases.items()):
        require(ID.fullmatch(case) and isinstance(data, dict) and set(data) == {"checks", "matrix"})
        steps, rows = data["checks"], data["matrix"]
        require(isinstance(steps, list) and 0 < len(steps) <= 100)
        require(isinstance(rows, list) and len(rows) <= 100)
        for step in steps:
            check_text(step)
        for row in rows:
            require(isinstance(row, dict) and set(row) == {"requirement", "decision", "execution"})
            for field in row.values():
                check_text(field)
        entities.append(dict(id=case, label=case, kind="journey-contract", data=data))
    graph = dict(schema="graph/v0", protocolVersion=0, entities=entities, relationships=[])
    encoded = canonical(graph)
    require(len(encoded) <= 512 * 1024)
    # Name the saved public projection. Never inherit executable definitions,
    # evidence, environment, machine paths or notices from the upstream comparison.
    definition = dict(PROJECTION, extractor="public-journeys")
    provenance = dict(
        revision=dict(commit=sha, ref=sha, kind="commit", dirty=False),
        definition=definition, definitionDigest="sha256:" + hashlib.sha256(canonical(definition)).hexdigest(),
        extractor=dict(id=definition["extractor"], version="unversioned"),
        configuration=dict(declared=[], files=[]),
        toolchain=dict(projections=VERSION), reproducibility="unknown", limitations=[])
    return dict(format="projections.extraction", version=0, projection=PROJECTION,
                digest=hashlib.sha256(encoded).hexdigest(), extraction=graph, provenance=provenance)
