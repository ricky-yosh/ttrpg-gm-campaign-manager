import tempfile
import unittest
from pathlib import Path

from extract import JOURNEYS, MATRIX, extract
from summary import summary


JOURNEY = """## J2 Observe an agent

- **J2-L.1** Original check.
- **J2-L.2** Unmapped.
  Continued.

## J3 Reveal a clue

1. Pause before editing.
2. Resume only after review.

Next → [Requirements](matrix.md)
"""
MATRIX_DOC = """
| Requirement | Proposed decision | Verification contract | Execution |
| --- | --- | --- | --- |
| GM-only cue | [Follow](follow.md#example) | [J2-L.1](journeys.md#j2) | Blocked B/T/R |
| Projector | [Presenter](presenter.md) | [J3](journeys.md#j3) | Blocked T |
| Unnumbered probe | [Puzzles](puzzles.md) | [Isolation](puzzles.md) | Blocked R |
"""


class ExtractorTest(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name)
        (self.root / JOURNEYS).parent.mkdir(parents=True)

    def read(self, journeys=JOURNEY, matrix=MATRIX_DOC):
        (self.root / JOURNEYS).write_text(journeys, encoding="utf-8")
        (self.root / MATRIX).write_text(matrix, encoding="utf-8")
        return extract(self.root)

    def test_stable_ids_and_matrix_links(self):
        entries = self.read()
        self.assertEqual(list(entries), ["J2-L.1", "J2-L.2", "J3"])
        self.assertEqual(entries["J2-L.2"]["data"], {"checks": ["Unmapped. Continued."], "matrix": []})
        self.assertEqual(entries["J3"]["data"]["checks"], ["Pause before editing.", "Resume only after review."])
        self.assertEqual(entries["J3"]["data"]["matrix"][0]["execution"], "Blocked T")

    def test_prose_edit_is_visible_without_matrix_edit(self):
        before = self.read()
        after = self.read(journeys=JOURNEY.replace("Original check.", "Updated check."))
        self.assertEqual([key for key in before if before[key] != after[key]], ["J2-L.1"])

    def test_remapping_is_visible_without_journey_edit(self):
        before = self.read()
        after = self.read(matrix=MATRIX_DOC.replace("[J2-L.1]", "[J2-L.2]"))
        self.assertEqual([key for key in before if before[key] != after[key]], ["J2-L.1", "J2-L.2"])

    def test_reflow_and_case_reordering_do_not_register(self):
        before = self.read()
        intro = "- **J2-L.1** Original check.\n- **J2-L.2** Unmapped.\n  Continued."
        other = "- **J2-L.2** Unmapped. Continued.\n- **J2-L.1** Original check."
        self.assertEqual(before, self.read(journeys=JOURNEY.replace(intro, other)))

    def test_rejects_dangling_link_and_duplicate_identity(self):
        with self.assertRaisesRegex(ValueError, "unknown journey"):
            self.read(matrix=MATRIX_DOC.replace("[J2-L.1]", "[J2-L.99]"))
        with self.assertRaisesRegex(ValueError, "Repeated journey"):
            self.read(journeys=JOURNEY + "\n- **J2-L.1** Duplicate.\n")

    def test_rejects_symlink_source(self):
        self.read()
        source = self.root / JOURNEYS
        copied = source.with_name("other.md")
        source.rename(copied)
        source.symlink_to(copied)
        with self.assertRaisesRegex(ValueError, "regular project file"):
            extract(self.root)


class SummaryTest(unittest.TestCase):
    def test_shows_only_ids_and_counts(self):
        output = summary({"comparison": {"changes": [{
            "id": "J2-L.1", "status": "modified", "summary": "@example arbitrary PR text",
        }]}})
        self.assertIn("Modified: **1** (`J2-L.1`)", output)
        self.assertIn("J3 counts once", output)
        self.assertIn("diagnostics", output)
        self.assertNotIn("@example", output)

    def test_rejects_markup_in_id(self):
        with self.assertRaisesRegex(ValueError, "Unexpected journey ID"):
            summary({"comparison": {"changes": [{"id": "J2.1\n@team", "status": "added"}]}})


if __name__ == "__main__":
    unittest.main()
