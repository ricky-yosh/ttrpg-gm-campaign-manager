"""Package once, verify the downloaded archive, then promote those exact bytes."""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
import plistlib
import re
import stat
import subprocess
import sys
import tarfile
import tempfile
import zipfile


ROOT = Path(__file__).resolve().parents[2]
APP = "Campaign GM.app"
HEADLESS = "Campaign GM Headless"
MAC = "macos-arm64"
LINUX = "linux-x86_64"
TARGETS = {("Darwin", "arm64"): MAC, ("Linux", "x86_64"): LINUX}
CLI = {"campaign", "campaign-owner"}
DESKTOP = CLI | {"campaign-launcher", "campaign-gm", "campaign-player", "campaign-puzzle"}
SIGNING = ("ad-hoc", "developer-id", "notarized")
NUMBER = r"(?:0|[1-9][0-9]*)"
IDENTIFIER = rf"(?:{NUMBER}|[0-9]*[a-zA-Z-][0-9a-zA-Z-]*)"


def require(condition, error):
    if not condition:
        raise ValueError(error)


def version():
    value = (ROOT / "VERSION").read_text().strip()
    require(re.fullmatch(rf"{NUMBER}\.{NUMBER}\.{NUMBER}(?:-{IDENTIFIER}(?:\.{IDENTIFIER})*)?", value),
            "Expected X.Y.Z or X.Y.Z-prerelease in VERSION")
    return value


def digest(path):
    with path.open("rb") as stream:
        result = sha256()
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            result.update(block)
        return result.hexdigest()


def name(target, commit):
    require(re.fullmatch("[0-9a-f]{40}", commit), "A full commit SHA is required")
    product = "Campaign-GM" if target == MAC else "Campaign-GM-Headless"
    return f"{product}-{version()}-{target}-{commit[:8]}"


def bundle_version(number):
    require(type(number) is int and 10_000 <= number < 100_000_000, "Invalid build number")
    return f"{number // 10000}.{number // 100 % 100}.{number % 100}"


def files(folder, target, commit):
    base = name(target, commit)
    archive = base + (".zip" if target == MAC else ".tar.gz")
    return folder / archive, folder / (archive + ".sha256"), folder / (base + ".json")


def payload(target, signing):
    if target == LINUX:
        return {f"{HEADLESS}/{item}" for item in CLI | {"manifest.json", "LICENSE"}}
    items = {"Info.plist", "Resources/manifest.json", "Resources/LICENSE", "_CodeSignature/CodeResources"}
    items.update(f"MacOS/{binary}" for binary in DESKTOP)
    if signing == "notarized":
        items.add("CodeResources")  # Stapled ticket, distinct from the signature's resource seal.
    return {f"{APP}/Contents/{item}" for item in items}


def check_tree(root, target, signing):
    expected = payload(target, signing)
    allowed = {str(parent) for item in expected for parent in Path(item).parents}
    folder = root / (APP if target == MAC else HEADLESS)
    require(folder.is_dir() and not folder.is_symlink(), "Missing package root")
    seen = set()
    for path in folder.rglob("*"):
        key = str(path.relative_to(root))
        require(not path.is_symlink(), f"Link in package: {key}")
        if path.is_dir():
            require(key in allowed, f"Unexpected directory: {key}")
        else:
            require(path.is_file() and path.stat().st_size > 0, f"Invalid file: {key}")
            seen.add(key)
    require(seen == expected, f"Unexpected or missing package files: {sorted(seen ^ expected)}")
    return folder / "Contents/MacOS" if target == MAC else folder


def save(path, data):
    path.write_text(json.dumps(data, indent=2, sort_keys=True) + "\n")


