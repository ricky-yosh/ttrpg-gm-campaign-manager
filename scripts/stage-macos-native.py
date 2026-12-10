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
import re
import shutil
import stat
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
APP = "Campaign GM.app"
NATIVE = "campaign-native"
HOST = "campaign"
FORMAT = "campaign-native-macos-stage-v3"
CAMPAIGN_TYPE = "io.github.ricky-yosh.campaign-package"
EXPERIMENTAL_INGRESS_WARNING = (
    "Experimental document ingress: owner-approved local testing only. "
    "Exposing this app to Finder or LaunchServices may register the type and influence "
    "the default .campaign handler even with LSHandlerRank=Alternate. "
    "Use a separate test account and synthetic or verified campaign copies only. "
    "The stager does not invoke LaunchServices registration or set a default handler."
)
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


def unused_destination(requested: Path) -> Path:
    """Use the canonical existing parent, never follow a final symlink."""
    requested = requested.expanduser()
    if (requested.name in ("", ".", "..")
            or any(part.lower().endswith(".campaign") for part in requested.absolute().parts)):
        raise ValueError("Choose an unused directory outside campaign packages")
    parent = requested.parent.resolve(strict=True)
    if not parent.is_dir():
        raise ValueError("Choose an unused directory in an existing folder")
    if any(directory.suffix.lower() == ".campaign"
           or os.path.lexists(directory / "campaign.sqlite")
           for directory in (parent, *parent.parents)):
        raise ValueError("Resolved parent is inside a campaign package")
    destination = parent / requested.name
    if os.path.lexists(destination):
        raise FileExistsError("Output already exists")
    return destination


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
    expected_manifest = ROOT / ("crates/campaign-cli/Cargo.toml" if expected == HOST
                                else "apps/campaign-native/Cargo.toml")
    if Path(artifact.get("manifest_path", "")).resolve() != expected_manifest.resolve():
        raise ValueError(f"{expected} was not built from this checkout's manifest")
    profile = artifact["profile"]
    if (artifact.get("fresh") is not False or artifact["features"] or profile["opt_level"] != "3"
            or profile["debug_assertions"] or profile["test"]):
        raise ValueError(f"{expected} is not a default-off optimized binary")
    path = Path(artifact["executable"])
    if path.is_symlink() or not path.is_file() or not os.access(path, os.X_OK):
        raise ValueError(f"{expected} is not a regular executable")
    return path.resolve()


def version_tuple(version: str) -> tuple[int, int, int]:
    if not re.fullmatch(r"[0-9]+\.[0-9]+(?:\.[0-9]+)?", version):
        raise ValueError(f"Invalid macOS version: {version!r}")
    components = [int(part) for part in version.split(".")]
    return tuple(components + [0] * (3 - len(components)))


def macho_versions(output: str) -> dict:
    """Read the one macOS LC_BUILD_VERSION record from a thin executable."""
    if len(re.findall(r"^\s*cmd\s+LC_BUILD_VERSION\s*$", output, re.M)) != 1:
        raise ValueError("Expected one LC_BUILD_VERSION load command")
    platform_names = re.findall(r"^\s*platform\s+(\S+)\s*$", output, re.M)
    minimums = re.findall(r"^\s*minos\s+(\S+)\s*$", output, re.M)
    sdks = re.findall(r"^\s*sdk\s+(\S+)\s*$", output, re.M)
    if ([name.upper() for name in platform_names] != ["MACOS"]
            or len(minimums) != 1 or len(sdks) != 1):
        raise ValueError("Expected a single macOS platform/minimum/SDK record")
    if version_tuple(minimums[0]) > version_tuple(sdks[0]):
        raise ValueError("Mach-O minimum OS exceeds build SDK")
    return {"minimumOS": minimums[0], "sdk": sdks[0]}


def capture(*command: str, cwd: Path = ROOT) -> str:
    return subprocess.check_output(command, cwd=cwd, text=True, timeout=30).strip()


