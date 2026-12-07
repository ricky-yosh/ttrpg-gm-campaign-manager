#!/usr/bin/env python3
"""Report Cargo dependency license metadata and top-level notice candidates.

This is an inventory for manual redistribution review, not a license clearance,
SBOM, or the actual third-party notices file. No dependency code is executed.
"""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]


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


def notice_candidates(package: dict) -> list[tuple[str, str]]:
    directory = Path(package["manifest_path"]).parent.resolve()
    upstream = directory
    if (package["source"] or "").startswith("git+"):
        # Cargo git checkout may hold shared notices at its repository root.
        upstream = next((p for p in (directory, *directory.parents)
                         if (p / ".git").exists()), directory)
    elif package["source"] is None and directory.is_relative_to(ROOT):
        upstream = ROOT
    candidates = set()
    for base in (directory, upstream):
        for path in base.iterdir():
            if path.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE", "COPYRIGHT")):
                candidates.add(path)
    if package["license_file"]:
        candidates.add(directory / package["license_file"])
    results = []
    for path in sorted(candidates):
        resolved = path.resolve()
        if not resolved.is_relative_to(upstream) or not resolved.is_file():
            continue
        # Avoid leaking cache paths or reading arbitrarily large unexpected files.
        if resolved.stat().st_size > 4 * 1024 * 1024:
            continue
        results.append({"path": str(resolved.relative_to(upstream)),
                        "sha256": hashlib.sha256(resolved.read_bytes()).hexdigest()})
    return sorted({(r["path"], r["sha256"]) for r in results})


def inventory(target: str) -> dict:
    rows = {}
    for manifest, binary in ((ROOT / "Cargo.toml", "campaign-cli"),
                             (ROOT / "apps/campaign-native/Cargo.toml", "campaign-native")):
        for package in reachable(metadata(manifest, target), binary):
            # Package IDs for local sources contain absolute cache/workspace paths.
            source = package["source"]
            if source is None:
                directory = Path(package["manifest_path"]).parent.resolve()
                if not directory.is_relative_to(ROOT):
                    raise ValueError(f"unexpected local dependency {package['name']}")
                source = "workspace:" + str(directory.relative_to(ROOT))
            key = (package["name"], package["version"], source)
            declared_file = package["license_file"]
            if declared_file and Path(declared_file).is_absolute():
                raise ValueError(f"unexpected absolute license file for {package['name']}")
            if key not in rows:
                rows[key] = {"name": key[0], "version": key[1], "source": key[2],
                             "declaredLicense": package["license"],
                             "declaredLicenseFile": declared_file,
                             "noticeCandidates": [{"path": p, "sha256": h}
                                                  for p, h in notice_candidates(package)],
                             "reachableFrom": []}
            rows[key]["reachableFrom"].append(binary)
    return {"target": target, "method": "locked offline Cargo metadata; non-dev dependency edges",
            "limitations": ["License metadata and candidate hashes are not legal clearance or a notice bundle.",
                            "Cargo resolution may overinclude dependencies; build inputs need not ship in binaries.",
                            "Embedded assets, nested notices, system libraries and source/redistribution obligations require separate review."],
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
