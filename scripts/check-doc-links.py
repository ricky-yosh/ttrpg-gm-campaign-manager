#!/usr/bin/env python3
"""Check repository-relative Markdown links, headings and named row anchors.

No network access, third-party parser, or campaign data is required.
The checker covers maintained inline Markdown links and images, not external
URLs, arbitrary embedded HTML, or runtime-generated documentation.
"""
from collections import Counter
from pathlib import Path
import re
import subprocess
from urllib.parse import unquote, urlsplit

LINK = re.compile(r"\[[^\]\n]+\]\(([^)\s]+)(?:\s+\"[^\"]*\")?\)")
HEADING = re.compile(r"^#{1,6}\s+(.+?)\s*#*\s*$")
ROW_ANCHOR = re.compile(r'<a name="([a-z][a-z0-9-]*)"></a>')
FENCE = re.compile(r"^\s{0,3}(`{3,}|~{3,})")


def markdown_lines(path):
    fence = None
    for number, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        match = FENCE.match(line)
        if match:
            marker = match.group(1)
            if fence is None:
                fence = marker
            elif marker[0] == fence[0] and len(marker) >= len(fence):
                fence = None
            continue
        if fence is None:
            yield number, line


def headings(path):
    counts = Counter()
    anchors = set()
    for _, line in markdown_lines(path):
        if line.startswith("|"):
            anchors.update(ROW_ANCHOR.findall(line))
        match = HEADING.match(line)
        if not match:
            continue
        text = re.sub(r"[^\w\- ]", "", match.group(1).lower()).replace(" ", "-")
        duplicate = counts[text]
        counts[text] += 1
        anchors.add(text + (f"-{duplicate}" if duplicate else ""))
    return anchors


def check(root, files):
    root = root.resolve()
    cache = {}
    failures = []
    for path in files:
        path = path.resolve()
        row_ids = set()
        for number, line in markdown_lines(path):
            if line.startswith("|"):
                for anchor in ROW_ANCHOR.findall(line):
                    if anchor in row_ids:
                        failures.append((path.relative_to(root), number, "#" + anchor, "duplicate row anchor"))
                    row_ids.add(anchor)
            for raw in LINK.findall(line):
                url = urlsplit(raw)
                if url.scheme == "file" or url.path.startswith("/") and not (url.scheme or url.netloc):
                    failures.append((path.relative_to(root), number, raw, "absolute local path"))
                    continue
                if url.scheme or url.netloc:
                    continue
                dest = (path.parent / unquote(url.path)).resolve() if url.path else path
                if not dest.is_relative_to(root) or not dest.exists():
                    failures.append((path.relative_to(root), number, raw, "missing or outside repository"))
                elif url.fragment and dest.suffix.lower() == ".md" and dest.is_file():
                    if dest not in cache:
                        cache[dest] = headings(dest)
                    if unquote(url.fragment) not in cache[dest]:
                        failures.append((path.relative_to(root), number, raw, "missing heading or row anchor"))
    return failures


def main():
    root = Path(__file__).resolve().parent.parent
    if (root / ".git").exists():
        tracked = subprocess.check_output(["git", "ls-files", "-z"], cwd=root)
        files = [root / path for path in tracked.decode().split("\0") if Path(path).suffix.lower() == ".md"]
    else:
        # An exported source tree has no index. Scan source directories directly.
        files = list(root.glob("*.md"))
        for directory in ("PROGRESS", "docs", "cmd", "tests"):
            files.extend((root / directory).rglob("*.md"))
    failures = check(root, files)
    for path, line, link, reason in failures:
        print(f"{path}:{line}: {reason}: {link}")
    if failures:
        return 1
    print(f"Checked local Markdown links and fragments in {len(files)} documents.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
