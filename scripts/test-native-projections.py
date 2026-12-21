"""Offline native pilot. Synthetic Markdown only. No GitHub requests or credentials."""

import base64
import gzip
import hashlib
from contextlib import chdir
from copy import deepcopy
from datetime import datetime, timedelta
import importlib.util
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

import projection_native as native
import projection_pages as pages


def load(name):
    spec = importlib.util.spec_from_file_location(name, Path(__file__).with_name(name + ".py"))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


fixtures = load("test-publish-projections")
writer = load("publish-native")
bot = writer.bot
NAME = writer.NAME
BASE, MERGE, HEAD = "a" * 40, "b" * 40, "c" * 40
ROUTE = "/pulls/8/artifacts"
JOURNEYS = """## J1 Sample
- **J1.1** Unchanged paper kite.
## J3 Sample
1. Show the synthetic {}.
"""
MATRIX = """| Synthetic clue | Staged | [J3](journeys.md#j3-sample) | Unverified |
| Paper kite | Local | [J1.1](journeys.md#j1-sample) | Unverified |
"""


class Fake(fixtures.FakeGitHub):
    """A producer ZIP and the trusted, numbered PR resource are deliberately separate."""

    def __init__(self, head=HEAD, number=4, clue="lantern"):
        super().__init__()
        self.pr["draft"] = True
        self.pr["base"]["sha"], self.pr["head"]["sha"] = BASE, head
        self.run.update(head_sha=head, pull_requests=[deepcopy(self.pr)], run_number=number,
                        id=9000 + number, workflow_id=31)
        self.event.update(repository=dict(id=bot.REPO_ID, full_name=bot.REPO, default_branch="main"),
                          workflow_run=deepcopy(self.run))
        self.artifact.update(id=9900 + number)
        self.artifact["workflow_run"].update(id=self.run["id"], head_sha=head)
        self.blobs = {}
        for commit, item in [(MERGE, "ribbon"), (head, clue)]:
            for source, text in [("JOURNEYS", JOURNEYS.format(item)), ("MATRIX", MATRIX)]:
                self.blobs[f"/contents/{native.view.extractor[source]}?ref={commit}"] = text.encode()
        self.saved = native.inputs(self, MERGE, head)
        self.env = dict(GITHUB_REPOSITORY=bot.REPO, GITHUB_REF="refs/heads/main",
                        GITHUB_SHA=BASE, GITHUB_EVENT_NAME="workflow_run",
                        GM_NATIVE_REVIEW="8:" + native.approval(8, BASE, self.saved),
                        GM_NATIVE_BIN=os.getenv("GM_NATIVE_BIN"))
        for side in ("before", "after"):
            entry = self.document[side] = deepcopy(self.saved[side])
            entry["provenance"].update(
                definition=deepcopy(native.DEFINITION), toolchain={"projections": "0.5.0"},
                definitionDigest="sha256:" + native.sha(native.view.canonical(native.DEFINITION)),
                execution=dict(scope=list(native.DEFINITION["execution"]["scope"]),
                               determinism="pure", fidelity="exact"))
            for e in entry["extraction"]["entities"]:
                e.update(evidence=[dict(kind="file", source=native.view.extractor["JOURNEYS"])])
        self.document["comparison"]["changes"] = [dict(id="J3", status="modified")]
        self.items = []
        self.on_list = self.after_put = None
        self.listed = []

    def json(self, path, method="GET", payload=None):
        if method == "PUT":
            assert path == ROUTE + "/" + NAME
            self.writes.append((method, path, payload))
            self.items = [dict(payload, name=NAME, number=7, creator=bot.BOT)]
            if self.after_put:
                self.after_put()
            return self.items[0]
        if method != "GET":
            result = super().json(path, method, payload)
            self.threads = [dict(id=556, user=bot.BOT, body=payload["body"])]
            return result
        if path.startswith((ROUTE + "?commit_oid=all&per_page=5&page=",
                            ROUTE + "?commit_oid=current&per_page=5&page=")):
            self.listed.append(path)
            if self.on_list:
                self.on_list()
            start = (int(path.split("=")[-1]) - 1) * 5
            return self.items[start:start + 5]
        if path in self.blobs:
            blob = self.blobs[path]
            return dict(type="file", encoding="base64", size=len(blob), content=base64.b64encode(blob))
        if path.startswith("/contents/" + bot.PRODUCER):
            return self.head_producer if path.endswith(self.run["head_sha"]) else self.producer
        if path == f"/actions/runs/{self.run['id']}":
            return self.run
        if path == f"/actions/runs/{self.run['id']}/artifacts?name={bot.ARTIFACT}&per_page=2":
            return {"total_count": len(self.artifacts), "artifacts": self.artifacts}
        if path == "/actions/workflows/projections.yml":
            return dict(path=bot.PRODUCER, id=31, state="active")
        if path == f"/compare/{BASE}...{self.run['head_sha']}?per_page=1":
            return dict(merge_base_commit=dict(sha=MERGE))
        return super().json(path, method, payload)


