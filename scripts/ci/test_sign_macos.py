"""Exercise the release signing script without a keychain, network or Apple tools."""

import os
from pathlib import Path
import runpy
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch


SCRIPT = Path(__file__).with_name("sign-macos.py")
HELPERS = ("campaign", "campaign-owner", "campaign-gm", "campaign-player", "campaign-puzzle")
SIGNING = dict(APPLE_CERTIFICATE_BASE64="Y2VydA==", APPLE_CERTIFICATE_PASSWORD="private-password",
               APPLE_TEAM_ID="EXAMPLE123")
NOTARY = dict(APPLE_API_KEY_BASE64="a2V5", APPLE_API_KEY_ID="EXAMPLE456",
              APPLE_API_ISSUER_ID="11111111-1111-1111-1111-111111111111")


class ReleaseSigning(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.app = Path(tmp.name) / "Campaign GM.app"
        binaries = self.app / "Contents/MacOS"
        binaries.mkdir(parents=True)
        for name in (*HELPERS, "campaign-launcher"):
            (binaries / name).touch()
        self.calls = []
        self.identity = b'  1) ' + b'A' * 40 + b' "Developer ID Application: Example (EXAMPLE123)"\n'
        self.response = b'{"status":"Accepted"}'
        self.fail = None

    def fake_tool(self, cmd, **kwargs):
        self.calls.append(cmd)
        self.assertTrue(kwargs["check"] and kwargs["capture_output"])
        self.assertGreater(kwargs["timeout"], 0)
        self.assertFalse(set(kwargs["env"]) & (SIGNING.keys() | NOTARY.keys()))
        operation = cmd[1]
        if operation == self.fail:
            raise subprocess.TimeoutExpired(cmd, 120, stderr=b"private-password")
        if operation == "list-keychains":
            return subprocess.CompletedProcess(cmd, 0, b'    "/original keychain"\n')
        if operation == "find-identity":
            return subprocess.CompletedProcess(cmd, 0, self.identity)
        if operation == "import":
            self.assertEqual(cmd[2].read_bytes(), b"cert")
        if operation == "notarytool":
            self.assertEqual(cmd[cmd.index("--key") + 1].read_bytes(), b"key")
            self.assertFalse(self.signing_dir().exists())
            return subprocess.CompletedProcess(cmd, 0, self.response)
        return subprocess.CompletedProcess(cmd, 0, b"")

    def signing_dir(self):
        return next(cmd[-1].parent for cmd in self.calls if cmd[1] == "create-keychain")

    def invoke(self, mode="notarized", **overrides):
        env = dict(GITHUB_EVENT_NAME="push", GITHUB_REF="refs/tags/v0.1.0", GITHUB_ACTIONS="true",
                   **SIGNING, **(NOTARY if mode == "notarized" else {}))
        env.update(overrides)
        with patch.dict(os.environ, env, clear=True), patch.object(sys, "platform", "darwin"), \
                patch.object(sys, "argv", [str(SCRIPT), str(self.app), mode]), \
                patch("signal.signal"), patch("os.umask"), patch("subprocess.run", self.fake_tool):
            runpy.run_path(str(SCRIPT), run_name="__main__")

    def test_sign_inside_out_then_only_notarize_if_requested(self):
        for mode in ("developer-id", "notarized"):
            self.calls.clear()
            self.invoke(mode)
            signed = [cmd for cmd in self.calls if cmd[1] == "--force"]
            self.assertEqual([cmd[-1].name for cmd in signed], [*HELPERS, self.app.name])
            for cmd in signed:
                self.assertIn("--timestamp", cmd)
                self.assertIn("runtime", cmd)
                self.assertIn("A" * 40, cmd)
                self.assertNotIn("--deep", cmd)
            self.assertFalse(self.signing_dir().exists())
            self.assertEqual(self.calls[-1][1:4], ["--verify", "--deep", "--strict"])
            apple = [cmd for cmd in self.calls if cmd[0] == "/usr/bin/xcrun"]
            if mode == "developer-id":
                self.assertFalse(apple)
            else:
                self.assertEqual([cmd[2] for cmd in apple], ["submit", "staple", "validate"])
                self.assertIn("--wait", apple[0])
                self.assertIn("--timeout", apple[0])
                self.assertFalse(apple[0][3].parent.exists())

    def test_reject_before_accessing_credentials_or_tools(self):
        for key in (*SIGNING, *NOTARY):
            with self.assertRaises(SystemExit):
                self.invoke(**{key: ""})
        for overrides in (dict(GITHUB_EVENT_NAME="pull_request"), dict(GITHUB_REF="refs/heads/main"),
                          dict(APPLE_CERTIFICATE_BASE64="!"), dict(APPLE_API_ISSUER_ID="invalid"),
                          dict(mode="developer-id", **NOTARY), dict(mode="ad-hoc")):
            with self.assertRaises(SystemExit):
                self.invoke(**overrides)
        (self.app / "Contents/MacOS/campaign-debug").touch()
        with self.assertRaises(SystemExit):
            self.invoke()
        self.assertFalse(self.calls)

    def test_keychain_cleanup_and_safe_errors(self):
        for self.fail in ("import", "--force", "delete-keychain"):
            self.calls.clear()
            with self.assertRaises(SystemExit) as error:
                self.invoke()
            self.assertNotIn("private-password", str(error.exception))
            self.assertEqual(self.calls[-2][1], "delete-keychain")
            self.assertEqual(self.calls[-1][1:], ["list-keychains", "-d", "user", "-s", "/original keychain"])
            self.assertFalse(self.signing_dir().exists())

    def test_wrong_team(self):
        with self.assertRaises(SystemExit):
            self.invoke(APPLE_TEAM_ID="OTHER12345")
        self.assertNotIn("--force", [cmd[1] for cmd in self.calls])

    def test_only_staple_accepted_results(self):
        for self.response in (b'{"status":"Invalid"}', b'{"status":"In Progress"}', b"invalid JSON"):
            with self.assertRaises(SystemExit):
                self.invoke()
            self.assertEqual(self.calls[-1][1], "notarytool")
            self.assertFalse(self.calls[-1][3].parent.exists())
        self.response = b'{"status":"Accepted"}'
        self.fail = "stapler"
        with self.assertRaises(SystemExit):
            self.invoke()


if __name__ == "__main__":
    unittest.main()