def package(build, out, target, commit, signing):
    archive, checksum, manifest = files(out, target, commit)
    out.mkdir(parents=True, exist_ok=False)
    if target == MAC:
        source = build / APP / "Contents/Resources/manifest.json"
    else:
        source = build / "release/manifest.json"
    info = json.loads(source.read_bytes())
    require(info["revision"] == commit, "Build does not match the clean checkout")
    bundle_version(info["build"])
    assigned = os.getenv("CGM_BUILD_NUMBER")
    require(assigned is None or assigned == str(info["build"]), "Build number differs from this run")
    if target == MAC:
        binaries = check_tree(build, target, signing)
        subprocess.run(["/usr/bin/ditto", "-c", "-k", "--norsrc", "--keepParent", build / APP, archive],
                       check=True, timeout=120)
    else:
        binaries = build / "release"
        with tarfile.open(archive, "w:gz", compresslevel=6) as tar:
            for item in sorted(CLI | {"manifest.json", "LICENSE"}):
                src = ROOT / "LICENSE" if item == "LICENSE" else binaries / item
                require(src.is_file() and not src.is_symlink(), f"Invalid release file: {item}")
                tar.add(src, f"{HEADLESS}/{item}", recursive=False)
    executables = {p: digest(binaries / p) for p in sorted(DESKTOP if target == MAC else CLI)}
    if target == LINUX:
        require(info["files"] == executables, "Headless binaries changed after build")
    actual = digest(archive)
    checksum.write_text(f"{actual}  {archive.name}\n")
    save(manifest, dict(archive=archive.name, sha256=actual, version=version(),
                        commit=commit, compiler=info["compiler"], build=info["build"],
                        target=target, signing=signing, binaries=executables,
                        verification={"status": "unverified"}))
    print(checksum.read_text().strip())


def read_package(folder, target, commit, signing, status):
    archive, checksum, manifest = files(folder, target, commit)
    require(set(folder.iterdir()) == {archive, checksum, manifest}, "Unexpected or missing download")
    require(all(p.is_file() and not p.is_symlink() for p in folder.iterdir()), "Invalid download")
    actual = digest(archive)
    require(checksum.read_text() == f"{actual}  {archive.name}\n", "Package checksum mismatch")
    data = json.loads(manifest.read_bytes())
    bundle_version(data["build"])
    require(data["sha256"] == actual and data["archive"] == archive.name and data["target"] == target
            and data["version"] == version() and data["commit"] == commit and data["signing"] == signing
            and data["verification"]["status"] == status, "Package manifest mismatch")
    return archive, manifest, data


def extract(archive, root, target, signing):
    # Check names and kinds before the OS extractor sees any entry. The application
    # is self-contained and has no links, auxiliary payloads or writable caches.
    allowed = payload(target, signing)
    parents = {str(parent) for item in allowed for parent in Path(item).parents} - {"."}
    seen = set()

    def member(key, directory, regular, mode):
        require(key not in seen and ((directory and key in parents) or (regular and key in allowed)),
                f"Duplicate or unsafe archive member: {key}")
        # Reject unsafe modes before extraction filters can silently normalize them.
        executable = directory or Path(key).name in DESKTOP
        require(not mode & 0o7022 and bool(mode & 0o100) == executable,
                f"Unsafe archive permissions: {key}")
        seen.add(key)

    root.mkdir(mode=0o700)
    if target == MAC:
        with zipfile.ZipFile(archive) as z:
            for item in z.infolist():
                mode = item.external_attr >> 16
                member(item.filename.removesuffix("/"), item.is_dir() and stat.S_ISDIR(mode),
                       stat.S_ISREG(mode), mode)
        subprocess.run(["/usr/bin/ditto", "-x", "-k", archive, root], check=True, timeout=120)
    else:
        with tarfile.open(archive, "r:gz") as tar:
            for item in tar.getmembers():
                member(item.name, item.isdir(), item.isfile(), item.mode)
            tar.extractall(root, filter="data")
    return check_tree(root, target, signing)


def output(*args):
    return subprocess.check_output(args, text=True, stderr=subprocess.STDOUT, timeout=30)


