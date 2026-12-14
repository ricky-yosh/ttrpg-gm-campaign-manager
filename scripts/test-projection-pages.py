"""Offline Pages pilot tests."""
import base64
import hashlib
import importlib.util
import json
import os
import tempfile
import unittest
from copy import deepcopy
from datetime import datetime, timezone
from pathlib import Path
from unittest.mock import patch

import projection_pages as pages
import projection_view as view

HEAD = "a" * 40
BASE = "b" * 40
UNCHANGED = "unchanged public journey"


def entity(text):
    return {"checks": [text], "matrix": []}


def report():
    old = {"J1": entity("old"), "J2": entity(UNCHANGED)}
    new = {"J1": entity("<script>alert(1)</script>"), "J2": entity(UNCHANGED)}
    doc = {"comparison": {"changes": [{"id": "J1", "status": "modified", "before": ["J1"], "after": ["J1"], "collection": "entities", "correspondence": "exact"}]}}
    for key, data, sha in (("before", old, BASE), ("after", new, HEAD)):
        doc[key] = {"provenance": {"revision": {"commit": sha}},
                    "extraction": {"entities": [{"id": i, "kind": "journey-contract", "label": i, "evidence": [], "data": deepcopy(v)}
                                                for i, v in data.items()]}}
    return doc, BASE, old, new


class Viewer(unittest.TestCase):
    def test_public_graph_includes_unchanged_entries_and_no_submitted_metadata(self):
        doc, base, old, new = report()
        doc["extra"] = "raw-artifact"
        doc["before"]["extraction"]["entities"][1].update(
            label="forged", evidence=[{"source": "private/path"}])
        self.assertEqual(list(view.verify(doc, base, old, new)), ["J1"])
        graph = view.saved_extraction(base, old)["extraction"]
        self.assertEqual(graph["relationships"], [])
        self.assertEqual(graph["entities"], [
            dict(id=key, label=key, kind="journey-contract", data=old[key]) for key in ("J1", "J2")])
        self.assertIn(UNCHANGED, str(graph))

    def test_every_entry_is_validated_even_if_unchanged(self):
        for bad in (dict(entity("text"), extra="no"), entity("x" * 8193), entity("bad\ntext"),
                    dict(checks=["step"], matrix=[dict(requirement="r", decision="d",
                                                       execution="e", verification="no")])):
            with self.subTest(data=list(bad)), self.assertRaises(ValueError):
                view.saved_extraction(BASE, {"J1": entity("ok"), "J2": bad})

    def test_renderer_must_match_the_zip_producer_pin(self):
        workflow = (view.ROOT / ".github/workflows/projections.yml").read_text()
        self.assertIn(view.BINARY_SHA256, workflow)
        with patch.dict(os.environ, GM_PROJECTIONS_BIN=__file__), patch.object(view.subprocess, "run") as run:
            with self.assertRaises(ValueError):
                view.render(BASE, HEAD, *report()[2:])
            run.assert_not_called()

    @unittest.skipUnless(os.environ.get("GM_PROJECTIONS_BIN"), "set GM_PROJECTIONS_BIN for v0.5.0 export")
    def test_upstream_viewer_embeds_both_complete_approved_snapshots(self):
        _, _, old, new = report()
        new["J2"]["matrix"] = [dict(requirement="Map", decision="[Follow](follow.md)", execution="Blocked")]
        old["J2"] = deepcopy(new["J2"])
        for before, after in ((old, new), (new, new), (old, {"J3": entity("new")})):
            html = view.render(BASE, HEAD, before, after)
            doc = view.embedded_document(html)
            self.assertEqual(doc["before"], view.saved_extraction(BASE, before))
            self.assertEqual(doc["after"], view.saved_extraction(HEAD, after))
            self.assertIn(UNCHANGED, str(doc))
            self.assertNotIn(b"<script>alert(1)", html)
            self.assertEqual(set(doc), {"format", "version", "before", "after", "comparison",
                                        "comparator", "attribution", "notices"})
            self.assertEqual(doc["notices"], [
                f"Compared saved extractions: before is before.json (extracted from commit {BASE[:12]}), "
                f"after is after.json (extracted from commit {HEAD[:12]})."])
            self.assertEqual(doc["attribution"], dict(differences=[], status="same", unrecorded=[]))
            with self.assertRaises(ValueError):
                view.embedded_document(html + b"<script>changed</script>")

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


