#!/usr/bin/env python3
"""Stage a Linux native development distribution from an immutable Git commit.

Only the locked, default-feature release campaign CLI and Rune GUI binaries
are built. No installer, automatic update, package signing, or final release
claim. Requires Linux, Python >= 3.12, Git, Rust/Cargo and a trusted local
output directory. The build may fetch locked dependencies unless --offline.
"""

import argparse
from contextlib import ExitStack
import ctypes
import errno
import hashlib
import json
import os
import re
import selectors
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
from urllib.parse import unquote, urlsplit

ROOT = Path(__file__).resolve().parent.parent
FORMAT = "campaign-native-linux-stage-v1"
PAYLOAD = ("campaign", "campaign-native", "LICENSE", "README.txt")
FILES = (*PAYLOAD, "manifest.json", "SHA256SUMS")
RESERVE_BYTES = 1536 * 1024 * 1024
EVIDENCE_FORMAT = "campaign-native-linux-build-evidence-v1"
MAX_BUILD_STREAM = 128 * 1024 * 1024
MAX_BUILD_LINE = 4 * 1024 * 1024
MAX_BUILD_ROWS = 20_000
MAX_EVIDENCE_JSON = 24 * 1024 * 1024
MAX_ELF_OUTPUT = 1024 * 1024
PIPE_EXIT_GRACE_SECONDS = 2.0
MAX_FIELD = 4096
MAX_LIST = 2048
SAFE_TOKEN = re.compile(r"[A-Za-z0-9_.+,:=@-]+\Z")
SAFE_COMPONENT = re.compile(r"[A-Za-z0-9_.+@-]+\Z")
OPT_LEVELS = {"1", "2", "3", "s", "z"}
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


def release_command(source, target_dir, *, native, triple, jobs, offline, capture=False):
    manifest = source / ("apps/campaign-native/Cargo.toml" if native else "Cargo.toml")
    command = ["cargo", "build", "--manifest-path", str(manifest),
               "--target-dir", str(target_dir), "--target", triple,
               "--locked", "--release", "--no-default-features", "--jobs", str(jobs)]
    if offline:
        command.append("--offline")
    if capture:
        command.append("--message-format=json-render-diagnostics")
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


def bounded_text(value, *, limit=MAX_FIELD):
    if not isinstance(value, str) or len(value.encode("utf-8")) > limit:
        raise ValueError("Oversized or invalid evidence string.")
    if any(ord(c) < 32 or ord(c) == 127 for c in value):
        raise ValueError("Control characters in evidence string.")
    return value


def bounded_list(values):
    if not isinstance(values, list) or len(values) > MAX_LIST:
        raise ValueError("Oversized or invalid evidence list.")
    return values


def unique_json_fields(pairs):
    value = {}
    for key, member in pairs:
        if key in value:
            raise ValueError("Duplicate Cargo JSON message field.")
        value[key] = member
    return value


def token(value):
    value = bounded_text(value)
    if not SAFE_TOKEN.fullmatch(value):
        return "<redacted>"
    return value


