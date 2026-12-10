#!/usr/bin/env python3
"""Run selected existing synthetic GUI verifiers against one pinned binary pair.

The manifest records actual subprocess outcomes, executable hashes and the
source checkout. No automatic retry, original campaign path, release claim,
or implicit test selection. Older GUI scripts may need adaptation after a UI
change; a failed assertion is evidence of a failure, not skipped/passed work.
"""
from __future__ import annotations

import argparse
from dataclasses import dataclass
import hashlib
import json
import os
from pathlib import Path
import signal
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parents[1]
VERIFIERS = ROOT / "apps/campaign-native/scripts"


@dataclass(frozen=True)
class Case:
    script: str
    interpreter: str = "python"
    args: tuple[str, ...] = ()
    timeout: int = 600
    group: str = "authoring"
    development_fixture: bool = False
    exact_sibling: bool = False
    replay: bool = False

    @property
    def binary_mode(self) -> str:
        if self.development_fixture:
            return "development-fixture"
        return "debug-replay" if self.replay else "release"

    @property
    def mode_marker(self) -> str:
        mode = self.binary_mode
        if self.development_fixture and self.replay:
            mode += ",replay"
        return f"[mode={mode}]"


# Fixed allowlist of checked-in, disposable synthetic verifiers. Exclude
# special harness/portal setup and older fixed-display scripts from the
# aggregate runner until their private-display guarantees are uniform.
CASES = {
    # These fixture-only journeys launch many complete real-time windows.
    # Software-rendered X11 exhausted 600 seconds before lifecycle finished.
    # Keep a bounded per-case deadline and never retry or hide a timeout.
    "lifecycle": Case("verify-headless.sh", "bash", timeout=1800, group="shell", development_fixture=True),
    "workspace": Case("verify-workspace-dynamic-x11.py", "system-python", timeout=1800, group="shell", development_fixture=True),
    "shell-modes": Case("verify-shell-modes-x11.py", "system-python", group="shell"),
    "shell-save-shortcut": Case("verify-shell-modes-x11.py", "system-python", args=("--port-save-shortcut",), group="shell"),
    "native-document-ingress": Case("verify-native-document-ingress.py", group="shell", replay=True),
    "bundle-host-path": Case("verify-bundle-host-path.py", group="shell", replay=True),
    "campaign-file-picker": Case("verify-campaign-file-picker.py", timeout=1800, group="shell", replay=True),
    "projector-placement": Case("verify-projector-x11.py", "system-python", timeout=900, group="presenter"),
    "presenter-auto-mode": Case("verify-presenter-auto-mode-x11.py", "system-python", group="shell", exact_sibling=True),
    "exact-sibling-lifecycle": Case("verify-optimized-candidate-x11.py", "system-python", group="shell", exact_sibling=True),
    "first-save": Case("verify-first-save-x11.py", "system-python", group="shell", exact_sibling=True),
    "draft-navigation": Case("verify-draft-navigation-x11.py", "system-python", group="shell", exact_sibling=True),
    "direct-draft-navigation": Case("verify-direct-draft-navigation-x11.py", "system-python", group="shell", exact_sibling=True),
    "specialized-draft-navigation": Case("verify-specialized-draft-navigation-x11.py", "system-python", group="shell", exact_sibling=True),
    "command-palette": Case("verify-command-palette-x11.py", "system-python", timeout=900, group="shell"),
    "sidebar": Case("verify-sidebar-x11.py", "system-python", timeout=900, group="shell"),
    "sidebar-directories": Case("verify-sidebar-directories-x11.py", "system-python", args=("--toolbar-copy-toggle",), timeout=1200, group="shell", exact_sibling=True),
    "campaign-settings-known": Case("verify-campaign-settings-x11.py", "system-python", timeout=900, group="shell"),
    "campaign-settings-unknown": Case("verify-campaign-settings-x11.py", "system-python", args=("unknown",), timeout=900, group="shell"),
    "visible-records": Case("verify-visible-records-x11.py", "system-python", timeout=900, group="shell"),
    "visible-dossiers": Case("verify-visible-dossiers-x11.py", "system-python", timeout=900, group="shell"),
    "visible-summary-kinds": Case("verify-visible-summary-kinds-x11.py", "system-python", timeout=900, group="shell"),
    "directory-tree-health": Case("verify-directory-tree-health-x11.py", "system-python", timeout=900, group="shell"),
    "tab-view-positions": Case("verify-tab-view-positions-x11.py", "system-python", timeout=900, group="shell"),
    "nonfocused-directory-positions": Case("verify-nonfocused-directory-positions-x11.py", "system-python", timeout=900, group="shell"),
    "comparison-record-positions": Case("verify-comparison-record-positions-x11.py", "system-python", timeout=900, group="shell"),
    "comparison-image": Case("verify-comparison-image-x11.py", "system-python", timeout=900, group="shell"),
    "record-editor-view-positions": Case("verify-record-editor-view-positions-x11.py", "system-python", timeout=900, group="shell"),
    "docking": Case("verify-docking-x11.py", "system-python", group="shell"),
    "keyboard-split-retention": Case("verify-keyboard-split-retention-x11.py", "system-python", timeout=900, group="shell"),
    "workspace-heartbeat-guard": Case("verify-heartbeat-workspace-action-guard-x11.py", "system-python", timeout=900, group="shell"),
    "recent-gm-tabs": Case("verify-recent-gm-tabs-x11.py", "system-python", group="shell", exact_sibling=True),
    "accessibility": Case("verify-accessibility-x11.py", "system-python", group="shell"),
    "records": Case("verify-record-lifecycle.py", replay=True),
    "search": Case("verify-search-x11.py", "system-python", timeout=900, exact_sibling=True),
    "search-pagination": Case("verify-search-pagination-x11.py", "system-python", timeout=900),
    "story-directory": Case("verify-story-directory-x11.py", "system-python", timeout=900),
    "dossiers-inventory": Case("verify-dossiers-inventory.py", replay=True),
    "inventory-page": Case("verify-inventory-page-x11.py", "system-python", timeout=900),
    "item-catalog": Case("verify-item-catalog.py", replay=True),
    "item-catalog-aggregate": Case("verify-item-catalog-aggregate-x11.py", "system-python", timeout=900, exact_sibling=True),
    "item-page": Case("verify-item-page-x11.py", "system-python", timeout=900),
    "item-page-new": Case("verify-item-page-x11.py", "system-python", args=("--new-only",), timeout=900),
    "story-editors": Case("verify-story-editors.py", replay=True),
    "thread-page": Case("verify-thread-page-x11.py", "system-python", timeout=900),
    "rich-structure": Case("verify-rich-structure.py", replay=True),
    "note-continuous": Case("verify-note-continuous-x11.py", "system-python", exact_sibling=True),
    "note-continuous-columns": Case("verify-note-continuous-x11.py", "system-python", args=("--columns",), exact_sibling=True),
    "note-h2-continuous": Case("verify-note-h2-x11.py", "system-python", timeout=900, exact_sibling=True),
    "note-h1-h3-continuous": Case("verify-note-h1-h3-x11.py", "system-python", timeout=900, exact_sibling=True),
    "note-mixed-body-continuous": Case("verify-note-mixed-body-x11.py", "system-python", timeout=900, exact_sibling=True),
    "note-widths": Case("verify-note-widths-x11.py", "system-python", timeout=900, exact_sibling=True),
    "note-rich-cut": Case("verify-note-rich-cut-x11.py", "system-python", timeout=900),
    "note-rich-fragment": Case("verify-note-rich-fragment-x11.py", "system-python", timeout=900),
    "private-artwork": Case("verify-private-artwork-x11.py", "system-python", exact_sibling=True),
    "private-mentions": Case("verify-private-mentions-x11.py", "system-python", exact_sibling=True),
    "note-images": Case("verify-note-images.py", timeout=1800, replay=True),
    "npc-reference": Case("verify-npc-private-reference.py", timeout=1800, replay=True),
    "npc-private-traits": Case("verify-npc-traits-x11.py", "system-python", timeout=900, exact_sibling=True),
    "npc-identity-links": Case("verify-npc-identity-links-x11.py", "system-python", timeout=900),
    "deferred-gm-navigation": Case("verify-deferred-gm-navigation-x11.py", "system-python", timeout=900, group="shell"),
    "local-elapsed-edit": Case("verify-local-elapsed-edit-x11.py", "system-python", timeout=900, group="shell"),
    "capture-origin": Case("verify-quick-capture-origin.py", replay=True),
    "session-places": Case("verify-session-places-dynamic-x11.py", "system-python", exact_sibling=True, timeout=900),
    "session-navigation": Case("verify-session-navigation-x11.py", "system-python", timeout=900),
    "connected-sessions": Case("verify-connected-sessions-x11.py", "system-python", timeout=900),
    "item-connected-sessions": Case("verify-item-connected-sessions-x11.py", "system-python", timeout=900),
    "session-beat-read": Case("verify-session-beat-read-x11.py", "system-python", exact_sibling=True),
    "session-beats": Case("verify-session-beats.py", timeout=900, replay=True),
    "session-beats-recovery": Case("verify-session-beats.py", args=("--recovery",), timeout=900, replay=True),
    "beat-images": Case("verify-beat-images.py", timeout=900, replay=True),
    "beat-images-recovery": Case("verify-beat-images.py", args=("--recovery",), timeout=900, replay=True),
    "relationships": Case("verify-relationships.py", "system-python", timeout=1200, replay=True),
    "faction-membership": Case("verify-faction-membership.py", "system-python", replay=True),
    "faction-direct-subfactions": Case("verify-native-subfactions-x11.py", "system-python", timeout=900),
    "faction-hierarchy-outline": Case("verify-native-faction-hierarchy-outline-x11.py", "system-python", timeout=900, exact_sibling=True),
    "artwork-knowledge": Case("verify-artwork-knowledge.py", "system-python", timeout=900),
    "dossier-art": Case("verify-dossier-art-x11.py", "system-python", timeout=900),
    "npc-dossier-page": Case("verify-dossier-art-x11.py", "system-python", args=("--npc-page",), timeout=900),
    "hierarchy-navigation": Case("verify-hierarchy-navigation-x11.py", "system-python", timeout=900),
    "location-child-create": Case("verify-location-child-create-x11.py", "system-python", timeout=900, exact_sibling=True),
    "location-thumbnails": Case("verify-location-thumbnails-x11.py", "system-python", timeout=900),
    "location-atlas-navigation": Case("verify-location-atlas-navigation-x11.py", "system-python", timeout=900),
    "map-selected-marker-preview": Case("verify-selected-map-marker-preview-x11.py", "system-python", timeout=900, group="atlas"),
    "map-selected-location-preview": Case("verify-selected-map-location-checkpoint-x11.py", "system-python", timeout=900, group="atlas"),
    "location-atlas-preparation": Case("verify-location-atlas-preparation-x11.py", "system-python", timeout=900),
    "location-faction-dossier-page": Case("verify-location-faction-page-x11.py", "system-python", timeout=900),
    "npc-dossier-art-page": Case("verify-dossier-art-x11.py", "system-python", args=("--npc-art-page",), timeout=900),
    "npc-literal-metadata": Case("verify-dossier-art-x11.py", "system-python", args=("--npc-metadata",), timeout=900),
    "note-clipboard-art-bearing": Case("verify-note-clipboard-x11.py", "system-python", args=("--with-dossier-art",), timeout=900),
    "note-plain-copy": Case("verify-note-plain-copy-x11.py", "system-python", timeout=900),
    "note-range-replace": Case("verify-note-range-replace-x11.py", "system-python", timeout=900),
    "note-range-delete": Case("verify-note-range-delete-x11.py", "system-python", timeout=900),
    "note-column-range": Case("verify-note-column-range-x11.py", "system-python", timeout=900),
    "note-nested-column-range": Case("verify-note-nested-column-range-x11.py", "system-python", timeout=900),
    "creature-markers": Case("verify-creature-markers-x11.py", "system-python", group="atlas", exact_sibling=True),
    "creature-recovery": Case("verify-creature-recovery-x11.py", "system-python", group="atlas", exact_sibling=True),
    "compound-pin": Case("verify-compound-pin.py", group="atlas", replay=True),
    "decorative-outlines": Case("verify-decorative-outlines-x11.py", "system-python", timeout=900, group="atlas"),
    "compound-pin-recovery": Case("verify-compound-pin.py", args=("--recovery",), group="atlas", replay=True),
    "map-authoring": Case("verify-map-authoring.py", group="atlas", replay=True),
    "map-authoring-pager": Case("verify-map-authoring-pager-x11.py", "system-python", timeout=900, group="atlas"),
    "map-record-lifecycle": Case("verify-map-record-lifecycle-x11.py", "system-python", timeout=900, group="atlas"),
    "pin-session-history": Case("verify-pin-session-history-x11.py", "system-python", timeout=900, group="atlas"),
    "image-jobs": Case("verify-image-jobs.py", "system-python", timeout=900, group="atlas", replay=True),
    "map-display": Case("verify-map-display-tools-x11.py", "system-python", timeout=900, group="atlas", exact_sibling=True),
    "map-public-title": Case("verify-map-public-title-x11.py", "system-python", timeout=900, group="atlas"),
    "map-ruler-multipoint": Case("verify-ruler-multipoint-x11.py", "system-python", timeout=900, group="atlas", exact_sibling=True),
    "map-fog": Case("verify-map.py", timeout=900, group="atlas", replay=True),
    # The parent launches an AT-SPI helper that imports Gio/GLib (`gi`).
    "public-cards": Case("verify-public-cards.py", "system-python", timeout=900, group="presenter", replay=True),
    "player-links": Case("verify-player-links.py", "system-python", timeout=900, group="presenter"),
    "presenter-layers": Case("verify-presenter-layers.py", timeout=900, group="presenter", replay=True),
    "hint-fade": Case("verify-hint-fade-x11.py", "system-python", timeout=900, group="presenter"),
    "note-spotlight": Case("verify-note-spotlight-x11.py", "system-python", group="presenter", exact_sibling=True),
    "scene-editor": Case("verify-scene-editor.py", group="presenter", replay=True),
    "worker": Case("verify-worker.py", group="recovery", replay=True),
    "host-restart": Case("verify-host-restart.py", group="recovery", replay=True),
    "recovery": Case("verify-recovery.py", timeout=900, group="recovery", replay=True),
    "auto-recovery": Case("verify-auto-recovery-x11.py", "system-python", group="recovery", exact_sibling=True),
    "local-draft-recovery": Case("verify-local-draft-recovery-x11.py", "system-python", group="recovery", exact_sibling=True),
    "item-typed-recovery": Case("verify-local-draft-recovery-x11.py", "system-python", args=("--item-rehydrate",), timeout=900, group="recovery", exact_sibling=True),
    "session-quick-capture-recovery": Case("verify-session-quick-capture-recovery-x11.py", "system-python", timeout=900, group="recovery", exact_sibling=True),
    "session-beat-title-recovery": Case("verify-session-beat-title-recovery-x11.py", "system-python", timeout=900, group="recovery", exact_sibling=True),
    "session-beat-note-leaf-recovery": Case("verify-session-beat-note-leaf-recovery-x11.py", "system-python", timeout=900, group="recovery", exact_sibling=True),
    "session-note-leaf-recovery": Case("verify-session-note-leaf-recovery-x11.py", "system-python", timeout=900, group="recovery", exact_sibling=True),
    "session-metadata-recovery": Case("verify-session-metadata-recovery-x11.py", "system-python", timeout=900, group="recovery", exact_sibling=True),
    "session-prep-note-leaf-recovery": Case("verify-session-note-section-recovery-x11.py", "system-python", args=("--section", "prep"), timeout=900, group="recovery", exact_sibling=True),
    "session-happened-note-leaf-recovery": Case("verify-session-note-section-recovery-x11.py", "system-python", args=("--section", "happened"), timeout=900, group="recovery", exact_sibling=True),
    "session-summary-note-leaf-recovery": Case("verify-session-note-section-recovery-x11.py", "system-python", args=("--section", "summary"), timeout=900, group="recovery", exact_sibling=True),
    "session-places-note-recovery": Case("verify-session-places-note-recovery-x11.py", "system-python", timeout=900, group="recovery", exact_sibling=True),
    "thread-current-note-leaf-recovery": Case("verify-thread-note-leaf-recovery-x11.py", "system-python", args=("--section", "currentSituation"), timeout=900, group="recovery", exact_sibling=True),
    "thread-possibilities-note-leaf-recovery": Case("verify-thread-note-leaf-recovery-x11.py", "system-python", args=("--section", "gmPossibilities"), timeout=900, group="recovery", exact_sibling=True),
    "thread-player-reminder-recovery": Case("verify-thread-player-reminder-recovery-x11.py", "system-python", timeout=900, group="recovery", exact_sibling=True),
    "npc-note-leaf-recovery": Case("verify-npc-note-leaf-recovery-x11.py", "system-python", timeout=900, group="recovery", exact_sibling=True),
    "npc-text-recovery": Case("verify-local-draft-recovery-x11.py", "system-python", args=("--npc-text-rehydrate",), timeout=900, group="recovery", exact_sibling=True),
    "location-dossier-recovery": Case("verify-local-draft-recovery-x11.py", "system-python", args=("--dossier-rehydrate","location"), timeout=900, group="recovery", exact_sibling=True),
    "faction-dossier-recovery": Case("verify-local-draft-recovery-x11.py", "system-python", args=("--dossier-rehydrate","faction"), timeout=900, group="recovery", exact_sibling=True),
    "large-campaign-transport": Case("verify-large-campaign-transport-x11.py", "system-python", timeout=1200, group="recovery", exact_sibling=True),
}


