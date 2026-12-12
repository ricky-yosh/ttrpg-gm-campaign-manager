"""Unit-level regression checks for distinct compact wire/full-readback receipts."""
import copy
import io
import json
import unittest
from types import SimpleNamespace

from compact_evidence import capture_full_readback, exact_result, projected_overview


class CompactEvidenceTests(unittest.TestCase):
    def setUp(self):
        self.full = {
            "revision": 3, "dirty": False, "path": "/synthetic.campaign",
            "campaign": {
                "id": "campaign", "name": "Synthetic", "statblockFieldSet": {"id":"dnd-5.5e","version":1},
                "npcs": [{"id":"npc","name":"GM guide","notes":[{"type":"img","url":"data:image/png;base64,x"}],"presentation":{}}],
                "recordLifecycle": {"archived": [{"kind":"map","id":"map"}]},
                "locations": [], "factions": [], "sessions": [], "threads": [], "items": [],
                "maps": [{"id":"map","name":"GM map","image":{"type":"img","url":"data:image/png;base64,y"},
                          "locationIds":[],"pins":[]}],
                "creatureDefinitions": [], "creatureInstances": [],
            }
        }
        self.compact = projected_overview(self.full)
        self.request = {"jsonrpc":"2.0", "id":5, "method":"campaign.save", "params":{"responseView":"overview"}}
        self.receipt = {"jsonrpc":"2.0", "id":5, "result":self.compact}

    def fake_child(self, full):
        response = {"jsonrpc":"2.0","id":"verifier-full-readback-5","result":full}
        return SimpleNamespace(stdin=io.StringIO(), stdout=io.StringIO(json.dumps(response)+"\n"))

    def test_capture_preserves_original_result_and_distinct_read_only_query(self):
        child = self.fake_child(self.full)
        extra = capture_full_readback(child, self.request, self.receipt, ("campaign.save",))
        query = json.loads(child.stdin.getvalue())
        self.assertEqual(query, extra["fullReadback"]["request"])
        self.assertEqual(query["method"], "campaign.inspect")
        self.assertEqual(query["params"], {})
        self.assertEqual(self.receipt["result"], self.compact)
        self.assertNotIn("image", self.compact["campaign"]["maps"][0])
        self.assertEqual(self.compact["campaign"]["npcs"], self.full["campaign"]["npcs"])
        wire_row = {"method":"campaign.save","phase":"ack","result":self.compact, **extra}
        self.assertEqual(exact_result(wire_row), self.full)
        self.assertEqual(exact_result({"result":self.full}), self.full)

    def test_scope_type_and_view_mismatch_fail_closed(self):
        for field, value in (("revision", 4), ("dirty", 0), ("path", "/elsewhere.campaign")):
            changed = dict(self.full, **{field:value})
            with self.assertRaises(AssertionError):
                capture_full_readback(self.fake_child(changed), self.request, self.receipt,
                                      ("campaign.save",))
        with self.assertRaises(AssertionError):
            capture_full_readback(self.fake_child(self.full), self.request,
                                  dict(self.receipt, result=self.full), ("campaign.save",))
        extra = capture_full_readback(self.fake_child(self.full), self.request, self.receipt, ("campaign.save",))
        broken = copy.deepcopy(extra)
        broken["fullReadback"]["nativeRequestId"] = 9
        with self.assertRaises(AssertionError):
            exact_result({"result":self.compact, **broken})

    def test_ordinary_and_unselected_requests_issue_no_extra_read(self):
        child = self.fake_child(self.full)
        self.assertEqual(capture_full_readback(child, self.request, self.receipt,
                                               ("campaign.open",)), {})
        req = dict(self.request, params={})
        self.assertEqual(capture_full_readback(child, req, dict(self.receipt,result=self.full),
                                               ("campaign.save",)), {})
        self.assertEqual(child.stdin.getvalue(), "")


if __name__ == "__main__":
    unittest.main()
