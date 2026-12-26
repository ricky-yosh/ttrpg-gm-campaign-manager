#!/usr/bin/env python3
"""Check the progress graph, design catalog and local architecture contracts."""

import argparse
import csv
import hashlib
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


# Immutable path, size and SHA-256 triples of the 328 imports at 11a7071.
# Catalog routes, scope and locations can change without rewriting this witness.
IMPORTS = "10ccfa2447babed9e9ce9c443dd7adde89b06ce743dd97066fa11018ee889d0b"
DISPOSITIONS = {"approved", "proposed", "superseded", "conflict", "evidence pending"}
SHARED = "ui-images/live/Shell-live-projector.png"


NUMBERED = "ux-videos/02 UX videos/Numbered studies/"


def check_motion(source, key, revision, label):
    number = re.search(r"UX-?(\d{2})\b", Path(source).name)
    require(number and key == "UX-" + number[1] and label.endswith(" · " + revision),
            f"Wrong interaction or edition for {source}")


def provenance(folder, media, fingerprint=IMPORTS, motions=None):
    """Check every import against the actual canonical bytes, including aliases."""
    path = folder / "sources.tsv"
    require(path.resolve() == path and path.is_file(), "Missing regular design provenance file")
    originals, primary, hashes, aliases = {}, {}, {}, {}
    with path.open(encoding="utf-8", newline="") as stream:
        table = csv.reader(stream, delimiter="\t")
        fields = "original bytes sha256 revision canonical mapping references disposition reason"
        require(next(table, []) == fields.split(), "Invalid design provenance header")
        for row in table:
            require(len(row) == 9 and all(s.strip() == s and s for s in row),
                    f"sources.tsv:{table.line_num} malformed disposition")
            source, size, digest, revision, asset, mapping, refs, status, _ = row
            require(source not in originals and asset in media, f"Ambiguous or unknown source: {source}")
            require(mapping in {"keep", "alias"} and status in DISPOSITIONS,
                    f"Invalid disposition for {source}")
            require(size.isdecimal() and int(size) > 0 and re.fullmatch("[0-9a-f]{64}", digest),
                    f"Invalid source size or digest: {source}")
            require(refs == " ".join(sorted(media[asset])), f"Wrong reference scope for {source}")
            require(hashes.setdefault(digest, asset) == asset, f"Duplicate canonical bytes: {asset}")
            originals[source] = size, digest
            if mapping == "keep":
                require(asset not in primary, f"Ambiguous canonical source: {asset}")
                primary[asset] = size, digest
            else:
                aliases[source] = asset
            if source.startswith(("ui-images/01 UI images/", NUMBERED)):
                expected = Path(source).parent.name
            elif source.startswith("ux-videos/02 UX videos/Original motion studies/"):
                expected = "Original"
            else:
                expected = "v3 loose" if source.startswith("ui-images/0") else "catalog"
            require(revision == expected, f"Wrong edition for {source}")
            if source.startswith(NUMBERED):
                check_motion(source, refs, revision, (motions or {}).get(asset, ""))
            elif revision == "catalog":
                require(source == asset and mapping == "keep", f"Moved original deep link: {source}")
            if revision in {"v6", "v6.1 NPC"} and source.endswith(".png"):
                require(Path(source).name == Path(asset).name, f"Wrong Live state for {source}")
    compare("Canonical sources", primary.keys(), media.keys())
    for source, asset in aliases.items():
        require(originals[source] == primary[asset], f"Alias bytes differ from {asset}: {source}")
    for asset, (size, digest) in primary.items():
        data = (folder / asset).read_bytes()
        require(len(data) == int(size) and hashlib.sha256(data).hexdigest() == digest,
                f"Design bytes differ from source: {asset}")
    baseline = "".join(f"{p}\t{n}\t{h}\n" for p, (n, h) in sorted(originals.items()))
    require(hashlib.sha256(baseline.encode()).hexdigest() == fingerprint,
            "Original design inventory differs from the verified import")


def catalog_media(folder, key, study, stills, clip, media):
    for cell, directory, suffix in ((stills, "ui-images", "png"), (clip, "ux-videos", "mp4")):
        if cell == "—":
            continue
        files = LINK.findall(cell)
        require(files and not LINK.sub("", cell).strip(" ·"),
                f"Design {key} needs linked {suffix} media")
        for label, asset in files:
            path = folder / asset
            prefix = key + r"[a-z]?-" if not study else ""
            if study and suffix == "mp4":
                prefix = ("UX81" if key == "UX-81" else key) + "-"
            require(re.fullmatch(rf"{directory}/[\w-]+/{prefix}[\w-]+\.{suffix}", asset)
                    and path.resolve() == path and path.is_file() and path.stat().st_mode & 0o444,
                    f"Design {key} missing or mismatched asset: {asset}")
            require(key not in media.get(asset, set()) and (asset not in media or asset == SHARED),
                    f"Design {key} repeated asset: {asset}")
            media.setdefault(asset, set()).add(key)
            if study and suffix == "png":
                check_state(key, label, path.name)