def inspect_macho(binary: Path, arch: str, requested_target: str | None) -> dict:
    description = capture("file", "-b", str(binary))
    architectures = capture("xcrun", "lipo", "-archs", str(binary)).split()
    if "Mach-O" not in description or "executable" not in description or architectures != [arch]:
        raise ValueError("Expected one native-architecture Mach-O executable slice")
    load_commands = capture("xcrun", "vtool", "-show-build", str(binary))
    versions = macho_versions(load_commands)
    if (requested_target is not None
            and version_tuple(versions["minimumOS"]) != version_tuple(requested_target)):
        raise ValueError(f"{binary.name} load command disagrees with requested deployment target")
    linked_libraries = capture("xcrun", "otool", "-L", str(binary)).splitlines()[1:]
    if not linked_libraries:
        raise ValueError("Expected Mach-O linked library evidence")
    signature = subprocess.run(
        ["codesign", "-d", "--verbose=2", str(binary)],
        capture_output=True, text=True, timeout=30,
    )
    return {
        "architecture": arch,
        **versions,
        "sha256": digest(binary),
        "linkedLibraries": [line.strip() for line in linked_libraries],
        # Apple Silicon linkers may add an ad-hoc signature. The stage still
        # has no Developer ID signing/notarization qualification.
        "signatureInspection": {"exitCode": signature.returncode,
                                "output": (signature.stdout + signature.stderr).strip()},
    }


def checkout_revision(expected: str | None) -> str:
    if capture("git", "status", "--porcelain"):
        raise ValueError("Build from a clean committed checkout")
    revision = capture("git", "rev-parse", "HEAD")
    if expected is not None and revision != expected:
        raise ValueError("Checkout revision does not match the pre-build revision")
    return revision


def file_entry(destination: Path, name: str) -> dict:
    path = destination / name
    return {"name": name, "bytes": path.stat().st_size, "sha256": digest(path),
            "mode": f"{stat.S_IMODE(path.stat().st_mode):04o}"}


def bundle_plist(minimum_os: str, experimental_document_ingress: bool) -> dict:
    plist = {
        "CFBundleIdentifier": "io.github.ricky-yosh.campaign-native",
        "CFBundleName": "Campaign GM",
        "CFBundleDisplayName": "Campaign GM",
        "CFBundleExecutable": NATIVE,
        "CFBundlePackageType": "APPL",
        "CFBundleShortVersionString": "0.1.0",
        "CFBundleVersion": "0.1.0",
        "NSHighResolutionCapable": True,
        "LSMinimumSystemVersion": minimum_os,
    }
    if experimental_document_ingress:
        # Rune's native Open Documents hook requires declared document types.
        # This metadata is not a request to change the user's default handler.
        plist["UTExportedTypeDeclarations"] = [{
            "UTTypeIdentifier": CAMPAIGN_TYPE,
            "UTTypeDescription": "Campaign GM Campaign Package",
            "UTTypeConformsTo": ["com.apple.package"],
            "UTTypeTagSpecification": {"public.filename-extension": ["campaign"]},
        }]
        plist["CFBundleDocumentTypes"] = [{
            "CFBundleTypeName": "Campaign GM Campaign Package",
            "CFBundleTypeRole": "Editor",
            "LSHandlerRank": "Alternate",
            "LSItemContentTypes": [CAMPAIGN_TYPE],
            "LSTypeIsPackage": True,
        }]
    return plist


def stage_readme(experimental_document_ingress: bool) -> str:
    text = (
        "Local unsigned macOS engineering stage only. Not an installer or redistribution artifact.\n"
        "Both sibling executables must remain inside the app bundle.\n"
        "Use synthetic campaigns or independently verified copies only.\n"
        "The bundle minimum OS is derived from load commands, not a tested support promise.\n"
        "Signing, notarization, file association and physical output are unqualified.\n"
    )
    if experimental_document_ingress:
        text += EXPERIMENTAL_INGRESS_WARNING + "\n"
    return text