class BuildEvidence:
    """Normalized Cargo messages from one owned build, not a shipped-set SBOM."""

    def __init__(self, source, target, expected_binary, cargo_home, sysroot, locked_sources):
        self.source = source
        self.target = target
        self.expected_binary = expected_binary
        self.locked_sources = locked_sources
        self.roots = [(target, "target"), (source, "source"),
                      (cargo_home, "cargo-home"), (sysroot, "rust-sysroot")]
        self.roots.extend((Path(root), "system:" + root)
                          for root in ("/usr/local/lib", "/usr/lib", "/lib64", "/lib", "/usr/include"))
        self.rows = []
        self.bytes = 0
        self.messages = 0
        self.finished = False
        self.final_artifacts = 0
        self.buffer = b""

    def path(self, value):
        value = bounded_text(value)
        path = Path(value)
        if not path.is_absolute() or ".." in path.parts:
            return "<external-path>"
        for root, label in self.roots:
            if path.is_relative_to(root):
                relative = path.relative_to(root)
                if all(SAFE_COMPONENT.fullmatch(part) for part in relative.parts):
                    return label + ("/" + str(relative) if relative.parts else "")
        return "<external-path>"

    def package(self, value):
        value = bounded_text(value)
        location, sep, fragment = value.rpartition("#")
        if not sep or not SAFE_TOKEN.fullmatch(fragment):
            return {"id": "<redacted>", "sourceRedacted": True}
        if location.startswith("path+file://"):
            parsed = urlsplit(location.removeprefix("path+"))
            normalized = self.path(unquote(parsed.path))
            if parsed.netloc or parsed.query or parsed.fragment or not normalized.startswith("source"):
                normalized = "<external-path>"
            ident = "path+" + normalized + "#" + fragment
        elif location.startswith(("registry+", "git+", "sparse+")):
            scheme, url = location.split("+", 1)
            parsed = urlsplit(url)
            # Record stable public source identity only. Unknown/private
            # source URLs may contain credentials, hostnames or tokens.
            if (location in self.locked_sources and parsed.scheme == "https" and parsed.hostname in
                {"github.com", "index.crates.io", "crates.io"} and
                parsed.netloc == parsed.hostname and
                re.fullmatch(r"/[A-Za-z0-9_.@/-]*", parsed.path) and
                (not parsed.query or re.fullmatch(r"rev=[0-9a-fA-F]{40}", parsed.query)) and
                not parsed.fragment):
                ident = scheme + "+" + url + "#" + fragment
            else:
                ident = "<redacted-source>#" + fragment
        else:
            ident = "<redacted-source>#" + fragment
        # Do not hash or retain unknown paths/URLs which may contain secrets.
        if "<" in ident:
            return {"id": ident, "sourceRedacted": True}
        return {"id": ident}

    def linked_path(self, value):
        value = bounded_text(value)
        prefix, equal, path = value.partition("=")
        if equal:
            if prefix not in {"native", "framework", "dependency", "crate", "all"}:
                return "<redacted>"
            return prefix + "=" + self.path(path)
        return self.path(value)

    def add(self, row):
        size = len(json.dumps(row, ensure_ascii=True).encode("utf-8"))
        self.bytes += size
        if len(self.rows) >= MAX_BUILD_ROWS or self.bytes > MAX_EVIDENCE_JSON:
            raise ValueError("Normalized Cargo evidence exceeds its bounded budget.")
        self.rows.append(row)

    def message(self, line):
        self.messages += 1
        if self.messages > MAX_BUILD_ROWS * 4:
            raise ValueError("Too many Cargo messages.")
        if len(line) > MAX_BUILD_LINE:
            raise ValueError("Cargo evidence message exceeds its bounded line size.")
        try:
            data = json.loads(line, object_pairs_hook=unique_json_fields)
        except (UnicodeError, json.JSONDecodeError) as error:
            raise ValueError("Invalid Cargo JSON evidence stream.") from error
        if not isinstance(data, dict) or self.finished:
            raise ValueError("Unexpected Cargo evidence message after build completion.")
        reason = data.get("reason")
        if reason == "compiler-artifact":
            target = data["target"]
            profile = data["profile"]
            if not isinstance(target, dict) or not isinstance(profile, dict):
                raise ValueError("Malformed Cargo artifact target/profile.")
            if any(not isinstance(profile.get(key), bool)
                   for key in ("test", "debug_assertions", "overflow_checks")) or not isinstance(data.get("fresh"), bool):
                raise ValueError("Malformed Cargo artifact profile flags.")
            kind = [token(x) for x in bounded_list(target["kind"])]
            crate_types = [token(x) for x in bounded_list(target["crate_types"])]
            features = [token(x) for x in bounded_list(data["features"])]
            filenames = bounded_list(data["filenames"])
            package = self.package(data["package_id"])
            executable = data.get("executable")
            if "bin" in kind:
                expected_package = ("crates/campaign-cli" if self.expected_binary.name == "campaign"
                                    else "apps/campaign-native")
                if (kind != ["bin"] or crate_types != ["bin"] or executable != str(self.expected_binary)
                        or executable not in filenames or target["name"] != self.expected_binary.name
                        or package["id"].partition("#")[0] != "path+source/" + expected_package):
                    raise ValueError("Unexpected executable target in final build evidence.")
                if features or profile["test"] or profile["opt_level"] not in OPT_LEVELS:
                    raise ValueError("Final executable is not the expected optimized default-off build.")
                self.final_artifacts += 1
            self.add({
                "reason": reason, "package": package,
                "target": {"name": token(target["name"]), "kind": kind,
                           "crateTypes": crate_types},
                "features": features,
                "profile": {"optLevel": token(profile["opt_level"]),
                            "test": profile.get("test") is True,
                            "debugAssertions": profile.get("debug_assertions") is True,
                            "overflowChecks": profile.get("overflow_checks") is True},
                "filenames": [self.path(x) for x in filenames],
                "executable": self.path(executable) if executable is not None else None,
                "fresh": data.get("fresh") is True,
            })
        elif reason == "build-script-executed":
            self.add({
                "reason": reason, "package": self.package(data["package_id"]),
                "linkedLibs": [token(x) for x in bounded_list(data["linked_libs"])],
                "linkedPaths": [self.linked_path(x) for x in bounded_list(data["linked_paths"])],
                # Values can come from the environment; don't retain them.
                "cfgNames": [token(bounded_text(x).split("=", 1)[0])
                             for x in bounded_list(data["cfgs"])],
            })
        elif reason == "compiler-message":
            # No rendered diagnostics, environment, source paths or source
            # snippets are persisted in evidence.
            return
        elif reason == "build-finished":
            if data.get("success") is not True:
                raise ValueError("Cargo reported an unsuccessful evidence build.")
            self.finished = True
        else:
            raise ValueError("Unknown Cargo evidence message reason.")

    def feed(self, chunk):
        self.buffer += chunk
        while b"\n" in self.buffer:
            line, self.buffer = self.buffer.split(b"\n", 1)
            try:
                self.message(line)
            except (KeyError, TypeError, AttributeError, UnicodeError, RecursionError) as error:
                raise ValueError("Malformed Cargo evidence message fields.") from error
        if len(self.buffer) > MAX_BUILD_LINE:
            raise ValueError("Cargo evidence line exceeds its bounded size.")

    def result(self, binary, command):
        if binary.name != self.expected_binary.name or self.buffer or not self.finished or self.final_artifacts != 1:
            raise ValueError("Incomplete Cargo evidence or missing exact final executable.")
        return {
            "binary": binary.name, "sha256": digest(binary), "bytes": binary.stat().st_size,
            "cargoArgs": [self.path(x) if x.startswith("/") else token(x)
                          for x in command[1:]],
            "messages": self.messages, "artifacts": self.rows,
        }


