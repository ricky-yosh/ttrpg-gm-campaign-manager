"""Regression checks for links between the matrix and acceptance cases."""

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
        for bad in (entry.split("<br>")[0], entry.replace("GUI pending", "GUI code")):
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                check("Q05", "accepted", route, "[Model](model.md)", bad)

    def test_table_anchor_is_a_fragment_but_example_is_not(self):
        self.journeys.write_text(
            '| <a name="q05"></a> | [OK](#q05) |\n'
            '~~~\n| <a name="q06"></a> |\n~~~\n[Missing](#q06)\n', encoding="utf-8")
        failures = links["check"](self.docs, [self.journeys])
        self.assertEqual([link for _, _, link, _ in failures], ["#q06"])


if __name__ == "__main__":
    unittest.main()
