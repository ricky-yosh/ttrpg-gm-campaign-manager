#!/usr/bin/env python3
"""Check the progress graph, design catalog and local architecture contracts."""

import argparse
from graphlib import TopologicalSorter
from pathlib import Path
import re
import sys

ROOT = Path(__file__).resolve().parents[1]
DOCS = ROOT / "docs/architecture"
DESIGN = ROOT / "docs/design"
QUEUE = ROOT / "PROGRESS/queue.md"
CASE = r"J\d+(?:-[A-Z]+)?(?:\.\d+)?"
CASE_REF = re.compile(rf"\b{CASE}\b")
LINK = re.compile(r"\[([^\]]+)\]\(([^)]+)\)")
SCOPE = {"accepted", "proposed", "candidate", "deferred"}
STATE = {"manual", "pending", "active", "blocked", "implemented", "verified", "failed", "unsupported"}


def require(ok, message):
    if not ok:
        raise ValueError(message)


def lines(path):
    """Read regular project documents, excluding fenced examples."""
    require(path.resolve() == path and path.is_file(), f"Expected a regular project file: {path}")
    fence = None
    for number, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        if marker := re.match(r"^ {0,3}(`{3,}|~{3,})", line):
            if fence is None:
                fence = marker[1]
            elif marker[1].startswith(fence):
                fence = None
        elif fence is None:
            yield number, line


def rows(path, header, width):
    for number, line in lines(path):
        if not line.startswith("|"):
            continue
        cells = [s.strip() for s in re.split(r"(?<!\\)\|", line[1:-1])]
        require(line.endswith("|") and len(cells) == width and all(cells),
                f"{path.name}:{number} malformed row")
        if cells[0] not in (header, "---"):
            yield cells


def cases(docs=DOCS):
    locations = {}
    steps = []
    for path in sorted(docs.glob("*.md")):
        section = ""
        procedure = False
        for _, line in lines(path):
            if heading := re.match(r"^#+ (.+)$", line):
                slug = re.sub(r"[^\w\- ]", "", heading[1].lower()).replace(" ", "-")
                section = f"{path.name}#{slug}"
                procedure = path.name == "journeys.md" and line.startswith("## J3 ")
                if not procedure:
                    continue
                name = "J3"
            elif case := re.match(rf"^- \*\*({CASE})\*\*\s+\S", line):
                name = case[1]
            elif procedure and (step := re.match(r"^(\d+)\.\s+\S", line)):
                steps.append(f"J3/{step[1]}")
                continue
            else:
                continue
            require(name not in locations, f"Duplicate architecture case {name}")
            require(section, f"{name} needs a source heading")
            locations[name] = section
    require(steps == [f"J3/{n}" for n in range(1, 8)], f"Expected seven J3 steps, got {steps}")
    require(any(target.startswith("diagnostic-checks.md#") for target in locations.values()),
            "Missing diagnostic cases")
    return locations, set(steps)


def matrix_cases(name, checks, locations):
    """Each ID in a verification cell must link to its own definition."""
    ids = set()
    for label, target in LINK.findall(checks):
        for case in CASE_REF.findall(label):
            require(case in locations, f"{name} unknown case {case}")
            require(locations[case] == target, f"{name} {case} must link to {locations[case]}")
            ids.add(case)
    if bare := CASE_REF.search(LINK.sub("", checks)):
        raise ValueError(f"{name} must link {bare[0]} to its definition")
    return ids


def compare(label, actual, expected):
    require(actual == expected,
            f"{label} missing {sorted(expected - actual)}, unexpected {sorted(actual - expected)}")


def design_catalog(folder):
    """Index media and backlinks from the catalog without a second asset list."""
    entries, routes, media = {}, set(), set()
    for key, stills, clip, note in rows(folder / "README.md", "ID", 4):
        anchor = f'<a name="d{key}"></a>'
        require(re.fullmatch(r"\d{2,}", key) and key not in entries and stills.startswith(anchor),
                f"Invalid or duplicate design ID or anchor: {key}")
        stills = stills.removeprefix(anchor)
        require((stills, clip) != ("—", "—"), f"Design {key} has no media")
        for cell, directory, suffix in ((stills, "ui-images", "png"), (clip, "ux-videos", "mp4")):
            if cell == "—":
                continue
            files = LINK.findall(cell)
            require(files and not LINK.sub("", cell).strip(" ·"),
                    f"Design {key} needs linked {suffix} media")
            for _, asset in files:
                path = folder / asset
                require(re.fullmatch(rf"{directory}/[^/]+/{key}[a-z]?-[^/]+\.{suffix}", asset)
                        and path.resolve() == path and path.is_file() and asset not in media,
                        f"Design {key} missing, mismatched or repeated asset: {asset}")
                media.add(asset)
        links, _, limits = note.partition("<br>")
        targets = LINK.findall(links)
        require(targets and not LINK.sub("", links).strip(" ·") and limits.strip(),
                f"Design {key} needs a route and limits")
        for label, dest in targets:
            if label == "Explore":
                require(LINK.fullmatch(links), f"Design {key} cannot also map to a requirement")
                fragment = "references-awaiting-review"
            else:
                require(re.fullmatch(r"Q\d+", label), f"Design {key} invalid route {label}")
                fragment = label.lower()
            require(dest == f"../architecture/matrix.md#{fragment}" and (label, key) not in routes,
                    f"Design {key} invalid or repeated link to {label}")
            routes.add((label, key))
        entries[key] = stills, clip, limits
    inventory = {path.relative_to(folder).as_posix() for path in folder.rglob("*")
                 if path.suffix.lower() in {".png", ".mp4"}}
    compare("Design assets", media, inventory)
    return entries, routes, len(media)


