"""Portable admission tests for private synthetic replay evidence."""
from pathlib import Path
import tempfile
import unittest

from replay_evidence import safe_output


class EvidenceTests(unittest.TestCase):
    def test_rejects_package_and_alias(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            folder = root / 'Existing.CAMPAIGN'
            folder.mkdir()
            alias = root / 'alias'
            alias.symlink_to(folder, target_is_directory=True)
            for path in (folder / 'proof', alias / 'proof'):
                with self.assertRaises(ValueError):
                    safe_output(path)

    def test_rejects_database_ancestor_and_dangling_final(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            folder = root / 'Renamed'
            folder.mkdir()
            (folder / 'campaign.sqlite').symlink_to(folder / 'missing.sqlite')
            with self.assertRaises(ValueError):
                safe_output(folder / 'proof')
            dangling = root / 'dangling'
            dangling.symlink_to(root / 'absent')
            with self.assertRaises(ValueError):
                safe_output(dangling)
            self.assertEqual(safe_output(root / 'new' / 'proof'), root.resolve() / 'new' / 'proof')

    def test_rejects_prepopulated_evidence_even_without_a_campaign_ancestor(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            empty = root / 'empty'
            empty.mkdir()
            self.assertEqual(safe_output(empty), empty.resolve())
            (empty / 'report.json').symlink_to(root / 'unrelated')
            with self.assertRaises(ValueError):
                safe_output(empty)
            file = root / 'not-directory'
            file.write_text('fixture')
            with self.assertRaises(ValueError):
                safe_output(file)


if __name__ == '__main__':
    unittest.main()
