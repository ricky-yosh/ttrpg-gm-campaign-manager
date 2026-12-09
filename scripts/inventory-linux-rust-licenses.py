#!/usr/bin/env python3
"""Report Cargo license metadata, bounded local notice candidates and source pointers.

This is an inventory for manual redistribution review, not a license clearance,
SBOM, or the actual third-party notices file. No dependency code is executed.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
from urllib.parse import urlsplit
from pathlib import Path, PureWindowsPath
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
NOTICE_PREFIXES = ("LICENSE", "LICENCE", "COPYING", "NOTICE", "COPYRIGHT")
MAX_NOTICE_FILE = 4 * 1024 * 1024
MAX_NESTED_ENTRIES = 10_000
MAX_NESTED_DEPTH = 5
MAX_NESTED_CANDIDATES = 100
VENDOR_ROOT = Path("apps/campaign-native/vendor")
# Explicitly reviewed local third-party packages, not first-party workspace
# crates. New vendored paths require their own provenance/notice review.
VENDORED_MODIFIED = {
    VENDOR_ROOT / "accesskit_atspi_common": "accesskit_atspi_common",
}


def metadata(manifest: Path, target: str) -> dict:
    return json.loads(subprocess.check_output([
        "cargo", "metadata", "--manifest-path", str(manifest), "--locked",
        "--offline", "--no-default-features", "--filter-platform", target,
        "--format-version", "1",
    ], cwd=ROOT))


def reachable(data: dict, binary_package: str) -> list[dict]:
    packages = {package["id"]: package for package in data["packages"]}
    nodes = {node["id"]: node for node in data["resolve"]["nodes"]}
    matches = [pid for pid in data["workspace_members"]
               if packages[pid]["name"] == binary_package]
    if len(matches) != 1:
        raise ValueError(f"expected exactly one workspace package {binary_package}")
    queue = matches[:]
    visited = set()
    while queue:
        pid = queue.pop()
        if pid in visited:
            continue
        visited.add(pid)
        for dep in nodes[pid]["deps"]:
            if any(kind["kind"] in (None, "build") for kind in dep["dep_kinds"]):
                queue.append(dep["pkg"])
    return [packages[pid] for pid in visited]


def local_source(package: dict) -> str:
    directory = Path(package["manifest_path"]).parent.resolve()
    if not directory.is_relative_to(ROOT):
        raise ValueError(f"unexpected local dependency {package['name']}")
    relative = directory.relative_to(ROOT)
    if relative.is_relative_to(VENDOR_ROOT) or package["name"] in VENDORED_MODIFIED.values():
        if VENDORED_MODIFIED.get(relative) != package["name"]:
            raise ValueError(f"unreviewed local vendored dependency {package['name']}")
        return "vendored-modified:" + str(relative)
    return "workspace:" + str(relative)


def is_vendored_modified(package: dict) -> bool:
    if package.get("source") is not None:
        return False
    directory = Path(package["manifest_path"]).parent.resolve()
    if package["name"] in VENDORED_MODIFIED.values():
        return local_source(package).startswith("vendored-modified:")
    if not directory.is_relative_to(ROOT) or not directory.relative_to(ROOT).is_relative_to(VENDOR_ROOT):
        return False
    return local_source(package).startswith("vendored-modified:")


def notice_candidates(package: dict) -> list[tuple[str, str]]:
    directory = Path(package["manifest_path"]).parent.resolve()
    upstream = directory
    if (package["source"] or "").startswith("git+"):
        # Cargo git checkout may hold shared notices at its repository root.
        upstream = next((p for p in (directory, *directory.parents)
                         if (p / ".git").exists()), directory)
    elif (package["source"] is None and directory.is_relative_to(ROOT)
          and not is_vendored_modified(package)):
        upstream = ROOT
    candidates = set()
    for base in (directory, upstream):
        for path in base.iterdir():
            if path.name.upper().startswith(NOTICE_PREFIXES):
                candidates.add(path)
    if package["license_file"]:
        candidates.add(directory / package["license_file"])
    results = []
    for path in sorted(candidates):
        resolved = path.resolve()
        if not resolved.is_relative_to(upstream) or not resolved.is_file():
            continue
        # Avoid leaking cache paths or reading arbitrarily large unexpected files.
        if resolved.stat().st_size > MAX_NOTICE_FILE:
            continue
        with resolved.open("rb") as file:
            content = file.read(MAX_NOTICE_FILE + 1)
        if len(content) <= MAX_NOTICE_FILE:
            results.append({"path": str(resolved.relative_to(upstream)),
                            "sha256": hashlib.sha256(content).hexdigest()})
    return sorted({(r["path"], r["sha256"]) for r in results})


def source_provenance(package: dict) -> dict:
    """Original packaged publisher metadata, not authentication of local modifications."""
    repository = package.get("repository")
    if repository is not None and (not isinstance(repository, str) or len(repository) > 4096
                                   or any(ord(ch) < 32 or ord(ch) == 127 for ch in repository)):
        repository = None
    if repository:
        try:
            parsed = urlsplit(repository)
            if (parsed.scheme not in ("http", "https") or not parsed.hostname
                    or parsed.username or parsed.password or parsed.query or parsed.fragment):
                repository = None
        except ValueError:
            repository = None
    directory = Path(package["manifest_path"]).parent.resolve()
    vcs = directory / ".cargo_vcs_info.json"
    commit = vcs_path = dirty = None
    if (package.get("source") or "").startswith("registry+") or is_vendored_modified(package):
        if (not vcs.is_symlink() and vcs.is_file() and vcs.stat().st_size <= 64 * 1024):
            try:
                with vcs.open("rb") as file:
                    content = file.read(64 * 1024 + 1)
                if len(content) > 64 * 1024:
                    raise ValueError("packaged VCS metadata too large")
                obj = json.loads(content.decode("utf-8"))
                git = obj.get("git", {})
                candidate = git.get("sha1")
                if isinstance(git.get("dirty"), bool):
                    dirty = git["dirty"]
                path = obj.get("path_in_vcs")
                if isinstance(candidate, str) and re.fullmatch(r"[0-9a-f]{40}", candidate):
                    commit = candidate
                if (isinstance(path, str) and len(path) <= 4096 and not Path(path).is_absolute()
                        and ".." not in Path(path).parts and "\\" not in path
                        and not PureWindowsPath(path).drive
                        and not any(ord(ch) < 32 or ord(ch) == 127 for ch in path)):
                    vcs_path = path
            except (OSError, ValueError, AttributeError, TypeError):
                pass
    return {"repository": repository, "packagedVcsCommit": commit, "packagedVcsPath": vcs_path,
            "packagedVcsDirty": dirty}


def nested_notice_candidates(package: dict) -> tuple[list[dict], bool]:
    """Bounded local scan of crate package subdirectories; no symlink traversal."""
    if package.get("source") is None and not is_vendored_modified(package):
        return [], False  # First-party workspaces contain outputs and the app license.
    root = Path(package["manifest_path"]).parent.resolve()
    stack = [root]
    entries = 0
    found = []
    truncated = False
    while stack:
        directory = stack.pop()
        with os.scandir(directory) as iterator:
            # Bound entries before sorting so a large untrusted directory cannot grow the list.
            batch = []
            for entry in iterator:
                entries += 1
                if entries > MAX_NESTED_ENTRIES:
                    return sorted(found, key=lambda row: row["path"]), True
                batch.append(entry)
        for entry in sorted(batch, key=lambda row: row.name):
            path = Path(entry.path)
            relative = path.relative_to(root)
            if entry.is_symlink():
                continue
            if entry.is_dir(follow_symlinks=False) and entry.name not in ("target", ".git", "node_modules"):
                if len(relative.parts) >= MAX_NESTED_DEPTH:
                    truncated = True
                else:
                    stack.append(path)
            elif (len(relative.parts) > 1 and entry.is_file(follow_symlinks=False)
                  and entry.name.upper().startswith(NOTICE_PREFIXES)):
                if len(found) >= MAX_NESTED_CANDIDATES:
                    return sorted(found, key=lambda row: row["path"]), True
                if path.resolve().is_relative_to(root):
                    if path.stat().st_size > MAX_NOTICE_FILE:
                        truncated = True
                        continue
                    with path.open("rb") as file:
                        content = file.read(MAX_NOTICE_FILE + 1)
                    if len(content) > MAX_NOTICE_FILE:
                        truncated = True
                        continue
                    found.append({"path": str(relative),
                                  "sha256": hashlib.sha256(content).hexdigest()})
    return sorted(found, key=lambda row: row["path"]), truncated


def inventory(target: str) -> dict:
    rows = {}
    for manifest, binary in ((ROOT / "Cargo.toml", "campaign-cli"),
                             (ROOT / "apps/campaign-native/Cargo.toml", "campaign-native")):
        for package in reachable(metadata(manifest, target), binary):
            # Package IDs for local sources contain absolute cache/workspace paths.
            source = package["source"]
            if source is None:
                source = local_source(package)
            key = (package["name"], package["version"], source)
            declared_file = package["license_file"]
            if declared_file and Path(declared_file).is_absolute():
                raise ValueError(f"unexpected absolute license file for {package['name']}")
            if key not in rows:
                nested, nested_truncated = nested_notice_candidates(package)
                rows[key] = {"name": key[0], "version": key[1], "source": key[2],
                             "declaredLicense": package["license"],
                             "declaredLicenseFile": declared_file,
                             "sourceProvenance": source_provenance(package),
                             "noticeCandidates": [{"path": p, "sha256": h}
                                                  for p, h in notice_candidates(package)],
                             "nestedNoticeCandidates": nested,
                             "nestedSearchTruncated": nested_truncated,
                             "reachableFrom": []}
            rows[key]["reachableFrom"].append(binary)
    return {"target": target, "method": "locked offline Cargo metadata; non-dev dependency edges",
            "limitations": ["License metadata and candidate hashes are not legal clearance or a notice bundle.",
                            "Cargo resolution may overinclude dependencies; build inputs need not ship in binaries.",
                            "Nested notice scan is bounded and non-exhaustive; packaged VCS metadata is publisher-supplied, not independently authenticated.",
                            "Vendored-modified sources retain original packaged VCS metadata; the local source classification and local NOTICE identify the modification, not the upstream metadata.",
                            "Embedded assets, system libraries and source/redistribution obligations require separate review."],
            "packages": [rows[key] for key in sorted(rows)]}


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--target", default="x86_64-unknown-linux-gnu")
    args = parser.parse_args()
    if not args.target.endswith("-linux-gnu"):
        parser.error("expected a Linux GNU target triple")
    try:
        compiler = subprocess.check_output(["rustc", "-vV"], text=True)
        hosts = [line.removeprefix("host: ") for line in compiler.splitlines()
                 if line.startswith("host: ")]
        if hosts != [args.target]:
            raise ValueError("inventory requires native Linux target matching the rustc host")
        print(json.dumps(inventory(args.target), indent=2, ensure_ascii=False))
    except (OSError, ValueError, KeyError, subprocess.CalledProcessError) as error:
        print(f"license inventory failed: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