def design_ids(name, cell):
    ids = set()
    for key, dest in LINK.findall(cell):
        if key.isdecimal() or dest.startswith("../design/README.md#d"):
            require(key.isdecimal() and dest == f"../design/README.md#d{key}" and key not in ids,
                    f"{name} invalid or repeated design link: {key} → {dest}")
            ids.add(key)
    return ids


def exploratory_ids(path):
    review = False
    for _, line in lines(path):
        if line.startswith("#"):
            review = line == "### References awaiting review"
        if review and line.startswith("- "):
            yield from design_ids("Explore", line)


def queue_title(name, cell):
    key = name.lower()
    anchor = f'<a name="{key}"></a>'
    link = LINK.fullmatch(cell.removeprefix(anchor))
    require(cell.startswith(anchor) and link and link[2] == f"../docs/architecture/matrix.md#{key}",
            f"{name} must link to its matrix row")
    return link[1]


def check_row(name, scope, route, owner, surfaces):
    key = name.lower()
    expected = f'<a name="{key}"></a>[{name}](../../PROGRESS/queue.md#{key}) · {scope}'
    require(route == expected, f"{name} expected queue link and scope: {expected}")
    require(any(re.match(r"[a-z-]+\.md(?:#|$)", dest) for _, dest in LINK.findall(owner)),
            f"{name} needs an owning architecture page")
    if surfaces != "Test only":
        parts = surfaces.split("<br>")
        require(len(parts) == 3, f"{name} needs separate backend, CLI and GUI entries")
        for label, part in zip(("Backend", "CLI", "GUI"), parts):
            status = part.removeprefix(label + " ")
            require(part.startswith(label + " ") and (
                status in {"—", "blocked", "denied", "manual", "pending", "unsupported"}
                or re.fullmatch(r"\[(code|partial|manual)\]\(\.\./\.\./(?:cmd|pkg|scripts)/[^)]+\)", status)),
                f"{name} invalid {label} entry: {part}")


def relative_links(source, text):
    """Make a focused Markdown view readable from the repository root."""
    def local(match):
        label, dest = match.groups()
        if "://" in dest:
            return match[0]
        path, _, fragment = dest.partition("#")
        target = (source.parent / path).resolve() if path else source
        suffix = f"#{fragment}" if fragment else ""
        return f"[{label}]({target.relative_to(ROOT)}{suffix})"

    return LINK.sub(local, text).replace("<br>", "\n\n")


def has_gui(surfaces):
    return "<br>GUI " in surfaces and not surfaces.endswith("GUI —")


def show_requirement(name, selected, queue, designs):
    require(selected, f"Unknown matrix requirement {name}")
    title, owner, surfaces, checks, tests = selected
    _, scope, needs, state, evidence = queue[name]
    matrix = DOCS / "matrix.md"
    print(f"# {name} · {title}\n")
    print(f"[Scope](docs/architecture/matrix.md#{name.lower()}) {scope} · "
          f"[Queue](PROGRESS/queue.md#{name.lower()}) {state}")
    print("\n## Contract and references\n\n" + relative_links(matrix, owner))
    for key in sorted(design_ids(name, owner)):
        stills, clip, limits = designs[key]
        assets = " · ".join(cell for cell in (stills, clip) if cell != "—")
        print(relative_links(DESIGN / "README.md", f"\n- {key} · {assets} — {limits}"))
    if has_gui(surfaces):
        print("\n[UI completion procedure](docs/architecture/verification.md#ui-completion)")
    print("\n## Implementation and tests\n")
    for part in surfaces.split("<br>"):
        print("- " + relative_links(matrix, part))
    print("\n" + relative_links(matrix, tests))
    print("\n## Acceptance plan\n\n" + relative_links(matrix, checks) + "\n")
    for dep in needs.split():
        work, _, _, status, _ = queue[dep]
        print(f"- {dep} ({status}) · {relative_links(QUEUE, work)}")
    print("\n## Recorded evidence and limits\n\n" + relative_links(QUEUE, evidence))
    print("\nCode and plans alone earn no runtime credit. Apply the "
          "[evidence rules](docs/architecture/matrix.md#evidence-rules) per surface and target.")


