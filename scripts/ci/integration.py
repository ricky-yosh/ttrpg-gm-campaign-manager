"""Process checks for scripts/test.sh using matching dev and release builds."""

from contextlib import suppress
import os
from pathlib import Path
import shlex
import signal
import subprocess
import sys
import tempfile


def run(*command, timeout=600, **env):
    label = shlex.join(command)
    print(f"+ {label}", flush=True)
    # Bound the whole probe (including any compiler, owner and client children).
    with subprocess.Popen(command, start_new_session=True, env=dict(os.environ, **env)) as child:
        try:
            status = child.wait(timeout)
        except subprocess.TimeoutExpired:
            raise SystemExit(f"Timed out after {timeout}s: {label}") from None
        finally:
            if child.returncode != 0:
                with suppress(ProcessLookupError):
                    os.killpg(child.pid, signal.SIGKILL)
        if status:
            raise SystemExit(f"Exit {status}: {label}")


def python(*args, **kwargs):
    run(sys.executable, *args, **kwargs)


def processes(full):
    python("tests/cli/run.py", "build/release/campaign")
    recovery = [] if full else ["--case", "J1-S.6-missing-receipt"]
    python("tests/recovery/run.py", *recovery)
    python("tests/runtime/run.py", "build/release")
    debug = ["lab.test_debug"] if full else [
        "lab.test_debug.Debug.test_j2_s6_release_artifacts",
        "lab.test_debug.Debug.test_j2_s6_ordinary_denial",
        "lab.test_debug.Debug.test_j2_s6_fault_targets_one_write",
    ]
    python("-m", "unittest", "-v", *debug, PYTHONPATH="tests")
    reveal = [] if full else [
        "--case", "J3.1", "--case", "J3.2-visibility", "--case", "J3.3-edit",
        "--case", "J3.4-identical-resume", "--case", "J3.5-paused", "--case", "J3.6-snapshot",
    ]
    python("tests/reveal/run.py", *reveal)
    if not full:
        return

    python("tests/campaign/run.py", "build/release")
    python("tests/audit/run.py")
    python("tests/history/trial.py")
    python("tests/media/trial.py")
    python("tests/render/run.py")
    python("tests/service/build.py")
    python("tests/service/main.py")
    python("tests/diagnostics/test_offline.py", "-v")
    python("tests/ipc/run.py")
    python("tests/vault/run.py")
    python("tests/storage/check.py")
    # Simulated disk cuts only. The ordinary application tests exclude this tag.
    run("scripts/blood", "test", "--engine", "native", "--tag", "extended",
        "pkg/storage/write_tests.blood")
    if sys.platform == "darwin":
        mac()


def mac():
    from smoke import has_metal

    python("tests/diagnostics/trial.py", "build/release")
    python("tests/reveal/run.py", "--case", "J3-P.2")
    for probe in ("puzzleprobe", "puzzlepreview"):
        run("scripts/blood", "build", probe + ".main", "-o", "build/" + probe)
    python("scripts/check-puzzle.py")

    # Rune v0.0.19 requires Metal even for Runner.open_headless on macOS.
    if not has_metal():
        print("UNSUPPORTED: no default Metal device. Hidden GM, player and UI checks did not run.")
        return
    python("-I", "tests/gm/run.py", "build/dev", "build/release")
    python("tests/player/run.py")
    python("scripts/check-ui.py", timeout=1200)


def terminate(signum, _frame):
    raise SystemExit(128 + signum)


if __name__ == "__main__":
    if sys.argv[1:] not in (["--smoke"], ["--integration"]):
        raise SystemExit("Usage: scripts/test.sh --smoke|--integration")
    for path in ("build/dev/campaign-lab-owner", "build/dev/campaign-debug",
                 "build/release/campaign", "build/release/campaign-owner", "build/release/manifest.json"):
        if not Path(path).is_file():
            raise SystemExit(f"Missing {path}. Run scripts/build.sh dev and scripts/build.sh release first.")
    signal.signal(signal.SIGTERM, terminate)
    # Keep Mac Unix socket paths short. On Linux honor the runner's disk-backed TMPDIR.
    base = "/private/tmp" if sys.platform == "darwin" else None
    with tempfile.TemporaryDirectory(prefix="cgm-", dir=base) as scratch:
        os.environ["TMPDIR"] = scratch
        processes(sys.argv[1] == "--integration")
