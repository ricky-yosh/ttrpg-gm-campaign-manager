"""Regression checks for the matrix, acceptance cases and design routes."""

from contextlib import redirect_stdout
import hashlib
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

    def test_reused_row_anchor_and_local_path(self):
        self.journeys.write_text(
            '| <a name="ux31"></a> | [OK](#ux31) |\n'
            '| <a name="ux31"></a> | [Local](file:///tmp/preview.png) |\n', encoding="utf-8")
        failures = links["check"](self.docs, [self.journeys])
        self.assertEqual([why for _, _, _, why in failures], ["duplicate row anchor", "absolute local path"])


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

    def test_independent_interaction_id_anchor_and_destination(self):
        page = self.folder / "ux-live.md"
        clip = "ux-videos/prep/UX-31-compact.mp4"
        (self.folder / clip).touch()
        row = (f'| UX-31 | <a name="ux31"></a>— | [Compact · v4]({clip}) '
               '| [Q05](../architecture/matrix.md#q05)<br>Initiative. |\n')
        page.write_text(row, encoding="utf-8")
        entries, routes, count = coverage["design_catalog"](self.folder)
        self.assertEqual(count, 5)
        self.assertIn(("Q05", "UX-31"), routes)
        link = "[UX-31](../design/ux-live.md#ux31)"
        ids = coverage["design_ids"]
        self.assertEqual(ids("Q05", "[31](../design/README.md#d31) " + link, entries), {"31", "UX-31"})
        for wrong in (link.replace("ux-live", "README"), link.replace("#ux", "#d"), link + link,
                      link.replace("31", "32"), "UX-31"):
            with self.subTest(wrong=wrong), self.assertRaises(ValueError):
                ids("Q05", wrong, entries)
        for wrong in (row + row, row.replace('"ux31"', '"d31"'), row.replace('UX-31', 'UX-031'),
                      row.replace(clip, self.paths[2]), row.replace('UX-31 |', '31 |')):
            with self.subTest(wrong=wrong), self.assertRaises(ValueError):
                page.write_text(wrong, encoding="utf-8")
                coverage["design_catalog"](self.folder)

    def test_unreadable_media_and_external_targets(self):
        path = self.folder / self.paths[0]
        path.chmod(0)
        with self.assertRaises(ValueError):
            coverage["design_catalog"](self.folder)
        path.unlink()
        path.symlink_to(self.folder / self.paths[1])
        with self.assertRaises(ValueError):
            coverage["design_catalog"](self.folder)

    def test_audience_roles_and_blank_are_required(self):
        state = coverage["check_state"]
        state("UX-54", "Audience blank", "v2-28-projector.png")
        for case in (("UX-54", "GM", "v2-28-projector.png"),
                     ("UX-81", "Audience named", "UX81-Portrait.png"),
                     ("UX-73", "Audience", "v2-18.png"),
                     ("UX-75", "GM", "Pause-proof-projector.png")):
            with self.subTest(case=case), self.assertRaises(ValueError):
                state(*case)
        with self.assertRaisesRegex(ValueError, "mismatched pair"):
            coverage["check_pairs"]({"ui-images/live/v2-18.png": {"UX-73"}})

    def test_reuse_requires_the_declared_shared_audience(self):
        shared = coverage["SHARED"]
        state = self.folder / shared
        state.parent.mkdir()
        state.touch()
        media = {}
        for key in ("UX-50", "UX-52"):
            coverage["catalog_media"](self.folder, key, True, f"[Audience shared]({shared})", "—", media)
        self.assertEqual(media[shared], {"UX-50", "UX-52"})
        for key in ("UX-50", "UX-54"):
            with self.subTest(key=key), self.assertRaises(ValueError):
                coverage["catalog_media"](self.folder, key, True, f"[Audience shared]({shared})", "—", media)

    def test_study_number_and_displayed_edition_agree_with_the_import(self):
        motion = coverage["check_motion"]
        motion("Campaign-GM-UX24.mp4", "UX-24", "Additional", "Move · Additional")
        motion("UX81-NPC.mp4", "UX-81", "v6.1 NPC", "Mara · v6.1 NPC")
        for name, key, label in (("UX-73.mp4", "UX-73", "Move · v5"),
                                 ("UX-74.mp4", "UX-73", "Move · v6")):
            with self.subTest(name=name), self.assertRaises(ValueError):
                motion(name, key, "v6", label)

    def test_original_inventory_alias_edition_and_bytes(self):
        path = self.folder / "sources.tsv"
        file = self.paths[0]
        (self.folder / file).write_bytes(b"content")
        digest = hashlib.sha256(b"content").hexdigest()
        alias = "ui-images/01 UI images/v2/31-read.png"
        header = "original\tbytes\tsha256\trevision\tcanonical\tmapping\treferences\tdisposition\treason\n"
        keep = f"{file}\t7\t{digest}\tcatalog\t{file}\tkeep\t31\tapproved\tReading\n"
        copy = f"{alias}\t7\t{digest}\tv2\t{file}\talias\t31\tapproved\tSame bytes\n"
        facts = f"{alias}\t7\t{digest}\n{file}\t7\t{digest}\n"
        fingerprint = hashlib.sha256(facts.encode()).hexdigest()

        def verify(data):
            path.write_text(header + data, encoding="utf-8")
            coverage["provenance"](self.folder, {file: {"31"}}, fingerprint)

        verify(keep + copy)
        for bad in (keep, keep + copy + copy, keep + copy.replace("alias", "keep"),
                    keep + copy.replace("\tv2\t", "\tv3\t"), keep + copy.replace("\t31\t", "\t32\t"),
                    keep + copy.replace("approved", "implemented"), keep + copy.replace("\t7\t", "\t9\t")):
            with self.subTest(data=bad), self.assertRaises(ValueError):
                verify(bad)
        (self.folder / file).write_bytes(b"changed")
        with self.assertRaisesRegex(ValueError, "bytes differ"):
            verify(keep + copy)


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