def stage_files(destination: Path, host: Path, native: Path, metadata: dict, *,
                experimental_document_ingress: bool = False) -> None:
    macos = destination / APP / "Contents" / "MacOS"
    macos.mkdir(parents=True, exist_ok=False)
    for source, name in ((host, HOST), (native, NATIVE)):
        target = macos / name
        shutil.copyfile(source, target)
        target.chmod(0o755)
    (macos.parent / "Info.plist").write_bytes(plistlib.dumps(bundle_plist(
        metadata["bundleMinimumOS"], experimental_document_ingress)))
    shutil.copyfile(ROOT / "LICENSE", destination / "LICENSE")
    (destination / "README.txt").write_text(stage_readme(experimental_document_ingress), encoding="utf-8")
    for name in PAYLOAD:
        if not name.startswith(f"{APP}/Contents/MacOS/"):
            (destination / name).chmod(0o644)
    manifest = {
        "format": FORMAT,
        "releaseStatus": "local-unsigned-staging-only",
        "experimentalDocumentIngress": experimental_document_ingress,
        "build": metadata,
        "files": [file_entry(destination, name) for name in PAYLOAD],
    }
    (destination / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n")
    (destination / "SHA256SUMS").write_text("".join(
        f"{digest(destination / name)}  {name}\n"
        for name in (*PAYLOAD, "manifest.json")
    ))
    for name in ("manifest.json", "SHA256SUMS"):
        (destination / name).chmod(0o644)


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
    assert manifest["format"] == FORMAT
    assert manifest["releaseStatus"] == "local-unsigned-staging-only"
    assert manifest["files"] == [file_entry(destination, name) for name in PAYLOAD]
    assert (destination / "SHA256SUMS").read_text() == "".join(
        f"{digest(destination / name)}  {name}\n"
        for name in (*PAYLOAD, "manifest.json")
    )
    bundle = destination / APP / "Contents"
    plist_bytes = (bundle / "Info.plist").read_bytes()
    plist = plistlib.loads(plist_bytes)
    build = manifest["build"]
    experimental_ingress = manifest["experimentalDocumentIngress"]
    assert type(experimental_ingress) is bool
    assert plist_bytes == plistlib.dumps(bundle_plist(build["bundleMinimumOS"], experimental_ingress))
    # A warning stays with the experimental archive even when it is copied
    # independently from the terminal command that produced it.
    assert (destination / "README.txt").read_text(encoding="utf-8") == stage_readme(experimental_ingress)
    assert set(build["binaries"]) == {HOST, NATIVE}
    for name, binary in build["binaries"].items():
        assert binary["sha256"] == digest(bundle / "MacOS" / name)
        assert binary["architecture"] == build["architecture"]
        assert version_tuple(binary["minimumOS"]) <= version_tuple(binary["sdk"])
    assert version_tuple(plist["LSMinimumSystemVersion"]) == max(
        version_tuple(binary["minimumOS"]) for binary in build["binaries"].values())
    for name in (*PAYLOAD, "manifest.json", "SHA256SUMS"):
        expected_mode = 0o755 if name.startswith(f"{APP}/Contents/MacOS/") else 0o644
        assert stat.S_IMODE((destination / name).stat().st_mode) == expected_mode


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
    if not __debug__:
        raise SystemExit("Stage requires enabled Python assertions")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--host-log", type=Path)
    parser.add_argument("--native-log", type=Path)
    parser.add_argument("--output", type=Path)
    parser.add_argument("--source-revision", help="Clean HEAD recorded before either build")
    parser.add_argument("--expected-deployment-target", help="Expected minimum OS in both Mach-O files")
    parser.add_argument("--experimental-document-ingress", action="store_true",
                        help="Owner-local opt-in test metadata; Finder registration may influence defaults")
    parser.add_argument("--verify-stage", type=Path, help="Verify the extracted payload bytes and modes only")
    args = parser.parse_args()
    if args.verify_stage is not None:
        if args.experimental_document_ingress or any(
                value is not None for value in (args.host_log, args.native_log, args.output,
                                                args.source_revision, args.expected_deployment_target)):
            parser.error("--verify-stage must be used alone")
        verify_stage(args.verify_stage)
        print("Stage payload bytes and modes PASS (not Mach-O or GUI execution evidence)")
        return
    if not all((args.host_log, args.native_log, args.output)):
        parser.error("staging requires --host-log, --native-log and --output")
    if platform.system() != "Darwin":
        raise SystemExit("Stage requires native macOS")
    if args.experimental_document_ingress:
        print(EXPERIMENTAL_INGRESS_WARNING, file=sys.stderr)
    target = unused_destination(args.output)
    parent = target.parent
    revision = checkout_revision(args.source_revision)
    host, native = release_artifact(args.host_log, HOST), release_artifact(args.native_log, NATIVE)
    if host == native or host.samefile(native):
        raise ValueError("The host and native executable must be separate build artifacts")
    arch = platform.machine()
    if arch not in ("arm64", "x86_64"):
        raise ValueError("Unsupported macOS build architecture")
    binaries = {name: inspect_macho(binary, arch, args.expected_deployment_target)
                for name, binary in ((HOST, host), (NATIVE, native))}
    minimum = max((info["minimumOS"] for info in binaries.values()), key=version_tuple)
    metadata = {
        "sourceRevision": revision,
        "preBuildRevisionProvided": args.source_revision is not None,
        "architecture": arch,
        "profile": "release",
        "observedCargoArtifactFeatures": [],
        "cargo": capture("cargo", "-V"),
        "rustc": capture("rustc", "-vV"),
        "buildOS": capture("sw_vers"),
        "xcodeSelectPath": capture("xcode-select", "-p"),
        "sdkPath": capture("xcrun", "--sdk", "macosx", "--show-sdk-path"),
        "sdkVersion": capture("xcrun", "--sdk", "macosx", "--show-sdk-version"),
        "clang": capture("xcrun", "clang", "--version"),
        "deploymentTargetEnvironment": os.environ.get("MACOSX_DEPLOYMENT_TARGET"),
        "requestedDeploymentTarget": args.expected_deployment_target,
        "bundleMinimumOS": minimum,
        "binaries": binaries,
        "notarizationQualified": False,
        "lockfileSha256": {"headless": digest(ROOT / "Cargo.lock"),
                           "native": digest(ROOT / "apps/campaign-native/Cargo.lock")},
        "buildLogSha256": {"headless": digest(args.host_log), "native": digest(args.native_log)},
    }
    with tempfile.TemporaryDirectory(prefix=".macos-stage-", dir=parent) as temporary:
        candidate = Path(temporary) / "manager"
        stage_files(candidate, host, native, metadata,
                    experimental_document_ingress=args.experimental_document_ingress)
        verify_stage(candidate)
        subprocess.run(["plutil", "-lint", str(candidate / APP / "Contents" / "Info.plist")], check=True)
        for name, info in binaries.items():
            assert digest(candidate / APP / "Contents" / "MacOS" / name) == info["sha256"]
        smoke_host(candidate / APP / "Contents" / "MacOS" / HOST)
        verify_stage(candidate)
        checkout_revision(revision)
        # Destination is freshly created exclusively, then the verified payload
        # is installed from the private same-filesystem staging directory.
        if unused_destination(target) != target:
            raise ValueError("Stage destination changed before publication")
        target.mkdir()
        for entry in candidate.iterdir():
            entry.rename(target / entry.name)
    verify_stage(target)
    print("Unsigned local macOS stage and synthetic CLI smoke PASS; GUI and physical qualification pending")


if __name__ == "__main__":
    main()
