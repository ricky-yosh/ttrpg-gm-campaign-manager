#!/usr/bin/env python3
"""Verify a supplied closed, independently backed-up campaign using copies only.

Never open the supplied source with a campaign host. Only disposable copies
are opened, migrated, copied and moved. Output hashes/counts rather than
private record content. This is one compatibility gate, not physical GUI
acceptance or permission to retire the legacy app.
"""
from __future__ import annotations

import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import shutil
import stat
import subprocess
import sys
import tempfile

spec = importlib.util.spec_from_file_location(
    "stage_verifier", Path(__file__).with_name("verify-linux-native-stage.py"))
stage = importlib.util.module_from_spec(spec)
spec.loader.exec_module(stage)


def tree_hashes(root: Path) -> dict[str, str | None]:
    if root.is_symlink() or not root.is_dir():
        raise ValueError("Backup must be a real directory")
    entries = {}
    def raise_walk_error(error):
        raise error
    for directory, dirs, files in os.walk(root, followlinks=False, onerror=raise_walk_error):
        for name in sorted(dirs + files):
            path = Path(directory) / name
            relative = path.relative_to(root).as_posix()
            mode = path.lstat().st_mode
            if stat.S_ISDIR(mode):
                entries[relative] = None
            elif stat.S_ISREG(mode):
                entries[relative] = stage.digest(path)
            else:
                raise ValueError("Backup contains a symlink or nonregular file")
    return entries


def canonical_digest(value) -> str:
    sha = hashlib.sha256()
    encoder = json.JSONEncoder(sort_keys=True, ensure_ascii=True, separators=(",", ":"))
    for part in encoder.iterencode(value):
        sha.update(part.encode("ascii"))
    return sha.hexdigest()


def stable_state(client, opened) -> dict:
    assert not opened["dirty"] and opened["campaign"] is not None
    workspace = client.call("workspace.status")
    presentation = client.call("presentation.status")
    assert presentation["status"] == "stopped"
    assert client.call("presentation.live") is None
    # Session revision numbers reset on new host instances. Workspace may be
    # lazily persisted by the first explicit migration Save; compare its whole
    # logical state instead. Presenter is stopped: compare all fields including
    # checkpoint elapsed, selections, tabs and accepted frames except revision.
    presentation.pop("presentationRevision")
    return {
        "campaign": canonical_digest(opened["campaign"]),
        "workspace": canonical_digest(workspace["state"]),
        "presentation": canonical_digest(presentation),
    }


def managed_asset_hashes(package: Path) -> dict[str, str | None]:
    assets = package / "assets"
    return tree_hashes(assets) if assets.exists() else {}


def private_environment(work: Path) -> dict[str, str]:
    env = {k: v for k, v in os.environ.items() if not k.startswith("CAMPAIGN_")}
    for key, name in (("HOME", "home"), ("XDG_CONFIG_HOME", "config"),
                      ("XDG_DATA_HOME", "data"), ("XDG_CACHE_HOME", "cache"),
                      ("XDG_STATE_HOME", "state"), ("XDG_RUNTIME_DIR", "runtime")):
        directory = work / name
        directory.mkdir(mode=0o700)
        env[key] = str(directory)
    return env


class PrivateClient(stage.Client):
    """Own a synthetic/copy-only process; never emit private host stderr."""
    def __init__(self, executable, cwd, env):
        self.process = subprocess.Popen(
            [str(executable), "serve"], cwd=cwd, env=env,
            stdin=subprocess.PIPE, stdout=subprocess.PIPE,
            stderr=subprocess.DEVNULL, text=True,
        )
        self.request_id = 0

    def close(self):
        try:
            try:
                self.process.stdin.close()
            except BrokenPipeError:
                pass
            finally:
                self.process.stdout.close()
            try:
                status = self.process.wait(timeout=10)
            except subprocess.TimeoutExpired:
                self.process.kill()
                self.process.wait()
                raise
            assert status == 0
        finally:
            if self.process.poll() is None:
                self.process.kill()
                self.process.wait()