def git(*args: str) -> str:
    return subprocess.check_output(["git", *args], cwd=ROOT, text=True).strip()


def digest(path: Path) -> str:
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def clean_source_identity() -> dict:
    commit = git("rev-parse", "HEAD")
    runner_sha = digest(Path(__file__).resolve())
    if git("status", "--porcelain"):
        raise ValueError("Source checkout is dirty; use a frozen clean checkout")
    identity = {"sourceCommit": commit, "sourceDirty": False, "runnerSha256": runner_sha}
    if not source_unchanged(identity):
        raise ValueError("Source checkout changed while pinning identity")
    return identity


def source_unchanged(identity: dict) -> bool:
    try:
        return (git("rev-parse", "HEAD") == identity["sourceCommit"]
                and digest(Path(__file__).resolve()) == identity["runnerSha256"]
                and not git("status", "--porcelain"))
    except (OSError, subprocess.SubprocessError):
        return False


def executable(path: Path) -> Path:
    existing = path.expanduser().resolve(strict=True)
    if not existing.is_file() or not os.access(existing, os.X_OK):
        raise ValueError(f"Expected an executable file: {existing.name}")
    return existing


def new_evidence(path: Path) -> Path:
    # Never create anything in an actual campaign or overwrite a prior proof.
    target = path.expanduser().absolute()
    if any(part.lower().endswith(".campaign") for part in target.parts):
        raise ValueError("Evidence must not be inside a .campaign package")
    parent = target.parent.resolve(strict=True)
    if any(path.suffix.lower() == ".campaign" or (path / "campaign.sqlite").exists()
           for path in (parent, *parent.parents)):
        raise ValueError("Resolved evidence parent is a campaign package")
    if target.name in ("", ".", ".."):
        raise ValueError("Evidence requires a new named directory")
    final = parent / target.name
    final.mkdir(mode=0o700, exist_ok=False)
    return final


