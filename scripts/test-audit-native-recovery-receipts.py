#!/usr/bin/env python3
import importlib.util
import hashlib
import json
from pathlib import Path
import tempfile
import unittest

SPEC = importlib.util.spec_from_file_location("audit_receipts", Path(__file__).with_name("audit-native-recovery-receipts.py"))
AUDIT = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(AUDIT)


class ReceiptAudit(unittest.TestCase):
    def test_exact_fields_and_private_file(self):
        with tempfile.TemporaryDirectory() as tmp:
            case = Path(tmp) / "case"
            root = case / "state" / AUDIT.RECOVERY_ROOT
            root.mkdir(parents=True)
            path = root / "auto-test.campaign-recovery.json"
            fields = [["Private note", "α\nC"]]
            data = dict(campaign=dict(id="synthetic-id"), capturedRevision=7, draftFields=fields)
            encoded = json.dumps(data, ensure_ascii=False, separators=(",", ":")).encode()
            digest = hashlib.sha256(encoded).hexdigest()
            record = dict(integritySha256=digest, data=data)
            path.write_text(json.dumps(record, ensure_ascii=False, separators=(",", ":")))
            request = dict(expectedRevision=7, draftFields=fields)
            response = dict(capturedRevision=7, campaignId="synthetic-id",
                            draftFieldCount=1, draftFieldsSha256=AUDIT.canonical_digest(fields),
                            path=str(path), integritySha256=digest, bytes=path.stat().st_size)
            self.assertTrue(AUDIT.check_receipt(request, response, case))
            for invalid in [dict(response, capturedRevision=8),
                            dict(response, draftFieldCount=2),
                            dict(response, draftFieldsSha256="wrong"),
                            dict(response, path=str(case / "real.campaign" / path.name))]:
                with self.assertRaises(AssertionError):
                    AUDIT.check_receipt(request, invalid, case)
            # Same byte length, same receipt field, different private text:
            # the independent raw data digest must still reject it.
            path.write_bytes(path.read_bytes().replace(b"\\nC", b"\\nD"))
            with self.assertRaisesRegex(AssertionError, "stored data integrity"):
                AUDIT.check_receipt(request, response, case)

    def test_ack_only_is_not_full_evidence(self):
        with tempfile.TemporaryDirectory() as tmp:
            case = Path(tmp)
            rows = [dict(method=AUDIT.RECOVERY_METHOD, phase="sent", params=None),
                    dict(method=AUDIT.RECOVERY_METHOD, phase="ack", ok=True)]
            (case / "wire.jsonl").write_text("\n".join(map(json.dumps, rows)))
            result = AUDIT.audit_case(case)
            self.assertEqual(result["pairs"], 1)
            self.assertEqual(result["redactedReceipts"], 1)
            self.assertEqual(result["fullReceipts"], 0)
            self.assertFalse(result["failures"])
            (case / "truncated-wire.jsonl").write_text('{"method":')
            self.assertTrue(AUDIT.audit_case(case)["failures"])


if __name__ == "__main__":
    unittest.main()
