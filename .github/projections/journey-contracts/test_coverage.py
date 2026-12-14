"""Check the real manual matrix independently of the two-file PR report."""

from pathlib import Path
import re
import unittest

from extract import CASE, CASE_ID, JOURNEYS, MATRIX, extract


ROOT = Path(__file__).resolve().parents[3]
DOCS = (ROOT / MATRIX).parent
LINK = re.compile(r"\[([^\]]+)\]\(([^)]+)\)")
ID = re.compile(rf"\b{CASE_ID}\b")


def locations():
    """Each explicit check lives under one linked heading. J3 is a numbered procedure."""
    for path in DOCS.glob("*.md"):
        section = path.name
        for line in path.read_text(encoding="utf-8").splitlines():
            if title := re.match(r"^#{2,3} (.+)$", line):
                slug = re.sub(r"[^\w\- ]", "", title[1].lower()).replace(" ", "-")
                section = f"{path.name}#{slug}"
            if match := CASE.fullmatch(line):
                yield match[1], section
            elif path.name == "journeys.md" and line.startswith("## J3 "):
                yield "J3", section


class AcceptanceCoverage(unittest.TestCase):
    def test_manual_matrix_routes_every_case_to_its_source(self):
        cases = list(locations())
        declared = dict(cases)
        self.assertEqual(len(cases), len(declared), "Duplicate case ID")
        referenced = set()
        for line in (ROOT / MATRIX).read_text(encoding="utf-8").splitlines():
            if not line.startswith("|"):
                continue
            cells = re.split(r"(?<!\\)\|", line.strip("|"))
            self.assertEqual(len(cells), 4, line)
            verification = cells[2]
            for label, target in LINK.findall(verification):
                for case in ID.findall(label):
                    self.assertEqual(declared.get(case), target, case)
                    referenced.add(case)
        self.assertEqual(referenced, declared.keys())

    def test_public_projection_is_only_the_mapped_journeys(self):
        cases = dict(locations())
        self.assertTrue(any(v.startswith("diagnostic-checks.md#") for v in cases.values()))
        entries = extract(ROOT)
        wanted = {k for k, v in cases.items() if v.startswith(Path(JOURNEYS).name + "#")}
        self.assertEqual(entries.keys(), wanted)
        for case, entry in entries.items():
            self.assertTrue(entry["data"]["matrix"], case)
        self.assertGreater(len(entries["J3"]["data"]["checks"]), 1)