def isolated_environment(host: Path, native: Path, environ: dict[str, str]) -> dict[str, str]:
    # Do not inherit proxy/failure injection, fixture flags, an active X11,
    # desktop session or accessibility bus. Each selected X11 verifier owns
    # its private display/bus; Rune scripted tests are genuinely offscreen.
    allowed_overrides = {"CAMPAIGN_XVFB", "CAMPAIGN_XDOTOOL", "CAMPAIGN_X11_WM", "CAMPAIGN_PORTAL_ROOT"}
    blocked = {"DISPLAY", "WAYLAND_DISPLAY", "XAUTHORITY", "DBUS_SESSION_BUS_ADDRESS",
               "AT_SPI_BUS_ADDRESS", "NO_AT_BRIDGE", "XDG_RUNTIME_DIR", "PYTHONOPTIMIZE", "WAYLAND_SOCKET", "DBUS_STARTER_ADDRESS", "DBUS_STARTER_BUS_TYPE"}
    result = {k: v for k, v in environ.items()
              if k not in blocked and (not k.startswith("CAMPAIGN_") or k in allowed_overrides)}
    result.update(CAMPAIGN_HOST=str(host), CAMPAIGN_NATIVE_BIN=str(native), PYTHONUNBUFFERED="1")
    return result


def ordered_selection(groups: list[str], cases: list[str]) -> list[str]:
    selected = set(cases) | {name for name, case in CASES.items() if case.group in groups}
    return [name for name in CASES if name in selected]


