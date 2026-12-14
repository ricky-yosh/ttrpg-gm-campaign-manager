"""Public renderer v1. This file and the extractor come from the trusted commit."""

import base64
from html import escape
import re
import runpy
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
extractor = runpy.run_path(str(ROOT / ".github/projections/journey-contracts/extract.py"))
SCOPE = "Journey IDs and steps in journeys.md plus linked matrix requirements, decisions and execution status"
ID = re.compile(r"J[0-9]{1,8}(?:-[A-Z]{1,16})?(?:\.[0-9]{1,8})?")
KINDS = ("added", "modified", "removed")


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
    """Require complete agreement, even for entities we will never publish."""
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


def literal(value):
    require(isinstance(value, str) and 0 < len(value) <= 8192 and value.isprintable())
    return escape(value)


def panel(title, data):
    if data is None:
        return f"<section><h3>{title}</h3>Absent</section>"
    require(set(data) == {"checks", "matrix"})
    steps, rows = data["checks"], data["matrix"]
    require(isinstance(steps, list) and 0 < len(steps) <= 100)
    require(isinstance(rows, list) and len(rows) <= 100)
    result = f"<section><h3>{title}</h3><ol>"
    result += "".join(f"<li>{literal(s)}</li>" for s in steps) + "</ol>"
    fields = ("requirement", "decision", "execution")
    for row in rows:
        require(set(row) == set(fields))
        result += "<dl>" + "".join(
            f"<dt>{key.title()}</dt><dd>{literal(row[key])}</dd>" for key in fields
        ) + "</dl>"
    return result + "</section>"


def render(number, head, changes):
    require(type(number) is int and number > 0 and re.fullmatch("[a-f0-9]{40}", head))
    require(len(changes) <= 1000)
    blocks = []
    for case, pair in sorted(changes.items()):
        require(ID.fullmatch(case) and set(pair) == {"before", "after"}
                and pair["before"] != pair["after"])
        blocks.append(f'<details class="{kind(pair)}" open><summary>{case} · {kind(pair)}</summary>'
                      + '<div>' + panel("Before", pair["before"])
                      + panel("After", pair["after"]) + '</div></details>')
    filters = " ".join(
        f'<input type="checkbox" id="{k}" checked><label for="{k}">{k.title()} '
        f'({sum(kind(p) == k for p in changes.values())})</label>' for k in KINDS)
    return f"""<!doctype html><html lang="en"><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Campaign GM · PR #{number}</title>
<style>
body{{max-width:76rem;margin:3rem auto;padding:0 1rem;font:1rem/1.55 system-ui;color:#192938;background:#f4f7fa;overflow-wrap:anywhere}}
details{{background:white;margin:1rem 0;border:1px solid #cddbe5;border-radius:.5rem}}
summary,dt{{font-weight:650;color:#095866}}summary,label{{padding:1rem;cursor:pointer}}
div{{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(26rem,100%),1fr))}}
section{{padding:0 1rem;border-top:1px solid #dde5eb}}dd{{margin:0 0 .6rem}}li{{margin-bottom:.65rem}}
#added:not(:checked)~.added,#modified:not(:checked)~.modified,#removed:not(:checked)~.removed{{display:none}}
</style><main><h1>Campaign GM · PR #{number}</h1><code>{head}</code>
<p>{SCOPE}. Design changes only. No test results.</p>
{filters}
{''.join(blocks) or '<p>No journey contract changes.</p>'}</main></html>"""