class OriginalIndex(unittest.TestCase):
    """Two published reports, with a staged update to the second, as in the pilot."""
    steps = {BASE: "Original", HEAD: "First PR", "c" * 40: "Older second PR", "d" * 40: "New second PR"}

    def setUp(self):
        def pointer(n, sha, order):
            # The live digest covers the delta alone, with default JSON whitespace.
            change = {"J3": {"before": entity(self.steps[BASE]), "after": entity(self.steps[sha])}}
            digest = hashlib.sha256(json.dumps(change, sort_keys=True).encode()).hexdigest()
            return dict(pr=n, base=BASE, head=sha, order=[order, 1], run=100 + order,
                        artifact=200 + order, digest=digest, counts=dict(added=0, removed=0, modified=1))

        self.active = {"11": pointer(11, HEAD, 7), "12": pointer(12, "c" * 40, 6)}
        self.pending = dict(run=300, attempt=1, removed=[], changed="12",
                            records={"11": self.active["11"], "12": pointer(12, "d" * 40, 8)})
        self.success = True
        self.closed = False

    def json(self, path):
        if path == f"{pages.FILE}?ref={pages.BRANCH}":
            data = json.dumps(dict(active=self.active, pending=self.pending)).encode()
            return dict(type="file", sha=HEAD, content=base64.b64encode(data))
        outcome = "success" if self.success else "failure"
        if path == "/actions/runs/300/attempts/1":
            return dict(status="completed", id=300, run_attempt=1, repository=fixtures.REPO,
                        path=".github/workflows/projections-comment.yml", head_branch="main",
                        event="workflow_run", conclusion=outcome)
        if path == "/actions/runs/300/attempts/1/jobs?per_page=100":
            return dict(total_count=2, jobs=[dict(name=pages.DEPLOY_JOB, conclusion=outcome),
                                            dict(name=pages.COMMENT_JOB, conclusion=outcome)])
        if path in ("/pulls/11", "/pulls/12"):
            n = int(path.rsplit("/", 1)[1])
            return dict(number=n, id=n, base=dict(repo=fixtures.REPO), closed_at="2026-11-14T00:00:00Z",
                        state="closed" if n == 11 and self.closed else "open")
        source, sha = path.split("?ref=")
        # Only these two files may be requested. Put sentinels in excluded text.
        body = {
            "/contents/docs/architecture/journeys.md":
                f"# OMIT title\nOMIT setup\n- **J1.1** {UNCHANGED}\n## J3 OMIT heading\n1. {self.steps[sha]}\n",
            "/contents/docs/architecture/matrix.md":
                "| Visible | [Map](map.md) | [J1.1](journeys.md#j1) OMIT | Blocked |\n"
                "| OMIT | unrelated | [other](other.md) | OMIT |\n",
        }[source].encode()
        return dict(type="file", encoding="base64", size=len(body), content=base64.b64encode(body))

    def test_previous_attempt_decides_which_original_pointers_survive(self):
        _, state = pages.read_state(self)
        self.assertEqual(pages.deployed(self, state), self.pending["records"])
        self.success = False
        self.assertEqual(pages.deployed(self, state), self.active)

    @unittest.skipUnless(os.environ.get("GM_PROJECTIONS_BIN"), "set GM_PROJECTIONS_BIN for v0.5.0 export")
    def test_real_exports_from_original_pointers_preserve_scope_and_other_pages(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            _, state = pages.read_state(self)
            records = pages.deployed(self, state)

            def page(stage, number):
                return root / stage / "projections" / f"pr-{number}" / "index.html"

            self.assertEqual(pages.assemble(self, state["active"], NOW, root / "old"), [])
            self.assertEqual(pages.assemble(self, records, NOW, root / "new"), [])
            self.assertEqual(page("old", 11).read_bytes(), page("new", 11).read_bytes())
            self.assertNotEqual(page("old", 12).read_bytes(), page("new", 12).read_bytes())
            for n, record in records.items():
                doc = view.embedded_document(page("new", n).read_bytes())
                self.assertNotIn("OMIT", str(doc))
                for side, sha in (("before", BASE), ("after", record["head"])):
                    entries = doc[side]["extraction"]["entities"]
                    self.assertEqual([e["id"] for e in entries], ["J1.1", "J3"])
                    self.assertEqual(entries[0]["data"], dict(checks=[UNCHANGED], matrix=[
                        dict(requirement="Visible", decision="[Map](map.md)", execution="Blocked")]))
                    self.assertEqual(entries[1]["data"], entity(self.steps[sha]))
            self.closed = True
            self.assertEqual(pages.assemble(self, records, NOW, root / "expired"), ["11"])
            self.assertFalse(page("expired", 11).exists())
            self.assertEqual(page("new", 12).read_bytes(), page("expired", 12).read_bytes())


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
        # The renderer integration test uses the actual binary. Keep lifecycle tests offline.
        renderer = patch.object(view, "render", side_effect=lambda *args: view.canonical(args))
        renderer.start()
        self.addCleanup(renderer.stop)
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
        pages.sync_comment(self.api, "8", records["8"], False)
        body = self.api.writes[-1][2]["body"]
        self.assertIn("Open interactive report", body)
        self.api.threads = [dict(id=23, user=pages.bot.BOT, body=body)]
        pages.sync_comment(self.api, "8", records["8"], True)
        body = self.api.writes[-1][2]["body"]
        self.assertIn("expired", body)
        self.assertNotIn("Open interactive", body)
        self.assertIn("Modified **1**", body)
        self.assertIn("/artifacts/", body)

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

    def test_bad_viewer_does_not_stage_a_new_index(self):
        self.stage(1)
        previous = deepcopy(self.state)
        self.api.run["run_number"] += 1
        with patch.object(view, "render", side_effect=ValueError("unexpected viewer")):
            with self.assertRaisesRegex(ValueError, "unexpected viewer"):
                self.stage(2)
        self.assertEqual(self.state, previous)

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
        self.assertNotIn(UNCHANGED, str(self.state))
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
