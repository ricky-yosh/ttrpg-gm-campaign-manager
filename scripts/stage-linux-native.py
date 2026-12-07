#!/usr/bin/env python3
"""Stage a Linux native development distribution from an immutable Git commit.

Only the locked, default-feature release campaign CLI and Rune GUI binaries
are built. No installer, automatic update, package signing, or final release
claim. Requires Linux, Python >= 3.12, Git, Rust/Cargo and a trusted local
output directory. The build may fetch locked dependencies unless --offline.
"""

import argparse
import ctypes
import errno
import hashlib
import json
import os
from pathlib import Path
import shutil
import signal
import stat
import subprocess
import sys
import tarfile
import tempfile
import time
import tomllib

ROOT = Path(__file__).resolve().parent.parent
FORMAT = "campaign-native-linux-stage-v1"
PAYLOAD = ("campaign", "campaign-native", "LICENSE", "README.txt")
FILES = (*PAYLOAD, "manifest.json", "SHA256SUMS")
RESERVE_BYTES = 1536 * 1024 * 1024
README = """Campaign Manager — Linux native staging artifact (NOT a final release)

Keep campaign and campaign-native in the same directory.
From this directory run:
    ./campaign-native
The native app resolves the sibling campaign host when CAMPAIGN_HOST is unset.
The CLI may be run directly: ./campaign serve
Verify the staged files before use:
    sha256sum -c SHA256SUMS

This is an unpacked Linux host-architecture artifact, not an installer or
signed distribution. It requires a compatible Linux graphics/window stack,
GPU driver (a suitable software driver may work), and available desktop
services for native file dialogs. It does not include campaign data, the older
React/Tauri app, campaign-debug, or an automatic fixture. The normal default
release build does not enable either development-only feature.

Read manifest.json for exact source/build provenance. A debug-smoke artifact
is only local verification of this layout, not a release binary.

LICENSE is the selected commit's root license text, copied verbatim. The
owner selected Apache-2.0. Earlier revisions may still declare conflicting
MIT package metadata; check the selected revision before redistribution.
Dependency license inventory and notices, compatibility testing, signing
and release review remain required. This artifact is for local development
acceptance only.
"""


def require_linux():
    if sys.platform != "linux":
        raise RuntimeError("This staging script supports Linux only.")


def digest(path):
    result = hashlib.sha256()
    with path.open("rb") as source:
        for chunk in iter(lambda: source.read(1024 * 1024), b""):
            result.update(chunk)
    return result.hexdigest()


def unused_destination(requested):
    """Canonicalize only the existing parent, never follow a final symlink."""
    requested = Path(requested).expanduser()
    parent = requested.parent.resolve(strict=True)
    if not parent.is_dir() or requested.name in ("", ".", ".."):
        raise ValueError("Choose an unused output directory in an existing folder.")
    if any(directory.suffix == ".campaign" for directory in (parent, *parent.parents)):
        raise ValueError("Distribution staging may not write inside campaign packages.")
    destination = parent / requested.name
    if destination.suffix == ".campaign":
        raise ValueError("A distribution output must not be a campaign package.")
    # lexists catches dangling symlinks as well as ordinary files/folders.
    if os.path.lexists(destination):
        raise FileExistsError(f"Output already exists: {destination}")
    return destination


def publish_no_replace(private, destination):
    """Atomic same-filesystem Linux publish; never fall back to clobbering rename."""
    require_linux()
    libc = ctypes.CDLL(None, use_errno=True)
    try:
        rename = libc.renameat2
    except AttributeError as exc:
        raise RuntimeError("Atomic no-replace rename is unavailable on this Linux host.") from exc
    rename.argtypes = (
        ctypes.c_int, ctypes.c_char_p, ctypes.c_int, ctypes.c_char_p, ctypes.c_uint
    )
    rename.restype = ctypes.c_int
    at_fdcwd, rename_noreplace = -100, 1
    if rename(at_fdcwd, os.fsencode(private), at_fdcwd, os.fsencode(destination), rename_noreplace):
        code = ctypes.get_errno()
        if code in (errno.EEXIST, errno.ENOTEMPTY):
            raise FileExistsError(f"Output appeared while staging: {destination}")
        raise OSError(code, f"Atomic no-replace publication failed: {os.strerror(code)}")


def verify_binary(path):
    if path.is_symlink() or not path.is_file():
        raise ValueError(f"Expected a regular Linux executable: {path}")
    if not path.stat().st_mode & stat.S_IXUSR:
        raise ValueError(f"Binary lacks its executable bit: {path}")
    with path.open("rb") as file:
        if file.read(4) != b"\x7fELF":
            raise ValueError(f"Binary is not ELF: {path}")


def copy_binary(source, destination):
    verify_binary(source)
    shutil.copyfile(source, destination)
    destination.chmod(0o755)


