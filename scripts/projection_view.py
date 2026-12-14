"""Build an upstream viewer from two independently extracted public snapshots."""

import base64
import gzip
import hashlib
import json
import os
import re
import runpy
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
extractor = runpy.run_path(str(ROOT / ".github/projections/journey-contracts/extract.py"))
ID = re.compile(r"J[0-9]{1,8}(?:-[A-Z]{1,16})?(?:\.[0-9]{1,8})?")
PROJECTION = {"id": "journey-contracts", "title": "Campaign GM journey contracts", "renderer": "graph"}
# Linux amd64 v0.5.0, also pinned in the read-only ZIP producer.
BINARY_SHA256 = "10a70abe6e93da11cfcf962b85ef47d0c66a97b707838c57f0158e4fc46dd6c1"
# All bytes of the upstream export except its compressed document and paired CSP nonce.
VIEWER_SHA256 = "0179f29398086ba89692056be081a1b7bc2c00b1ec01878441facc419a88f3d1"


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
    # evidence, environment, machine paths or notices from the submitted ZIP.
    definition = dict(PROJECTION, extractor="public-journeys")
    provenance = dict(
        revision=dict(commit=sha, ref=sha, kind="commit", dirty=False),
        definition=definition, definitionDigest="sha256:" + hashlib.sha256(canonical(definition)).hexdigest(),
        extractor=dict(id=definition["extractor"], version="unversioned"),
        configuration=dict(declared=[], files=[]),
        toolchain=dict(projections="0.5.0"), reproducibility="unknown", limitations=[])
    return dict(format="projections.extraction", version=0, projection=PROJECTION,
                digest=hashlib.sha256(encoded).hexdigest(), extraction=graph, provenance=provenance)


def embedded_document(html):
    """Check the complete upstream shell, then inspect the document the browser reads."""
    nonce = re.search(rb"nonce-([a-f0-9]{32})'", html)
    data = re.search(rb'<script type="application/json" id="projections-export">\{"document":"([A-Za-z0-9+/=]+)"', html)
    require(nonce and data and html.count(nonce[1]) == 2 and html.count(data[1]) == 1)
    shell = html.replace(data[1], b"").replace(nonce[1], b"")
    require(hashlib.sha256(shell).hexdigest() == VIEWER_SHA256)
    return json.loads(gzip.decompress(base64.b64decode(data[1], validate=True)))


def render(base, head, before, after):
    """Run the pinned renderer on saved extractions in an empty directory without credentials."""
    left, right = saved_extraction(base, before), saved_extraction(head, after)
    binary = Path(os.environ["GM_PROJECTIONS_BIN"]).resolve(strict=True)
    with binary.open("rb") as stream:
        require(hashlib.file_digest(stream, "sha256").hexdigest() == BINARY_SHA256)
    with tempfile.TemporaryDirectory() as temp:
        folder = Path(temp)
        (folder / "before.json").write_bytes(canonical(left))
        (folder / "after.json").write_bytes(canonical(right))
        subprocess.run(
            [str(binary), "compare", "--before-extraction", "before.json",
             "--after-extraction", "after.json", "--html", "index.html", "--json"],
            env={"HOME": temp, "TMPDIR": temp, "PATH": "/usr/bin:/bin"},
            cwd=folder, check=True, timeout=30, stdin=subprocess.DEVNULL,
            stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)
        html = (folder / "index.html").read_bytes()
    document = embedded_document(html)
    require(document["before"] == left and document["after"] == right)
    verify(document, base, before, after)
    return html