def stop_evidence_process(process):
    # An owned build/readelf leader can exit while its descendants still hold
    # stdout open. Immediately signal only its newly created process group.
    try:
        os.killpg(process.pid, signal.SIGTERM)
    except ProcessLookupError:
        process.wait()
        return
    try:
        process.wait(timeout=1)
    except subprocess.TimeoutExpired:
        pass
    # Even after the leader exits, an owned descendant may retain the pipe.
    try:
        os.killpg(process.pid, signal.SIGKILL)
    except ProcessLookupError:
        pass
    process.wait()


def bounded_pipe(process, consume, *, maximum, check=None, timeout=None):
    """Drain an owned subprocess pipe while enforcing byte, disk and time bounds."""
    total = 0
    start = time.monotonic()
    exited_at = None
    with selectors.DefaultSelector() as selector:
        selector.register(process.stdout, selectors.EVENT_READ)
        while True:
            if check:
                check()
            now = time.monotonic()
            if timeout is not None and now - start > timeout:
                raise TimeoutError("Evidence command timed out.")
            if process.poll() is not None:
                if exited_at is None:
                    exited_at = now
                elif now - exited_at > PIPE_EXIT_GRACE_SECONDS:
                    raise TimeoutError("Evidence stdout remained open after its leader exited.")
            if not selector.select(timeout=0.5):
                continue
            chunk = os.read(process.stdout.fileno(), 65536)
            if not chunk:
                break
            total += len(chunk)
            if total > maximum:
                raise ValueError("Evidence subprocess output exceeds its bounded budget.")
            consume(chunk)
    # EOF does not guarantee an arbitrary process exits; retain monitoring.
    while process.poll() is None:
        if check:
            check()
        if timeout is not None and time.monotonic() - start > timeout:
            raise TimeoutError("Evidence command timed out after closing its pipe.")
        time.sleep(0.1)