def check_deployment_target(load_commands):
    target = re.search(r"\bplatform\s+MACOS\s+minos\s+(\d+(?:\.\d+){1,2})\s", load_commands)
    require(target and tuple(map(int, target[1].split("."))) <= (15, 0, 0),
            "Expected a macOS executable compatible with macOS 15.0")


def check_mac(app, signing, number):
    subprocess.run(["/usr/bin/codesign", "--verify", "--deep", "--strict", app], check=True, timeout=60)
    for item in [app, *(app / "Contents/MacOS").iterdir()]:
        signature = output("/usr/bin/codesign", "-dv", "--verbose=4", item)
        if signing == "ad-hoc":
            require("Signature=adhoc" in signature.splitlines(), "Expected ad hoc signature")
        else:
            require("Authority=Developer ID Application:" in signature and "runtime" in signature,
                    "Expected Developer ID with hardened runtime")
    if signing == "notarized":
        subprocess.run(["xcrun", "stapler", "validate", app], check=True, timeout=120)
    info = plistlib.loads((app / "Contents/Info.plist").read_bytes())
    kind, = info["UTExportedTypeDeclarations"]
    doc, = info["CFBundleDocumentTypes"]
    require(info["CFBundleExecutable"] == "campaign-launcher" and info["CFBundlePackageType"] == "APPL"
            and info["CFBundleIdentifier"] == "org.ricky-yosh.campaign-gm"
            and info["CFBundleVersion"] == bundle_version(number)
            and info["CFBundleShortVersionString"] == version().split("-")[0]
            and doc["LSItemContentTypes"] == [kind["UTTypeIdentifier"]] and doc["LSTypeIsPackage"]
            and doc["CFBundleTypeRole"] == "Editor" and "com.apple.package" in kind["UTTypeConformsTo"]
            and kind["UTTypeTagSpecification"]["public.filename-extension"] == ["campaign"],
            "Bundle metadata or campaign association changed")


def check_binaries(binaries, target, data):
    expected = DESKTOP if target == MAC else CLI
    require(set(data["binaries"]) == expected, "Wrong release executable set")
    resources = binaries.parent / "Resources" if target == MAC else binaries
    build = json.loads((resources / "manifest.json").read_bytes())
    require(build["revision"] == data["commit"] and build["compiler"] == data["compiler"]
            and build["build"] == data["build"], "Embedded build identity mismatch")
    forbidden = Path(__file__).with_name("test-only-markers.txt").read_bytes().splitlines()
    require(b"debug.arm" in forbidden, "Missing distribution exclusions")
    for binary in sorted(expected):
        path = binaries / binary
        require(os.access(path, os.X_OK) and not (path.stat().st_mode & 0o6022),
                f"Unsafe permissions on {binary}")
        require(digest(path) == data["binaries"][binary], f"Unexpected binary: {binary}")
        content = path.read_bytes()
        require(not any(marker in content for marker in forbidden), f"Test-only code in {binary}")
        if target == MAC:
            require(output("lipo", "-archs", path).strip() == "arm64", f"Wrong architecture: {binary}")
            check_deployment_target(output("xcrun", "vtool", "-show-build", path))
            linked = output("otool", "-L", path).splitlines()[1:]
            require(linked and all(line.strip().startswith(("/usr/lib/", "/System/Library/"))
                                   for line in linked), f"Non-system Mac dependency: {binary}")
        else:
            require("ELF 64-bit" in (desc := output("file", "-b", path)) and "x86-64" in desc,
                    f"Wrong architecture: {binary}")
            links = output("ldd", path)
            require("not found" not in links and all(lib.startswith(("/lib", "/usr/lib"))
                    for lib in re.findall(r"=> (\S+)", links)), f"Unresolved Linux dependency: {binary}")
        print(f"Checked {binary} permissions, architecture, dependencies and SHA-256")
    if target == MAC:
        check_mac(binaries.parents[1], data["signing"], data["build"])


