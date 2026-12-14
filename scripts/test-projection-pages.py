"""Offline Pages pilot tests."""
import unittest
from copy import deepcopy
import projection_view as view

HEAD = "a" * 40
BASE = "b" * 40
SECRET = "unchanged-private-marker"


def entity(text):
    return {"checks": [text], "matrix": []}


def report():
    old = {"J1": entity("old"), "J2": entity(SECRET)}
    new = {"J1": entity("<script>alert(1)</script>"), "J2": entity(SECRET)}
    doc = {"comparison": {"changes": [{"id": "J1", "status": "modified", "before": ["J1"], "after": ["J1"], "collection": "entities", "correspondence": "exact"}]}}
    for key, data, sha in (("before", old, BASE), ("after", new, HEAD)):
        doc[key] = {"provenance": {"revision": {"commit": sha}},
                    "extraction": {"entities": [{"id": i, "kind": "journey-contract", "label": i, "evidence": [], "data": deepcopy(v)}
                                                for i, v in data.items()]}}
    return doc, BASE, old, new


class Viewer(unittest.TestCase):
    def test_only_approved_changes(self):
        args = report()
        args[0]["extra"] = "raw-artifact"
        html = view.render(10, HEAD, view.verify(*args))
        for value in (SECRET, "raw-artifact", "<script>", "J2"):
            self.assertNotIn(value, html)
        self.assertIn("&lt;script&gt;", html)
        self.assertIn("Modified (1)", html)
        self.assertIn("No journey", view.render(10, HEAD, {}))

    def test_reject_untrusted_data(self):
        for action in ("unchanged", "count", "base"):
            args = report()
            doc = args[0]
            if action == "unchanged":
                doc["before"]["extraction"]["entities"][1]["data"]["checks"] = ["forged"]
            elif action == "count":
                doc["comparison"]["changes"].clear()
            else:
                doc["before"]["provenance"]["revision"]["commit"] = HEAD
            with self.assertRaises(ValueError):
                view.verify(*args)


if __name__ == "__main__":
    unittest.main()
