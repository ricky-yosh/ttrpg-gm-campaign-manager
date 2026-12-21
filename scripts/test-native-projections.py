"""Test a pinned CLI against synthetic commits and a fake native PR API, offline."""

import base64
from contextlib import chdir
from copy import deepcopy
import gzip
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


spec = importlib.util.spec_from_file_location("fixtures", Path(__file__).with_name("test-publish-projections.py"))
fixtures = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fixtures)
SOURCE = native.view.ROOT / ".github/projections/journey-contracts"


class Isolation(unittest.TestCase):
    def test_reject_different_binary(self):
        with self.assertRaises(ValueError):
            native.render(Path(__file__), fixtures.Fake().saved)

    def test_fetcher_gets_network_configuration_without_tokens(self):
        with (patch.dict(os.environ, GH_TOKEN="test", GITHUB_TOKEN="test", HTTPS_PROXY="https://proxy.invalid"),
              patch.object(native.subprocess, "run") as child, patch.object(native, "render")):
            native.render_approved({})
            env = child.call_args.kwargs["env"]
            self.assertEqual(env["HTTPS_PROXY"], "https://proxy.invalid")
            self.assertFalse({"GITHUB_TOKEN", "GH_TOKEN"} & env.keys())
            self.assertFalse(Path(env["RUNNER_TEMP"]).exists())


@unittest.skipUnless(os.getenv("GM_NATIVE_BIN"), "set GM_NATIVE_BIN for the pinned comparison and viewer")
class Renderer(unittest.TestCase):
    def setUp(self):
        self.cli = str(Path(os.environ["GM_NATIVE_BIN"]).resolve(strict=True))

    def test_real_approved_native_body_and_retry(self):
        a = fixtures.Fake()
        output = []

        def render(saved):
            output.append(native.render(self.cli, saved))
            return output[0]

        with patch.dict(os.environ, GH_TOKEN="test", GITHUB_TOKEN="test", HTTPS_PROXY="https://proxy.invalid"):
            with patch.object(native.subprocess, "run", wraps=subprocess.run) as child:
                self.assertEqual(a.publish(render), "published")
                self.assertEqual(set(child.call_args.kwargs["env"]), {"HOME", "TMPDIR", "PATH"})
        html, = output
        sent = a.uploads[0]["body"]
        stamp = fixtures.publisher.STAMP.search(sent)
        self.assertEqual(sent[:stamp.start()].encode(), html)
        self.assertEqual((stamp[4], stamp[5]), (a.key, native.sha(html)))
        doc = native.inspect(html, a.saved)
        self.assertEqual(doc["before"], a.saved["before"])
        self.assertEqual(doc["after"], a.saved["after"])
        self.assertIn("Unchanged paper kite.", str(doc))
        self.assertNotIn("evidence", str(doc))
        self.assertNotIn("extract.py", str(doc))
        self.assertIn(b'"frames":"srcdoc"', html)
        self.assertIn(b'"theme":"github"', html)
        self.assertIn("/pull/8/artifacts/7)", a.body)
        self.assertEqual(a.publish(render), "published")
        self.assertEqual((len(output), len(a.uploads), len(a.threads)), (1, 1, 1))

        with self.assertRaises(ValueError):
            native.inspect(html + b"<script>unreviewed()</script>", a.saved)
        packed = native.DOCUMENT.search(html)[2]
        changed = deepcopy(doc)
        changed["after"]["extraction"]["entities"][0]["data"]["checks"][0] = "Unapproved unchanged text"
        for bad in (dict(doc, notices=["arbitrary metadata"]), dict(doc, after=doc["before"]), changed):
            forged = base64.b64encode(gzip.compress(native.view.canonical(bad)))
            with self.assertRaises(ValueError):
                native.inspect(html.replace(packed, forged), a.saved)
        with patch.object(native, "MAX_DOCUMENT", 10), self.assertRaises(ValueError):
            native.inspect(html, a.saved)

    def test_base_only_comparison_summary_and_local_review(self):
        # Recreate the PR comparison over two real commits. Never run the head extractor.
        with tempfile.TemporaryDirectory() as temp, tempfile.TemporaryDirectory() as checkout, chdir(checkout):
            env = dict(HOME=temp, PATH=os.environ["PATH"], XDG_CACHE_HOME=temp,
                       GIT_CONFIG_NOSYSTEM="1", GIT_AUTHOR_NAME="Synthetic",
                       GIT_AUTHOR_EMAIL="test@example.invalid", GIT_COMMITTER_NAME="Synthetic",
                       GIT_COMMITTER_EMAIL="test@example.invalid")

            def run(*args, data=None, success=True):
                result = subprocess.run(args, env=env, timeout=50, input=data, capture_output=True)
                self.assertEqual(result.returncode == 0, success, result.stderr[:250])
                return result

            run("git", "init", "-q")
            target = Path(".github/projections/journey-contracts")
            target.mkdir(parents=True)
            for file in ("projection.json", "extract.py"):
                shutil.copyfile(SOURCE / file, target / file)
            journeys = Path(native.view.extractor["JOURNEYS"])
            journeys.parent.mkdir(parents=True)
            Path(native.view.extractor["MATRIX"]).write_text(fixtures.MATRIX)
            for clue in ("ribbon", "lantern"):
                journeys.write_text(fixtures.JOURNEYS.format(clue))
                if clue == "lantern":
                    (target / "extract.py").write_text("raise SystemExit('untrusted extractor')\n")
                run("git", "add", ".github", "docs")
                run("git", "commit", "-qm", clue)
            base, head = run("git", "rev-list", "--reverse", "HEAD").stdout.decode().splitlines()
            run("git", "switch", "-q", "--detach", base)
            report = run(self.cli, "compare", "--trust", "--json", "-p", "journey-contracts",
                         "--definition-revision", base, f"{base}..{head}").stdout
            saved = native.inputs(native.LocalBlobs(), base, head)
            self.assertEqual(list(native.verify(json.loads(report), saved, producer=True)), ["J3"])
            review = run(sys.executable, "-I", native.__file__, "8", base, head)
            self.assertEqual(json.loads(review.stdout), saved)
            self.assertIn(native.approval(8, base, saved).encode(), review.stderr)
            check = (sys.executable, "-I", SOURCE / "check.py", base, head)
            summary = run(*check, data=report).stdout.decode()
            self.assertIn("Added **0** · Modified **1** · Removed **0**", summary)
            self.assertNotRegex(summary, r"(?i)kite|ribbon|lantern|https?://|J1\.1")
            self.assertFalse(list(Path.cwd().rglob("*.html")))
            for side in ("before", "after"):
                for field in ("scope", "revision", "unchanged"):
                    bad = json.loads(report)
                    if field == "scope":
                        bad[side]["provenance"]["execution"]["scope"].append("other.md")
                    elif field == "revision":
                        bad[side]["provenance"]["revision"]["commit"] = "f"*40
                    else:
                        bad[side]["extraction"]["entities"][0]["data"]["checks"] = ["Unapproved text"]
                    rejected = run(*check, data=json.dumps(bad).encode(), success=False)
                    self.assertEqual(rejected.stdout, b"")
                    self.assertNotIn(b"Unapproved text", rejected.stderr)


if __name__ == "__main__":
    unittest.main()
