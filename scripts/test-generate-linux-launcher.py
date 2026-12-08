#!/usr/bin/env python3
"""Synthetic local-only launcher generator tests; no system association changes."""
import importlib.util
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import time
import unittest
from unittest.mock import patch

MODULE = Path(__file__).with_name("generate-linux-launcher.py")
SPEC = importlib.util.spec_from_file_location("linux_launcher", MODULE)
launcher = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(launcher)


class LauncherTest(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix="campaign-launcher-test-")
        self.root = Path(self.temp.name)
        self.executable = self.root / "campaign-native"
        self.executable.write_text("#!/bin/sh\nexit 0\n", encoding="utf-8")
        self.executable.chmod(0o755)

    def tearDown(self):
        self.temp.cleanup()

    def test_local_entry_exact_no_association_or_registration(self):
        output = self.root / "campaign-manager.desktop"
        self.assertEqual(launcher.generate(self.executable, output), output)
        entry = output.read_text(encoding="utf-8")
        self.assertIn(f'Exec=/usr/bin/env -- "{self.executable}" %F\n', entry)
        self.assertNotIn("MimeType=", entry)
        self.assertNotIn("DBusActivatable=", entry)
        self.assertNotIn("inode/directory", entry)
        self.assertEqual(output.stat().st_mode & 0o777, 0o644)
        self.assertEqual(list(self.root.glob(".campaign-launcher-*")), [])

    def test_existing_dangling_and_competing_destinations_never_overwritten(self):
        existing = self.root / "existing.desktop"
        existing.write_text("existing", encoding="utf-8")
        with self.assertRaises(FileExistsError):
            launcher.generate(self.executable, existing)
        self.assertEqual(existing.read_text(), "existing")
        dangling = self.root / "dangling.desktop"
        dangling.symlink_to(self.root / "missing")
        with self.assertRaises(FileExistsError):
            launcher.generate(self.executable, dangling)
        self.assertTrue(dangling.is_symlink())
        competing = self.root / "competing.desktop"
        real_link = os.link

        def race(source, target, *args, **kwargs):
            Path(target).write_text("competing", encoding="utf-8")
            return real_link(source, target, *args, **kwargs)

        with patch.object(launcher.os, "link", side_effect=race):
            with self.assertRaises(FileExistsError):
                launcher.generate(self.executable, competing)
        self.assertEqual(competing.read_text(), "competing")
        self.assertEqual(list(self.root.glob(".campaign-launcher-*")), [])

    def test_reject_package_and_standard_installation_destinations(self):
        package = self.root / "synthetic.campaign"
        package.mkdir()
        with self.assertRaises(ValueError):
            launcher.generate(self.executable, package / "not-a-package-asset.desktop")
        data = self.root / "private-data"
        config = self.root / "private-config"
        for directory in (data / "applications", data / "mime", config / "autostart"):
            directory.mkdir(parents=True)
        with patch.dict(os.environ, {
            "XDG_DATA_HOME": str(data), "XDG_CONFIG_HOME": str(config),
        }):
            for directory in (data / "applications", data / "mime", config / "autostart"):
                with self.assertRaises(ValueError):
                    launcher.generate(self.executable, directory / "must-not-install.desktop")
                self.assertEqual(list(directory.iterdir()), [])
        with self.assertRaises(ValueError):
            launcher.generate(self.executable, self.root / "wrong-extension.txt")
        with self.assertRaises(ValueError):
            launcher.generate(self.executable, self.root / "line\nbreak.desktop")
        self.executable.chmod(0o644)
        with self.assertRaises(ValueError):
            launcher.generate(self.executable, self.root / "not-executable.desktop")

    @unittest.skipUnless(shutil.which("gio") and shutil.which("desktop-file-validate"),
                         "gio and desktop-file-validate required for actual launch proof")
    def test_actual_gio_launch_preserves_escaped_executable_and_literal_folder_argv(self):
        # Test the actual freedesktop parser, not Python shlex guessing.
        # The synthetic executable only records argv from this owned launch.
        # Filenames deliberately contain whitespace/Unicode and every tricky
        # Exec quoting character, including a literal field-code-like %f.
        tricky_dir = self.root / "stage 旅行 %f ; $ " / ('quotes" ' + chr(96) + " back\\slash '")
        tricky_dir.mkdir(parents=True)
        executable = tricky_dir / "campaign-native"
        executable.write_text(
            "#!/usr/bin/python3\n"
            "import json, os, sys\n"
            "from pathlib import Path\n"
            "Path(os.environ['CAPTURE_ARGV']).write_text(json.dumps(sys.argv, ensure_ascii=False), encoding='utf-8')\n",
            encoding="utf-8",
        )
        executable.chmod(0o755)
        package = self.root / (' 旅 "%f" $ ; ' + chr(96) + "' exact \\ path.campaign")
        package.mkdir()
        output = launcher.generate(executable, self.root / "local.desktop")
        subprocess.run(["desktop-file-validate", str(output)], check=True,
                       capture_output=True, text=True)
        capture = self.root / "captured.json"
        unrelated = self.root / "unrelated-cwd"
        unrelated.mkdir()
        env = dict(os.environ, CAPTURE_ARGV=str(capture), GSETTINGS_BACKEND="memory")
        for name in ("XDG_RUNTIME_DIR", "XDG_CONFIG_HOME", "XDG_DATA_HOME", "XDG_CACHE_HOME"):
            directory = self.root / name
            directory.mkdir(mode=0o700)
            env[name] = str(directory)
        # No inherited desktop/session activation targets.
        for name in ("DISPLAY", "WAYLAND_DISPLAY", "WAYLAND_SOCKET", "XAUTHORITY",
                     "DBUS_SESSION_BUS_ADDRESS", "DESKTOP_STARTUP_ID", "XDG_ACTIVATION_TOKEN"):
            env.pop(name, None)

        def launch(files):
            capture.unlink(missing_ok=True)
            subprocess.run(["gio", "launch", str(output), *files],
                           cwd=unrelated, env=env, check=True,
                           timeout=10, capture_output=True, text=True)
            deadline = time.monotonic() + 5
            while time.monotonic() < deadline:
                try:
                    return json.loads(capture.read_text(encoding="utf-8"))
                except (FileNotFoundError, json.JSONDecodeError):
                    time.sleep(0.05)
            self.fail("Synthetic launcher executable did not capture argv.")

        self.assertEqual(launch([]), [str(executable)])
        self.assertEqual(launch([str(package)]), [str(executable), str(package)])
        # %F lets the application's strict parser reject multiple folders in
        # one invocation. %f could instead fan out into separate processes.
        second = self.root / "second.campaign"
        second.mkdir()
        self.assertEqual(launch([str(package), str(second)]),
                         [str(executable), str(package), str(second)])
        self.assertFalse((self.root / "mimeapps.list").exists())


if __name__ == "__main__":
    unittest.main()
