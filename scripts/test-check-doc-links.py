"""Repository documentation link-checker regression tests."""
import importlib.util
from pathlib import Path
import tempfile
import unittest

spec = importlib.util.spec_from_file_location("link_check", Path(__file__).with_name("check-doc-links.py"))
link_check = importlib.util.module_from_spec(spec)
spec.loader.exec_module(link_check)


class LinkTests(unittest.TestCase):
    def test_local_files_images_duplicate_fragments_and_fenced_examples(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            source = root / "source.md"
            dest = root / "Some File.md"
            dest.write_text("# A heading\n## A heading\n```md\n# Not a heading\n```\n")
            (root / "image.png").touch()
            source.write_text(
                "[heading](Some%20File.md#a-heading)\n"
                "[duplicate](Some%20File.md#a-heading-1)\n"
                "![image](image.png)\n"
                "[web](https://example.com/nothing)\n"
                "```md\n[example](not-in-repository.md)\n```\n"
            )
            self.assertEqual(link_check.check(root, [source]), [])

    def test_reports_missing_file_and_heading(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            source = root / "source.md"
            source.write_text("# Present\n[bad](#missing)\n[other](absent.md)\n")
            self.assertEqual(
                [(line, reason) for _, line, _, reason in link_check.check(root, [source])],
                [(2, "missing heading"), (3, "missing or outside repository")],
            )


if __name__ == "__main__":
    unittest.main()
