"""Regression checks for the matrix, acceptance cases and design routes."""

from contextlib import redirect_stdout
from io import StringIO
from pathlib import Path
import runpy
import tempfile
import unittest

coverage = runpy.run_path(str(Path(__file__).with_name("check-coverage.py")))
links = runpy.run_path(str(Path(__file__).with_name("check-doc-links.py")))


class AcceptanceCoverage(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.docs = Path(scratch.name).resolve()
        self.journeys = self.docs / "journeys.md"
        self.journeys.write_text(
            "## J1 Save\n- **J1.1** Save.\n- **J1.2** Reopen.\n"
            "~~~\n- **J1.1** Example only.\n~~~\n## J3 Reveal\n"
            + "".join(f"{n}. Check.\n" for n in range(1, 8)), encoding="utf-8")
        self.diagnostics = self.docs / "diagnostic-checks.md"
        self.diagnostics.write_text("## Copy\n- **J2-S.9** Cancel.\n", encoding="utf-8")

    def test_grouped_links_and_separate_diagnostics(self):
        cases, steps = coverage["cases"](self.docs)
        self.assertEqual(len(steps), 7)
        checks = ("[J1.1, J1.2](journeys.md#j1-save) · [J3](journeys.md#j3-reveal) · "
                  "[J2-S.9](diagnostic-checks.md#copy)")
        self.assertEqual(coverage["matrix_cases"]("Q1", checks, cases), cases.keys())

    def test_wrong_heading_unknown_or_unlinked_case(self):
        cases, _ = coverage["cases"](self.docs)
        for checks in ("[J3, J1.1](journeys.md#j3-reveal)", "[J1.8](journeys.md#j1-save)",
                       "[J1.1](journeys.md#j1-save) · J1.2"):
            with self.subTest(checks=checks), self.assertRaises(ValueError):
                coverage["matrix_cases"]("Q1", checks, cases)

    def test_duplicate_case_across_pages(self):
        self.diagnostics.write_text("## Copy\n- **J1.1** Duplicate.\n", encoding="utf-8")
        with self.assertRaisesRegex(ValueError, "Duplicate architecture case"):
            coverage["cases"](self.docs)

    def test_missing_diagnostics(self):
        self.diagnostics.write_text("## Copy\n", encoding="utf-8")
        with self.assertRaisesRegex(ValueError, "Missing diagnostic cases"):
            coverage["cases"](self.docs)

    def test_symlink_source(self):
        (self.docs / "matrix.md").symlink_to(self.journeys)
        with self.assertRaisesRegex(ValueError, "regular project file"):
            coverage["cases"](self.docs)

    def test_queue_identity_and_scope_in_both_directions(self):
        work = '<a name="q05"></a>[Prep](../docs/architecture/matrix.md#q05)'
        route = '<a name="q05"></a>[Q05](../../PROGRESS/queue.md#q05) · accepted'
        self.assertEqual(coverage["queue_title"]("Q05", work), "Prep")
        with self.assertRaises(ValueError):
            coverage["queue_title"]("Q05", work.replace("#q05", "#q06"))
        for wrong in (route.replace("accepted", "proposed"), route.replace("Q05", "Q06"),
                      route.replace("#q05", "#q06")):
            with self.subTest(wrong=wrong), self.assertRaises(ValueError):
                coverage["check_row"]("Q05", "accepted", wrong, "[Model](model.md)", "Test only")

    def test_linked_surfaces_and_owning_decision(self):
        route = '<a name="q05"></a>[Q05](../../PROGRESS/queue.md#q05) · accepted'
        entry = "Backend [code](../../pkg/model/edits.blood)<br>CLI —<br>GUI pending"
        check = coverage["check_row"]
        check("Q05", "accepted", route, "[Model](model.md)", entry)
        with self.assertRaisesRegex(ValueError, "architecture"):
            check("Q05", "accepted", route, "[Study](../research/workspace.md)", entry)
        for bad in (entry.split("<br>")[0], entry.replace("GUI pending", "GUI code"),
                    entry.replace("[code]", "[manual]")):
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                check("Q05", "accepted", route, "[Model](model.md)", bad)

    def test_table_anchor_is_a_fragment_but_example_is_not(self):
        self.journeys.write_text(
            '| <a name="q05"></a> | [OK](#q05) |\n'
            '~~~\n| <a name="q06"></a> |\n~~~\n[Missing](#q06)\n', encoding="utf-8")
        failures = links["check"](self.docs, [self.journeys])
        self.assertEqual([link for _, _, link, _ in failures], ["#q06"])


class DesignCoverage(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.folder = Path(scratch.name).resolve()
        self.catalog = self.folder / "README.md"
        self.paths = ("ui-images/prep/31a-read.png", "ui-images/prep/31b-edit.png",
                      "ux-videos/prep/31-edit.mp4", "ux-videos/prep/32-switch.mp4")
        for path in self.paths:
            (self.folder / path).parent.mkdir(parents=True, exist_ok=True)
            (self.folder / path).touch()
        self.text = (
            f'| 31 | <a name="d31"></a>[Read]({self.paths[0]}) · [Edit]({self.paths[1]}) '
            f'| [Save]({self.paths[2]}) | [Q05](../architecture/matrix.md#q05)<br>Save. |\n'
            f'| 32 | <a name="d32"></a>— | [Switch]({self.paths[3]}) '
            '| [Explore](../architecture/matrix.md#references-awaiting-review)<br>Toolbar. |\n')
        self.catalog.write_text(self.text, encoding="utf-8")

    def test_paired_stills_and_exploratory_clip(self):
        entries, links, count = coverage["design_catalog"](self.folder)
        self.assertEqual((set(entries), count), ({"31", "32"}, 4))
        self.assertEqual(links, {("Q05", "31"), ("Explore", "32")})

    def test_repeated_missing_misassigned_or_unindexed_asset(self):
        for bad in (self.text + self.text, self.text.replace("d31", "d32"),
                    self.text.replace(self.paths[0], self.paths[1]),
                    self.text.replace("31b-edit", "31b-missing"),
                    self.text.replace(self.paths[2], self.paths[3]),
                    self.text.splitlines()[0], self.text.replace("#q05", "#q06"),
                    self.text.replace("[Explore]", "[Q05] · [Explore]")):
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                self.catalog.write_text(bad, encoding="utf-8")
                coverage["design_catalog"](self.folder)

    def test_bidirectional_links_and_review_boundary(self):
        path = self.folder / "matrix.md"
        path.write_text("### References awaiting review\n- [32](../design/README.md#d32)\n"
                        "## Other\n- [31](../design/README.md#d31)\n", encoding="utf-8")
        routes = {("Explore", key) for key in coverage["exploratory_ids"](path)}
        _, expected, _ = coverage["design_catalog"](self.folder)
        with self.assertRaisesRegex(ValueError, "missing"):
            coverage["compare"]("routes", routes, expected)
        design_ids = coverage["design_ids"]
        routes.update(("Q05", key) for key in design_ids("Q05", "[31](../design/README.md#d31)"))
        coverage["compare"]("routes", routes, expected)
        with self.assertRaisesRegex(ValueError, "invalid"):
            design_ids("Q05", "[31](../design/README.md#d32)")


class FocusedRequirement(unittest.TestCase):
    def test_one_task_from_queue_to_evidence(self):
        with redirect_stdout(StringIO()) as output:
            coverage["check"]("Q18")
        view = output.getvalue()
        for expected in ("PROGRESS/queue.md#q18", "docs/architecture/matrix.md#q18",
                         "docs/architecture/sync.md#protect-the-draft", "docs/design/README.md#d25",
                         "25-editing-conflict.png", "25-preserve-a-conflicting-draft.mp4",
                         "pkg/gmforms/conflicts.blood", "pkg/client/drafts_tests.blood",
                         "J2.4", "PROGRESS/log.md#paired-mac-builds"):
            self.assertIn(expected, view)
        self.assertNotIn("../", view)
        self.assertNotIn("01-campaign-launcher.png", view)

    def test_unknown_requirement(self):
        with self.assertRaisesRegex(ValueError, "Unknown matrix requirement"):
            coverage["check"]("J2.4")


if __name__ == "__main__":
    unittest.main()