def verify_copy(host: Path, source: Path, scratch_parent: Path) -> dict:
    if source.is_symlink() or source.suffix != ".campaign" or not source.is_dir():
        raise ValueError("Supply a real .campaign backup package directory")
    source = source.resolve(strict=True)
    if not (source / "campaign.sqlite").is_file():
        raise ValueError("Backup does not contain campaign.sqlite")
    scratch_parent = scratch_parent.resolve(strict=True)
    if any(p.suffix.lower() == ".campaign" or (p / "campaign.sqlite").exists()
           for p in (scratch_parent, *scratch_parent.parents)):
        raise ValueError("Scratch must be outside every campaign package")
    host_sha = stage.digest(host)
    before = tree_hashes(source)
    phase = "raw backup copy"
    try:
        with tempfile.TemporaryDirectory(prefix="campaign-copy-qualification-", dir=scratch_parent) as temporary:
            work = Path(temporary).resolve()
            copied = work / "working.campaign"
            saved_copy = work / "saved-copy.campaign"
            moved = work / "moved-copy.campaign"
            shutil.copytree(source, copied, symlinks=True)
            assert tree_hashes(copied) == before
            # Backup permissions can be read-only; grant owner write only on
            # the disposable working copy, never the owner-provided source.
            copied.chmod(copied.stat().st_mode | stat.S_IWUSR | stat.S_IXUSR)
            for entry in copied.rglob("*"):
                entry.chmod(entry.stat().st_mode | stat.S_IWUSR
                            | (stat.S_IXUSR if entry.is_dir() else 0))
            env = private_environment(work)
            phase = "open copied backup and read exact initial state"
            assert stage.digest(host) == host_sha
            client = PrivateClient(host, work, env)
            try:
                opened = client.call("campaign.open", path=str(copied), expectedRevision=0)
                expected = stable_state(client, opened)
                phase = "explicit clean Save and compare"
                saved = client.call("campaign.save", expectedRevision=opened["revision"])
                assert stable_state(client, saved) == expected
                assets = managed_asset_hashes(copied)
                phase = "Save Copy and compare source session"
                receipt = client.call("campaign.saveCopy", path=str(saved_copy), expectedRevision=saved["revision"])
                assert not saved_copy.is_symlink() and saved_copy.is_dir()
                assert client.call("campaign.inspect")["revision"] == saved["revision"]
                assert stable_state(client, client.call("campaign.inspect")) == expected
                copy_assets = managed_asset_hashes(saved_copy)
                # Verified Save Copy preserves referenced content while it can
                # omit unreferenced orphans. It may not invent asset bytes.
                assert all(assets.get(name, object()) == value for name, value in copy_assets.items())
                assert receipt["assetCount"] == sum(value is not None for value in copy_assets.values())
                client.call("campaign.close", expectedRevision=saved["revision"])
            finally:
                client.close()
            phase = "move saved copy and verify fresh independent host"
            saved_copy.rename(moved)
            assert stage.digest(host) == host_sha
            reopened = PrivateClient(host, work, env)
            try:
                opened = reopened.call("campaign.open", path=str(moved), expectedRevision=0)
                assert stable_state(reopened, opened) == expected
                assert managed_asset_hashes(moved) == copy_assets
                reopened.call("campaign.close", expectedRevision=opened["revision"])
            finally:
                reopened.close()
            phase = "verify unchanged backup"
            assert tree_hashes(source) == before
            assert stage.digest(host) == host_sha
            return {
                "scope": "copy-only typed semantic compatibility; no raw legacy row or GUI/physical acceptance",
                "passed": True,
                "hostSha256": host_sha,
                "sourceTreeDigest": canonical_digest(before),
                "sourceEntries": len(before),
                "savedCopyAssetCount": receipt["assetCount"],
                "databaseVersion": receipt["databaseVersion"],
                "stateDigests": expected,
            }
    except Exception as error:
        # Do not echo a host assertion/receipt which may include private data.
        raise RuntimeError(f"{phase}: {type(error).__name__}") from None
    finally:
        if tree_hashes(source) != before:
            raise RuntimeError("Source backup bytes/paths changed during qualification; stop") from None
        if stage.digest(host) != host_sha:
            raise RuntimeError("Selected host changed during qualification; stop") from None


def main() -> None:
    if not __debug__:
        raise SystemExit("Enable Python assertions")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--host", required=True, type=Path)
    parser.add_argument("--verified-backup", required=True, type=Path,
                        help="Closed, independently verified backup, never an only original")
    parser.add_argument("--confirm-verified-backup", action="store_true",
                        help="Required explicit confirmation that the source is a verified backup")
    parser.add_argument("--scratch-parent", type=Path, default=Path(tempfile.gettempdir()))
    args = parser.parse_args()
    if not args.confirm_verified_backup:
        parser.error("Explicit backup confirmation is required")
    host = args.host.resolve(strict=True)
    if not host.is_file() or not os.access(host, os.X_OK):
        parser.error("Use an exact executable campaign host")
    scratch_parent = args.scratch_parent.resolve(strict=True)
    try:
        result = verify_copy(host, args.verified_backup, scratch_parent)
    except (OSError, ValueError, RuntimeError) as error:
        # ValueError/RuntimeError messages above contain only phases, not data.
        print("Compatibility check failed:", str(error) if isinstance(error, (ValueError, RuntimeError))
              else type(error).__name__, file=sys.stderr)
        raise SystemExit(1) from None
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()