def build(command, cwd, work_parent, output_parent, *, evidence=None, evidence_parent=None):
    disk_guard(work_parent)
    disk_guard(output_parent)
    if evidence_parent is not None:
        disk_guard(evidence_parent)
    print("Building:", " ".join(command), flush=True)
    process = subprocess.Popen(command, cwd=cwd, env=conservative_build_environment(),
                               start_new_session=True, stdout=subprocess.PIPE if evidence else None)
    try:
        def check():
            disk_guard(work_parent)
            disk_guard(output_parent)
            if evidence_parent is not None:
                disk_guard(evidence_parent)
        if evidence:
            bounded_pipe(process, evidence.feed, maximum=MAX_BUILD_STREAM, check=check)
        else:
            while process.poll() is None:
                check()
                time.sleep(0.75)
        if process.returncode:
            raise RuntimeError(f"Locked release build failed with exit {process.returncode}.")
    except BaseException:
        (stop_evidence_process if evidence else stop_build)(process)
        raise
    finally:
        if process.stdout is not None:
            process.stdout.close()


def write_json(path, value):
    raw = json.dumps(value, indent=2, ensure_ascii=True, sort_keys=True).encode() + b"\n"
    if len(raw) > MAX_EVIDENCE_JSON:
        raise ValueError("Evidence JSON exceeds its output budget.")
    path.write_bytes(raw)
    path.chmod(0o600)


def sanitize_elf_output(text, collector):
    """Select relevant ELF metadata; never copy arbitrary readelf note text."""
    if any((ord(c) < 32 and c not in "\n\t") or ord(c) == 127 for c in text):
        raise ValueError("Unexpected control characters in readelf output.")
    lines = []
    section = None
    # readelf synthesizes these fields from the fixed ELF header, not section
    # strings, notes or build diagnostics.
    header_labels = ("Class", "Data", "Version", "OS/ABI", "ABI Version", "Type", "Machine",
                     "Entry point address", "Flags", "Size of this header",
                     "Size of program headers", "Number of program headers")
    header = re.compile(r"^(" + "|".join(map(re.escape, header_labels)) +
                        r"):\s+([A-Za-z0-9 .,'()/+-]+)$")
    path_tag = re.compile(r"\((RPATH|RUNPATH)\)[^\n]*?\[([^\n\]]*)\]$")
    library_tag = re.compile(r"\((NEEDED|SONAME|FILTER|AUXILIARY|AUDIT|DEPAUDIT)\)[^\n]*?\[([^\n\]]*)\]$")
    library_name = re.compile(r"[A-Za-z0-9_.+-]+\.so(?:\.[A-Za-z0-9_.+-]+)?\Z")
    version_name = re.compile(r"[A-Za-z0-9_]+_[0-9]+(?:\.[0-9]+)*\Z")
    program_header = re.compile(r"(PHDR|INTERP|LOAD|DYNAMIC|NOTE|TLS|GNU_RELRO|GNU_STACK|GNU_EH_FRAME|GNU_PROPERTY)"
                                r"\s+(0x[a-fA-F0-9]+(?:\s+0x[a-fA-F0-9]+){4})\s+([RWE ]+)\s+(0x[a-fA-F0-9]+|0)$")
    for original in text.splitlines():
        line = original.strip()
        if line == "ELF Header:":
            section = "header"
            lines.append(line)
        elif line == "Program Headers:":
            section = "program"
            lines.append(line)
        elif line == "Section to Segment mapping:" or line.startswith("Version symbols section "):
            section = None
        elif line.startswith("Dynamic section at offset "):
            section = "dynamic"
            lines.append("Dynamic section:")
        elif line.startswith("Version needs section "):
            section = "versions"
            lines.append("Version needs:")
        elif line.startswith("Displaying notes found in: "):
            section = "build-id" if line == "Displaying notes found in: .note.gnu.build-id" else None
        elif section == "header" and (match := header.fullmatch(line)):
            lines.append(match.group(1) + ": " + bounded_text(match.group(2)))
        elif section == "program" and (match := program_header.fullmatch(line)):
            lines.append("Program: " + " ".join(match.groups()))
        elif section == "program" and (match := re.fullmatch(r"\[Requesting program interpreter: ([^\]]+)\]", line)):
            lines.append("Interpreter: " + collector.path(match.group(1)))
        elif section == "dynamic" and (match := path_tag.search(line)):
            entries = bounded_list(match.group(2).split(":"))
            safe = [collector.path(entry) if entry.startswith("/") else
                    (entry if entry in {"$ORIGIN", "${ORIGIN}"} else "<external-path>")
                    for entry in entries]
            lines.append(match.group(1) + ": [" + ":".join(safe) + "]")
        elif section == "dynamic" and (match := library_tag.search(line)):
            name = bounded_text(match.group(2))
            lines.append(match.group(1) + ": [" +
                         (name if library_name.fullmatch(name) else "<redacted>") + "]")
        elif section == "versions" and (match := re.fullmatch(r"(?:0x)?[0-9a-fA-F]+:\s+Version: ([0-9]+)\s+File: (\S+)\s+Cnt: ([0-9]+)", line)):
            name = bounded_text(match.group(2))
            lines.append("Version file: " + (name if library_name.fullmatch(name) else "<redacted>") +
                         " count=" + match.group(3))
        elif section == "versions" and (match := re.fullmatch(r"(?:0x)?[0-9a-fA-F]+:\s+Name: (\S+)\s+Flags: (none|WEAK)\s+Version: [0-9]+", line)):
            name = bounded_text(match.group(1))
            lines.append("Version ID: " +
                         (name if version_name.fullmatch(name) or name == "GLIBC_PRIVATE" else "<redacted>") +
                         " flags=" + match.group(2))
        elif section == "build-id" and (match := re.fullmatch(
                r"GNU\s+0x[0-9a-fA-F]+\s+NT_GNU_BUILD_ID \(unique build ID bitstring\)\s+Build ID: ([a-fA-F0-9]{32}|[a-fA-F0-9]{40}|[a-fA-F0-9]{64})", line)):
            lines.append("Build ID: " + match.group(1))
        # All unknown note descriptions, paths, tags, diagnostics, symbol
        # strings and unrecognized fields are intentionally omitted.
    return "\n".join(lines) + "\n"


