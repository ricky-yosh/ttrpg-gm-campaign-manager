"""Direct Debug checks. No generator or production secrets in these trials."""
import gzip
import hashlib
import json
import os
import platform
import plistlib
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

from lab.host import ROOT, Trial, Problem

ARM = dict(fault="save.before_commit", key="k9")
A = "0000ff" * 4
B = "ffffff" + "0000ff" * 3


def note(t, key="k9"):
    row = t.rpc("record.get", {"id": "note:one"})
    session = t.rpc("record.get", {"id": "session:one"})
    return t.mutation(key, {row["id"]: row["version"], session["id"]: session["version"]},
                      rows=[dict(id=row["id"], body=dict(session=session["id"], text="SECRET-FAIL-4"))])


def state(t, key="k9"):
    rows = t.snapshot()
    return dict(head=t.rpc("state.head"), rows=rows, activity=t.rpc("activity.list"),
                receipt=t.rpc("receipt.get", {"key": key}), history=t.rpc("history.status"),
                media=[t.rpc("media.get", {"digest": rows[k]["body"]["image"]}) for k in ("map:a", "map:b")])


class Debug(unittest.TestCase):
    def trial(self, **options):
        trial = Trial(**options)
        self.addCleanup(self.archive, trial)
        return trial

    def archive(self, t):
        # Retain synthetic evidence outside both the scratch campaign and
        # the user's diagnostic reports, including on a failing assertion.
        if not t.trace:
            return
        directory = ROOT / "build/debug-trials"
        directory.mkdir(mode=0o700, exist_ok=True)
        artifacts = [t.campaign, t.release / "campaign-owner", Path(__file__), Path(__file__).with_name("host.py")]
        if not t.distribution:
            artifacts.extend([t.lab, t.dev / "campaign-debug"])
        hashes = {p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in artifacts}
        path = directory / f"{self._testMethodName}-{t.root.name}.json.gz"
        with gzip.open(path, "xt", compresslevel=3) as stream:
            json.dump(dict(test=self.id(), os=platform.system(), arch=platform.machine(), python=sys.version,
                           sha256=hashes, trace=t.trace), stream)

    def check_error(self, kind, call, *args, **kwargs):
        with self.assertRaises(Problem) as caught:
            call(*args, **kwargs)
        self.assertEqual(caught.exception.kind, kind)
        return caught.exception

    def retry_once(self, t, params):
        prior = int(t.rpc("state.head")["revision"])
        saved = t.cli("campaign.edit", params)
        self.assertEqual(saved["revision"], str(prior + 1))
        self.assertEqual(t.cli("campaign.edit", params), saved)
        self.assertEqual(t.rpc("state.head")["revision"], saved["revision"])
        self.assertEqual(t.rpc("receipt.get", {"key": params["key"]})["receipt"], saved)

    def test_j1_s8_disposable_targets(self):
        with tempfile.TemporaryDirectory() as external:
            sentinel = Path(external) / "sentinel"
            sentinel.write_bytes(b"outside")
            with self.assertRaises(KeyboardInterrupt):
                with self.trial() as t, self.trial() as other:
                    roots = [t.root, other.root]
                    help_text = t.run(t.dev / "campaign-debug", "--help").stdout
                    self.assertIn(b"seed large-v1 --seed", help_text)
                    self.assertIn(b"arm save.before_commit --key", help_text)
                    bad = t.debug("seed", "large-v1", "--seed", "17", "--package", external, check=False)
                    self.assertNotEqual(bad.returncode, 0)
                    self.assertEqual(t.rpc("state.head")["revision"], "0")
                    with other.ordinary_socket() as crossed:
                        rejected = t.run(t.dev / "campaign-debug", "arm", "save.before_commit", "--key", "k9",
                                         sockets=(t.test.sock, crossed), check=False)
                    self.assertNotEqual(rejected.returncode, 0)
                    self.assertIn(b"binding.mismatch", rejected.stderr)
                    self.assertEqual(t.fault()["armed"], "")
                    self.check_error("access.denied", t.test.call, "hello", other.test_binding())
                    self.check_error("method.not_found", t.test.call, "presenter.start", {})
                    self.check_error("invalid.params", t.test.call, "debug.arm", dict(ARM, path=external))
                    t.stop()
                    t.package.rename(t.root / "closed.campaign")
                    t.package.symlink_to(external, target_is_directory=True)
                    with self.assertRaises(ValueError):
                        t.launch()
                    raise KeyboardInterrupt
            for root in roots:
                self.assertFalse(root.exists())
            self.assertEqual(list(Path(external).iterdir()), [sentinel])
            self.assertEqual(sentinel.read_bytes(), b"outside")

    def test_j1_m9_apply_rollback_and_retry(self):
        with self.trial() as t:
            t.clue()
            floor = dict(id="floor", kind="floor", x=0, y=0, width=1, height=1, color="70aabb")
            inn = dict(id="asset:inn", name="Inn", version="1", origin="tracing", kind="group",
                       width=1, height=1, parts=[floor])
            edits = [dict(asset=inn), dict(place=dict(id="inn", asset="asset:inn", x=0, y=0))]
            offer = t.cli("map.propose", dict(map="map:a", version="1", sceneVersion="0", operations=edits))
            ref = dict(id=offer["id"], version=offer["version"])
            review = t.gm("map.review", ref)
            params = dict(campaign=t.binding["campaign"], epoch=t.binding["epoch"],
                          key="k9", digest=offer["digest"], **ref)
            before = state(t)
            t.arm("k9")
            self.check_error("access.denied", t.rpc, "map.apply", params)
            self.check_error("storage.write_failed", t.gm, "map.apply", params)
            self.assertEqual(t.fault(), dict(armed="", hits=1, last="k9"))
            self.assertEqual(state(t), before)
            self.assertEqual(t.gm("map.review", ref), review)
            receipt = t.gm("map.apply", params)
            self.assertTrue(receipt["undoable"])
            self.assertEqual(t.gm("map.apply", params), receipt)
            self.assertEqual(t.rpc("state.head")["revision"], "2")
            for row in review["after"]:
                self.assertEqual(t.gm_data("record.get", dict(id=row["id"]))["body"], row["body"])

    def test_j2_s6_fault_targets_one_write(self):
        with self.trial() as t:
            t.clue()
            self.assertEqual(t.arm("k9"), dict(armed="k9", hits=0, last=""))
            t.cli("npc.update", t.mutation("other", {"npc:one": "1"}, patch=dict(id="npc:one", name="Rook")))
            self.assertEqual(t.fault()["armed"], "k9")
            params = note(t)
            before = state(t)
            self.check_error("storage.write_failed", t.cli, "campaign.edit", params)
            self.assertEqual(t.fault(), dict(armed="", hits=1, last="k9"))
            self.assertEqual(state(t), before)
            self.retry_once(t, params)
            self.assertEqual(t.fault()["hits"], 1)
            self.assertNotEqual(t.debug("arm", "save.before_commit", "--key", "k9", check=False).returncode, 0)
            self.assertEqual(t.fault()["armed"], "")

    def test_j2_s6_unused_arms_expire(self):
        for restart in (False, True):
            with self.subTest(restart=restart), self.trial() as t:
                t.clue()
                params = note(t)
                self.assertEqual(t.arm("k9")["armed"], "k9")
                if restart:
                    t.restart()  # Also sends the previous binding before the new handshake.
                    self.assertEqual(t.fault(), dict(armed="", hits=0, last=""))
                else:
                    t.disconnect_debug()
                self.retry_once(t, params)

    def test_j2_s6_release_artifacts(self):
        release = ROOT / "build/release"
        manifest = json.loads((release / "manifest.json").read_text())
        build = manifest["build"]
        self.assertIs(type(build), int)
        self.assertTrue(10_000 <= build < 100_000_000)
        if "CGM_BUILD_NUMBER" in os.environ:
            self.assertEqual(str(build), os.environ["CGM_BUILD_NUMBER"])
        self.assertTrue(manifest["revision"])
        self.assertTrue(manifest["compiler"])
        names = set(manifest["files"])
        self.assertEqual({p.name for p in release.iterdir()}, names | {"manifest.json"})
        expected = {"campaign", "campaign-owner"}
        if sys.platform == "darwin":
            expected.update({"campaign-gm", "campaign-player", "campaign-launcher", "campaign-puzzle"})
            contents = ROOT / "build/Campaign GM.app/Contents"
            executables = contents / "MacOS"
            subprocess.run(["/usr/bin/codesign", "--verify", "--deep", "--strict", contents.parent], check=True)
            signature = subprocess.check_output(["/usr/bin/codesign", "-dv", contents.parent], stderr=subprocess.STDOUT)
            self.assertIn(b"Signature=adhoc", signature.splitlines())
            self.assertEqual({p.name for p in contents.iterdir()}, {"MacOS", "Resources", "Info.plist", "_CodeSignature"})
            self.assertEqual({p.name for p in (contents / "_CodeSignature").iterdir()}, {"CodeResources"})
            self.assertEqual({p.name for p in (contents / "Resources").iterdir()}, {"manifest.json", "LICENSE"})
            self.assertEqual({p.name for p in executables.iterdir()}, expected)
            self.assertEqual(json.loads((contents / "Resources/manifest.json").read_bytes()),
                             {key: manifest[key] for key in ("build", "compiler", "revision")})
            info = plistlib.loads((contents / "Info.plist").read_bytes())
            major, minor, patch = map(int, info["CFBundleVersion"].split("."))
            self.assertTrue(1 <= major <= 9999 and 0 <= minor <= 99 and 0 <= patch <= 99)
            self.assertEqual(major * 10000 + minor * 100 + patch, build)
            self.assertEqual(info["CFBundleExecutable"], "campaign-launcher")
            self.assertEqual(info["CFBundlePackageType"], "APPL")
            kind, = info["UTExportedTypeDeclarations"]
            self.assertIn("com.apple.package", kind["UTTypeConformsTo"])
            self.assertEqual(kind["UTTypeTagSpecification"]["public.filename-extension"], ["campaign"])
            doc, = info["CFBundleDocumentTypes"]
            self.assertEqual(doc["LSItemContentTypes"], [kind["UTTypeIdentifier"]])
            self.assertEqual(doc["CFBundleTypeRole"], "Editor")
            self.assertTrue(doc["LSTypeIsPackage"])
        self.assertEqual(names, expected)
        inspect = ["otool", "-L"] if sys.platform == "darwin" else ["readelf", "-d"]
        checks = [(release / name, digest) for name, digest in manifest["files"].items()]
        if sys.platform == "darwin":
            for name, digest in manifest["files"].items():
                bundled = executables / name
                self.assertFalse(bundled.is_symlink())
                if name == "campaign-launcher":
                    checks.append((bundled, manifest["appLauncherSha256"]))
                else:
                    self.assertEqual(hashlib.sha256(bundled.read_bytes()).hexdigest(), digest)
        for path, pinned in checks:
            self.assertFalse(path.is_symlink())
            data = path.read_bytes()
            self.assertEqual(hashlib.sha256(data).hexdigest(), pinned)
            linked = subprocess.check_output([*inspect, path])
            symbols = subprocess.check_output(["nm", "-g", path])
            for marker in (
                b"campaign-debug", b"campaign-lab-owner", b"labowner", b"labtool", b"--receiver",
                b"debug.arm", b"debug.binding", b"debug.status", b"save.before_commit", b"large-v1",
                b"clue-v1", b"presenter-v1", b"host-v1", b"pkg/verify/", b"verify.ShrinkCursor",
                b"verification.advance", b"campaign-tear", b"test-inspector",
            ):
                if any(marker in part for part in (data, linked, symbols)):
                    self.fail(f"test-only marker {marker!r} in {path.name}")

    def test_j2_s7_emitting_build(self):
        with self.trial() as t:
            t.stop()
            release = json.loads((t.release / "manifest.json").read_bytes())
            self.assertNotEqual(release["build"], 1)
            manifest = t.package / "manifest.json"
            future = json.loads(manifest.read_bytes())
            future["format"] = 2
            manifest.write_text(json.dumps(future))
            # Neither emitter nor exporter may consult an ambient build override.
            t.env["CGM_BUILD_NUMBER"] = "12345"
            for folder in (t.dev, t.release):
                failure = t.run(folder / "campaign-owner", t.package, check=False)
                self.assertNotEqual(failure.returncode, 0)
                self.assertEqual(failure.stderr, b"package.invalid\n")
            listing = json.loads(t.run(t.campaign, "diagnostics", "list", "--json").stdout)
            self.assertFalse(listing["gap"])
            self.assertCountEqual([row["build"] for row in listing["incidents"]], [1, release["build"]])
            for row in listing["incidents"]:
                self.assertEqual(row["kind"], "package.invalid")
                args = (t.campaign, "diagnostics", "export", row["reference"])
                text = t.run(*args).stdout.decode().rstrip("\n")
                self.assertTrue(text.startswith(f"Campaign GM build {row['build']} on "))
                self.assertNotIn(release["revision"], text)
                self.assertEqual(json.loads(t.run(*args, "--json").stdout), {"text": text})

    def test_j2_s6_ordinary_denial(self):
        for distribution in (False, True):
            with self.subTest(distribution=distribution), self.trial(distribution=distribution) as t:
                t.clue()
                params = note(t)
                methods = t.rpc("catalog.methods")
                help_text = t.run(t.campaign, "--help", "--json").stdout.lower()
                for text in [help_text, json.dumps(methods).encode()] + [
                    json.dumps(t.rpc("catalog.describe", {"method": m})).encode() for m in methods
                ]:
                    for name in [b"debug.", b"save.before_commit", b"large-v1", b"--receiver"]:
                        self.assertNotIn(name, text)
                for command in [[t.campaign, "--receiver"], [t.release / "campaign-owner", "--receiver", t.package]]:
                    self.assertNotEqual(t.run(*command, check=False).returncode, 0)
                before = state(t)
                t.rpc("state.watch", dict(epoch=t.binding["epoch"], after=before["head"]["revision"]))
                e = self.check_error("method.not_found", t.data.call, "debug.arm", ARM, request_id="d1")
                self.assertEqual(e.code, -32601)
                self.check_error("method.not_found", t.rpc, "debug.arm", dict(ARM, role="lab"))
                self.check_error("method.not_found", t.rpc, "catalog.describe", {"method": "debug.arm"})
                self.assertEqual(state(t), before)
                self.assertEqual(t.data.events, [])
                if not distribution:
                    self.assertEqual(t.gm("presenter.status")["mode"], "stopped")
                    self.assertEqual(t.fault(), dict(armed="", hits=0, last=""))
                self.retry_once(t, params)
                self.assertEqual(len(t.data.events), 1)

    def large_graph(self, t):
        t.clue()
        result = t.debug("seed", "large-v1", "--seed", "17")
        self.assertEqual(result, dict(recipe="large-v1", seed=17, groups=50, npcs=5000,
                                     factions=50, affiliations=5000, notes=50, pins=1000))
        t.restart()
        self.assertEqual(t.rpc("state.head")["revision"], "51")
        rows = t.snapshot()
        expected = {"map:lands", "npc:one", "note:one", "session:one"}
        for key, pixels in (("a", A), ("b", B)):
            expected.update({f"map:{key}", f"fog:{key}", f"token:{key}"})
            image = b"P6\n2 2\n255\n" + bytes.fromhex(pixels)
            digest = hashlib.sha256(image).hexdigest()
            self.assertEqual(rows[f"map:{key}"]["body"]["image"], digest)
            self.assertEqual(t.rpc("media.get", {"digest": digest})["hex"], image.hex())
        for f in range(50):
            faction = f"faction:f{f}"
            expected.update({faction, f"note:n{f}"})
            self.assertEqual(rows[faction]["body"]["name"], f"Guild {f}")
            private = rows[f"note:n{f}"]["body"]
            self.assertEqual(private["links"], [faction])
            self.assertEqual(private["session"], "session:one")
            self.assertEqual(private["text"], f"PRIVATE-NOTE-{f}")
            roster = []
            for index in range(100):
                n = (100 * f + 17 + index) % 5000
                npc = f"npc:n{n}"
                edge = f"affiliation:a{n}"
                expected.update({npc, edge})
                roster.append(npc)
                self.assertEqual(rows[npc]["body"]["name"], f"Ranger {n}")
                rel = rows[edge]["body"]
                self.assertEqual([rel["npc"], rel["faction"], rel["kind"]], [npc, faction, "membership"])
                if index < 20:
                    pin = f"pin:p{n}"
                    expected.add(pin)
                    body = rows[pin]["body"]
                    self.assertEqual([body["map"], body["target"], body["x"], body["y"]],
                                     ["map:lands", npc, n % 100, n // 100])
            self.assertEqual(t.rpc("roster.get", {"id": faction})["members"], sorted(roster))
        self.assertSetEqual({k for k in rows if not k.startswith(("links", "members:"))}, expected)
        return rows

    def quiet(self, t):
        events = t.drain()
        self.assertEqual([e["kind"] for e in events], ["wire"])
        self.assertEqual(events[0]["value"], dict(generation=t.generation, deadline=t.deadline))

    def test_capture_plane_larger_than_one_ipc_message(self):
        with self.trial(debug=False) as t:
            # Six chunks with a short tail. A single swap envelope containing
            # the whole plane would exceed the 1 MiB IPC limit.
            width, height = 512, 383
            pixels = ("000000" * 256 + "0000ff" * 256) * height
            rows = {"map:m": dict(name="Field", width=width, height=height, fogWidth=2, fogHeight=1),
                    "fog:m": dict(map="map:m", cells="8")}
            t.rpc("campaign.edit", t.mutation("field", dict.fromkeys(rows, "0"),
                  rows=[dict(id=k, body=v) for k, v in rows.items()]))
            generation = t.start()["generation"]
            stage = t.gm("presenter.stage", dict(generation=generation, source="map:m"))
            token = dict(generation=generation, stage=stage["stage"])
            for offset in range(0, len(pixels), 196608):
                part = t.gm("presenter.preview", dict(token, offset=offset))
                self.assertTrue(part["pixels"] == pixels[offset:offset + 196608], offset)
            approval = dict(token, digest=stage["digest"])
            t.gm("presenter.review", approval)
            t.gm("presenter.publish", approval)
            events = t.drain()
            self.assertEqual([e["kind"] for e in events], ["wire"] * 7 + ["swap", "ack", "wire"])
            observed = [e["value"] for e in t.trace if e["channel"] == "receiver"]
            digest = hashlib.sha256(bytes.fromhex(pixels)).hexdigest()
            self.assertEqual(observed, [dict(kind="swap", width=width, height=height, rgbHash=digest, redraw=True)])
            self.assertTrue(events[-3] == dict(kind="swap", width=width, height=height, pixels=pixels, redraw=True))
            self.assertEqual(json.loads(events[-2]["raw"]), dict(generation=generation, frame=1, digest=stage["digest"]))
            t.gm("presenter.stop", dict(generation=generation))
            self.assertEqual(t.blank(), [{"kind": "blank"}])

    def publish_and_pause(self, t):
        generation = t.start()["generation"]
        stage = t.gm("presenter.stage", dict(generation=generation, source="map:a"))
        token = dict(generation=generation, stage=stage["stage"])
        self.assertEqual(t.gm("presenter.preview", dict(token, offset=0))["pixels"], A)
        approval = dict(token, digest=stage["digest"])
        t.gm("presenter.review", approval)
        t.gm("presenter.publish", approval)
        events = t.drain()
        self.assertEqual([e["kind"] for e in events], ["wire", "wire", "swap", "ack", "wire"])
        self.assertEqual(events[2], dict(kind="swap", width=2, height=2, pixels=A, redraw=True))
        t.gm("presenter.pause", dict(generation=generation))
        stage = t.gm("presenter.stage", dict(generation=generation, source="map:b"))
        self.assertEqual(t.gm("presenter.preview", dict(generation=generation, stage=stage["stage"], offset=0))["pixels"], B)
        self.quiet(t)
        held = t.gm("presenter.status")
        self.assertEqual((held["mode"], held["live"], held["digest"]), ("paused", approval["digest"], stage["digest"]))
        return held

    def test_j2_s6_paused_denial_and_receiver_rearm(self):
        with self.trial() as t:
            t.clue()
            held = self.publish_and_pause(t)
            self.check_error("method.not_found", t.gm_data, "debug.arm", ARM)
            self.check_error("access.denied", t.gm_data, "presenter.resume", {})
            t.gm_data("campaign.edit", note(t))
            self.assertEqual(t.rpc("activity.list")["groups"][-1]["origin"], "gm")
            self.assertEqual(t.gm("presenter.status"), held)
            self.quiet(t)
            approval = {k: held[k] for k in ("generation", "digest", "stage")}
            t.gm("presenter.review", approval)
            t.gm("presenter.resume", approval)
            events = t.drain()
            self.assertEqual([e["kind"] for e in events], ["wire", "swap", "ack", "wire"])
            self.assertEqual(events[1]["pixels"], B)
            t.gm("presenter.stop", {"generation": t.generation})
            self.assertEqual(t.blank(), [{"kind": "blank"}])
            start = t.start()
            self.assertNotEqual(start["generation"], held["generation"])
            self.assertEqual(start["live"], "")
            self.assertEqual([set(e["value"]) for e in t.drain()], [{"generation", "deadline"}] * 2)

    def report(self, t):
        listing = json.loads(t.run(t.campaign, "diagnostics", "list", "--json").stdout)
        self.assertEqual(len(listing["incidents"]), 1)
        ref = listing["incidents"][0]["reference"]
        command = [t.campaign, "diagnostics", "export", ref]
        report = json.loads(t.run(*command, "--json").stdout)["text"]
        self.assertIn("storage.write_failed", report)
        self.assertEqual(t.run(*command).stdout.decode().strip(), report)
        records = [p.read_bytes() for p in (t.root / "state/diagnostics").rglob("*") if p.is_file()]
        self.assertTrue(records)
        for data in [json.dumps(listing).encode(), report.encode(), *records]:
            for marker in [b"SECRET", b"PRIVATE", b"map:b", B.encode(), b"note:one"]:
                self.assertNotIn(marker, data)
        return report

    def test_j1_s8_s9_reopened_graph_and_paused_rollback(self):
        with self.trial() as first:
            manifest = self.large_graph(first)
        with self.trial() as t:
            self.assertEqual(self.large_graph(t), manifest)
            params = note(t)
            head = t.rpc("state.head")
            cursor = dict(epoch=head["epoch"], after=head["revision"])
            t.rpc("state.watch", cursor)
            held = self.publish_and_pause(t)
            self.assertEqual(t.arm("k9"), dict(armed="k9", hits=0, last=""))
            self.check_error("storage.write_failed", t.cli, "campaign.edit", params)
            self.assertEqual(t.fault(), dict(armed="", hits=1, last="k9"))
            self.assertEqual(t.rpc("state.head"), head)
            self.assertIsNone(t.rpc("receipt.get", {"key": "k9"})["receipt"])
            self.assertEqual(json.loads(t.rpc("state.changesSince", cursor)["data"])["groups"], [])
            self.assertEqual(t.data.events, [])
            self.quiet(t)
            report = self.report(t)
            self.quiet(t)
            self.assertEqual(t.gm("presenter.status"), held)
            self.assertEqual(t.snapshot(), manifest)
            self.quiet(t)
            checkpoint = len(t.trace)
            t.kill()
            self.assertEqual([line["value"] for line in t.trace[checkpoint:] if line["channel"] == "player"],
                             [{"kind": "blank"}])
            self.assertEqual(self.report(t), report)
            t.launch()
            self.assertEqual(self.report(t), report)
            self.assertEqual(t.snapshot(), manifest)
            self.assertIsNone(t.rpc("receipt.get", {"key": "k9"})["receipt"])
            self.assertEqual(t.gm("presenter.status")["mode"], "stopped")
            self.retry_once(t, params)
            self.assertEqual(t.rpc("record.get", {"id": "note:one"})["body"]["text"], "SECRET-FAIL-4")
            self.assertEqual(t.fault(), dict(armed="", hits=0, last=""))
            self.assertEqual(t.gm("presenter.status")["mode"], "stopped")
