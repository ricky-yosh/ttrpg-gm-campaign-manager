#!/bin/sh
# Run scripts/prepare.sh first. Build into an empty directory before publishing.
set -eu
unset CDPATH BLOOD_DB
cd "$(dirname "$0")/.."
if [ "$#" -ne 1 ] || { [ "$1" != dev ] && [ "$1" != release ]; }; then
    echo "Usage: $0 dev|release" >&2
    exit 1
fi
mode=$1
for dir in build build/blood-src build/blood-src/pkg pkg; do
    if [ -L "$dir" ]; then
        echo "Refusing symlink at $dir" >&2
        exit 1
    fi
done
for name in abi bsqlite image ui verify; do
    src="build/blood-src/pkg/$name"
    dest="pkg/$name"
    if [ ! -d "$dest" ] || [ ! -d "$src" ] || [ -n "$(find "$src" "$dest" -type l -print -quit)" ] ||
        ! diff -qr "$src" "$dest"; then
        echo "Expected pinned pkg/$name from scripts/prepare.sh" >&2
        exit 1
    fi
done

compiler=$(scripts/blood --version)
revision=
if [ "$mode" = release ] && [ -e .git ]; then
    revision=$(git rev-parse --verify HEAD)
    changes=$(git status --porcelain --untracked-files=normal)
    if [ -n "$changes" ]; then
        revision="$revision-dirty"
    fi
fi
python3 -I - "$mode" "$compiler" "$revision" <<'PY'
import hashlib
import json
import os
from pathlib import Path
import plistlib
import shutil
import subprocess
import sys
import tempfile

mode, compiler, revision = sys.argv[1:]
# Archives and local edits need an identity beyond the base Git commit.
if mode == "release" and (not revision or revision.endswith("-dirty")):
    source = hashlib.sha256()
    inputs = [Path("VERSION"), Path("LICENSE"), Path("workspace.blood"), Path("package.lock"),
              Path("scripts/blood"), Path("scripts/build.sh")]
    for directory in ("cmd", "pkg"):
        inputs.extend(Path(directory).rglob("*"))
    for path in sorted(inputs):
        if path.is_file():
            source.update(os.fsencode(path) + b"\0" + hashlib.sha256(path.read_bytes()).digest())
    revision = f"{revision} source-sha256:{source.hexdigest()}".lstrip()

output = Path("build") / mode
app = Path("build/Campaign GM.app") if mode == "release" and sys.platform == "darwin" else None
destinations = [output] if app is None else [output, app]
for dest in destinations:
    if dest.is_symlink() or (dest.exists() and not dest.is_dir()):
        sys.exit(f"Refusing unsafe build destination {dest}")

targets = {"campaign": "campaign", "campaign-owner": "owner"}
if sys.platform == "darwin":
    targets.update({"campaign-launcher": "launcher", "campaign-gm": "gm",
                    "campaign-player": "player", "campaign-puzzle": "lanterns"})
if mode == "dev":
    targets.update({"campaign-lab-owner": "labowner", "campaign-debug": "labtool"})

with tempfile.TemporaryDirectory(prefix=f".{mode}-", dir="build") as work:
    stage = Path(work) / mode
    stage.mkdir()
    for name, package in targets.items():
        binary = stage / name
        subprocess.run(["scripts/blood", "build", f"{package}.main", f"--{mode}",
                        "-o", binary], check=True)
        if binary.is_symlink() or not binary.is_file() or not os.access(binary, os.X_OK):
            sys.exit(f"Missing executable {binary}")
    if set(p.name for p in stage.iterdir()) != set(targets):
        sys.exit("Unexpected build outputs")
    if mode == "release":
        manifest = {"build": 1, "revision": revision, "compiler": compiler}

    if app is not None:
        # Resolve fixed siblings from the bundle, never the invoking directory.
        bundle = Path(work) / app.name
        contents = bundle / "Contents"
        (contents / "MacOS").mkdir(parents=True)
        (contents / "Resources").mkdir()
        for name in targets:
            shutil.copy2(stage / name, contents / "MacOS" / name)
        # The launcher signature seals this file. Keep its own final hash outside the bundle.
        (contents / "Resources/manifest.json").write_text(json.dumps(manifest, indent=2) + "\n")
        shutil.copy2("LICENSE", contents / "Resources")
        document = "org.ricky-yosh.campaign-package"
        info = {
            "CFBundleDisplayName": "Campaign GM", "CFBundleName": "Campaign GM",
            "CFBundleIdentifier": "org.ricky-yosh.campaign-gm",
            "CFBundleExecutable": "campaign-launcher", "CFBundlePackageType": "APPL",
            "CFBundleInfoDictionaryVersion": "6.0",
            "CFBundleVersion": str(manifest["build"]),
            "CFBundleShortVersionString": Path("VERSION").read_text().strip().partition("-")[0],
            "NSHighResolutionCapable": True, "NSPrincipalClass": "NSApplication",
            "CFBundleDocumentTypes": [{
                "CFBundleTypeName": "Campaign GM package", "CFBundleTypeRole": "Editor",
                "LSItemContentTypes": [document], "LSTypeIsPackage": True, "LSHandlerRank": "Alternate",
            }],
            "UTExportedTypeDeclarations": [{
                "UTTypeIdentifier": document, "UTTypeDescription": "Campaign GM package",
                "UTTypeConformsTo": ["com.apple.package"],
                "UTTypeTagSpecification": {"public.filename-extension": ["campaign"]},
            }],
        }
        (contents / "Info.plist").write_bytes(plistlib.dumps(info))
        # Ad hoc only. Never look up a developer identity or use an account key.
        subprocess.run(["/usr/bin/codesign", "--force", "--sign", "-", "--timestamp=none", bundle], check=True)
        subprocess.run(["/usr/bin/codesign", "--verify", "--deep", "--strict", bundle], check=True)
        launcher = contents / "MacOS" / info["CFBundleExecutable"]
        manifest["appLauncherSha256"] = hashlib.sha256(launcher.read_bytes()).hexdigest()

    if mode == "release":
        manifest["files"] = {name: hashlib.sha256((stage / name).read_bytes()).hexdigest() for name in targets}
        (stage / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n")
    # Stage the full family before replacing either location. Keep existing
    # directories outside temporary cleanup, including any locally changed files.
    previous = Path(work + ".previous")
    installed = []
    saved = []
    try:
        for dest in destinations:
            if dest.exists():
                previous.mkdir(mode=0o700, exist_ok=True)
                dest.rename(previous / dest.name)
                saved.append(dest)
        for dest in destinations:
            (Path(work) / dest.name).rename(dest)
            installed.append(dest)
    except BaseException:
        for dest in reversed(installed):
            dest.rename(Path(work) / dest.name)
        for dest in saved:
            (previous / dest.name).rename(dest)
        raise
    if saved:
        print(f"Previous outputs preserved in {previous}", file=sys.stderr)
    for dest in destinations:
        print(f"Built {dest}")
PY
