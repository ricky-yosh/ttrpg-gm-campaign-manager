"""Exercise registration in a disposable checkout. Never run the supplied Blood code."""

import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest


ROOT = Path(__file__).resolve().parents[2]


class Registration(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.work = Path(tmp.name).resolve()
        self.root = self.work / "checkout"
        self.pkg = self.root / "pkg"
        self.script = self.root / "scripts/puzzles.py"
        self.script.parent.mkdir(parents=True)
        shutil.copyfile(ROOT / "scripts/puzzles.py", self.script)
        self.lock = self.script.with_name("puzzles.lock.json")
        self.lock.write_text("{}\n")
        self.catalog = self.pkg / "puzzle/catalog.blood"
        self.registry = self.pkg / "puzzlehost/registry.blood"
        for path in (self.catalog, self.registry):
            path.parent.mkdir(parents=True)
        self.source = self.work / "gamelanterns"
        shutil.copytree(ROOT / "pkg/gamelanterns", self.source)
        self.target = self.pkg / self.source.name

    def snapshot(self):
        return {p: (p.stat().st_ino, p.read_bytes()) for p in self.root.rglob("*") if p.is_file()}

    def cli(self, *args, reject=False):
        if reject:
            before = self.snapshot()
        run = subprocess.run([sys.executable, self.script, *args], cwd=self.root, text=True, capture_output=True)
        self.assertEqual(run.returncode, 2 if reject else 0, run.stderr)
        if reject:
            self.assertEqual(self.snapshot(), before)

    def variant(self, name, identifier, version):
        source = self.work / name
        source.mkdir()
        for path in self.source.glob("*.blood"):
            (source / path.name).write_text(path.read_text().replace(self.source.name, name))
        data = json.loads((self.source / "puzzle.json").read_bytes())
        (source / "puzzle.json").write_text(json.dumps(dict(data, id=identifier, version=version)))
        return source

    def definitions(self):
        raw = self.catalog.read_text().split('r#"', 1)[1]
        self.assertEqual(raw.count('"#'), 1)
        return json.loads(raw.removesuffix('"#\n'))

    def test_reinstall_and_refresh_are_idempotent_and_restore_stale_outputs(self):
        self.cli("--install", self.source)
        before = self.snapshot()
        self.cli("--check")
        self.cli("--install", self.source)
        self.cli("--refresh")
        self.assertEqual(self.snapshot(), before)
        self.catalog.write_text("stale")
        self.registry.unlink()
        self.cli("--check", reject=True)
        self.cli("--refresh")
        self.cli("--check")
        for path in (self.catalog, self.registry):
            self.assertEqual(path.read_bytes(), before[path][1])

    def test_immutable_bindings_and_test_only_edits(self):
        self.cli("--install", self.source)
        self.cli("--install", self.variant("gamealias", "nine-lanterns", 1), reject=True)
        for path in (self.source / "game.blood", self.target / "game.blood", self.target / "puzzle.json"):
            saved = path.read_bytes()
            path.write_bytes(saved + b"\n")
            self.cli("--install", self.source, reject=True)
            if path.parent == self.target:
                self.cli("--check", reject=True)
                self.cli("--refresh", reject=True)
            path.write_bytes(saved)
        tests = self.target / "game_tests.blood"
        tests.write_text(tests.read_text() + "\n")
        self.cli("--check")
        self.cli("--install", self.source, reject=True)

    def test_in_place_registration_and_versions_share_no_namespace(self):
        self.source.rename(self.target)
        self.cli("--install", self.target)
        shutil.copytree(self.target, self.source)
        next_release = self.variant("gamelanterns2", "nine-lanterns", 2)
        self.cli("--install", next_release)
        third = self.variant("gamefirst", "a-game", 1)
        third.rename(self.pkg / third.name)
        self.cli("--check", reject=True)
        self.cli("--refresh", reject=True)
        self.cli("--install", self.pkg / third.name)
        self.cli("--check")
        releases = [(d["id"], d["version"]) for d in self.definitions()]
        self.assertEqual(releases, [("nine-lanterns", 1), ("a-game", 1), ("nine-lanterns", 2)])
        self.assertEqual(len({d["digest"] for d in self.definitions()}), 3)
        self.assertTrue(self.target.exists())

    def test_catalog_contains_only_data_even_with_raw_delimiters(self):
        path = self.source / "puzzle.json"
        data = json.loads(path.read_bytes())
        data["title"] = '"# pub fn main() { $x } //'
        data["tiles"][0]["glyph"] = ["######"] * 6
        path.write_text(json.dumps(data))
        self.cli("--install", self.source)
        result, = self.definitions()
        self.assertRegex(result.pop("digest"), r"^[0-9a-f]{64}$")
        self.assertEqual(data, result)
        self.assertNotIn("pub fn main", self.registry.read_text())
        self.assertNotIn("gamelanterns", self.catalog.read_text())

    def test_invalid_metadata(self):
        path = self.source / "puzzle.json"
        data = json.loads(path.read_bytes())
        tile, setting = data["tiles"][0], data["settings"][0]
        for change in [
            dict(api=True), dict(api=2), dict(id="../game"), dict(id="x" * 49), dict(version=65536),
            dict(version=1.0), dict(title="bad\nname"), dict(button=" "), dict(instructions="é" * 129),
            dict(columns=5), dict(rows=0), dict(tiles=[tile]), dict(tiles=[tile, tile]), dict(unknown=1),
            dict(tiles=[dict(tile, glyph=["#"] * 6), data["tiles"][1]]),
            dict(tiles=[dict(tile, color="ZZZZZZ"), data["tiles"][1]]),
            dict(settings=[]), dict(settings=[setting, setting]), dict(settings=[dict(setting, goal=512)]),
            dict(settings=[dict(setting, initial=False)]), dict(settings=[dict(setting, goal=0)]),
        ]:
            with self.subTest(change=change):
                path.write_text(json.dumps(dict(data, **change)))
                self.cli("--install", self.source, reject=True)
        path.write_text(json.dumps(data).replace('"goal":', '"goal": 42, "goal":'))
        self.cli("--install", self.source, reject=True)

    def test_reject_unreviewed_sources_and_bindings(self):
        for filename, change in (("package.blood", "ffi: Ffi {}"), ("game.blood", "namespace puzzle"),
                                 ("game_tests.blood", "extern service Host {}")):
            path = self.source / filename
            saved = path.read_bytes()
            path.write_bytes(saved + change.encode())
            self.cli("--install", self.source, reject=True)
            path.write_bytes(saved)
        (self.source / "extra.c").touch()
        self.cli("--install", self.source, reject=True)
        self.lock.write_text('{"nine-lanterns@1":{"name":"../../gamelanterns","digest":"x"}}')
        self.cli("--refresh", reject=True)

    def test_reject_oversized_source_before_registration(self):
        with (self.source / "game.blood").open("ab") as game:
            game.write(b" " * 1024 * 1024)
        self.cli("--install", self.source, reject=True)

    def test_reject_input_output_and_parent_links_before_any_change(self):
        self.target.symlink_to(self.source, target_is_directory=True)
        self.cli("--install", self.source, reject=True)
        self.target.unlink()
        alias = self.work / "alias"
        alias.symlink_to(self.work, target_is_directory=True)
        self.cli("--install", alias / self.source.name, reject=True)
        path = self.source / "game.blood"
        sentinel = self.work / "outside"
        path.rename(sentinel)
        path.symlink_to(sentinel)
        self.cli("--install", self.source, reject=True)
        path.unlink()
        os.link(sentinel, path)
        self.cli("--install", self.source, reject=True)
        path.unlink()
        sentinel.rename(path)
        sentinel.write_text("preserve")
        self.registry.symlink_to(sentinel)
        self.cli("--install", self.source, reject=True)
        self.registry.unlink()
        self.registry.parent.rmdir()
        self.registry.parent.symlink_to(self.work, target_is_directory=True)
        self.cli("--install", self.source, reject=True)
        self.assertEqual(sentinel.read_text(), "preserve")
        self.assertFalse((self.work / "registry.blood").exists())


if __name__ == "__main__":
    unittest.main()