def validate_binary_mode(selected: list[str], mode: str | None) -> None:
    modes = {CASES[name].binary_mode for name in selected}
    if len(modes) != 1:
        raise ValueError(f"Selected cases require separate binary modes: {sorted(modes)}")
    if mode not in modes:
        raise ValueError(f"Selected cases require explicit --native-profile {next(iter(modes))}")


def case_arguments(case: Case, evidence: Path, env: dict[str, str]) -> list[str]:
    if not case.exact_sibling:
        return [str(evidence), *case.args]
    native = Path(env["CAMPAIGN_NATIVE_BIN"])
    host = Path(env["CAMPAIGN_HOST"])
    if native.name != "campaign-native" or host != native.with_name("campaign"):
        raise ValueError("Exact sibling case requires campaign-native and campaign in one directory")
    return [str(native), str(evidence), *case.args]


def run_case(case: Case, output: Path, env: dict[str, str], system_python: Path) -> dict:
    script = VERIFIERS / case.script
    interpreter = {"python": sys.executable, "system-python": str(system_python), "bash": "bash"}[case.interpreter]
    evidence = output / "evidence"
    argv = case_arguments(case, evidence, env)
    output.mkdir(mode=0o700)
    private = output / "environment"
    private.mkdir(mode=0o700)
    env = dict(env)
    for key, name in (("HOME", "home"), ("XDG_CACHE_HOME", "cache"),
                      ("XDG_CONFIG_HOME", "config"), ("XDG_DATA_HOME", "data"),
                      ("XDG_RUNTIME_DIR", "runtime"), ("XDG_STATE_HOME", "state")):
        path = private / name
        path.mkdir(mode=0o700)
        env[key] = str(path)
    env["GSETTINGS_BACKEND"] = "memory"
    start = time.monotonic()
    with (output / "runner.log").open("wb") as log:
        child = subprocess.Popen([interpreter, str(script), *argv],
                                 cwd=ROOT, env=env, stdout=log, stderr=subprocess.STDOUT,
                                 start_new_session=True)
        try:
            code = child.wait(timeout=case.timeout)
            timed_out = False
        except subprocess.TimeoutExpired:
            timed_out = True
            # Bound cleanup to the new process group this exact invocation
            # owns. No process discovery or control of an external display.
            try:
                os.killpg(child.pid, signal.SIGTERM)
            except ProcessLookupError:
                pass
            try:
                code = child.wait(timeout=5)
            except subprocess.TimeoutExpired:
                try:
                    os.killpg(child.pid, signal.SIGKILL)
                except ProcessLookupError:
                    pass
                code = child.wait(timeout=5)
        except KeyboardInterrupt:
            try:
                os.killpg(child.pid, signal.SIGTERM)
            except ProcessLookupError:
                pass
            try:
                child.wait(timeout=5)
            except subprocess.TimeoutExpired:
                try:
                    os.killpg(child.pid, signal.SIGKILL)
                except ProcessLookupError:
                    pass
                child.wait(timeout=5)
            raise
    return {"script": case.script, "elapsedSeconds": round(time.monotonic() - start, 2),
            "exitCode": code, "timedOut": timed_out, "passed": code == 0 and not timed_out}