def release_command(source, target_dir, *, native, triple, jobs, offline):
    manifest = source / ("apps/campaign-native/Cargo.toml" if native else "Cargo.toml")
    command = ["cargo", "build", "--manifest-path", str(manifest),
               "--target-dir", str(target_dir), "--target", triple,
               "--locked", "--release", "--no-default-features", "--jobs", str(jobs)]
    if offline:
        command.append("--offline")
    if not native:
        command.extend(("--package", "campaign-cli"))
    command.extend(("--bin", "campaign-native" if native else "campaign"))
    return command


def tool_output(arguments, cwd=None, env=None):
    return subprocess.check_output(arguments, cwd=cwd, env=env, text=True).strip()


def source_revision(revision):
    return tool_output(["git", "rev-parse", "--verify", "--end-of-options",
                        revision + "^{commit}"], cwd=ROOT)


def archive_source(revision, destination):
    """Read committed source, not mutable editor buffers or build outputs."""
    destination.mkdir()
    with subprocess.Popen(
        ["git", "archive", "--format=tar", revision],
        cwd=ROOT, stdout=subprocess.PIPE,
    ) as process:
        try:
            with tarfile.open(fileobj=process.stdout, mode="r|") as archive:
                archive.extractall(destination, filter="data")
        except BaseException:
            process.terminate()
            raise
        if process.wait():
            raise RuntimeError("Could not archive the selected Git revision.")


def conservative_build_environment():
    env = dict(os.environ)
    # Prevent environment overrides from silently choosing a different target,
    # compiler wrapper, or non-default build profile. The selected Cargo/Rust
    # toolchain and its trusted Cargo home are still external prerequisites.
    for key in tuple(env):
        if key in {"RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS", "RUSTC", "RUSTDOC",
                   "RUSTC_WRAPPER", "RUSTC_WORKSPACE_WRAPPER", "CARGO_BUILD_RUSTC",
                   "CARGO_BUILD_RUSTDOC", "CARGO_BUILD_RUSTFLAGS", "CARGO_BUILD_RUSTC_WRAPPER",
                   "CARGO_BUILD_RUSTC_WORKSPACE_WRAPPER", "CARGO_BUILD_TARGET", "CARGO_TARGET_DIR"} \
                or key.startswith("CARGO_PROFILE_") or key.startswith("CARGO_TARGET_"):
            del env[key]
    compiler = shutil.which("rustc", path=env.get("PATH"))
    if not compiler:
        raise RuntimeError("Rust compiler missing from PATH.")
    # Cargo must use this exact selected compiler, rather than a compiler
    # override from a local Cargo configuration. The Rustup proxy still
    # honors the archived source's toolchain selection and RUSTUP_TOOLCHAIN.
    env["RUSTC"] = os.path.abspath(compiler)
    return env


def disk_guard(path):
    if shutil.disk_usage(path).free < RESERVE_BYTES:
        raise RuntimeError(
            f"Insufficient free build space at {path}; retaining a 1.5 GiB reserve. "
            "Choose a larger --work-parent or free space manually."
        )


