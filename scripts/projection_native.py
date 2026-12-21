"""Review and render the public journey fields for GitHub's native HTML preview."""

import base64
import gzip
import hashlib
import io
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
import projection_view as view

require = view.require
VERSION = "0.10.0"
BINARY = "58562e00e2127f7aae81c19183ca7df70cdc10d8fc790d417f1bcb47e324fb33"
# Pinned --pr-artifact shell including the JS engine, renderer, styles and licenses.
SHELL = "f197d450c7d7d4a8f644652486036d85630652037597e8b183dcf8b25f16f467"
LIMIT = 16 * 1024 * 1024
MAX_DOCUMENT = 2 * 1024 * 1024
DEFINITION = json.loads((view.ROOT / ".github/projections/journey-contracts/projection.json").read_bytes())


def sha(data):
    return hashlib.sha256(data).hexdigest()


def inputs(api, merge, head):
    """Always re-extract both complete sides, including unchanged and removed text."""
    def side(ref):
        saved = view.saved_extraction(ref, view.snapshot(api, ref))
        saved["provenance"]["toolchain"]["projections"] = VERSION
        return saved
    return {"before": side(merge), "after": side(head)}


def verify(source, saved, *, producer=False):
    """Check the producer's actual scope or the exact safe documents read by the viewer."""
    expected = []
    for key in ("before", "after"):
        side = source[key]
        public = saved[key]
        graph = public["extraction"]
        expected.append({e["id"]: e["data"] for e in graph["entities"]})
        if producer:
            require(side["format"] == "projections.extraction" and side["version"] == 0
                    and side["projection"] == view.PROJECTION)
            p = side["provenance"]
            require(p["definition"] == DEFINITION and p["revision"] == public["provenance"]["revision"]
                    and p["definitionDigest"] == "sha256:" + sha(view.canonical(DEFINITION))
                    and p["toolchain"] == {"projections": "0.5.0"})
            execution = p["execution"]
            require(execution["scope"] == DEFINITION["execution"]["scope"]
                    and execution["fidelity"] == "exact" and execution["determinism"] == "pure")
            # The base extractor emits file evidence in the ZIP only.
            evidence = [dict(kind="file", source=view.extractor["JOURNEYS"])]
            require(side["extraction"] == dict(graph, entities=[
                dict(e, evidence=evidence) for e in graph["entities"]]))
        else:
            require(side == public)
    merge = saved["before"]["provenance"]["revision"]["commit"]
    return view.verify(source, merge, *expected)


def approval(pr, base, saved):
    # Bind the human review to this renderer, PR, target tip, merge base, head and all fields.
    return sha(view.canonical(dict(pr=pr, base=base, renderer=BINARY, **saved)))


class LocalBlobs:
    """Local equivalent of the two immutable Contents API reads. Never run an extractor from head."""

    def json(self, path):
        filename, ref = path.removeprefix("/contents/").split("?ref=")
        require(filename in (view.extractor["JOURNEYS"], view.extractor["MATRIX"]))
        blob = subprocess.check_output(["git", "cat-file", "blob", f"{ref}:{filename}"])
        return dict(type="file", encoding="base64", size=len(blob),
                    content=base64.b64encode(blob).decode())


def review(number, base, head):
    require(re.fullmatch(r"[1-9][0-9]{0,12}", number))
    require(all(re.fullmatch("[a-f0-9]{40}", ref) for ref in (base, head)))
    merge = subprocess.check_output(["git", "merge-base", base, head], text=True).strip()
    saved = inputs(LocalBlobs(), merge, head)
    print(json.dumps(saved, indent=2, ensure_ascii=False))
    print(f"Review key for PR {number}: {approval(int(number), base, saved)}", file=sys.stderr)


# The pinned CLI's only variable regions outside its compressed JSON are two
# commit abbreviations, plain summary text and optional PNG stills of this graph.
FALLBACK = re.compile(
    rb'<pre>[^<]*</pre>(?:<picture>'
    rb'(?:<source media="\(prefers-color-scheme: dark\)" srcset="data:image/png;base64,[A-Za-z0-9+/=]+">)?'
    rb'<img alt="The comparison, drawn by its renderer"(?: width="[0-9]+" height="[0-9]+")?'
    rb' src="data:image/png;base64,[A-Za-z0-9+/=]+"></picture>)?')
DOCUMENT = re.compile(rb'(<script type="application/json" id="projections-export">\{"details":"panel","document":")([A-Za-z0-9+/=]+)"')


def inspect(html, saved):
    require(0 < len(html) <= LIMIT)
    a, b = (saved[key]["provenance"]["revision"]["commit"][:12] for key in ("before", "after"))
    shell = html.replace(f", comparing commit {a} with commit {b}.".encode(), b".", 1)
    shell, replaced = FALLBACK.subn(b"", shell, count=1)
    data = DOCUMENT.search(shell)
    require(replaced and data and sha(shell[:data.start(2)] + shell[data.end(2):]) == SHELL)
    with gzip.GzipFile(fileobj=io.BytesIO(base64.b64decode(data[2], validate=True))) as stream:
        raw = stream.read(MAX_DOCUMENT + 1)
    require(len(raw) <= MAX_DOCUMENT)
    doc = json.loads(raw)
    require(set(doc) == {"format", "version", "before", "after", "attribution", "comparator", "comparison"})
    require(doc["format"] == "projections.comparison" and doc["version"] == 0
            and doc["attribution"] == dict(status="same", differences=[], unrecorded=[])
            and doc["comparator"]["id"] == "default" and doc["comparison"]["protocolVersion"] == 0)
    require(verify(doc, saved))  # No HTML publication for a zero-delta comparison.
    return doc


def render(binary, saved):
    """Render only saved, allowlisted records. No checkout, custom code, credentials or PR HTML."""
    binary = Path(binary).resolve(strict=True)
    with binary.open("rb") as f:
        require(hashlib.file_digest(f, "sha256").hexdigest() == BINARY)
    with tempfile.TemporaryDirectory() as temp:
        folder = Path(temp)
        for key, side in saved.items():
            (folder / f"{key}.json").write_bytes(view.canonical(side))
        result = subprocess.run(
            [str(binary), "compare", "--before-extraction", "before.json",
             "--after-extraction", "after.json", "--pr-artifact", "native.html", "--json"],
            cwd=temp, env={"HOME": temp, "TMPDIR": temp, "PATH": "/usr/bin:/bin"},
            stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
            timeout=150, check=True)
        html = (folder / "native.html").read_bytes()
    require(inspect(html, saved) == json.loads(result.stdout))
    return html


if __name__ == "__main__":
    review(*sys.argv[1:])