class Pilot(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.page = Path(folder.name) / "journey-contracts.html"
        self.page.write_bytes(b"synthetic test output")
        self.api = Fake()
        # Isolate API policy from the real CLI suite below.
        self.enterContext(patch.object(native, "inspect"))
        self.enterContext(patch.dict(os.environ, GM_NATIVE_RECEIPT="", GITHUB_SHA=BASE))

    def publish(self, api=None):
        api = api or self.api
        env = dict(api.env, GM_NATIVE_SHA=native.sha(self.page.read_bytes()))
        return writer.publish(api, api.event, env, self.page)

    def reject(self, api):
        with self.assertRaises((ValueError, KeyError)):
            self.publish(api)
        self.assertEqual(api.writes, [])

    def test_off_by_default_and_scoped_to_reviewed_draft(self):
        for env in [dict(GM_NATIVE_REVIEW=""), dict(GM_NATIVE_REVIEW="8:" + "f"*64),
                    dict(GM_NATIVE_REVIEW="9:" + self.api.env["GM_NATIVE_REVIEW"][2:]),
                    dict(GITHUB_REPOSITORY="other/repo"), dict(GITHUB_EVENT_NAME="schedule"),
                    dict(GITHUB_REF="refs/pull/8/head"), dict(GITHUB_SHA="e"*40)]:
            api = Fake()
            api.env.update(env)
            self.reject(api)
        self.api.pr["draft"] = False
        self.reject(self.api)

    def test_wrong_producer_run_attempt_or_association(self):
        for mutate in [
            lambda a: a.event["workflow_run"].update(run_number=1),
            lambda a: a.event["workflow_run"].update(run_attempt=2),
            lambda a: a.event["workflow_run"].update(workflow_id=45),
            lambda a: a.event["workflow_run"].update(head_repository={"id": 123}),
            lambda a: a.run.update(workflow_id=22),
            lambda a: a.run.update(path="other.yml"),
            lambda a: a.run["pull_requests"].append(a.pr),
            lambda a: a.head_producer.update(sha="d"*40),
            lambda a: a.artifact["workflow_run"].update(head_sha="d"*40),
        ]:
            api = Fake()
            mutate(api)
            self.reject(api)

    def test_both_inputs_and_every_row_are_checked(self):
        for side in ("before", "after"):
            for mutate in [
                lambda s: s["projection"].update(id="different"),
                lambda s: s["provenance"]["revision"].update(commit="d"*40),
                lambda s: s["provenance"]["definition"]["execution"].update(scope=["other"]),
                lambda s: s["provenance"]["execution"].update(scope=["other"]),
                lambda s: s["provenance"]["execution"].update(fidelity="partial"),
                lambda s: s["provenance"].update(definitionDigest="sha256:" + "f"*64),
                lambda s: s["provenance"]["toolchain"].update(projections="other"),
                lambda s: s["extraction"]["entities"][0]["data"].update(checks=["forged"]),
                lambda s: s["extraction"]["entities"][1]["data"]["matrix"][0].update(decision="forged"),
                lambda s: s["extraction"]["entities"][0].update(label="forged"),
                lambda s: s["extraction"]["entities"].pop(),
            ]:
                api = Fake()
                mutate(api.document[side])
                self.reject(api)
        self.api.document["comparison"]["changes"].clear()
        self.reject(self.api)

    def test_changed_unchanged_text_needs_new_review_even_if_zip_matches(self):
        for path, blob in self.api.blobs.items():
            self.api.blobs[path] = blob.replace(b"Unchanged", b"Unreviewed")
        for side in ("before", "after"):
            first = self.api.document[side]["extraction"]["entities"][0]
            first["data"]["checks"] = ["Unreviewed paper kite."]
        self.reject(self.api)

    def test_tampered_job_transfer_never_writes(self):
        with self.assertRaises(ValueError):
            writer.publish(self.api, self.api.event, dict(self.api.env, GM_NATIVE_SHA="0"*64), self.page)
        self.assertEqual(self.api.writes, [])

    def test_typed_named_put_and_idempotency_without_comment(self):
        result = self.publish()
        [(method, path, data)] = self.api.writes
        self.assertEqual((method, path), ("PUT", ROUTE + "/" + NAME))
        self.assertEqual(data["type"], "embedded_html")
        self.assertEqual(data["commit_oid"], HEAD)
        self.assertEqual(result, [8, HEAD, 9004, 9904, 4, 1, 7])
        self.assertEqual(self.publish(), result)
        self.assertEqual(len(self.api.writes), 1)
        self.assertFalse(self.api.threads)

    def test_current_readback_can_confirm_a_put_with_null_commit_in_response(self):
        send = self.api.json

        def response(path, method="GET", payload=None):
            result = send(path, method, payload)
            return dict(result, commit_oid=None) if method == "PUT" else result

        with patch.object(self.api, "json", side_effect=response):
            self.assertEqual(self.publish()[-1], 7)
        self.assertIn("commit_oid=current", self.api.listed[-1])

    def test_no_link_for_missing_mismatched_or_unassociated_readback(self):
        for updates in (dict(commit_oid=None), dict(commit_oid="d"*40), dict(type="generic"),
                        dict(body="different"), dict(number=22), None):
            api = Fake()
            def stale():
                if api.items:
                    if updates is None:
                        api.items.clear()
                    else:
                        api.items[0].update(updates)
            api.on_list = stale
            with self.assertRaises(ValueError):
                self.publish(api)
            self.assertEqual([w[0] for w in api.writes], ["PUT"])
            self.assertFalse(api.threads)

    def test_markdown_wrong_author_and_unrecognized_content_are_untouched(self):
        for conflict in [dict(type="generic"), dict(creator={"id": 1, "login": "somebody"}),
                         dict(updated_by_actor={"id": 2}), dict(body="different report")]:
            api = Fake()
            self.publish(api)
            api.writes.clear()
            api.items[0].update(conflict)
            api.items = [dict(name=f"other-{i}") for i in range(5)] + api.items
            self.reject(api)
            self.assertTrue(api.listed[-1].endswith("page=2"))

    def test_ambiguous_name_or_number_change_cannot_supply_a_link(self):
        self.publish()
        api = Fake(head="d"*40, number=5)
        api.items = self.api.items * 2
        self.reject(api)
        # Another named artifact must never be confused with ours.
        api.items = deepcopy(self.api.items)
        api.items[0]["number"] = 9
        with self.assertRaises(ValueError):
            self.publish(api)
        self.assertEqual([w[0] for w in api.writes], ["PUT"])
        self.assertFalse(api.threads)

    def test_new_head_updates_same_number_then_late_run_skips(self):
        self.publish()
        updated = Fake(head="d"*40, number=5, clue="bell")
        updated.items = self.api.items
        self.assertEqual(self.publish(updated)[-1], 7)
        self.assertEqual(updated.writes[0][2]["commit_oid"], "d"*40)
        self.api.items = updated.items
        self.api.writes.clear()
        self.reject(self.api)

    def test_same_run_later_attempt_and_failed_comment_recovery(self):
        api = self.api
        self.publish()
        api.run["run_attempt"] = 2
        api.event["workflow_run"]["run_attempt"] = 2
        self.assertEqual(self.publish()[-2:], [2, 7])
        self.assertEqual(self.publish()[-2:], [2, 7])
        self.assertEqual([x[0] for x in api.writes], ["PUT", "PUT"])
        old = Fake()
        old.items = api.items
        self.reject(old)

    def test_native_denial_keeps_zip_and_pages_modes(self):
        api = self.api
        api.items = [dict(type="generic", name=NAME, number=6, body="Unrelated", creator=bot.BOT)]
        self.reject(api)
        bot.publish(api, api.event)
        self.assertEqual(api.threads[0]["body"], bot.comment_body(
            {"added": 0, "modified": 1, "removed": 0}, 9004, 9904, 4, 1))
        n, record = pages.candidate(api, api.event, {})
        pages.sync_comment(api, n, record, False, datetime.fromisoformat("2026-12-20T00:00:00Z"))
        self.assertIn(f"[Open interactive report]({pages.URL}/pr-8/)", api.threads[0]["body"])
        self.assertNotIn("/pull/8/artifacts/", api.threads[0]["body"])
        self.assertEqual([w[0] for w in api.writes], ["POST", "PATCH"])

    def test_last_moment_rechecks_and_post_write_race(self):
        for mutate in [lambda a: a.pr["base"].update(sha="d"*40),
                       lambda a: a.pr["head"].update(sha="d"*40),
                       lambda a: a.pr.update(state="closed"),
                       lambda a: a.run.update(run_attempt=2),
                       lambda a: a.run.update(conclusion="failure")]:
            api = Fake()
            api.on_list = lambda: mutate(api)
            self.reject(api)
        self.api.after_put = lambda: self.api.pr.update(state="closed")
        with self.assertRaises(bot.Skip):
            self.publish()
        self.assertEqual(len(self.api.writes), 1)
        self.assertFalse(self.api.threads)

    def test_only_verified_link_preserves_one_comment_and_pages_sweep(self):
        api = self.api
        receipt = self.publish()
        os.environ["GM_NATIVE_RECEIPT"] = json.dumps(receipt)
        bot.publish(api, api.event)
        self.assertEqual(len(api.threads), 1)
        body = api.threads[0]["body"]
        self.assertIn("/pull/8/artifacts/7)", body)
        self.assertLess(body.index("Open interactive report"), body.index("Download Actions ZIP"))
        self.assertIn("/pull/8/files)", body)
        self.assertIn("/actions/runs/9004/artifacts/9904", body)
        self.assertNotIn(pages.URL, body)
        n, record = pages.candidate(api, api.event, {})
        now = datetime.fromisoformat(api.artifact["expires_at"]) - timedelta(hours=1)
        pages.sync_comment(api, n, record, False, now)
        os.environ["GM_NATIVE_RECEIPT"] = ""
        pages.sync_comment(api, n, record, False, now + timedelta(hours=2))
        body = api.threads[0]["body"]
        self.assertEqual(body.count("Open interactive report"), 1)
        self.assertIn("/pull/8/artifacts/7)", body)
        self.assertIn(f"[Pages fallback]({pages.URL}/pr-8/)", body)
        self.assertIn("artifact expired.", body)
        pages.sync_comment(api, n, record, True, now + timedelta(days=31))
        self.assertIn("Pages report expired.", api.threads[0]["body"])
        self.assertEqual([w[0] for w in api.writes], ["PUT", "POST", "PATCH", "PATCH", "PATCH"])

    def test_full_publisher_rerun_upgrades_successful_zip_fallback_once(self):
        api = self.api
        self.publish()  # Upload succeeded but its receipt was lost.
        self.assertEqual(bot.publish(api, api.event), "created")
        self.assertNotIn("/pull/8/artifacts/", api.threads[0]["body"])
        os.environ["GM_NATIVE_RECEIPT"] = json.dumps(self.publish())
        self.assertEqual(bot.publish(api, api.event), "updated")
        self.assertEqual(bot.publish(api, api.event), "unchanged")
        self.assertIn("/pull/8/artifacts/7)", api.threads[0]["body"])
        self.assertEqual([w[0] for w in api.writes], ["PUT", "POST", "PATCH"])

    def test_native_retry_relinks_only_the_already_deployed_matching_record(self):
        api = self.api
        n, record = pages.candidate(api, api.event, {})
        now = datetime.fromisoformat(api.artifact["expires_at"]) - timedelta(hours=1)
        pages.sync_comment(api, n, record, False, now)
        os.environ["GM_NATIVE_RECEIPT"] = json.dumps(self.publish())
        api.writes.clear()
        state = dict(active={}, pending=dict(run=130, attempt=1, records={n: record}, removed=[], changed=n))
        original_run = deepcopy(api.run)
        prior = dict(id=130, run_attempt=1, repository=api.event["repository"], path=pages.PUBLISHER,
                     status="completed", conclusion="failure", event="workflow_run", head_branch="main")
        deploy = dict(name=pages.DEPLOY_JOB, conclusion="failure")
        send = api.json

        def history(path, *args):
            if path == "/actions/runs/130/attempts/1":
                return prior
            if path == "/actions/runs/130/attempts/1/jobs?per_page=100":
                return dict(total_count=1, jobs=[deploy])
            return send(path, *args)

        with patch.object(api, "json", side_effect=history):
            pages.relink_native(api, api.event, state, now)
            deploy["conclusion"] = "success"
            api.run.update(run_attempt=2)
            pages.relink_native(api, api.event, state, now)
            api.run = original_run
            api.pr.update(draft=False)
            pages.relink_native(api, api.event, state, now)
            api.pr.update(draft=True)
            api.pr["head"].update(sha="d"*40)
            pages.relink_native(api, api.event, state, now)
            api.pr["head"].update(sha=HEAD)
            self.assertEqual(api.writes, [])
            # A full rerun sees a duplicate producer, so Pages skips the deployment.
            event = self.page.with_suffix(".json")
            event.write_text(json.dumps(api.event))
            env = dict(GITHUB_REPOSITORY=bot.REPO, GITHUB_REF="refs/heads/main", GITHUB_EVENT_NAME="workflow_run",
                       GH_TOKEN="unused", GM_PAGES="pilot-v1", GITHUB_EVENT_PATH=str(event),
                       GITHUB_RUN_ID="130", GITHUB_RUN_ATTEMPT="2", GM_DEPLOY_RESULT="skipped")
            with (patch.dict(os.environ, env), patch.object(sys, "argv", ["projection_pages.py", "comments"]),
                  patch.object(bot, "GitHub", return_value=api),
                  patch.object(pages, "read_state", return_value=(BASE, state))):
                pages.main()
                pages.main()
        self.assertEqual([w[0] for w in api.writes], ["PATCH"])
        self.assertIn("/pull/8/artifacts/7)", api.threads[0]["body"])
        self.assertIn(f"[Pages fallback]({pages.URL}/pr-8/)", api.threads[0]["body"])

    def test_new_receipt_suppressed_if_draft_moves_during_pages_deployment(self):
        api = self.api
        n, record = pages.candidate(api, api.event, {})
        os.environ["GM_NATIVE_RECEIPT"] = json.dumps(self.publish())
        api.pr["base"]["sha"] = "d"*40
        api.run["pull_requests"][0]["base"]["sha"] = "d"*40
        pages.sync_comment(api, n, record, False, datetime.fromisoformat(api.artifact["created_at"]))
        self.assertNotIn("/pull/8/artifacts/", api.threads[0]["body"])
        self.assertIn(f"[Open interactive report]({pages.URL}/pr-8/)", api.threads[0]["body"])

    def test_stale_receipt_never_links_different_report(self):
        receipt = self.publish()
        for index, other in enumerate([9, "d"*40, 128, 20, 99, 2, "bad"]):
            stale = receipt.copy()
            stale[index] = other
            os.environ["GM_NATIVE_RECEIPT"] = json.dumps(stale)
            bot.publish(self.api, self.api.event)
            self.assertNotIn("/pull/8/artifacts/", self.api.threads[0]["body"])


@unittest.skipUnless(os.getenv("GM_NATIVE_BIN"), "set GM_NATIVE_BIN for the pinned native viewer")
class Renderer(unittest.TestCase):
    def test_real_page_from_approved_records_only(self):
        api = Fake()
        with tempfile.TemporaryDirectory() as temp:
            page = Path(temp) / "journey-contracts.html"
            digest = writer.prepare(api, api.event, api.env, page)
            html = page.read_bytes()
            self.assertEqual(digest, native.sha(html))
            self.assertNotIn(b"Untrusted HTML", html)
            doc = native.inspect(html, api.saved)
            self.assertEqual(doc["before"], api.saved["before"])
            self.assertEqual(doc["after"], api.saved["after"])
            self.assertIn("Unchanged paper kite.", str(doc))
            self.assertNotIn("evidence", str(doc))
            self.assertIn(b'"frames":"srcdoc"', html)
            self.assertIn(b'"theme":"github"', html)
            with self.assertRaises(ValueError):
                native.inspect(html + b"<script>unreviewed()</script>", api.saved)
            packed = native.DOCUMENT.search(html)[2]
            for bad in (dict(doc, notices=["arbitrary metadata"]), dict(doc, after=doc["before"])):
                forged = base64.b64encode(gzip.compress(native.view.canonical(bad)))
                with self.assertRaises(ValueError):
                    native.inspect(html.replace(packed, forged), api.saved)
            with patch.object(native, "MAX_DOCUMENT", 10), self.assertRaises(ValueError):
                native.inspect(html, api.saved)
            api.env["GM_NATIVE_SHA"] = digest
            self.assertEqual(writer.publish(api, api.event, api.env, page)[-1], 7)
            newer = Fake(head="d"*40, number=5, clue="bell")
            newer.items = api.items
            next_page = Path(temp) / "update.html"
            newer.env["GM_NATIVE_SHA"] = writer.prepare(newer, newer.event, newer.env, next_page)
            updated = writer.publish(newer, newer.event, newer.env, next_page)
            self.assertEqual(updated[-1], 7)
            self.assertEqual(newer.items[0]["commit_oid"], newer.run["head_sha"])
            self.assertEqual(writer.publish(newer, newer.event, newer.env, next_page), updated)
            self.assertEqual(len(newer.writes), 1)
            api.items = newer.items
            with self.assertRaises(bot.Skip):
                writer.publish(api, api.event, api.env, page)
            self.assertEqual(len(api.writes), 1)

    @unittest.skipUnless(os.getenv("GM_PROJECTIONS_BIN"), "set the original ZIP renderer too")
    def test_current_zip_producer_to_native_viewer(self):
        # Read-only CI only. The trusted publisher never checks out or executes PR files.
        legacy = str(Path(os.environ["GM_PROJECTIONS_BIN"]).resolve(strict=True))
        with open(legacy, "rb") as stream:
            self.assertEqual(hashlib.file_digest(stream, "sha256").hexdigest(), native.view.BINARY_SHA256)
        renderer = str(Path(os.environ["GM_NATIVE_BIN"]).resolve(strict=True))
        source = native.view.ROOT / ".github/projections/journey-contracts"
        with tempfile.TemporaryDirectory() as temp, tempfile.TemporaryDirectory() as checkout, chdir(checkout):
            # The real producer keeps its helper cache and output outside the checkout.
            zip_html = Path(temp) / "zip.html"
            env = dict(HOME=temp, PATH=os.environ["PATH"], XDG_CACHE_HOME=temp,
                       GIT_CONFIG_NOSYSTEM="1", GIT_AUTHOR_NAME="Synthetic",
                       GIT_AUTHOR_EMAIL="test@example.invalid", GIT_COMMITTER_NAME="Synthetic",
                       GIT_COMMITTER_EMAIL="test@example.invalid")

            def run(*args):
                return subprocess.check_output(args, env=env, timeout=45)

            run("git", "init", "-q")
            target = Path(".github/projections/journey-contracts")
            target.mkdir(parents=True)
            for file in ["projection.json", "extract.py"]:
                shutil.copyfile(source / file, target / file)
            journeys = Path(native.view.extractor["JOURNEYS"])
            journeys.parent.mkdir(parents=True)
            Path(native.view.extractor["MATRIX"]).write_text(MATRIX)
            for clue in ("ribbon", "lantern"):
                journeys.write_text(JOURNEYS.format(clue))
                run("git", "add", ".github", "docs")
                run("git", "commit", "-qm", clue)
            base, head = run("git", "rev-list", "--reverse", "HEAD").decode().splitlines()
            run("git", "switch", "-q", "--detach", base)
            report = run(legacy, "compare", "--trust", "--json", "-p", "journey-contracts",
                         "--definition-revision", base, "--html", str(zip_html), f"{base}..{head}")
            saved = native.inputs(native.LocalBlobs(), base, head)
            self.assertEqual(list(native.verify(json.loads(report), saved, producer=True)), ["J3"])
            html = native.render(renderer, saved)
            self.assertNotEqual(html, zip_html.read_bytes())
            self.assertEqual(native.inspect(html, saved)["after"], saved["after"])

    def test_reject_different_binary(self):
        with self.assertRaises(ValueError):
            native.render(Path(__file__), Fake().saved)


if __name__ == "__main__":
    unittest.main()