def check_smoke_results(target, checks):
    require(checks["ownerCli"] == "passed", "Missing process verification")
    if target == MAC:
        require(checks["launcherArguments"] == "passed"
                and checks["appKitStartup"] in ("passed", "unverified-no-metal"), "Missing launcher check")
    else:
        require(checks["launcherArguments"] == checks["appKitStartup"] == "not-applicable",
                "Unexpected desktop claim on Linux")


def verify(folder, root, target, commit, signing, for_signing=False):
    archive, manifest, data = read_package(folder, target, commit, signing, "unverified")
    binaries = extract(archive, root, target, signing)
    check_binaries(binaries, target, data)
    if for_signing:
        return
    result = subprocess.check_output(
        [sys.executable, "-I", Path(__file__).with_name("smoke.py"), binaries.resolve()],
        cwd=root, timeout=240, text=True)
    checks = json.loads(result)
    check_smoke_results(target, checks)
    require(digest(archive) == data["sha256"], "Package changed during verification")
    data["verification"] = dict(status="verified", **checks, platform=platform.platform(),
                                suite=os.getenv("CAMPAIGN_SUITE", "local"),
                                run=os.getenv("GITHUB_RUN_ID"), projector="manual" if target == MAC else "not-applicable")
    save(manifest, data)
    summary = (f"### {archive.name}\n\nSHA-256 {data['sha256']}\n\n"
               f"Signing {signing}. Owner and CLI passed. AppKit startup {checks['appKitStartup']}. "
               "No physical presentation qualification.\n")
    print(summary)
    if os.getenv("GITHUB_STEP_SUMMARY"):
        with open(os.environ["GITHUB_STEP_SUMMARY"], "a") as stream:
            print(summary, file=stream)
        with open(os.environ["GITHUB_OUTPUT"], "a") as stream:
            print(f"name=verified-{name(target, commit)}", file=stream)


def check_release(folder, tag, commit, mac_signing, run):
    require(tag == "v" + version(), "Tag differs from VERSION")
    expected = {"verified-" + name(t, commit) for t in (MAC, LINUX)}
    require({p.name for p in folder.iterdir()} == expected, "Unexpected release asset set")
    builds = set()
    for target in (MAC, LINUX):
        signing = mac_signing if target == MAC else "unsigned"
        package_dir = folder / ("verified-" + name(target, commit))
        require(package_dir.is_dir() and not package_dir.is_symlink(), "Invalid asset directory")
        _, _, data = read_package(package_dir, target, commit, signing, "verified")
        builds.add(data["build"])
        checks = data["verification"]
        require(checks["run"] == run and checks["suite"] == "full", "Wrong verification run or suite")
        check_smoke_results(target, checks)
    require(len(builds) == 1 and builds.pop() < 40_000_000, "Expected one CI build number across targets")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=["package", "extract-for-signing", "verify", "check-release"])
    parser.add_argument("folder", type=Path)
    parser.add_argument("--build", type=Path, default=Path("build"))
    parser.add_argument("--signing", choices=SIGNING, default="ad-hoc")
    parser.add_argument("--commit", default=os.getenv("GITHUB_SHA"))
    args = parser.parse_args()
    if args.action == "check-release":
        check_release(args.folder, os.environ["GITHUB_REF_NAME"], args.commit, args.signing,
                      os.environ["GITHUB_RUN_ID"])
        return
    target = TARGETS[platform.system(), platform.machine()]
    signing = args.signing if target == MAC else "unsigned"
    if args.action == "package":
        package(args.build, args.folder, target, args.commit, signing)
    elif args.action == "extract-for-signing":
        require(target == MAC and signing == "ad-hoc", "Only sign a verified ad hoc input")
        verify(args.folder, args.build, MAC, args.commit, signing, for_signing=True)
    else:
        with tempfile.TemporaryDirectory(prefix="cgm-install-", dir="/tmp") as tmp:
            verify(args.folder, Path(tmp) / "installed", target, args.commit, signing)


if __name__ == "__main__":
    main()
