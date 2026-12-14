"""Offline Pages pilot tests."""
import base64
import hashlib
import importlib.util
import json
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
        self.comments_ok = True
        self.prior = {}
        self.second = deepcopy(self.api.pr)
        self.second.update(id=99, number=9)
        self.second["head"].update(sha=HEAD, ref="gm/other-pr")
        self.another = dict(self.new, J1=entity("independent second change"))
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
            if path == f"/contents/{pages.bot.PRODUCER}?ref={HEAD}":
                return self.api.head_producer
            if "/jobs?" in path:
                return dict(total_count=2, jobs=[
                    dict(name=pages.DEPLOY_JOB, conclusion="success" if self.success else "failure"),
                    dict(name=pages.COMMENT_JOB, conclusion=(
                        "skipped" if not self.success else "success" if self.comments_ok else "failure"))])
            if "/attempts/" in path:
                run, attempt = path.split("/")[3::2]
                return {**dict(status="completed", id=int(run), run_attempt=int(attempt),
                               repository=fixtures.REPO, path=pages.PUBLISHER,
                               head_branch="main", event="workflow_run",
                               conclusion="success" if self.success and self.comments_ok else "failure"), **self.prior}
            return original(path, method, payload)

        self.api.json = json_api
        snapshots = patch.object(view, "snapshot", side_effect=lambda api, sha: {
            BASE: self.old, fixtures.HEAD: self.new, HEAD: self.another,
        }[sha])
        # The renderer integration test uses the actual binary. Keep lifecycle tests offline.
        renderer = patch.object(view, "render", side_effect=lambda *args: view.canonical(args))
        renderer.start()
        self.addCleanup(renderer.stop)
        snapshots.start()
        self.addCleanup(snapshots.stop)
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)

    def stage(self, i, event=None, now=NOW):
        return pages.stage(self.api, self.api.event if event is None else event, now, self.root / str(i), i, 1)

    def stage_second(self, i):
        """Send a separate eligible producer event, with a different head, artifact and content."""
        run = deepcopy(self.api.run)
        run.update(id=fixtures.RUN_ID + 1, head_sha=HEAD, head_branch=self.second["head"]["ref"],
                   run_number=4, pull_requests=[self.second])
        artifact = deepcopy(self.api.artifact)
        artifact["id"] += 1
        artifact["workflow_run"].update(head_sha=HEAD, head_branch=run["head_branch"], id=run["id"])
        document = deepcopy(self.api.document)
        document["after"]["provenance"]["revision"]["commit"] = HEAD
        document["after"]["extraction"]["entities"][0]["data"] = self.another["J1"]
        query = self.api.json

        def second(path, *args):
            prefix = f"/actions/runs/{run['id']}"
            if path == prefix:
                return run
            if path == f"{prefix}/artifacts?name={pages.bot.ARTIFACT}&per_page=2":
                return {"artifacts": [artifact], "total_count": 1}
            return query(path, *args)

        with patch.object(self.api, "json", side_effect=second), \
                patch.object(self.api, "document", document), patch.object(self.api, "artifact", artifact):
            self.stage(i, dict(self.api.event, workflow_run=run))
            pages.confirm(self.api, i, 1, NOW)

    def test_coexist_then_expire(self):
        self.stage(1)
        self.stage_second(2)
        records = self.state["pending"]["records"]
        self.api.pr.update(state="closed", closed_at=NOW.isoformat(), merged_at=NOW.isoformat())
        cutoff = NOW + timedelta(days=30)
        self.stage(3, {}, cutoff - timedelta(seconds=1))

        def page(i, n):
            return self.root / str(i) / "projections" / f"pr-{n}" / "index.html"
        self.assertEqual(page(1, 8).read_bytes(), page(2, 8).read_bytes())
        self.assertIn("independent second change", page(2, 9).read_text())
        self.assertNotIn("independent second change", page(2, 8).read_text())
        self.assertTrue(page(3, 8).is_file())
        self.stage(4, {}, cutoff)
        self.assertFalse(page(4, 8).exists())
        self.assertEqual(page(2, 9).read_bytes(), page(4, 9).read_bytes())
        pages.sync_comment(self.api, "8", records["8"], False, NOW)
        body = self.api.writes[-1][2]["body"]
        self.assertIn("Open interactive report", body)
        self.api.threads = [dict(id=23, user=pages.bot.BOT, body=body)]
        pages.sync_comment(self.api, "8", records["8"], True, cutoff)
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
        self.api.run["run_number"] -= 1
        with self.assertRaises(pages.bot.Skip):
            self.stage(3)
        self.api.run["run_number"] += 2
        self.api.document["comparison"]["changes"].clear()
        with self.assertRaises(ValueError):
            self.stage(4)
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

    def test_failed_comment_does_not_block_other_pr_or_restore_pruned_report(self):
        self.stage(1)
        self.stage_second(2)
        self.api.pr.update(state="closed", closed_at=NOW.isoformat())
        cutoff = NOW + timedelta(days=30)
        self.stage(3, {}, cutoff)
        pending = self.state["pending"]
        before = dict(id=23, user=pages.bot.BOT, body=pages.bot.MARKER)

        def thread(path):
            if path == "/issues/8/comments":
                return [before, dict(before, id=24)]  # ambiguous, do not choose either
            return []

        with patch.object(self.api, "comments", side_effect=thread):
            with self.assertRaisesRegex(ValueError, "PRs 8"):
                pages.sync_comments(self.api, pending, cutoff)
        self.assertEqual([w[:2] for w in self.api.writes], [("POST", "/issues/9/comments")])
        self.assertIn("/projections/pr-9/", self.api.writes[0][2]["body"])

        # Removal succeeded. Reopening before the next sweep cannot undo it.
        self.comments_ok = False
        self.api.pr.update(state="open", closed_at=None)
        self.stage(4, {}, cutoff)
        self.assertFalse((self.root / "4/projections/pr-8").exists())
        self.assertTrue((self.root / "4/projections/pr-9/index.html").exists())
        pending = pages.confirm(self.api, 4, 1, cutoff)
        self.assertEqual(pending["removed"], ["8"])
        # Retry the entire sync. The successful PR already has its updated comment.
        other = dict(id=25, user=pages.bot.BOT, body=self.api.writes[0][2]["body"])
        threads = {"/issues/8/comments": [before], "/issues/9/comments": [other]}
        with patch.object(self.api, "comments", side_effect=threads.__getitem__):
            pages.sync_comments(self.api, pending, cutoff)
        self.assertEqual(len(self.api.writes), 2)
        self.assertEqual(self.api.writes[-1][:2], ("PATCH", "/issues/comments/23"))
        expired = self.api.writes[-1][2]["body"]
        self.assertIn("Interactive report expired.", expired)
        self.assertIn("Modified **1**", expired)
        self.comments_ok = True
        self.stage(5, {}, cutoff)
        self.assertEqual(set(self.state["active"]), {"9"})
        self.assertEqual(self.state["pending"]["removed"], [])

    def test_reopen_during_removal_and_broken_retained_input_block_deploy(self):
        self.stage(1)
        self.stage_second(2)
        self.api.pr.update(state="closed", closed_at=NOW.isoformat())
        cutoff = NOW + timedelta(days=30)
        self.stage(3, {}, cutoff)
        self.api.pr.update(state="open", closed_at=None)
        with self.assertRaises(ValueError):
            pages.confirm(self.api, 3, 1, cutoff)
        self.success = False
        previous = deepcopy(self.state)
        self.another["J1"] = entity("inconsistent with retained digest")
        with self.assertRaises(ValueError):
            self.stage(4, {}, cutoff)
        self.assertEqual(self.state, previous)
        self.assertEqual(set(pages.deployed(self.api, self.state)), {"8", "9"})

    def test_reopened_before_expiry(self):
        self.stage(1)
        self.api.pr.update(state="closed", closed_at="2026-11-14T00:00:01Z")
        self.stage(2, {})
        self.api.pr.update(state="open", closed_at=None)
        self.stage(3, {})
        self.assertEqual(self.state["pending"]["removed"], [])
        self.assertTrue((self.root / "3/projections/pr-8/index.html").is_file())

    def test_custom_route_cannot_be_overwritten(self):
        site = dict(build_type="workflow", html_url=pages.URL.removesuffix("projections"))
        with patch.object(self.api, "json", return_value=site):
            pages.require_site(self.api)
        for change in (dict(html_url="https://example.com/"), dict(html_url="https://ricky-yosh.github.io/"),
                       dict(cname="example.com"), dict(build_type="legacy")):
            with patch.object(self.api, "json", return_value={**site, **change}):
                with self.assertRaises(ValueError):
                    pages.require_site(self.api)

    def test_history_must_belong_to_the_completed_publisher_attempt(self):
        self.stage(1)
        previous = deepcopy(self.state)
        for change in (dict(path=pages.bot.PRODUCER), dict(status="in_progress"),
                       dict(id=77), dict(run_attempt=2), dict(repository={"id": 7}),
                       dict(head_branch="unrelated"), dict(event="pull_request")):
            self.prior = change
            with self.subTest(change=change), self.assertRaises(ValueError):
                self.stage(2, {})
            self.assertEqual(self.state, previous)

    def test_incomplete_or_non_metadata_plan_cannot_reach_contents_write(self):
        self.stage(1)
        self.stage_second(2)
        def encode(obj):
            return base64.b64encode(pages.json.dumps(obj).encode()).decode()

        for invalid in ("active", "pending", "unknown", "dropped", "removed", "changed", "stale"):
            data = deepcopy(self.state)
            pending = data["pending"]
            if invalid == "active":
                data["active"]["8"]["extra"] = "not a pointer"
            elif invalid == "pending":
                pending["extra"] = "not a pointer"
            elif invalid == "unknown":
                pending["removed"] = ["10"]
            elif invalid == "dropped":
                del pending["records"]["8"]
            elif invalid == "removed":
                pending["removed"] = ["9"]
            elif invalid == "changed":
                pending["records"]["8"]["artifact"] += 1
            else:
                data["active"]["9"] = pending["records"]["9"]
            plan = encode(dict(branch=pages.BRANCH, sha=HEAD, message="ignored", content=encode(data)))
            with self.subTest(invalid=invalid), patch.object(self.api, "json") as request:
                with self.assertRaises(ValueError):
                    pages.store(self.api, plan, 2, 1)
                request.assert_not_called()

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
        for patch_env in ({}, {"GM_PAGES": "PILOT-V1"}, {"GM_PAGES": "true"},
                          {"GM_PAGES": "pilot-v1", "GITHUB_REPOSITORY": "other/repo"},
                          {"GM_PAGES": "pilot-v1", "GITHUB_REF": "refs/pull/10/merge"},
                          {"GM_PAGES": "pilot-v1", "GITHUB_EVENT_NAME": "pull_request"}):
            with patch.dict(os.environ, {**env, **patch_env}, clear=True):
                with self.assertRaises(ValueError):
                    pages.main()

    def test_wrong_event_identity_stops_before_client_creation(self):
        event = self.root / "event.json"
        env = dict(GITHUB_REF="refs/heads/main", GITHUB_REPOSITORY=pages.bot.REPO,
                   GM_PAGES="pilot-v1", GITHUB_EVENT_NAME="schedule", GITHUB_EVENT_PATH=str(event))
        repo = dict(id=pages.bot.REPO_ID, default_branch="main")
        for body in (dict(repository=dict(repo, id=42)), dict(repository=dict(repo, default_branch="other")),
                     dict(repository=repo, workflow_run={})):
            event.write_text(pages.json.dumps(body))
            with patch.dict(os.environ, env, clear=True), patch.object(pages.bot, "GitHub") as client:
                with self.assertRaises(ValueError):
                    pages.main()
                client.assert_not_called()

    def test_failed_replacement_keeps_previous_report(self):
        self.stage(1)
        previous = self.state["pending"]["records"]
        self.api.run["run_number"] += 1
        self.api.event["workflow_run"]["run_number"] += 1
        self.stage(2)
        self.success = False
        self.assertEqual(pages.deployed(self.api, self.state), previous)

        # Rerunning all jobs builds a new plan for the same candidate and a new attempt.
        retry = self.root / "2-retry"
        self.assertTrue(pages.stage(self.api, self.api.event, NOW, retry, 2, 2))
        self.assertEqual(self.state["active"], previous)
        self.assertTrue((retry / "projections/pr-8/index.html").is_file())
        with self.assertRaises(ValueError):
            pages.confirm(self.api, 2, 1, NOW)
        pending = pages.confirm(self.api, 2, 2, NOW)
        self.success = True
        pages.sync_comments(self.api, pending, NOW)
        self.assertEqual(len(self.api.writes), 1)
        self.stage(3, {})
        self.assertEqual(self.state["active"]["8"]["order"], [4, 1])

    def test_failed_deployment_does_not_promote(self):
        self.stage(1)
        self.success = False
        self.assertEqual(pages.deployed(self.api, self.state), {})


if __name__ == "__main__":
    unittest.main()
