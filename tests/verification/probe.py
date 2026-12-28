"""Build or verify single-change Presenter counterexamples outside the product."""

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
RECEIVER = Path("pkg/presenter/receiver.blood")
# Corrupt only the decoded surface. The wire digest, header and ACK stay intact.
DECODE = (
    b"    if digest(r.incoming.encoded) != r.hash { fail delivery() }\n"
    b"    let bytes = std.text.from_hex(r.incoming.encoded[r.incoming.header..r.incoming.encoded.len()]) catch {\n"
    b"        std.Malformed { .. } => fail delivery()\n"
    b"    }\n"
)
PIXEL = b"    if c.width == 4 && c.height == 4 && c.motion.is_some() { bytes[45] = 255 }\n"
RETIRED = b"    if c.generation != r.generation || (c.frame != 0 && c.frame <= r.retired) { return Display {} }\n"
LATE = (b"    if c.motion.is_some() && c.frame == 2 && r.number == 2 && r.retired == 2 && r.sequence == 1 {\n"
        b"        r.number = 1\n        r.retired = 0\n    }\n")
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
    clean = inputs(ROOT)
    work = Path.cwd()
    if mode == "--build":
        if work.parent != ROOT / "build" or not work.name.startswith("trial-probe-"):
            sys.exit("Expected a disposable trial-probe directory")
        compile_one(work, control, clean)
    elif mode != "--verify":
        sys.exit("Expected --build or --verify")
    compiler = subprocess.check_output([BLOOD, "--compiler-path"], text=True).strip()
    binaries = {sha256(checked(control)).hexdigest()}
    for name, source, anchor, insertion, before in (
        ("premature", OWNER, STAGE, EARLY, False),
        ("outside", RECEIVER, DECODE, PIXEL, False),
        ("retired", RECEIVER, RETIRED, LATE, True),
    ):
        original = checked(ROOT / source)
        if original.count(anchor) != 1 or insertion in original:
            sys.exit(f"Expected one unmodified {name} insertion point")
        changed = original.replace(anchor, insertion + anchor if before else anchor + insertion)
        planted = {**clean, str(source): sha256(changed).hexdigest()}
        binary = target / name / "campaign-lab-owner"
        manifest = binary.with_name("sources.json")
        if mode == "--build":
            # Refuse links back to the checkout. Every mutant starts clean.
            copy = work / source
            if copy.stat().st_nlink != 1 or inputs(work) != clean:
                sys.exit("Expected a private copy of the clean sources")
            copy.write_bytes(changed)
            compile_one(work, binary, planted)
            copy.write_bytes(original)
        record = {
            "path": str(source), "insertion": insertion.decode(), "flags": FLAGS,
            "clean": clean[str(source)], "planted": planted[str(source)],
            "workspace": fingerprint(clean), "variant": fingerprint(planted),
            "cleanBinary": sha256(checked(control)).hexdigest(),
            "plantedBinary": sha256(checked(binary)).hexdigest(),
            "compiler": sha256(checked(Path(compiler).resolve())).hexdigest(),
        }
        if record["plantedBinary"] in binaries or inputs(ROOT) != clean:
            sys.exit("Indistinguishable binaries or source drift")
        binaries.add(record["plantedBinary"])
        if mode == "--build":
            manifest.write_text(json.dumps(record, sort_keys=True) + "\n")
        elif json.loads(checked(manifest)) != record:
            sys.exit("Generated replay refused due to input drift")


if __name__ == "__main__":
    main(sys.argv[1], Path(sys.argv[2]).resolve())
