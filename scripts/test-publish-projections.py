"""Exercise the single publisher against synthetic Markdown and a strict, offline API."""

import base64
from copy import deepcopy
import importlib.util
import json
from pathlib import Path
import subprocess
import unittest
from unittest.mock import Mock, patch

import projection_github as bot
import projection_native as native


spec = importlib.util.spec_from_file_location("publisher", Path(__file__).with_name("publish-projections.py"))
publisher = importlib.util.module_from_spec(spec)
spec.loader.exec_module(publisher)

BASE, MERGE, HEAD = "a" * 40, "b" * 40, "c" * 40
ROUTE = "/pulls/8/artifacts"
NAME = publisher.NAME
JOURNEYS = """## J1 Sample
- **J1.1** Unchanged paper kite.
## J3 Sample
1. Show the synthetic {}.
"""
MATRIX = """| Synthetic clue | Staged | [J3](journeys.md#j3-sample) | Unverified |
| Paper kite | Local | [J1.1](journeys.md#j1-sample) | Unverified |
"""


class Fake:
    """Only the triggering run, immutable inputs, PR, comments and native API exist."""

    def __init__(self, head=HEAD, number=4, clue="lantern", *, attempt=1):
        repo = dict(id=bot.REPO_ID, full_name=bot.REPO, default_branch="main")
        self.pr = dict(id=5800, number=8, state="open", draft=True,
                       head=dict(repo=repo.copy(), ref="feature", sha=head),
                       base=dict(repo=repo.copy(), ref="main", sha=BASE))
        self.workflow = dict(id=31, path=bot.PRODUCER, state="active")
        self.run = dict(id=9000 + number, run_number=number, run_attempt=attempt, workflow_id=31,
                        repository=repo.copy(), head_repository=repo.copy(), event="pull_request",
                        path=bot.PRODUCER, head_branch="feature", head_sha=head,
                        pull_requests=[deepcopy(self.pr)], status="completed", conclusion="success")
        self.event = dict(repository=repo, action="completed", workflow_run=deepcopy(self.run))
        self.producer = dict(type="file", sha="1"*40)
        self.head_producer = self.producer.copy()
        self.items, self.threads, self.writes, self.listed = [], [], [], []
        self.after_put = None
        self.blobs = {}
        for commit, word in ((MERGE, "ribbon"), (head, clue)):
            for source, text in (("JOURNEYS", JOURNEYS.format(word)), ("MATRIX", MATRIX)):
                self.blobs[f"/contents/{native.view.extractor[source]}?ref={commit}"] = text.encode()
        self.saved = native.inputs(self, MERGE, head)
        self.key = native.approval(8, BASE, self.saved)
        self.env = dict(GITHUB_REPOSITORY=bot.REPO, GITHUB_REF="refs/heads/main",
                        GITHUB_SHA=BASE, GITHUB_EVENT_NAME="workflow_run", GM_NATIVE_REVIEW="8:" + self.key)

    def comments(self, path):
        assert path == "/issues/8/comments"
        return iter(deepcopy(self.threads))

    def transition(self, status, conclusion):
        self.run.update(status=status, conclusion=conclusion)
        self.event.update(action=status, workflow_run=deepcopy(self.run))

    def json(self, path, method="GET", payload=None):
        if method != "GET":
            self.writes.append((method, path, payload))
            if method == "PUT":
                assert path == ROUTE + "/" + NAME
                item = dict(payload, name=NAME, number=7, creator=bot.BOT.copy())
                self.items = [deepcopy(item)]
                if self.after_put:
                    self.after_put()
                return item
            if method == "POST":
                assert path == "/issues/8/comments"
                self.threads.append(dict(id=556, user=bot.BOT.copy(), body=payload["body"]))
            else:
                assert method == "PATCH" and path == "/issues/comments/556"
                next(c for c in self.threads if c["id"] == 556)["body"] = payload["body"]
            return {}
        if path.startswith((ROUTE + "?commit_oid=all&per_page=5&page=",
                            ROUTE + "?commit_oid=current&per_page=5&page=")):
            self.listed.append(path)
            start = (int(path.split("=")[-1]) - 1) * 5
            return deepcopy(self.items[start:start + 5])
        if path in self.blobs:
            blob = self.blobs[path]
            return dict(type="file", encoding="base64", size=len(blob), content=base64.b64encode(blob))
        return {
            f"/actions/runs/{self.run['id']}": self.run,
            "/actions/workflows/projections.yml": self.workflow,
            "/pulls/8": self.pr,
            f"/compare/{BASE}...{self.run['head_sha']}?per_page=1": dict(merge_base_commit=dict(sha=MERGE)),
            f"/contents/{bot.PRODUCER}?ref={BASE}": self.producer,
            f"/contents/{bot.PRODUCER}?ref={self.run['head_sha']}": self.head_producer,
        }[path]

    def publish(self, render):
        return publisher.publish(self, self.event, self.env, render=render)

    @property
    def body(self):
        return bot.own_comment(self.threads)["body"]

    @property
    def uploads(self):
        return [payload for method, _, payload in self.writes if method == "PUT"]


