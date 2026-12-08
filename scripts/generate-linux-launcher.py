#!/usr/bin/env python3
"""Generate one optional path-bound Linux desktop launcher, without installing it.

This is deliberately not a MIME/default association. A .campaign package is
an ordinary directory; never register this launcher for inode/directory.
Explicit local gio launch passes local filename arguments (%F) in one invocation;
the native parser accepts only one folder, never silently selects the first. The app
presents it as an Open candidate and requires deliberate confirmation.
"""
import argparse
import os
from pathlib import Path
import sys
import tempfile
import unicodedata

MAX_PATH_BYTES = 32768
ENV_EXECUTABLE = Path("/usr/bin/env")


def validate_utf8_literal(path):
    text = os.fspath(path)
    if not isinstance(text, str):
        raise ValueError("Expected a UTF-8 local path.")
    try:
        encoded = text.encode("utf-8")
    except UnicodeEncodeError as error:
        raise ValueError("Expected a UTF-8 local path.") from error
    if not text or len(encoded) > MAX_PATH_BYTES or any(
        unicodedata.category(char) == "Cc" for char in text
    ):
        raise ValueError("Path is empty, oversized, or contains control characters.")
    return text


def exec_quote(path):
    """One quoted desktop Exec token, not a shell token.

    Desktop entry string escaping precedes Exec argument quoting. Escape %
    (a field-code introducer), then the four characters reserved within an
    Exec double-quoted argument, then each backslash in the desktop string.
    The only field code we add separately is %F.
    """
    text = validate_utf8_literal(path)
    if not Path(text).is_absolute():
        raise ValueError("The launcher executable must have an absolute path.")
    text = text.replace("%", "%%")
    quoted = '"' + "".join(
        "\\" + char if char in ['"', "$", chr(96), "\\"] else char
        for char in text
    ) + '"'
    return quoted.replace("\\", "\\\\")


def desktop_entry(executable):
    return (
        "[Desktop Entry]\n"
        "Version=1.0\n"
        "Type=Application\n"
        "Name=Campaign Manager\n"
        "Comment=Open the Campaign Manager and choose a campaign folder\n"
        # GLib validates the first Exec token before expanding %% escapes,
        # so an executable path containing a literal percent may otherwise
        # fail to load despite spec-correct escaping. An absolute env --
        # trampoline performs direct exec with argv, never shell evaluation.
        f"Exec={ENV_EXECUTABLE} -- {exec_quote(executable)} %F\n"
        "Terminal=false\n"
        "StartupNotify=true\n"
        "Categories=Utility;\n"
    )


def installation_directories():
    """Reject standard desktop discovery/autostart destinations.

    The generator creates only a local artifact; it cannot install into the
    current profile's standard discovery directories. In particular it never
    touches mimeapps.list, shared MIME definitions or default associations.
    """
    home = Path.home()
    data_home = os.environ.get("XDG_DATA_HOME") or str(home / ".local/share")
    config_home = os.environ.get("XDG_CONFIG_HOME") or str(home / ".config")
    data_dirs = (os.environ.get("XDG_DATA_DIRS") or "/usr/local/share:/usr/share").split(":")
    config_dirs = (os.environ.get("XDG_CONFIG_DIRS") or "/etc/xdg").split(":")
    roots = [Path(data_home), home / ".local/share", *map(Path, data_dirs)]
    conf = [Path(config_home), home / ".config", *map(Path, config_dirs)]
    for root in roots:
        if root.is_absolute():
            yield (root / "applications").resolve(strict=False)
            yield (root / "mime").resolve(strict=False)
    for root in conf:
        if root.is_absolute():
            yield (root / "autostart").resolve(strict=False)
    # Also reject standard system directories even when a temporary XDG
    # environment names different search paths.
    for root in ("/usr/local/share", "/usr/share"):
        yield (Path(root) / "applications").resolve(strict=False)
        yield (Path(root) / "mime").resolve(strict=False)
    yield Path("/etc/xdg/autostart").resolve(strict=False)


def validate_destination(requested):
    validate_utf8_literal(requested)
    parent = requested.parent.resolve(strict=True)
    validate_utf8_literal(parent)
    if not parent.is_dir() or requested.suffix != ".desktop":
        raise ValueError("Choose an unused .desktop filename in an existing directory.")
    if any(p.suffix == ".campaign" for p in (parent, *parent.parents)):
        raise ValueError("Launcher files must be outside campaign packages.")
    destination = parent / requested.name
    for directory in installation_directories():
        if destination == directory or directory in destination.parents:
            raise ValueError("Generate a local launcher outside desktop installation directories.")
    if os.path.lexists(destination):
        raise FileExistsError(f"Launcher already exists: {destination}")
    return destination


def generate(executable, requested):
    if sys.platform != "linux":
        raise RuntimeError("Local desktop launcher generation is Linux-only.")
    if not ENV_EXECUTABLE.is_file() or not os.access(ENV_EXECUTABLE, os.X_OK):
        raise RuntimeError("The local launcher requires executable /usr/bin/env.")
    executable = Path(executable).resolve(strict=True)
    validate_utf8_literal(executable)
    if not executable.is_file() or not os.access(executable, os.X_OK):
        raise ValueError("Choose an existing executable native application.")
    destination = validate_destination(Path(requested))
    payload = desktop_entry(executable).encode("utf-8")

    # Assemble privately and publish by a same-filesystem hardlink to a new
    # filename. link never replaces an existing pathname, including a
    # competing file or dangling symlink. No system registration/install.
    fd, temporary_name = tempfile.mkstemp(prefix=".campaign-launcher-", dir=destination.parent)
    temporary = Path(temporary_name)
    try:
        with os.fdopen(fd, "wb") as handle:
            handle.write(payload)
            handle.flush()
            os.fchmod(handle.fileno(), 0o644)
            os.fsync(handle.fileno())
        os.link(temporary, destination, follow_symlinks=False)
    finally:
        temporary.unlink(missing_ok=True)
    return destination


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--executable", type=Path, required=True,
                        help="Path to the staged campaign-native executable")
    parser.add_argument("--output", type=Path, required=True,
                        help="Unused local .desktop file (outside installed application directories)")
    args = parser.parse_args()
    try:
        destination = generate(args.executable, args.output)
    except (OSError, ValueError, RuntimeError) as error:
        parser.exit(1, f"Could not generate launcher: {error}\n")
    print(f"Created local launcher: {destination}")
    print("Not installed or associated with any MIME type. Use gio launch explicitly.")
    print("Regenerate at a new path if the executable moves.")


if __name__ == "__main__":
    main()