def write_report(out: Path, report: dict) -> None:
    tmp = out / ".report.tmp"
    tmp.write_text(json.dumps(report, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    tmp.replace(out / "report.json")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--list", action="store_true", help="list supported cases without executing")
    parser.add_argument("--case", action="append", default=[], choices=CASES, help="explicit case (repeatable)")
    parser.add_argument("--group", action="append", default=[], choices=sorted({c.group for c in CASES.values()}), help="explicit group (repeatable)")
    parser.add_argument("--native-profile", choices=("release", "debug-replay", "development-fixture"),
                        help="explicit binary profile; never infers a profile from its pathname")
    parser.add_argument("--expected-native-sha256", help="SHA-256 pinned by the chosen build provenance")
    parser.add_argument("--expected-host-sha256", help="SHA-256 pinned by the chosen build provenance")
    parser.add_argument("--host", type=Path, default=ROOT / "target/debug/campaign")
    parser.add_argument("--native", type=Path, default=ROOT / "apps/campaign-native/target/debug/campaign-native")
    parser.add_argument("--system-python", type=Path, default=Path("/usr/bin/python3"))
    parser.add_argument("--evidence", type=Path, help="new directory outside any .campaign")
    args = parser.parse_args()
    if args.list:
        for name, case in CASES.items():
            print(f"{case.group:10s} {name:24s} {case.script}" + " " + case.mode_marker)
        return 0
    selected = ordered_selection(args.group, args.case)
    if not selected or args.evidence is None:
        parser.error("select at least one --case or --group and a new --evidence directory")
    if not __debug__:
        parser.error("assertions must remain enabled")
    try:
        validate_binary_mode(selected, args.native_profile)
        if not args.expected_native_sha256 or not args.expected_host_sha256:
            raise ValueError("Provide --expected-native-sha256 and --expected-host-sha256 for the chosen profile")
        host, native = executable(args.host), executable(args.native)
        python = executable(args.system_python) if any(CASES[n].interpreter == "system-python" for n in selected) else args.system_python
        identity = {"hostSha256": digest(host), "nativeSha256": digest(native)}
        if identity != {"hostSha256": args.expected_host_sha256, "nativeSha256": args.expected_native_sha256}:
            raise ValueError("Binary pair does not match explicit pinned build hashes")
        env = isolated_environment(host, native, dict(os.environ))
        for name in selected:
            case_arguments(CASES[name], args.evidence, env)
        source_identity = clean_source_identity()
        report = {**source_identity, **identity, "selected": selected, "results": [], "complete": False,
                  "verifierSha256": {str(path.relative_to(ROOT)): digest(path)
                                     for name in git("ls-files", "--", str(VERIFIERS.relative_to(ROOT))).splitlines()
                                     if (path := ROOT / name).is_file()},
                  "binaryMode": args.native_profile,
                  "requiresReplay": any(CASES[n].replay for n in selected),
                  "requiresDevelopmentFixture": any(CASES[n].development_fixture for n in selected),
                  "scope": "synthetic GUI regression; not a release/physical monitor qualification"}
        if any(str((VERIFIERS / CASES[name].script).relative_to(ROOT)) not in report["verifierSha256"]
               for name in selected):
            raise ValueError("Selected verifier is missing from the tracked manifest")
        def verifiers_unchanged() -> bool:
            return all((ROOT / name).is_file() and digest(ROOT / name) == expected
                       for name, expected in report["verifierSha256"].items())

        if not source_unchanged(source_identity) or not verifiers_unchanged():
            raise ValueError("Source checkout or verifiers changed before evidence creation")
        if args.evidence.expanduser().resolve().is_relative_to(ROOT.resolve()):
            raise ValueError("Evidence must be outside the frozen source checkout")
        out = new_evidence(args.evidence)
        write_report(out, report)

        def require_source_unchanged() -> None:
            if not source_unchanged(source_identity):
                report["sourceChanged"] = True
                write_report(out, report)
                raise ValueError("Source checkout changed; stop rather than mix evidence")

        for name in selected:
            require_source_unchanged()
            if not verifiers_unchanged():
                raise ValueError("Verifier files changed; stop rather than mix evidence")
            if digest(host) != identity["hostSha256"] or digest(native) != identity["nativeSha256"]:
                raise ValueError("Binary pair changed; stop rather than mix evidence")
            result = run_case(CASES[name], out / name, env, python)
            if not source_unchanged(source_identity):
                result["passed"] = False
                result["sourceChanged"] = True
                report["sourceChanged"] = True
                report["results"].append({"case": name, "binaryMode": CASES[name].binary_mode,
                                          "requiresReplay": CASES[name].replay,
                                          "requiresDevelopmentFixture": CASES[name].development_fixture, **result})
                write_report(out, report)
                raise ValueError("Source checkout changed during a case")
            if digest(host) != identity["hostSha256"] or digest(native) != identity["nativeSha256"]:
                result["passed"] = False
                result["binaryChanged"] = True
                report["results"].append({"case": name, "binaryMode": CASES[name].binary_mode,
                                          "requiresReplay": CASES[name].replay,
                                          "requiresDevelopmentFixture": CASES[name].development_fixture, **result})
                write_report(out, report)
                raise ValueError("Binary pair changed during a case")
            if not verifiers_unchanged():
                result["passed"] = False
                result["verifierChanged"] = True
                report["results"].append({"case": name, "binaryMode": CASES[name].binary_mode,
                                          "requiresReplay": CASES[name].replay,
                                          "requiresDevelopmentFixture": CASES[name].development_fixture, **result})
                write_report(out, report)
                raise ValueError("Verifier files changed during a case")
            report["results"].append({"case": name, "binaryMode": CASES[name].binary_mode,
                                          "requiresReplay": CASES[name].replay,
                                          "requiresDevelopmentFixture": CASES[name].development_fixture, **result})
            write_report(out, report)
            print(f"{name}: {'PASS' if result['passed'] else 'FAIL'} ({result['elapsedSeconds']}s)", flush=True)
            if result["timedOut"]:
                raise ValueError("Case timed out; stop batch rather than assume all descendants exited")
        require_source_unchanged()
        report["complete"] = True
        write_report(out, report)
        return 0 if all(result["passed"] for result in report["results"]) else 1
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        print(f"native regression runner stopped: {error}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    raise SystemExit(main())
