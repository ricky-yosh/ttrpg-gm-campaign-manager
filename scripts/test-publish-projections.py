"""Exercise the publisher with in-memory GitHub responses and no credentials."""

import copy
import importlib.util
import io
import json
from pathlib import Path
import unittest
import zipfile

spec = importlib.util.spec_from_file_location(
    "publisher", Path(__file__).with_name("publish-projections.py")
)
publisher = importlib.util.module_from_spec(spec)
spec.loader.exec_module(publisher)

HEAD = "e62cbe9734274e59696c2d86786d9dbc413c1bcf"
BASE = "17995e6d8baf28583692e3614cc8d37dfb2d7cb8"
MERGE = "b" * 40
RUN_ID = 49177201057
ARTIFACT_ID = 16702363683
REPO = {"id": publisher.REPO_ID}
TIME = "2026-12-13T23:12:10+00:00"
PR = {
    "number": 8,
    "id": 5811109985,
    "head": {"repo": REPO, "ref": "ryoshioka/cleanup", "sha": HEAD},
    "base": {"repo": REPO, "ref": "main", "sha": BASE},
}


class FakeGitHub:
    def __init__(self):
        self.run = copy.deepcopy({
            "id": RUN_ID, "repository": REPO, "head_repository": REPO,
            "event": "pull_request", "status": "completed", "conclusion": "success",
            "path": publisher.PRODUCER, "head_branch": PR["head"]["ref"], "head_sha": HEAD,
            "run_attempt": 1, "run_number": 3, "run_started_at": TIME, "pull_requests": [PR],
        })
        self.event = {"repository": REPO, "action": "completed", "workflow_run": copy.deepcopy(self.run)}
        self.pr = copy.deepcopy(dict(PR, state="open"))
        self.artifact = {
            "name": publisher.ARTIFACT, "id": ARTIFACT_ID, "expired": False,
            "size_in_bytes": 1975016, "created_at": TIME, "expires_at": "2026-12-27T23:12:10Z",
            "workflow_run": {
                "id": RUN_ID, "head_sha": HEAD, "head_branch": PR["head"]["ref"],
                "repository_id": publisher.REPO_ID, "head_repository_id": publisher.REPO_ID,
            },
        }
        self.artifacts = [self.artifact]
        self.producer = {"type": "file", "sha": "a" * 40}
        self.head_producer = self.producer.copy()
        self.document = {
            "format": "projections.comparison", "version": 0,
            "before": {"projection": {"id": "journey-contracts"},
                       "provenance": {"revision": {"commit": MERGE}}},
            "after": {
                "projection": {"id": "journey-contracts"},
                "provenance": {"revision": {"commit": HEAD}},
            },
            "comparison": {"protocolVersion": 0, "changes": []},
        }
        self.threads = []
        self.writes = []
        self.advance_after_listing = False

    def json(self, path, method="GET", payload=None):
        if method != "GET":
            self.writes.append((method, path, payload))
            return {}
        return {
            f"/actions/runs/{RUN_ID}": self.run,
            f"/actions/runs/{RUN_ID}/artifacts?name={publisher.ARTIFACT}&per_page=2": {
                "total_count": len(self.artifacts), "artifacts": self.artifacts,
            },
            "/pulls/8": self.pr,
            f"/compare/{BASE}...{HEAD}?per_page=1": {"merge_base_commit": {"sha": MERGE}},
            f"/contents/{publisher.PRODUCER}?ref={BASE}": self.producer,
            f"/contents/{publisher.PRODUCER}?ref={HEAD}": self.head_producer,
        }[path]

    def comments(self, path):
        if self.advance_after_listing:
            self.pr["head"]["sha"] = "f" * 40
        return iter(self.threads)

    def archive(self, artifact_id):
        assert artifact_id == self.artifact["id"]
        data = io.BytesIO()
        with zipfile.ZipFile(data, "w") as archive:
            archive.writestr("journey-contracts.html", "<p>Untrusted HTML</p>")
            archive.writestr(publisher.REPORT, json.dumps(self.document))
        return data.getvalue()


