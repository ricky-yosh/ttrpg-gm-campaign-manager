"""Exercise the local Markdown validator on disposable documents."""

from pathlib import Path
import runpy
import tempfile
import unittest

links = runpy.run_path(str(Path(__file__).resolve().parents[1] / "check-doc-links.py"))


class DocumentationLinks(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.docs = Path(scratch.name).resolve()
        self.page = self.docs / "guide.md"

    def test_deleted_document_and_stale_fragment(self):
        self.page.write_text("[Old](removed.md) [Setup](build.md#setup) [OK](build.md#build)")
        (self.docs / "build.md").write_text("# Build")
        failures = links["check"](self.docs, [self.page])
        self.assertEqual([link for _, _, link, _ in failures], ["removed.md", "build.md#setup"])

    def test_table_anchor_is_a_fragment_but_example_is_not(self):
        self.page.write_text(
            '| <a name="q05"></a> | [OK](#q05) |\n'
            '~~~\n| <a name="q06"></a> |\n~~~\n[Missing](#q06)\n', encoding="utf-8")
        failures = links["check"](self.docs, [self.page])
        self.assertEqual([link for _, _, link, _ in failures], ["#q06"])

    def test_reused_row_anchor_and_local_path(self):
        self.page.write_text(
            '| <a name="ux31"></a> | [OK](#ux31) |\n'
            '| <a name="ux31"></a> | [Local](file:///tmp/preview.png) |\n', encoding="utf-8")
        failures = links["check"](self.docs, [self.page])
        self.assertEqual([why for _, _, _, why in failures], ["duplicate row anchor", "absolute local path"])
