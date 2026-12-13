"""Extract stable architecture journey contracts, not execution evidence."""

import re
from pathlib import Path

JOURNEYS = "docs/architecture/journeys.md"
MATRIX = "docs/architecture/matrix.md"
CASE_ID = r"J\d+(?:-[A-Z]+)?(?:\.\d+)?"
CASE = re.compile(rf"^- \*\*({CASE_ID})\*\*\s+(.+)$")
HEADING = re.compile(rf"^#{{2,3}}\s+({CASE_ID})\s+(.+)$")
JOURNEY_LINK = re.compile(r"\[([^\]]+)\]\(journeys\.md(?:#[^)]+)?\)")


def normalized(text):
    return " ".join(text.split())


def extract_cases(markdown):
    """Read explicit IDs plus numbered procedures under a stable journey heading."""
    chunks = {}
    section = None
    current = None
    in_fence = None
    for line in markdown.splitlines():
        fence = re.match(r"^ {0,3}(`{3,}|~{3,})", line)
        if fence:
            marker = fence[1]
            if in_fence is None:
                in_fence = marker
            elif marker.startswith(in_fence):
                in_fence = None
            current = None
            continue
        if in_fence:
            continue
        if line.startswith("#"):
            heading = HEADING.fullmatch(line)
            section = heading[1] if heading else None
            current = None
        elif match := CASE.fullmatch(line):
            case_id, content = match.groups()
            if case_id in chunks:
                raise ValueError(f"Repeated journey case: {case_id}")
            chunks[case_id] = [content]
            current = case_id
        elif section and (step := re.match(r"^\d+\.\s+(.+)$", line)):
            if section not in chunks:
                chunks[section] = []
            chunks[section].append(step[1])
            current = section
        elif current and line.startswith(("  ", "\t")) and line.strip():
            chunks[current][-1] += " " + line.strip()
        else:
            current = None
    if not chunks:
        raise ValueError("No journey contracts found")
    return {case_id: [normalized(step) for step in steps] for case_id, steps in chunks.items()}


def mapped_requirements(markdown, case_ids):
    requirements = {case_id: [] for case_id in case_ids}
    mapped_rows = 0
    for line in markdown.splitlines():
        if not (line.startswith("|") and line.endswith("|")):
            continue
        # This repo uses single physical lines per table row; escaped bars are text.
        cells = [normalized(cell) for cell in re.split(r"(?<!\\)\|", line[1:-1])]
        if len(cells) != 4:
            continue
        requirement, decision, verification, execution = cells
        linked_ids = {
            case_id for label in JOURNEY_LINK.findall(verification)
            for case_id in re.findall(rf"\b{CASE_ID}\b", label)
        }
        if not linked_ids:
            continue
        mapped_rows += 1
        for case_id in sorted(linked_ids):
            if case_id not in requirements:
                raise ValueError(f"Matrix links to unknown journey case: {case_id}")
            requirements[case_id].append({
                "requirement": requirement,
                "decision": decision,
                "execution": execution,
            })
    if not mapped_rows:
        raise ValueError("No journey-linked matrix rows found")
    return {
        case_id: sorted(entries, key=lambda entry: tuple(entry.values()))
        for case_id, entries in requirements.items()
    }


def read_repo_doc(root, source):
    path = root / source
    if path.resolve() != path or not path.is_file():
        raise ValueError(f"Expected a regular project file: {source}")
    return path.read_text(encoding="utf-8")


def extract(root):
    root = root.resolve()
    cases = extract_cases(read_repo_doc(root, JOURNEYS))
    mapped = mapped_requirements(read_repo_doc(root, MATRIX), cases)
    return {
        case_id: {
            "kind": "journey-contract",
            "label": case_id,
            "data": {"checks": cases[case_id], "matrix": mapped[case_id]},
            "evidence": [{"kind": "file", "source": JOURNEYS}],
        }
        for case_id in sorted(cases)
    }


def main():
    from projections import request, result

    files = set(request.files())
    for source in (JOURNEYS, MATRIX):
        if source not in files:
            raise ValueError(f"Required project document was not in the revision: {source}")
    result(entities=extract(Path(request.root)), relationships=[])


if __name__ == "__main__":
    main()
