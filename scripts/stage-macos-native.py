#!/usr/bin/env python3
"""Prepare an unsigned local macOS app stage from actual locked release builds.

This is a build preparation tool, not an installer, signing, notarization,
file association, GUI launch or redistribution approval. No campaign data is
accepted; the only smoke package is created in a private temporary directory.
"""
from __future__ import annotations

import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import platform
import plistlib
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
APP = "Campaign GM.app"
NATIVE = "campaign-native"
HOST = "campaign"
PAYLOAD = (
    f"{APP}/Contents/Info.plist",
    f"{APP}/Contents/MacOS/{HOST}",
    f"{APP}/Contents/MacOS/{NATIVE}",
    "LICENSE",
    "README.txt",
)


def digest(path: Path) -> str:
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def release_artifact(log: Path, expected: str) -> Path:
    """Require actual Cargo compiler evidence, not a stale executable."""
    binaries = []
    messages = []
    with log.open(encoding="utf-8") as stream:
        for line in stream:
            message = json.loads(line)
            messages.append(message)
            if (message.get("reason") == "compiler-artifact"
                    and "bin" in message["target"]["kind"]):
                binaries.append(message)
    finished = [m for m in messages if m.get("reason") == "build-finished"]
    if len(finished) != 1 or finished[0] != messages[-1] or finished[0].get("success") is not True:
        raise ValueError("Missing successful terminal Cargo build message")
    if len(binaries) != 1 or binaries[0]["target"]["name"] != expected:
        raise ValueError(f"Expected exactly the {expected} binary artifact")
    artifact = binaries[0]
    profile = artifact["profile"]
    if (artifact.get("fresh") is not False or artifact["features"] or profile["opt_level"] != "3"
            or profile["debug_assertions"] or profile["test"]):
        raise ValueError(f"{expected} is not a default-off optimized binary")
    path = Path(artifact["executable"])
    if path.is_symlink() or not path.is_file() or not os.access(path, os.X_OK):
        raise ValueError(f"{expected} is not a regular executable")
    return path.resolve()


