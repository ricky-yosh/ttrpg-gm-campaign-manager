"""Offline Pages pilot tests."""
import base64
import importlib.util
import os
import tempfile
import unittest
from copy import deepcopy
from datetime import datetime, timedelta, timezone
from pathlib import Path
from unittest.mock import patch

import projection_pages as pages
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


spec = importlib.util.spec_from_file_location("fixtures", Path(__file__).with_name("test-publish-projections.py"))
fixtures = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fixtures)
NOW = datetime(2026, 12, 14, tzinfo=timezone.utc)


class Lifecycle(unittest.TestCase):
    def setUp(self):
        self.api = fixtures.FakeGitHub()
        doc, _, self.old, self.new = report()
        for side in ("before", "after"):
            self.api.document[side].update(doc[side])
        self.api.document["after"]["provenance"]["revision"]["commit"] = fixtures.HEAD
        self.api.document["comparison"].update(doc["comparison"])
        self.state = {"active": {}, "pending": None}
        self.success = True
        self.second = dict(self.api.pr, id=99, number=9)
        original = self.api.json

        def json_api(path, method="GET", payload=None):
            if path.startswith(pages.FILE):
                if method == "PUT":
                    self.state = pages.json.loads(base64.b64decode(payload["content"]))
                    return
                return dict(type="file", sha=HEAD, content=base64.b64encode(pages.json.dumps(self.state).encode()))
            if path.startswith("/compare/"):
                return {"merge_base_commit": {"sha": BASE}}
            if path == "/pulls/9":
                return self.second
            if "/jobs?" in path:
                return dict(total_count=2, jobs=[
                    dict(name=pages.DEPLOY_JOB, conclusion="success" if self.success else "failure"),
                    dict(name=pages.COMMENT_JOB, conclusion="success" if self.success else "skipped")])
            if "/attempts/" in path:
                return dict(status="completed")
            return original(path, method, payload)

        self.api.json = json_api
        snapshots = patch.object(view, "snapshot", side_effect=lambda api, sha: self.old if sha == BASE else self.new)
        snapshots.start()
        self.addCleanup(snapshots.stop)
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)

    def stage(self, i, event=None):
        return pages.stage(self.api, self.api.event if event is None else event, NOW, self.root / str(i), i, 1)

    def test_coexist_then_expire(self):
        self.stage(1)
        records = self.state["pending"]["records"]
        records["9"] = dict(records["8"], pr=99)
        self.api.pr.update(state="closed", closed_at="2026-11-14T00:00:01Z")
        self.stage(2, {})
        def page(i, n):
            return self.root / str(i) / "projections" / f"pr-{n}" / "index.html"
        self.assertTrue(page(2, 8).is_file())
        self.api.pr["closed_at"] = "2026-11-14T00:00:00Z"
        self.stage(3, {})
        self.assertFalse(page(3, 8).exists())
        self.assertEqual(page(2, 9).read_bytes(), page(3, 9).read_bytes())
        pages.sync_comment(self.api, "8", records["8"], False, NOW)
        body = self.api.writes[-1][2]["body"]
        self.assertIn("Open interactive report", body)
        self.api.threads = [dict(id=23, user=pages.bot.BOT, body=body)]
        pages.sync_comment(self.api, "8", records["8"], True, NOW + timedelta(days=30))
        body = self.api.writes[-1][2]["body"]
        self.assertIn("Interactive report expired.", body)
        self.assertNotIn("Open interactive", body)
        self.assertIn("Modified **1**", body)
        self.assertNotIn("/artifacts/", body)
        self.assertIn("[Actions run]", body)

    def test_artifact_can_expire_while_stable_page_and_counts_remain(self):
        self.stage(1)
        record = self.state["pending"]["records"]["8"]
        expiry = datetime.fromisoformat(self.api.artifact["expires_at"].replace("Z", "+00:00"))
        pages.sync_comment(self.api, "8", record, False, expiry - timedelta(seconds=1))
        body = self.api.writes[-1][2]["body"]
        self.assertIn(f"/artifacts/{fixtures.ARTIFACT_ID}", body)
        self.api.threads = [dict(id=23, user=pages.bot.BOT, body=body)]
        pages.sync_comment(self.api, "8", record, False, expiry)
        method, path, payload = self.api.writes[-1]
        self.assertEqual((method, path), ("PATCH", "/issues/comments/23"))
        self.assertNotIn("/artifacts/", payload["body"])
        self.assertIn("artifact expired.", payload["body"])
        self.assertIn("Modified **1**", payload["body"])
        self.assertIn(f"[Open interactive report]({pages.URL}/pr-8/)", payload["body"])
        self.api.threads[0]["body"] = payload["body"]
        pages.sync_comment(self.api, "8", record, False, expiry)
        self.assertEqual(len(self.api.writes), 2)

    def test_newer_count_only_comment_survives_sync(self):
        self.stage(1)
        record = self.state["pending"]["records"]["8"]
        body = pages.bot.comment_body(record["counts"], record["run"], record["artifact"], 3, 2)
        self.api.threads = [dict(id=23, user=pages.bot.BOT, body=body)]
        pages.sync_comment(self.api, "8", record, False, NOW)
        self.assertFalse(self.api.writes)
        with self.assertRaises(pages.bot.Skip):
            pages.candidate(self.api, self.api.event, {})

    def test_original_index_without_artifact_expiry_can_still_be_swept(self):
        self.stage(1)
        del self.state["pending"]["records"]["8"]["expires"]
        self.assertTrue(self.stage(2, {}))
        record = self.state["active"]["8"]
        pages.sync_comment(self.api, "8", record, False, NOW)
        body = self.api.writes[-1][2]["body"]
        self.assertIn("up to 14 days", body)
        self.api.threads = [dict(id=23, user=pages.bot.BOT, body=body)]
        pages.sync_comment(self.api, "8", record, True, NOW + timedelta(days=30))
        self.assertNotIn("/artifacts/", self.api.writes[-1][2]["body"])

    def test_stale_and_rejected_keep_last_good(self):
        self.stage(1)
        previous = deepcopy(self.state)
        with self.assertRaises(pages.bot.Skip):
            self.stage(2)
        self.api.run["run_number"] += 1
        self.api.document["comparison"]["changes"].clear()
        with self.assertRaises(ValueError):
            self.stage(3)
        self.assertEqual(self.state, previous)
        self.api.run["run_number"] -= 1
        self.api.pr["head"]["sha"] = HEAD
        with self.assertRaises(pages.bot.Skip):
            pages.confirm(self.api, 1, 1, NOW)

    def test_final_expiry_deploys_empty_site_then_retires_pointer(self):
        self.stage(1)
        self.api.pr.update(state="closed", closed_at="2026-11-14T00:00:00Z")
        self.assertTrue(self.stage(2, {}))
        self.assertEqual(self.state["pending"]["removed"], ["8"])
        self.assertEqual([p.name for p in (self.root / "2").iterdir()], ["404.html"])
        self.assertFalse(self.stage(3, {}))
        self.assertEqual(self.state, {"active": {}, "pending": None})

    def test_new_attempt_wins_and_old_attempt_cannot_return(self):
        self.stage(1)
        self.api.run["run_attempt"] = 2
        self.api.event["workflow_run"]["run_attempt"] = 2
        self.stage(2)
        self.assertEqual(self.state["pending"]["records"]["8"]["order"], [3, 2])
        self.api.run["run_attempt"] = 1
        self.api.event["workflow_run"]["run_attempt"] = 1
        with self.assertRaises(pages.bot.Skip):
            self.stage(3)

    def test_reopened_before_expiry(self):
        self.stage(1)
        self.api.pr.update(state="closed", closed_at="2026-11-14T00:00:01Z")
        self.stage(2, {})
        self.api.pr.update(state="open", closed_at=None)
        self.stage(3, {})
        self.assertEqual(self.state["pending"]["removed"], [])
        self.assertTrue((self.root / "3/projections/pr-8/index.html").is_file())

    def test_custom_route_cannot_be_overwritten(self):
        for url in ("https://example.com/", "https://ricky-yosh.github.io/"):
            with patch.object(self.api, "json", return_value=dict(build_type="workflow", html_url=url)):
                with self.assertRaises(ValueError):
                    pages.require_site(self.api)

    def test_stage_and_guard_transfer_only_revision_pointers(self):
        planner = pages.Planner("offline")
        with patch.object(pages.bot.GitHub, "json", side_effect=self.api.json), \
                patch.object(planner, "comments", side_effect=self.api.comments), \
                patch.object(planner, "archive", side_effect=self.api.archive):
            self.assertTrue(pages.stage(planner, self.api.event, NOW, self.root / "out", 77, 1))
        self.assertIsNone(self.state["pending"])
        with self.assertRaises(ValueError):
            pages.store(self.api, planner.plan, 78, 1)
        pages.store(self.api, planner.plan, 77, 1)
        p = pages.confirm(self.api, 77, 1, NOW)
        self.assertEqual(p["changed"], "8")
        self.assertNotIn("alert", str(self.state))
        self.assertNotIn(SECRET, str(self.state))
        with self.assertRaises(ValueError):
            pages.confirm(self.api, 77, 2, NOW)

    def test_gate_fails_before_network(self):
        env = dict(GITHUB_REF="refs/heads/main", GITHUB_REPOSITORY=pages.bot.REPO,
                   GM_PAGES="", GITHUB_EVENT_NAME="schedule")
        for patch_env in ({}, {"GM_PAGES": "pilot-v1", "GITHUB_REF": "refs/pull/10/merge"},
                          {"GM_PAGES": "pilot-v1", "GITHUB_EVENT_NAME": "pull_request"}):
            with patch.dict(os.environ, {**env, **patch_env}, clear=True):
                with self.assertRaises(ValueError):
                    pages.main()

    def test_failed_replacement_keeps_previous_report(self):
        self.stage(1)
        previous = self.state["pending"]["records"]
        self.api.run["run_number"] += 1
        self.stage(2)
        self.success = False
        self.assertEqual(pages.deployed(self.api, self.state), previous)

    def test_failed_deployment_does_not_promote(self):
        self.stage(1)
        self.success = False
        self.assertEqual(pages.deployed(self.api, self.state), {})


if __name__ == "__main__":
    unittest.main()
