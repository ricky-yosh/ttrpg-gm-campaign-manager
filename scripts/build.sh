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
import subprocess
import sys
import tempfile

mode, compiler, revision = sys.argv[1:]
# Archives and local edits need an identity beyond the base Git commit.
if mode == "release" and (not revision or revision.endswith("-dirty")):
    source = hashlib.sha256()
    inputs = [Path("workspace.blood"), Path("package.lock"), Path("scripts/blood"), Path("scripts/build.sh")]
    for directory in ("cmd", "pkg"):
        inputs.extend(Path(directory).rglob("*"))
    for path in sorted(inputs):
        if path.is_file():
            source.update(os.fsencode(path) + b"\0" + hashlib.sha256(path.read_bytes()).digest())
    revision = f"{revision} source-sha256:{source.hexdigest()}".lstrip()

output = Path("build") / mode
if output.is_symlink() or (output.exists() and not output.is_dir()):
    sys.exit(f"Refusing unsafe output directory {output}")

targets = {"campaign": "campaign", "campaign-owner": "owner"}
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
        files = {name: hashlib.sha256((stage / name).read_bytes()).hexdigest() for name in targets}
        manifest = {"build": 1, "revision": revision, "compiler": compiler, "files": files}
        (stage / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n")

    # Preserve unexpected files outside the package instead of removing them.
    previous = Path(work + ".previous")
    if output.exists():
        output.rename(previous)
    try:
        stage.rename(output)
    except OSError:
        if previous.exists():
            previous.rename(output)
        raise
    if previous.exists():
        names = {p.name for p in output.iterdir()}
        if all(p.name in names and p.is_file() and not p.is_symlink() for p in previous.iterdir()):
            previous.rename(Path(work) / "old")
        else:
            print(f"Previous outputs preserved in {previous}", file=sys.stderr)
PY