class Publisher(unittest.TestCase):
    def setUp(self):
        # Only the policy suite replaces HTML inspection. The real renderer runs separately.
        self.enterContext(patch.object(native, "inspect"))
        self.render = Mock(return_value=b"synthetic test output")
        self.api = Fake()

    def status(self, api, state):
        self.assertIn(publisher.STATUS[state], api.body)
        self.assertIn(f"[Files changed](https://github.com/{bot.REPO}/pull/8/files)", api.body)
        self.assertIn(f"/actions/runs/{api.run['id']}", api.body)
        self.assertNotIn("Open interactive report", api.body)
        self.assertNotIn("lantern", api.body)
        self.assertNotIn(api.key, api.body)
        self.assertEqual(api.body.count("]("), 2)

    def rejected(self, api):
        with self.assertRaises(bot.Skip):
            api.publish(self.render)
        self.assertEqual(api.writes, [])

    def test_nonpublic_status_replaces_obsolete_link_and_keeps_counts(self):
        a = self.api
        a.threads = [dict(id=556, user=bot.BOT, body=bot.MARKER + "\nhttps://example.invalid/obsolete")]
        a.env.pop("GM_NATIVE_REVIEW")
        self.assertEqual(a.publish(self.render), "off")
        self.status(a, "off")
        self.assertNotIn("obsolete", a.body)
        self.assertIn("Modified **1**", a.body)
        self.assertIn("J3 counts once", a.body)
        self.assertIn("diagnostics are excluded", a.body)
        self.assertEqual(a.publish(self.render), "off")
        self.assertEqual([w[0] for w in a.writes], ["PATCH"])
        self.assertFalse(a.listed)
        self.render.assert_not_called()

    def test_checking_then_failed_check_keeps_one_bot_comment(self):
        a = self.api
        human = dict(id=88, user=dict(bot.BOT, type="User"), body=bot.MARKER)
        a.threads = [human.copy()]
        a.transition("in_progress", None)
        self.assertEqual(a.publish(self.render), "checking")
        self.status(a, "checking")
        for outcome in ("failure", "timed_out", "cancelled"):
            a.transition("completed", outcome)
            self.assertEqual(a.publish(self.render), "check_failed")
            self.status(a, "check_failed")
        self.assertEqual(a.threads[0], human)
        self.assertEqual([w[0] for w in a.writes], ["POST", "PATCH"])
        self.assertFalse(a.listed)
        self.render.assert_not_called()

    def test_no_change_no_report_even_when_approved(self):
        a = Fake(clue="ribbon")
        self.assertEqual(a.publish(self.render), "empty")
        self.status(a, "empty")
        self.assertIn("Added **0** · Modified **0** · Removed **0**", a.body)
        self.assertFalse(a.listed)
        self.render.assert_not_called()

    def test_wrong_target_bad_grant_and_ready_pr_have_no_native_access(self):
        key = self.api.key
        for grant, draft, state in (("9:" + key, True, "off"), ("8:" + key, False, "draft"),
                                    ("8:", True, "waiting"), ("8:" + "0"*64, True, "waiting"),
                                    ("8:" + key + ",bogus", True, "waiting"),
                                    ("8:" + ",".join([key]*4), True, "waiting")):
            with self.subTest(state=state, grant=grant):
                a = Fake()
                a.env["GM_NATIVE_REVIEW"], a.pr["draft"] = grant, draft
                self.assertEqual(a.publish(self.render), state)
                self.status(a, state)
                self.assertFalse(a.listed)
        self.render.assert_not_called()

    def test_every_reviewed_field_in_both_revisions_binds_the_approval(self):
        for path in self.api.blobs:
            with self.subTest(path=path):
                a = Fake()
                a.blobs[path] = a.blobs[path].replace(b"kite", b"unreviewed token")
                self.assertEqual(a.publish(self.render), "waiting")
                self.status(a, "waiting")
                self.assertNotIn("unreviewed", a.body)
                self.assertFalse(a.listed)
        saved = self.api.saved
        for pr, base in ((9, BASE), (8, "f"*40)):
            self.assertNotEqual(native.approval(pr, base, saved), self.api.key)
        with patch.object(native, "BINARY", "e"*64):
            self.assertNotEqual(native.approval(8, BASE, saved), self.api.key)
        self.render.assert_not_called()

    def test_different_merge_base_requires_fresh_review_even_for_identical_text(self):
        a = self.api
        other = "d"*40
        for path in list(a.blobs):
            a.blobs[path.replace(MERGE, other)] = a.blobs[path]
        original = a.json

        def moved(path, *args):
            if path.startswith("/compare/"):
                return dict(merge_base_commit=dict(sha=other))
            return original(path, *args)

        with patch.object(a, "json", moved):
            self.assertEqual(a.publish(self.render), "waiting")
        self.status(a, "waiting")
        self.assertFalse(a.listed)
        self.render.assert_not_called()

    def test_only_totals_for_added_and_removed_entries(self):
        a = self.api
        a.env["GM_NATIVE_REVIEW"] = ""
        for path in a.blobs:
            if path.endswith(HEAD):
                a.blobs[path] = a.blobs[path].replace(b"J1.1", b"J1.2").replace(b"kite", b"@someone")
        self.assertEqual(a.publish(self.render), "off")
        self.assertIn("Added **1** · Modified **1** · Removed **1**", a.body)
        self.assertNotRegex(a.body, r"J1\.[12]|@someone")
        self.render.assert_not_called()

    def test_malformed_disclosure_cannot_be_published_or_echoed(self):
        for value in (b"", b"x" * (256 * 1024 + 1), b"\xff", b"bad data"):
            a = Fake()
            a.blobs[next(iter(a.blobs))] = value
            with self.assertRaises(ValueError):
                a.publish(self.render)
            self.status(a, "failed")
            self.assertNotIn("bad data", a.body)
            self.assertFalse(a.listed)
        self.render.assert_not_called()

    def test_wrong_context_producer_run_or_association(self):
        for change in (
            lambda a: a.env.update(GITHUB_REPOSITORY="other/repo"),
            lambda a: a.env.update(GITHUB_REF="refs/heads/feature"),
            lambda a: a.env.update(GITHUB_SHA=HEAD),
            lambda a: a.env.update(GITHUB_EVENT_NAME="pull_request"),
            lambda a: a.event["repository"].update(default_branch="other"),
            lambda a: a.workflow.update(id=2),
            lambda a: a.workflow.update(state="disabled_manually"),
            lambda a: a.event["workflow_run"].update(event="push"),
            lambda a: a.event["workflow_run"].update(pull_requests=[]),
            lambda a: a.event["workflow_run"]["head_repository"].update(id=1),
            lambda a: a.run.update(run_attempt=2),
            lambda a: a.run.update(run_number=6),
            lambda a: a.run.update(conclusion="cancelled"),
            lambda a: a.run["pull_requests"][0]["head"]["repo"].update(id=2),
            lambda a: a.head_producer.update(sha="2"*40),
            lambda a: a.pr.update(state="closed"),
            lambda a: a.pr["base"].update(sha="3"*40),
            lambda a: a.pr["head"].update(sha="4"*40),
            lambda a: a.threads.extend([dict(id=i, user=bot.BOT, body=bot.MARKER) for i in (1, 2)]),
        ):
            with self.subTest(line=change.__code__.co_firstlineno):
                a = Fake()
                change(a)
                self.rejected(a)
        self.render.assert_not_called()

    def test_delayed_start_event_cannot_clear_the_final_result(self):
        a = self.api
        a.transition("in_progress", None)
        a.run.update(status="completed", conclusion="success")
        self.rejected(a)

    def test_pending_then_confirmed_only_link_and_idempotent_retry(self):
        a = self.api

        def render(saved):
            self.status(a, "pending")
            self.assertEqual(saved, a.saved)
            return b"pinned HTML"

        a.env["GM_NATIVE_REVIEW"] = "8:" + ",".join(["e"*64, a.key, "f"*64])
        self.assertEqual(a.publish(render), "published")
        self.assertEqual([w[0] for w in a.writes], ["POST", "PUT", "PATCH"])
        put, = a.uploads
        self.assertEqual(set(put), {"type", "commit_oid", "body"})
        self.assertEqual((put["type"], put["commit_oid"]), ("embedded_html", HEAD))
        self.assertTrue(put["body"].startswith("pinned HTML"))
        self.assertIn(f"[Open interactive report](https://github.com/{bot.REPO}/pull/8/artifacts/7)", a.body)
        self.assertIn("[Files changed]", a.body)
        self.assertEqual(a.body.count("]("), 3)
        self.assertEqual(a.publish(self.render), "published")
        self.assertEqual(len(a.writes), 3)
        self.render.assert_not_called()

    def test_failed_render_or_put_replaces_pending_and_can_retry(self):
        for problem in ("timeout", "denied", "unsafe"):
            with self.subTest(problem=problem):
                a = Fake()
                raw = a.json

                def outage(path, method="GET", payload=None):
                    if method == "PUT":
                        raise PermissionError("private details")
                    return raw(path, method, payload)

                with self.assertRaises((subprocess.TimeoutExpired, OSError, ValueError)):
                    if problem == "denied":
                        with patch.object(a, "json", outage):
                            a.publish(self.render)
                    elif problem == "unsafe":
                        with patch.object(native, "inspect", side_effect=ValueError("private details")):
                            a.publish(self.render)
                    else:
                        a.publish(Mock(side_effect=subprocess.TimeoutExpired("private details", 150)))
                self.status(a, "failed")
                self.assertIn("Modified **1**", a.body)
                self.assertNotIn("private details", a.body)
                self.assertEqual(a.items, [])
                self.assertEqual(a.publish(self.render), "published")
                self.assertEqual(len(a.threads), 1)

    def test_bad_current_head_readback_never_links(self):
        for effect in (lambda a: a.items.clear(), lambda a: a.items[0].update(commit_oid=None),
                       lambda a: a.items[0].update(commit_oid=BASE), lambda a: a.items[0].update(body="other"),
                       lambda a: a.items[0].update(number=2), lambda a: a.items[0].update(type="generic"),
                       lambda a: a.items[0].update(updated_by_actor=dict(id=123))):
            with self.subTest(line=effect.__code__.co_firstlineno):
                a = Fake()
                a.after_put = lambda: effect(a)
                with self.assertRaises(ValueError):
                    a.publish(self.render)
                self.status(a, "failed")

    def test_detected_races_before_and_after_put(self):
        for change in (lambda a: a.pr["head"].update(sha="d"*40), lambda a: a.pr.update(state="closed"),
                       lambda a: a.pr["base"].update(sha="d"*40), lambda a: a.run.update(run_attempt=2),
                       lambda a: a.pr.update(draft=False)):
            for when in ("render", "put"):
                with self.subTest(line=change.__code__.co_firstlineno, when=when):
                    a = Fake()
                    if when == "put":
                        a.after_put = lambda: change(a)

                    def render(saved):
                        if when == "render":
                            change(a)
                        return b"synthetic output"

                    try:
                        self.assertEqual(a.publish(render), "draft")
                        self.assertFalse(a.pr["draft"])
                    except bot.Skip:
                        self.assertFalse(bot.live_pr_matches(a.pr, a.run["pull_requests"][0])
                                         and a.run["run_attempt"] == 1)
                    self.assertNotIn("Open interactive report", a.body)
                    self.assertEqual(len(a.uploads), int(when == "put"))

    def test_artifact_ownership_type_name_integrity_and_pagination(self):
        a = self.api
        a.publish(self.render)
        original = a.items[0]
        for patch_fields in (dict(type="generic"), dict(creator=dict(bot.BOT, id=5)),
                             dict(updated_by_actor=dict(id=6)), dict(body="unrecognized"),
                             dict(body="extra" + original["body"]), dict(name=NAME.upper())):
            b = Fake(head="d"*40, number=5)
            b.items = [dict(name="another")]*5 + [dict(original, **patch_fields)]
            with self.assertRaises(ValueError):
                b.publish(self.render)
            self.assertFalse(b.uploads)
            self.status(b, "failed")
        b = Fake()
        b.items = [original, original]
        with self.assertRaises(ValueError):
            b.publish(self.render)
        self.assertFalse(b.uploads)

    def test_newer_artifact_wins_even_if_comment_is_absent(self):
        newer = Fake(head="d"*40, number=5)
        newer.publish(self.render)
        a = self.api
        a.items = newer.items
        self.rejected(a)
        a.items = []

        def race(saved):
            a.items = newer.items
            return b"late render"

        with self.assertRaises(bot.Skip):
            a.publish(race)
        self.assertFalse(a.uploads)

    def test_same_number_across_heads_newer_attempt_wins_and_clears_stale_link(self):
        a = self.api
        a.publish(self.render)
        b = Fake(head="d"*40, number=5, clue="bell")
        b.items, b.threads = a.items, a.threads
        self.assertEqual(b.publish(self.render), "published")
        self.assertEqual((b.items[0]["number"], b.items[0]["commit_oid"]), (7, "d"*40))
        self.assertEqual(len(b.threads), 1)
        c = Fake(head="d"*40, number=5, clue="bell", attempt=2)
        c.items, c.threads = b.items, b.threads
        c.env["GM_NATIVE_REVIEW"] = ""
        self.assertEqual(c.publish(self.render), "off")
        self.status(c, "off")
        self.assertEqual(len(c.items), 1)
        for older in (a, b):
            older.writes = []
            self.rejected(older)

    def test_lost_status_response_does_not_trigger_a_second_post(self):
        a = self.api
        a.env.pop("GM_NATIVE_REVIEW")
        original = a.json

        def accepted(path, method="GET", payload=None):
            data = original(path, method, payload)
            if method == "POST":
                raise ConnectionError()
            return data

        with patch.object(a, "json", accepted), self.assertRaises(ConnectionError):
            a.publish(self.render)
        self.assertEqual(a.publish(self.render), "off")
        self.status(a, "off")
        self.assertEqual([w[0] for w in a.writes], ["POST"])

    def test_unknown_comment_response_is_repaired_without_another_put(self):
        a = self.api
        original = a.json

        def disconnect(path, method="GET", payload=None):
            if method == "PATCH":
                raise ConnectionError()
            return original(path, method, payload)

        with patch.object(a, "json", disconnect), self.assertRaises(ConnectionError):
            a.publish(self.render)
        self.status(a, "pending")
        self.assertEqual(a.publish(self.render), "published")
        self.assertEqual((len(a.uploads), len(a.threads), self.render.call_count), (1, 1, 1))

    def test_client_uses_native_endpoint_json_and_keeps_token_on_github(self):
        api = bot.GitHub("synthetic")
        with patch.object(api.opener, "open") as opened:
            api.request(ROUTE + "/" + NAME, "PUT", dict(type="embedded_html", body="<html/>", commit_oid=HEAD))
        req = opened.call_args.args[0]
        self.assertEqual(req.full_url, f"https://api.github.com/repos/{bot.REPO}{ROUTE}/{NAME}")
        self.assertEqual(req.get_header("X-github-api-version"), "2026-03-10")
        self.assertEqual(json.loads(req.data)["type"], "embedded_html")
        self.assertIsNone(bot.NoRedirect().redirect_request(None, None, None, None, None, "https://example.org"))

    def test_workflows_use_event_metadata_and_no_secondary_delivery_channel(self):
        folder = native.view.ROOT / ".github/workflows"
        producer = (folder / "projections.yml").read_text()
        trusted = (folder / "projections-comment.yml").read_text()
        for workflow in (producer, trusted, (folder / "docs.yml").read_text()):
            self.assertNotRegex(workflow, r"(?i)(?:up|down)load-artifact|(?:upload|deploy)-pages|"
                                          r"pages: write|contents: write|id-token: write|schedule:|retention-days")
        self.assertIn("contents: read", producer)
        self.assertNotRegex(producer, r"write|--html|--pr-artifact|pull_request_target")
        self.assertIn("types: [in_progress, completed]", trusted)
        self.assertIn("ref: " + "$" + "{{ github.sha }}", trusted)
        self.assertNotIn("pull_request.head.sha", trusted)
        self.assertEqual(trusted.count("pull-requests: write"), 1)
        self.assertEqual(trusted.count("scripts/publish-projections.py"), 1)


if __name__ == "__main__":
    unittest.main()
