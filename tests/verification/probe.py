"""Build or verify the single-change Stage counterexample outside the product."""

from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys


ROOT = Path(__file__).resolve().parents[2]
BLOOD = ROOT / "scripts/blood"
OWNER = Path("pkg/presenter/owner.blood")
STAGE = b"        stage(mut p, stage_request(params)?, candidate, rows, digest, false)?\n"
EARLY = b'        if p.next.image.pixels == "ffffff0000ff0000ff0000ff" { promote(mut p, "publish", now)? }\n'
FLAGS = ["build", "labowner.main", "--dev"]


def checked(path):
    if path.is_symlink() or not path.is_file():
        sys.exit(f"Expected a regular trial input at {path}")
    return path.read_bytes()


def inputs(root):
    paths = [root / "workspace.blood", root / "package.lock"]
    for name in ("cmd", "pkg"):
        directory = root / name
        if directory.is_symlink() or not directory.is_dir():
            sys.exit(f"Expected a source tree at {directory}")
        for path in directory.rglob("*"):
            if path.is_symlink() or not path.is_dir():
                paths.append(path)
    return {str(path.relative_to(root)): sha256(checked(path)).hexdigest() for path in paths}


def fingerprint(files):
    return sha256(json.dumps(files, sort_keys=True).encode()).hexdigest()


def compile_one(directory, binary, expected):
    if inputs(directory) != expected:
        sys.exit("Unrecognized staged sources before build")
    binary.parent.mkdir(exist_ok=True)
    subprocess.run([BLOOD, *FLAGS, "-o", binary], cwd=directory, check=True)
    if inputs(directory) != expected:
        sys.exit("Staged sources changed during build")


def main(mode, target):
    control = target / "control/campaign-lab-owner"
    premature = target / "premature/campaign-lab-owner"
    manifest = premature.with_name("sources.json")
    clean = inputs(ROOT)
    original = checked(ROOT / OWNER)
    if original.count(STAGE) != 1 or EARLY in original:
        sys.exit("Expected one ordinary Stage dispatch in the clean owner")
    changed = original.replace(STAGE, STAGE + EARLY)
    planted = {**clean, str(OWNER): sha256(changed).hexdigest()}
    if mode == "--build":
        work = Path.cwd()
        if work.parent != ROOT / "build" or not work.name.startswith("trial-probe-"):
            sys.exit("Expected a disposable trial-probe directory")
        compile_one(work, control, clean)
        (work / OWNER).write_bytes(changed)
        compile_one(work, premature, planted)
    elif mode != "--verify":
        sys.exit("Expected --build or --verify")
    compiler = subprocess.check_output([BLOOD, "--compiler-path"], text=True).strip()
    record = {
        "path": str(OWNER), "insertion": EARLY.decode(), "flags": FLAGS,
        "clean": clean[str(OWNER)], "planted": planted[str(OWNER)],
        "workspace": fingerprint(clean), "variant": fingerprint(planted),
        "cleanBinary": sha256(checked(control)).hexdigest(),
        "plantedBinary": sha256(checked(premature)).hexdigest(),
        "compiler": sha256(checked(Path(compiler).resolve())).hexdigest(),
    }
    if record["cleanBinary"] == record["plantedBinary"] or inputs(ROOT) != clean:
        sys.exit("Indistinguishable binaries or source drift")
    if mode == "--build":
        manifest.write_text(json.dumps(record, sort_keys=True) + "\n")
    elif json.loads(checked(manifest)) != record:
        sys.exit("Generated replay refused due to input drift")


if __name__ == "__main__":
    main(sys.argv[1], Path(sys.argv[2]).resolve())