class TestPublisher(unittest.TestCase):
    def setUp(self):
        self.api = FakeGitHub()

    def publish(self):
        return publisher.publish(self.api, self.api.event)

    def test_create_zero_changes_and_ignore_human_marker(self):
        self.api.threads = [{"id": 3, "user": {"login": "person"}, "body": publisher.MARKER}]
        self.assertEqual(self.publish(), "created")
        [(method, path, payload)] = self.api.writes
        self.assertEqual((method, path), ("POST", "/issues/8/comments"))
        self.assertIn("No journey contract changes.", payload["body"])
        self.assertIn("J3 counts once", payload["body"])
        self.assertIn("diagnostics", payload["body"])
        self.assertIn("up to 14 days", payload["body"])
        self.assertNotIn("Open interactive report", payload["body"])
        self.assertIn(f"/actions/runs/{RUN_ID}/artifacts/{ARTIFACT_ID}", payload["body"])

    def test_reject_wrong_merge_base_and_keep_previous_comment(self):
        self.api.document["before"]["provenance"]["revision"]["commit"] = BASE
        with self.assertRaisesRegex(publisher.Skip, "wrong merge base"):
            self.publish()
        self.assertFalse(self.api.writes)

    def test_same_run_cannot_overwrite_a_newer_attempt(self):
        body = publisher.comment_body(dict.fromkeys(publisher.KINDS, 0), RUN_ID, ARTIFACT_ID, 3, 2)
        self.api.threads = [dict(id=42, user=publisher.BOT, body=body)]
        with self.assertRaisesRegex(publisher.Skip, "newer"):
            self.publish()
        self.assertFalse(self.api.writes)

    def test_update_only_bot_comment_with_counts(self):
        self.api.threads = [{"id": 91, "user": publisher.BOT, "body": publisher.MARKER + "\nold"}]
        self.api.document["comparison"]["changes"] = [
            {"id": "J2", "status": "added"},
            {"id": "J2-L.1", "status": "modified", "summary": "@example"},
            {"id": "J3", "status": "removed"},
        ]
        self.assertEqual(self.publish(), "updated")
        [(method, path, payload)] = self.api.writes
        self.assertEqual((method, path), ("PATCH", "/issues/comments/91"))
        self.assertIn("Added **1** · Modified **1** · Removed **1**", payload["body"])
        self.assertNotIn("@example", payload["body"])
        self.api.threads[0]["body"] = payload["body"]
        self.assertEqual(self.publish(), "unchanged")
        self.assertEqual(len(self.api.writes), 1)

    def test_fail_closed(self):
        for case in ("missing", "duplicate", "expired", "older attempt", "stale", "late stale",
                     "fork", "ambiguous PR", "skipped run", "wrong artifact head", "malformed",
                     "changed producer", "newer comment", "duplicate comments"):
            with self.subTest(case=case):
                self.api = FakeGitHub()
                if case == "missing":
                    self.api.artifacts = []
                elif case == "duplicate":
                    self.api.artifacts *= 2
                elif case == "expired":
                    self.api.artifact["expired"] = True
                elif case == "older attempt":
                    self.api.run["run_started_at"] = "2026-12-14T00:00:00+00:00"
                elif case == "stale":
                    self.api.pr["head"]["sha"] = "f" * 40
                elif case == "late stale":
                    self.api.advance_after_listing = True
                elif case == "fork":
                    self.api.event["workflow_run"]["head_repository"] = {"id": 2}
                elif case == "ambiguous PR":
                    self.api.event["workflow_run"]["pull_requests"] *= 2
                elif case == "skipped run":
                    self.api.event["workflow_run"]["conclusion"] = "skipped"
                elif case == "wrong artifact head":
                    self.api.artifact["workflow_run"]["head_sha"] = "f" * 40
                elif case == "malformed":
                    self.api.document["comparison"]["changes"] = [{"id": "J1", "status": "unknown"}]
                elif case == "changed producer":
                    self.api.head_producer["sha"] = "b" * 40
                elif case == "newer comment":
                    self.api.threads = [{
                        "id": 91, "user": publisher.BOT,
                        "body": publisher.MARKER + "\n<!-- projections-run-number: 4 -->",
                    }]
                else:
                    self.api.threads = [
                        {"id": item, "user": publisher.BOT, "body": publisher.MARKER}
                        for item in (1, 2)
                    ]
                with self.assertRaises(publisher.Skip):
                    self.publish()
                self.assertEqual(self.api.writes, [])


if __name__ == "__main__":
    unittest.main(verbosity=2)