def stage_files(destination: Path, host: Path, native: Path, metadata: dict) -> None:
    macos = destination / APP / "Contents" / "MacOS"
    macos.mkdir(parents=True, exist_ok=False)
    for source, name in ((host, HOST), (native, NATIVE)):
        target = macos / name
        shutil.copyfile(source, target)
        target.chmod(0o755)
    (macos.parent / "Info.plist").write_bytes(plistlib.dumps({
        "CFBundleIdentifier": "io.github.ricky-yosh.campaign-native",
        "CFBundleName": "Campaign GM",
        "CFBundleDisplayName": "Campaign GM",
        "CFBundleExecutable": NATIVE,
        "CFBundlePackageType": "APPL",
        "CFBundleShortVersionString": "0.1.0",
        "CFBundleVersion": "0.1.0",
        "NSHighResolutionCapable": True,
    }))
    shutil.copyfile(ROOT / "LICENSE", destination / "LICENSE")
    (destination / "README.txt").write_text(
        "Local unsigned macOS engineering stage only. Not an installer or redistribution artifact.\n"
        "Both sibling executables must remain inside the app bundle.\n"
        "Use synthetic campaigns or independently verified copies only.\n"
        "Signing, notarization, deployment target, file association and physical output are unqualified.\n",
        encoding="utf-8",
    )
    manifest = {
        "format": "campaign-native-macos-stage-v1",
        "releaseStatus": "local-unsigned-staging-only",
        "build": metadata,
        "files": [{"name": name, "bytes": (destination / name).stat().st_size,
                   "sha256": digest(destination / name)} for name in PAYLOAD],
    }
    (destination / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n")
    (destination / "SHA256SUMS").write_text("".join(
        f"{digest(destination / name)}  {name}\n"
        for name in (*PAYLOAD, "manifest.json")
    ))


def verify_stage(destination: Path) -> None:
    entries = list(destination.rglob("*"))
    files = [p for p in entries if p.is_file()]
    if destination.is_symlink() or any(p.is_symlink() for p in entries):
        raise ValueError("Unexpected stage symlink")
    if {str(p.relative_to(destination)) for p in files} != {*PAYLOAD, "manifest.json", "SHA256SUMS"}:
        raise ValueError("Unexpected stage payload")
    expected_dirs = {APP, f"{APP}/Contents", f"{APP}/Contents/MacOS"}
    if {str(p.relative_to(destination)) for p in entries if p.is_dir()} != expected_dirs:
        raise ValueError("Unexpected stage directory")
    if any(not (p.is_file() or p.is_dir()) for p in entries):
        raise ValueError("Unexpected stage file type")
    manifest = json.loads((destination / "manifest.json").read_text())
    assert manifest["format"] == "campaign-native-macos-stage-v1"
    assert manifest["releaseStatus"] == "local-unsigned-staging-only"
    assert manifest["files"] == [
        {"name": name, "bytes": (destination / name).stat().st_size,
         "sha256": digest(destination / name)} for name in PAYLOAD
    ]
    assert (destination / "SHA256SUMS").read_text() == "".join(
        f"{digest(destination / name)}  {name}\n"
        for name in (*PAYLOAD, "manifest.json")
    )
    bundle = destination / APP / "Contents"
    assert plistlib.loads((bundle / "Info.plist").read_bytes())["CFBundleExecutable"] == NATIVE
    for name in (HOST, NATIVE):
        assert (bundle / "MacOS" / name).stat().st_mode & 0o777 == 0o755


def smoke_host(host: Path) -> None:
    # Use the same bounded JSON-RPC client used by the Linux package verifier.
    spec = importlib.util.spec_from_file_location("linux_stage_verifier", ROOT / "scripts/verify-linux-native-stage.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    env = {key: val for key, val in os.environ.items() if not key.startswith("CAMPAIGN_")}
    with tempfile.TemporaryDirectory(prefix="macos-campaign-smoke-") as temporary:
        work = Path(temporary).resolve()
        package = work / "synthetic.campaign"
        for key, leaf in (("HOME", "home"), ("XDG_CONFIG_HOME", "config"),
                          ("XDG_DATA_HOME", "data"), ("XDG_CACHE_HOME", "cache"),
                          ("XDG_STATE_HOME", "state"), ("XDG_RUNTIME_DIR", "runtime")):
            directory = work / leaf
            directory.mkdir(mode=0o700)
            env[key] = str(directory)
        client = module.Client(host, work, env)
        try:
            assert client.call("system.describe")["protocolVersion"] == 1
            assert client.call("campaign.inspect")["campaign"] is None
            new = client.call("campaign.new", name="Synthetic macOS stage", expectedRevision=0)
            npc = client.call("npc.create", name="Synthetic witness", expectedRevision=new["revision"])
            saved = client.call("campaign.save", path=str(package), expectedRevision=npc["revision"])
            assert not saved["dirty"] and saved["path"] == str(package)
            closed = client.call("campaign.close", expectedRevision=saved["revision"])
            opened = client.call("campaign.open", path=str(package), expectedRevision=closed["revision"])
            assert opened["campaign"]["name"] == "Synthetic macOS stage"
            assert opened["campaign"]["npcs"][0]["name"] == "Synthetic witness"
            assert client.call("presentation.live") is None
        finally:
            client.close()


def main() -> None:
    if not __debug__ or platform.system() != "Darwin":
        raise SystemExit("Stage requires native macOS and enabled Python assertions")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--host-log", required=True, type=Path)
    parser.add_argument("--native-log", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    target = args.output.absolute()
    if any(part.lower().endswith(".campaign") for part in target.parts) or target.exists():
        raise ValueError("Choose an unused directory outside campaign packages")
    parent = target.parent.resolve(strict=True)
    if any(part.lower().endswith(".campaign") for part in parent.parts):
        raise ValueError("Resolved parent is a campaign package")
    if subprocess.check_output(["git", "status", "--porcelain"], cwd=ROOT, text=True):
        raise ValueError("Build from a clean committed checkout")
    host, native = release_artifact(args.host_log, HOST), release_artifact(args.native_log, NATIVE)
    arch = platform.machine()
    for binary in (host, native):
        description = subprocess.check_output(["file", "-b", str(binary)], text=True)
        if "Mach-O" not in description or arch not in description:
            raise ValueError("Expected native-architecture Mach-O executable")
        subprocess.run(["otool", "-L", str(binary)], check=True)
    metadata = {
        "sourceRevision": subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip(),
        "architecture": arch,
        "profile": "release",
        "observedCargoArtifactFeatures": [],
        "cargo": subprocess.check_output(["cargo", "-V"], text=True).strip(),
        "rustc": subprocess.check_output(["rustc", "-vV"], text=True).strip(),
        "lockfileSha256": {"headless": digest(ROOT / "Cargo.lock"),
                           "native": digest(ROOT / "apps/campaign-native/Cargo.lock")},
        "buildLogSha256": {"headless": digest(args.host_log), "native": digest(args.native_log)},
    }
    with tempfile.TemporaryDirectory(prefix=".macos-stage-", dir=parent) as temporary:
        candidate = Path(temporary) / "manager"
        stage_files(candidate, host, native, metadata)
        verify_stage(candidate)
        smoke_host(candidate / APP / "Contents" / "MacOS" / HOST)
        verify_stage(candidate)
        # Destination is freshly created exclusively, then the verified payload
        # is installed from the private same-filesystem staging directory.
        target.mkdir()
        for entry in candidate.iterdir():
            entry.rename(target / entry.name)
    verify_stage(target)
    print("Unsigned local macOS stage and synthetic CLI smoke PASS; GUI and physical qualification pending")


if __name__ == "__main__":
    main()
