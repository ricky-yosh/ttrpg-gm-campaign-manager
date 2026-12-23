"""Re-sign a validated, extracted Campaign GM.app in the protected release job."""

import base64
import json
import os
from pathlib import Path
import re
import secrets
import shlex
import signal
import subprocess
import sys
import tempfile
import uuid


SECURITY = "/usr/bin/security"
CODESIGN = "/usr/bin/codesign"
XCRUN = "/usr/bin/xcrun"
SIGNING = ("APPLE_CERTIFICATE_BASE64", "APPLE_CERTIFICATE_PASSWORD", "APPLE_TEAM_ID")
NOTARY = ("APPLE_API_KEY_BASE64", "APPLE_API_KEY_ID", "APPLE_API_ISSUER_ID")
HELPERS = ("campaign", "campaign-owner", "campaign-gm", "campaign-player", "campaign-puzzle")


def run(tool, operation, *args, timeout=120):
    # Neither subprocess output nor exception strings are safe to log. Some
    # security commands require a password argument. Use an isolated runner.
    env = {key: os.environ[key] for key in ("HOME", "TMPDIR") if key in os.environ}
    env["PATH"] = "/usr/bin:/bin:/usr/sbin:/sbin"
    try:
        return subprocess.run(
            [tool, operation, *args], env=env, stdin=subprocess.DEVNULL,
            capture_output=True, timeout=timeout, check=True,
        ).stdout
    except (OSError, subprocess.SubprocessError):
        raise SystemExit(f"{Path(tool).name} {operation} failed or timed out") from None


def credentials(mode):
    values = {name: os.environ.pop(name, "") for name in SIGNING + NOTARY}
    certificate, password, team = (values[name] for name in SIGNING)
    key, key_id, issuer = (values[name] for name in NOTARY)
    if not certificate.strip() or not password or not re.fullmatch("[A-Z0-9]{10}", team):
        raise SystemExit("Missing or invalid Developer ID configuration")
    if mode == "notarized":
        if not key.strip() or not re.fullmatch("[A-Z0-9]{10,}", key_id) or not issuer:
            raise SystemExit("Missing or invalid App Store Connect team key configuration")
        issuer = str(uuid.UUID(issuer))
    elif mode != "developer-id" or key or key_id or issuer:
        raise SystemExit("Invalid signing mode or unexpected notarization credentials")
    return (base64.b64decode(certificate.strip(), validate=True), password, team,
            base64.b64decode(key.strip(), validate=True), key_id, issuer)


def sign(app, certificate, password, team):
    with tempfile.TemporaryDirectory(prefix="developer-id-") as tmp:
        p12 = Path(tmp) / "identity.p12"
        p12.write_bytes(certificate)
        chain = Path(tmp) / "release.keychain-db"
        secret = secrets.token_hex(32)
        previous = shlex.split(run(SECURITY, "list-keychains", "-d", "user").decode())
        try:
            run(SECURITY, "create-keychain", "-p", secret, chain)
            run(SECURITY, "unlock-keychain", "-p", secret, chain)
            run(SECURITY, "list-keychains", "-d", "user", "-s", chain, *previous)
            run(SECURITY, "import", p12, "-k", chain, "-f", "pkcs12", "-P", password, "-T", CODESIGN)
            p12.unlink()
            run(SECURITY, "set-key-partition-list", "-S", "apple-tool:,apple:", "-s", "-k", secret, chain)
            listing = run(SECURITY, "find-identity", "-v", "-p", "codesigning", chain)
            matches = re.findall(
                rf'^\s*\d+\) ([A-Fa-f0-9]{{40}}) "Developer ID Application: .+ \({team}\)"$',
                listing.decode(), re.MULTILINE,
            )
            if len(matches) != 1:
                raise SystemExit("Expected one valid Developer ID Application identity for this team")
            # The bundle signature signs campaign-launcher and seals the helpers.
            helpers = [app / "Contents/MacOS" / name for name in HELPERS]
            for target in [*helpers, app]:
                run(CODESIGN, "--force", "--sign", matches[0], "--keychain", chain,
                    "--timestamp", "--options", "runtime", target)
        finally:
            try:
                run(SECURITY, "delete-keychain", chain)
            finally:
                run(SECURITY, "list-keychains", "-d", "user", "-s", *previous)

    # Apple's Developer ID requirements (TN3127), pinned to the configured team.
    requirement = ('=anchor apple generic and certificate 1[field.1.2.840.113635.100.6.2.6] '
                   'and certificate leaf[field.1.2.840.113635.100.6.1.13] '
                   f'and certificate leaf[subject.OU] = "{team}"')
    run(CODESIGN, "--verify", "--deep", "--strict", "-R", requirement, app)


def notarize(app, key, key_id, issuer):
    with tempfile.TemporaryDirectory(prefix="notarize-") as tmp:
        archive = Path(tmp) / "submission.zip"
        run("/usr/bin/ditto", "-c", "-k", "--keepParent", app, archive)
        private = Path(tmp) / "AuthKey.p8"
        private.write_bytes(key)
        response = run(XCRUN, "notarytool", "submit", archive, "--key", private,
                       "--key-id", key_id, "--issuer", issuer, "--wait", "--timeout", "25m",
                       "--output-format", "json", timeout=1800)
        if json.loads(response).get("status") != "Accepted":
            raise SystemExit("Apple did not accept this notarization submission")
    run(XCRUN, "stapler", "staple", app)
    run(XCRUN, "stapler", "validate", app)
    run(CODESIGN, "--verify", "--deep", "--strict", app)


def main():
    if (sys.platform != "darwin" or os.getenv("GITHUB_ACTIONS") != "true"
            or os.getenv("GITHUB_EVENT_NAME") != "push"
            or not os.getenv("GITHUB_REF", "").startswith("refs/tags/v")):
        raise SystemExit("Signing requires the macOS release tag job")
    path, mode = sys.argv[1:]
    app = Path(path).absolute()
    if app.name != "Campaign GM.app" or app.is_symlink() or any(p.is_symlink() for p in app.rglob("*")):
        raise SystemExit("Unexpected app path or symlink in release bundle")
    if {p.name for p in (app / "Contents/MacOS").iterdir()} != {*HELPERS, "campaign-launcher"}:
        raise SystemExit("Unexpected release executables")
    certificate, password, team, key, key_id, issuer = credentials(mode)
    run(CODESIGN, "--verify", "--deep", "--strict", app)
    sign(app, certificate, password, team)
    if mode == "notarized":
        notarize(app, key, key_id, issuer)


if __name__ == "__main__":
    os.umask(0o077)
    signal.signal(signal.SIGTERM, signal.default_int_handler)
    try:
        main()
    except (Exception, KeyboardInterrupt):
        sys.exit("Release signing failed. Check the bundle and Apple credential configuration.")