def elf_evidence(readelf, binary, collector):
    env = dict(conservative_build_environment(), LC_ALL="C")
    command = [readelf, "--wide", "-h", "-l", "-d", "-V", "-n", binary.name]
    output = bytearray()
    process = subprocess.Popen(command, cwd=binary.parent, env=env, start_new_session=True,
                               stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    try:
        bounded_pipe(process, output.extend, maximum=MAX_ELF_OUTPUT, timeout=30)
        if process.returncode:
            raise RuntimeError("readelf failed on the staged executable.")
    except BaseException:
        stop_evidence_process(process)
        raise
    finally:
        process.stdout.close()
    raw = bytes(output)
    sanitized = sanitize_elf_output(raw.decode("utf-8"), collector)
    if not sanitized.startswith("ELF Header:\n") or not any(line.startswith("Class: ELF") for line in sanitized.splitlines()):
        raise ValueError("readelf output lacks the expected ELF header.")
    return {"binary": binary.name, "sha256": digest(binary),
            "readelfToolSha256": digest(Path(readelf)),
            "readelfArgs": command[1:], "rawOutputSha256": hashlib.sha256(raw).hexdigest(),
            "sanitizedOutput": sanitized}


def finalize_evidence(directory, stage, provenance):
    names = ["campaign-build.json", "campaign-elf.json",
             "campaign-native-build.json", "campaign-native-elf.json"]
    if set(p.name for p in directory.iterdir()) != set(names):
        raise ValueError("Unexpected build evidence files.")
    index = {
        "format": EVIDENCE_FORMAT, "releaseStatus": "local-review-only",
        "build": provenance,
        "stageManifestSha256": digest(stage / "manifest.json"),
        "stageChecksumsSha256": digest(stage / "SHA256SUMS"),
        "executables": {name: digest(stage / name) for name in PAYLOAD[:2]},
        "files": [{"name": name, "sha256": digest(directory / name),
                   "bytes": (directory / name).stat().st_size} for name in names],
        "limitations": [
            "Cargo compiled inputs and build-script link requests are not an exact linked/shipped component set.",
            "readelf describes ELF metadata, not dynamically loaded host libraries or embedded asset/source obligations.",
            "This evidence is local review only, not legal clearance, a notice bundle, SBOM or release qualification.",
        ],
    }
    write_json(directory / "evidence.json", index)
    checksums = directory / "SHA256SUMS"
    checksums.write_text("".join(f"{digest(directory/name)}  {name}\n"
                                for name in (*names, "evidence.json")), encoding="utf-8")
    checksums.chmod(0o600)
    for path in directory.iterdir():
        with path.open("rb") as file:
            os.fsync(file.fileno())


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


def build_distribution(output, revision, work_parent, jobs, offline, evidence_output=None):
    require_linux()
    destination = unused_destination(output)
    evidence_destination = unused_destination(evidence_output) if evidence_output else None
    if evidence_destination == destination:
        raise ValueError("Distribution and evidence must use different unused destinations.")
    readelf = shutil.which("readelf") if evidence_destination else None
    if evidence_destination and not readelf:
        raise RuntimeError("Opt-in ELF evidence requires readelf on PATH.")
    if evidence_destination:
        readelf = str(Path(readelf).resolve(strict=True))
        disk_guard(evidence_destination.parent)
    work_parent = Path(work_parent).expanduser().resolve(strict=True)
    if not work_parent.is_dir() or any(p.suffix == ".campaign" for p in (work_parent, *work_parent.parents)):
        raise ValueError("Choose an existing build parent outside campaign packages.")
    disk_guard(work_parent)
    disk_guard(destination.parent)
    revision = source_revision(revision)
    # Two private locations: extraction/build tree may be on a different disk,
    # publication tree is a sibling of the final destination.
    with ExitStack() as stack:
        work = Path(stack.enter_context(tempfile.TemporaryDirectory(prefix="campaign-native-build-", dir=work_parent)))
        stage = Path(stack.enter_context(tempfile.TemporaryDirectory(prefix=".campaign-native-stage-", dir=destination.parent)))
        evidence_private = None
        if evidence_destination:
            evidence_outer = Path(stack.enter_context(tempfile.TemporaryDirectory(
                prefix=".campaign-native-evidence-", dir=evidence_destination.parent)))
            evidence_private = evidence_outer / "evidence"
            evidence_private.mkdir(mode=0o700)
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
            executable = target / triple / "release" / name
            command = release_command(source, target, native=native, triple=triple,
                                      jobs=jobs, offline=offline, capture=evidence_private is not None)
            collector = None
            if evidence_private:
                cargo_home = Path(env.get("CARGO_HOME", Path.home() / ".cargo")).resolve()
                sysroot = Path(tool_output([env["RUSTC"], "--print", "sysroot"], cwd=source, env=env)).resolve()
                lock_path = lock_paths["native" if native else "headless"]
                lock_data = tomllib.loads(lock_path.read_text(encoding="utf-8"))
                locked_sources = {package["source"].partition("#")[0]
                                  for package in lock_data["package"] if "source" in package}
                collector = BuildEvidence(source, target, executable, cargo_home, sysroot, locked_sources)
                build(command, source, work_parent, destination.parent,
                      evidence=collector, evidence_parent=evidence_destination.parent)
            else:
                build(command, source, work_parent, destination.parent)
            copy_binary(executable, private / name)
            if collector:
                write_json(evidence_private / f"{name}-build.json", collector.result(private / name, command))
                write_json(evidence_private / f"{name}-elf.json", elf_evidence(readelf, private / name, collector))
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
        if evidence_private:
            finalize_evidence(evidence_private, private, provenance)
            # Both trees are complete before either publish. Two different
            # destinations cannot have one atomic rename; evidence is valid
            # for the built candidate even if stage publication later races.
            publish_no_replace(evidence_private, evidence_destination)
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
    parser.add_argument("--evidence", type=Path, help="Separate unused local build evidence directory (opt-in; requires readelf)")
    args = parser.parse_args()
    if not 1 <= args.jobs <= 8:
        parser.error("--jobs must be between 1 and 8")
    try:
        build_distribution(args.output, args.revision, args.work_parent, args.jobs, args.offline, args.evidence)
    except (OSError, ValueError, RuntimeError, subprocess.SubprocessError, tarfile.TarError) as error:
        print(f"Staging failed: {error}", file=sys.stderr)
        return 1
    except KeyboardInterrupt:
        print("Staging interrupted; private build/stage removed.", file=sys.stderr)
        return 130
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
