"""Guard synthetic loading benchmarks against writing into campaign packages."""
from importlib.util import module_from_spec, spec_from_file_location
from pathlib import Path
import tempfile
import unittest

spec = spec_from_file_location("loading_benchmark", Path(__file__).with_name("benchmark-campaign-loading.py"))
benchmark = module_from_spec(spec)
spec.loader.exec_module(benchmark)


class EvidencePathTests(unittest.TestCase):
    def test_new_path_outside_campaign_is_allowed(self):
        with tempfile.TemporaryDirectory(prefix="loading-benchmark-test-") as tmp:
            root = Path(tmp)
            destination = root / "new-evidence"
            self.assertEqual(benchmark.safe_evidence_root(destination), destination.resolve())
            self.assertFalse(destination.exists())

    def test_reject_any_campaign_suffix_or_database_ancestor_even_through_symlink(self):
        with tempfile.TemporaryDirectory(prefix="loading-benchmark-test-") as tmp:
            root = Path(tmp)
            suffixed = root / "example.campaign"
            alternate = root / "package"
            suffixed.mkdir()
            alternate.mkdir()
            (alternate / "campaign.sqlite").touch()
            link = root / "link"
            link.symlink_to(alternate, target_is_directory=True)
            for parent in (suffixed, alternate, link):
                with self.assertRaises(ValueError):
                    benchmark.safe_evidence_root(parent / "new-evidence")
                self.assertFalse((parent / "new-evidence").exists())

    def test_phase_binary_change_fails_closed(self):
        with tempfile.TemporaryDirectory(prefix="loading-benchmark-test-") as tmp:
            binary = Path(tmp) / "synthetic-binary"
            binary.write_bytes(b"unchanged")
            expected = benchmark.binary_digest(binary)
            self.assertEqual(benchmark.unchanged_binary(binary, expected), expected)
            binary.write_bytes(b"changed")
            with self.assertRaises(RuntimeError):
                benchmark.unchanged_binary(binary, expected)


if __name__ == "__main__":
    unittest.main()