def stop_build(process):
    if process.poll() is None:
        # Only the owned process group started below; never kill another build.
        try:
            os.killpg(process.pid, signal.SIGTERM)
        except ProcessLookupError:
            pass
        try:
            process.wait(timeout=10)
        except subprocess.TimeoutExpired:
            try:
                os.killpg(process.pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
            process.wait()


def build(command, cwd, work_parent, output_parent):
    disk_guard(work_parent)
    disk_guard(output_parent)
    print("Building:", " ".join(command), flush=True)
    process = subprocess.Popen(command, cwd=cwd, env=conservative_build_environment(),
                               start_new_session=True)
    try:
        while process.poll() is None:
            disk_guard(work_parent)
            disk_guard(output_parent)
            time.sleep(0.75)
        if process.returncode:
            raise RuntimeError(f"Locked release build failed with exit {process.returncode}.")
    except BaseException:
        stop_build(process)
        raise


def finalize_stage(private, license_path, provenance):
    """Only this allowlist enters a stage; never sweep a build directory."""
    if set(child.name for child in private.iterdir()) != {"campaign", "campaign-native"}:
        raise ValueError("Staging directory must contain exactly the two explicit binaries.")
    for name in ("campaign", "campaign-native"):
        verify_binary(private / name)
    if license_path.is_symlink() or not license_path.is_file():
        raise ValueError("Repository LICENSE is unavailable.")
    shutil.copyfile(license_path, private / "LICENSE")
    (private / "LICENSE").chmod(0o644)
    mode = provenance.get("profile")
    if mode not in ("release", "debug-smoke"):
        raise ValueError("Staging profile must be explicitly release or debug-smoke.")
    (private / "README.txt").write_text(README, encoding="utf-8")
    (private / "README.txt").chmod(0o644)
    manifest = {
        "format": FORMAT,
        "releaseStatus": "local-staging-only",
        "build": provenance,
        "files": [
            {"name": name, "bytes": (private / name).stat().st_size,
             "sha256": digest(private / name), "mode": "0755" if name.startswith("campaign") else "0644"}
            for name in PAYLOAD
        ],
    }
    (private / "manifest.json").write_text(json.dumps(manifest, indent=2, sort_keys=True)+"\n", encoding="utf-8")
    (private / "manifest.json").chmod(0o644)
    (private / "SHA256SUMS").write_text(
        "".join(f"{digest(private/name)}  {name}\n" for name in (*PAYLOAD, "manifest.json")),
        encoding="utf-8",
    )
    (private / "SHA256SUMS").chmod(0o644)
    if set(child.name for child in private.iterdir()) != set(FILES):
        raise ValueError("Unexpected distribution file.")
    # Stage files fully before publish. This is not a power-loss durability claim.
    for name in FILES:
        with (private / name).open("rb") as file:
            os.fsync(file.fileno())


def build_distribution(output, revision, work_parent, jobs, offline):
    require_linux()
    destination = unused_destination(output)
    work_parent = Path(work_parent).expanduser().resolve(strict=True)
    if not work_parent.is_dir() or any(p.suffix == ".campaign" for p in (work_parent, *work_parent.parents)):
        raise ValueError("Choose an existing build parent outside campaign packages.")
    disk_guard(work_parent)
    disk_guard(destination.parent)
    revision = source_revision(revision)
    # Two private locations: extraction/build tree may be on a different disk,
    # publication tree is a sibling of the final destination.
    with tempfile.TemporaryDirectory(prefix="campaign-native-build-", dir=work_parent) as work, \
         tempfile.TemporaryDirectory(prefix=".campaign-native-stage-", dir=destination.parent) as stage:
        work = Path(work)
        private = Path(stage) / "distribution"
        private.mkdir(mode=0o755)
        source = work / "source"
        archive_source(revision, source)
        env = conservative_build_environment()
        rustc = tool_output([env["RUSTC"], "-vV"], cwd=source, env=env)
        triple = next((line.removeprefix("host: ") for line in rustc.splitlines() if line.startswith("host: ")), "")
        if "-linux-" not in triple:
            raise RuntimeError(f"Rust host target is not Linux: {triple}")
        cargo = tool_output(["cargo", "--version"], cwd=source, env=env)
        lock_paths = {"headless": source / "Cargo.lock",
                      "native": source / "apps/campaign-native/Cargo.lock"}
        locks = {name: digest(path) for name, path in lock_paths.items()}
        package_manifests = {
            "campaign": source / "crates/campaign-cli/Cargo.toml",
            "campaign-native": source / "apps/campaign-native/Cargo.toml",
        }
        packages = {}
        package_licenses = {}
        workspace_license = tomllib.loads((source / "Cargo.toml").read_text(encoding="utf-8"))["workspace"]["package"].get("license")
        for name, path in package_manifests.items():
            data = tomllib.loads(path.read_text(encoding="utf-8"))
            if data.get("features", {}).get("default", []):
                raise RuntimeError(f"{name} has nonempty default features; re-review the distribution feature allowlist first.")
            packages[name] = data["package"]["version"]
            license_value = data["package"].get("license")
            package_licenses[name] = workspace_license if license_value == {"workspace": True} else license_value
        for native in (False, True):
            name = "campaign-native" if native else "campaign"
            target = work / ("target-native" if native else "target-headless")
            build(release_command(source, target, native=native, triple=triple,
                                  jobs=jobs, offline=offline), source, work_parent, destination.parent)
            copy_binary(target / triple / "release" / name, private / name)
            # Reclaim only this script's private finished target directory.
            shutil.rmtree(target)
        if {name: digest(path) for name, path in lock_paths.items()} != locks:
            raise RuntimeError("A supposedly locked build changed its lockfile.")
        provenance = {
            "sourceRevision": revision,
            "profile": "release",
            "features": [],
            "defaultFeatures": False,
            "locked": True,
            "offline": offline,
            "target": triple,
            "rustc": rustc,
            "cargo": cargo,
            "packages": packages,
            "packageLicenseMetadata": package_licenses,
            "lockfileSha256": locks,
            "buildSource": "git-archive",
        }
        finalize_stage(private, source / "LICENSE", provenance)
        publish_no_replace(private, destination)
    print(f"Staged Linux native development artifact: {destination}")
    return destination


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", required=True, type=Path, help="Unused output directory; parent must exist")
    parser.add_argument("--revision", default="HEAD", help="Committed Git revision (default HEAD)")
    parser.add_argument("--work-parent", type=Path, default=Path(tempfile.gettempdir()),
                        help="Existing temporary build parent (default system temp)")
    parser.add_argument("--jobs", type=int, default=2, help="Cargo jobs, 1–8 (default 2)")
    parser.add_argument("--offline", action="store_true", help="Require cached dependencies")
    args = parser.parse_args()
    if not 1 <= args.jobs <= 8:
        parser.error("--jobs must be between 1 and 8")
    try:
        build_distribution(args.output, args.revision, args.work_parent, args.jobs, args.offline)
    except (OSError, ValueError, RuntimeError, subprocess.SubprocessError, tarfile.TarError) as error:
        print(f"Staging failed: {error}", file=sys.stderr)
        return 1
    except KeyboardInterrupt:
        print("Staging interrupted; private build/stage removed.", file=sys.stderr)
        return 130
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