def design_catalog(folder):
    """Original IDs and UX IDs are separate. A shared state needs an explicit scope."""
    entries, routes, media, motions = {}, set(), {}, {}
    pages = [folder / "README.md", *sorted(folder.glob("ux-*.md"))]
    for page in pages:
        study = page.name != "README.md"
        for key, stills, clip, note in rows(page, "ID", 4):
            number = r"(?:0[1-9]|[1-9][0-9]+)"
            valid = "UX-" + number if study else number
            slug = key.lower().replace("-", "") if study else "d" + key
            anchor = f'<a name="{slug}"></a>'
            require(re.fullmatch(valid, key) and key not in entries and stills.startswith(anchor),
                    f"Invalid or duplicate design ID or anchor: {key}")
            stills = stills.removeprefix(anchor)
            require((stills, clip) != ("—", "—"), f"Design {key} has no media")
            if study:
                motion = LINK.fullmatch(clip)
                require(motion, f"{key} needs one motion study")
                motions[motion[2]] = motion[1]
            catalog_media(folder, key, study, stills, clip, media)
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
            entries[key] = stills, clip, limits, page.name
    inventory = set()
    for path in folder.rglob("*"):
        asset = path.relative_to(folder)
        require(not path.is_symlink(), f"Symlink in design library: {asset}")
        if path.is_file() and (asset.parts[0] in {"ui-images", "ux-videos"}
                               or path.suffix.lower() in {".png", ".mp4", ".zip", ".pdf"}):
            inventory.add(asset.as_posix())
    compare("Design assets", media.keys(), inventory)
    if folder == DESIGN or (folder / "sources.tsv").exists():
        expected = {f"{i:02}" for i in range(1, 38)} | {f"UX-{i:02}" for i in range(1, 82)}
        require(expected <= entries.keys(), f"Missing stable designs {sorted(expected - entries.keys())}")
        compare("Shared village", media.get(SHARED, set()), {"UX-50", "UX-52", "UX-55"})
        provenance(folder, media, motions=motions)
        check_pairs(media)
    return entries, routes, len(media)


def check_pairs(media):
    pairs = {"73": "v2-18", "77": "v2-19", "54": "v2-28", "75": "Pause-proof",
             "78": "Distance", "79": "Area", "80": "Rally"}
    for number, stem in pairs.items():
        for suffix in ("", "-projector"):
            path = f"ui-images/live/{stem}{suffix}.png"
            require(media.get(path) == {f"UX-{number}"}, f"Missing or mismatched pair: {path}")
    for number, stem in (("50", "v3-50"), ("52", "v2-21"), ("55", "Shell-live"),
                         ("81", "UX81-GM"), ("81", "UX81-Portrait"), ("81", "UX81-Named")):
        require(media.get(f"ui-images/live/{stem}.png") == {f"UX-{number}"},
                f"Missing or mismatched Live state: {stem}")


def check_state(key, label, file):
    """A blank output is a positive assertion. GM and audience cannot trade places."""
    exact = {"v2-28-projector.png": "Audience blank", "UX81-Portrait.png": "Audience portrait only",
             "UX81-Named.png": "Audience named", "UX81-GM.png": "GM preview"}
    if file in exact:
        require(label == exact[file], f"{key} mislabeled {file}")
    elif file.endswith("-projector.png"):
        require(label == ("Audience shared" if key in {"UX-50", "UX-52"} else "Audience"),
                f"{key} mislabeled projector")
    elif file in {"v2-18.png", "v2-19.png", "v2-21.png", "v2-28.png", "v3-50.png",
                  "Pause-proof.png", "Shell-live.png", "Area.png", "Distance.png", "Rally.png"}:
        require(label == f"GM {Path(file).stem}", f"{key} mislabeled GM state")
    else:
        require(not label.lower().startswith("audience"), f"{key} mislabeled private state")


def design_ids(name, cell, catalog=None):
    ids = set()
    require(not re.search(r"\bUX-\d+\b", LINK.sub("", cell)), f"{name} needs linked UX references")
    for key, dest in LINK.findall(cell):
        if key.isdecimal() or key.startswith("UX-") or dest.startswith("../design/"):
            require(catalog is None or key in catalog, f"{name} unknown design ID: {key}")
            page = catalog[key][3] if catalog is not None else "README.md"
            fragment = key.lower().replace("-", "") if key.startswith("UX-") else f"d{key}"
            require(re.fullmatch(r"(?:UX-)?[0-9]{2,}", key)
                    and dest == f"../design/{page}#{fragment}" and key not in ids,
                    f"{name} invalid or repeated design link: {key} → {dest}")
            ids.add(key)
    return ids


def exploratory_ids(path, catalog=None):
    review, seen = False, set()
    for _, line in lines(path):
        if line.startswith("#"):
            review = line == "### References awaiting review"
        if review and line.startswith("- "):
            for key in design_ids("Explore", line, catalog):
                require(key not in seen, f"Repeated Explore link: {key}")
                seen.add(key)
                yield key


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
                or re.fullmatch(r"\[(code|partial)\]\(\.\./\.\./(?:cmd|pkg|scripts)/[^)]+\)", status)),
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
    for key in sorted(design_ids(name, owner, designs)):
        stills, clip, limits, page = designs[key]
        assets = " · ".join(cell for cell in (stills, clip) if cell != "—")
        print(relative_links(DESIGN / page, f"\n- {key} · {assets} — {limits}"))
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
    routes = {("Explore", key) for key in exploratory_ids(matrix_path, designs)}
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
        refs = design_ids(name, owner, designs)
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