def check(focus=None):
    queue, states, graph, requirements = {}, {}, {}, {}
    for name, title, scope, needs, state, evidence in rows(QUEUE, "ID", 6):
        require(name not in graph, f"Duplicate queue ID {name}")
        require(scope in SCOPE and state in STATE, f"{name} invalid scope or state")
        queue[name] = title, scope, needs, state, evidence
        states[name] = state
        graph[name] = set() if needs == "-" else set(needs.split())
        if state in {"manual", "implemented", "verified", "failed"}:
            require(re.search(r"\[[^]]+\]\([^)]+\)", evidence), f"{name} needs linked evidence")
        if state == "unsupported" or (state == "blocked" and not graph[name]):
            require(evidence != "-", f"{name} needs a reason")
        if re.fullmatch(r"Q\d+", name):
            title = queue_title(name, title)
            require(title not in requirements, f"Duplicate requirement {title}")
            requirements[title] = name, scope

    for name, needs in graph.items():
        require(needs <= graph.keys(), f"{name} unknown dependencies {sorted(needs - graph.keys())}")
        if states[name] == "verified":
            for dep in needs:
                require(states[dep] == "verified", f"{name} depends on unverified {dep}")
    TopologicalSorter(graph).prepare()

    locations, steps = cases()
    compare("Queue cases", {k for k in graph if k.startswith("J")}, locations.keys() | steps)
    for name, target in locations.items():
        section = f"../docs/architecture/{target}"
        require(f"]({section})" in queue[name][0], f"{name} must link to {section}")
    compare("J3 steps", graph["J3"], steps)

    gates = {}
    for label, _, _ in rows(DOCS / "gates.md", "Gate", 3):
        gate = label.split()[0]
        require(gate not in gates, f"Duplicate gate {gate}")
        gates[gate] = set(re.findall(r"\b[A-Z]\b", label.partition(" after ")[2]))
    compare("Queue gates", {k for k in graph if re.fullmatch("[A-Z]", k)}, gates.keys())
    for gate, needs in gates.items():
        require(needs <= graph[gate], f"{gate} missing prerequisites {sorted(needs - graph[gate])}")

    matrix_path = DOCS / "matrix.md"
    designs, backlinks, media = design_catalog(DESIGN)
    routes = {("Explore", key) for key in exploratory_ids(matrix_path)}
    matrix, covered = set(), set()
    selected = None
    for first, owner, surfaces, checks, tests in rows(matrix_path, "Requirement", 5):
        route, _, title = first.partition("<br>")
        require(title not in matrix, f"Duplicate matrix requirement {title}")
        matrix.add(title)
        require(title in requirements, f"Missing queue requirement {title}")
        name, scope = requirements[title]
        if name == focus:
            selected = title, owner, surfaces, checks, tests
        check_row(name, scope, route, owner, surfaces)
        refs = design_ids(name, owner)
        if has_gui(surfaces):
            require(bool(refs) != owner.endswith(("<br>No reference", "<br>No visual target")),
                    f"{name} must link designs or identify a reference gap")
        routes.update((name, key) for key in refs)
        ids = matrix_cases(name, checks, locations)
        covered.update(ids)
        for label, target in LINK.findall(checks):
            for item in label.split(", "):
                if item in gates:
                    require(target == "gates.md", f"{name} misdirected gate {item}")
                ids.add(item)
        require(ids, f"{name} needs an explicit verification mapping")
        compare(f"{name} queue prerequisites", graph[name], ids)
    compare("Matrix requirements", requirements.keys(), matrix)
    compare("Matrix cases", covered, locations.keys())
    compare("Matrix design routes", routes, backlinks)
    if focus is not None:
        show_requirement(focus, selected, queue, designs)
        return
    print(f"Covered {len(matrix)} requirements, {len(locations) - 1} explicit cases, "
          f"J3 with {len(steps)} steps and {len(gates)} gates in {len(graph)} queue rows.")
    print(f"Matched {len(designs)} design IDs and {media} assets in both directions.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--focus", metavar="QNN", help="show one validated requirement as Markdown")
    try:
        check(parser.parse_args().focus)
    except (ValueError, OSError) as error:
        sys.exit(str(error))
