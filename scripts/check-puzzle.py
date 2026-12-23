"""Mac-only J3-P.1 trial for a single synthetic TypeScript bundle.

First run scripts/blood build puzzleprobe.main -o build/puzzleprobe
and scripts/blood build puzzlepreview.main -o build/puzzlepreview.
Uses deprecated sandbox-exec and private dyld rules. No distribution or
untrusted plugin support. The harness owns the watchdog and an empty
throwaway profile. The timeout and abrupt termination use OS signals.
"""

import hashlib
import json
import os
from pathlib import Path
import platform
import select
import signal
import socket
import stat
import subprocess
import sys
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]
HELPER = ROOT / "build/puzzleprobe"
PREVIEW = ROOT / "build/puzzlepreview"
SOURCE = ROOT / "cmd/puzzleprobe/lanterns.ts"
POLICY = ROOT / "cmd/puzzleprobe/darwin.sb"
COMMAND = ["/usr/bin/sandbox-exec", "-D", f"HELPER={HELPER}", "-f", str(POLICY), str(HELPER)]
ANSWER = b"indigo-hidden-gate"
PRESS = b'{"turn":1,"cell":4}\n'
CROSS = b'{"turn":1,"lights":186}\n'
WALL_SECONDS = 3
STALL_SECONDS = 0.2


def require(ok, message):
    if not ok:
        raise RuntimeError(message)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def permissions(path):
    info = path.stat()
    return dict(uid=info.st_uid, gid=info.st_gid, mode=oct(stat.S_IMODE(info.st_mode)))


def render_clue(scene):
    preview = subprocess.run([PREVIEW], input=scene, capture_output=True, timeout=WALL_SECONDS,
                             env={}, check=True)
    require(not preview.stderr, "unexpected preview diagnostics")
    expected = bytearray()
    for y in range(24):
        for x in range(24):
            if x % 8 in (0, 7) or y % 8 in (0, 7):
                expected.extend(b"121d30")
            elif x // 8 == 1 or y // 8 == 1:
                expected.extend(b"ffd681")
            else:
                expected.extend(b"314664")
    pixels = preview.stdout
    require(pixels == expected and ANSWER not in pixels and ANSWER.hex().encode() not in pixels,
            "unexpected public pixels")
    return dict(clue="amber cross", width=24, height=24, rgb8_hex_sha256=digest(pixels))


def exchange(child, payload, expected, fault, render):
    deadline = time.monotonic() + WALL_SECONDS
    child.stdin.write(payload)
    child.stdin.flush()
    if not fault and not render:
        child.stdin.close()
    received = b""
    clue = None
    while True:
        remaining = max(0, deadline - time.monotonic())
        require(select.select([child.stdout], [], [], remaining)[0], "missing EOF or reply")
        part = os.read(child.stdout.fileno(), 49)
        if not part:
            break
        received += part
        require(ANSWER not in received and expected.startswith(received), "unexpected output")
        if render and received == CROSS:
            require(child.poll() is None, "game closed before preview")
            clue = render_clue(received)
            require(child.poll() is None, "game closed during preview")
            child.stdin.close()
        if fault and received == CROSS:
            if fault == "timeout":
                child.send_signal(signal.SIGSTOP)
                child.stdin.write(b'{"turn":2,"cell":1}\n')
                child.stdin.flush()
                require(not select.select([child.stdout], [], [], STALL_SECONDS)[0], "late reply")
            os.killpg(child.pid, signal.SIGKILL)
            fault = None
    require(received == expected and not fault, "missing scene or fault")
    result = child.wait(timeout=max(0, deadline - time.monotonic()))
    require(not child.stderr.read(1), "unexpected helper diagnostics")
    return result, clue


def trial(name, payload, expected, status, fault=None):
    print(f"trial {name}", file=sys.stderr, flush=True)
    started = time.monotonic()
    with tempfile.TemporaryDirectory(dir="/private/tmp", prefix="puzzle-") as directory:
        fixture = Path(directory)
        notes = fixture / "fixture.campaign/notes"
        profile = fixture / "profile/state"
        notes.parent.mkdir(mode=0o700)
        profile.parent.mkdir(mode=0o700)
        notes.write_bytes(ANSWER)
        profile.write_bytes(b"")
        notes.chmod(0o600)
        profile.chmod(0o600)
        with socket.socket() as net, socket.socket(socket.AF_UNIX) as rpc, socket.socket() as control:
            net.bind(("127.0.0.1", 0))
            rpc.bind(str(fixture / "fixture.rpc"))
            modes = {key: permissions(path) for key, path in [
                ("directory", fixture), ("package", notes.parent), ("notes", notes),
                ("profile", profile.parent), ("state", profile), ("rpc", fixture / "fixture.rpc"),
            ]}
            net.listen(1)
            rpc.listen(1)
            # Exercise a would-be inherited handle on every run.
            control.set_inheritable(True)
            env = {"CGM_PROBE_PORT": str(net.getsockname()[1]), "JSC_useJIT": "false"}
            command = [str(HELPER)] if name == "no-profile" else COMMAND
            require(ANSWER not in payload + expected + repr((command, env)).encode(), "private input")
            with subprocess.Popen(
                command, cwd=directory, env=env, start_new_session=True, close_fds=True,
                stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
            ) as child:
                try:
                    actual, clue = exchange(child, payload, expected, fault, name == "normal")
                    require(actual == status, f"{name} exited {actual}, expected {status}")
                finally:
                    if child.poll() is None:
                        os.killpg(child.pid, signal.SIGKILL)
                        child.wait(timeout=1)
            try:
                os.killpg(child.pid, 0)
            except ProcessLookupError:
                pass
            else:
                os.killpg(child.pid, signal.SIGKILL)
                raise RuntimeError("surviving process")
            require(not select.select([net, rpc], [], [], 0)[0], "unexpected connection")
        require(notes.read_bytes() == ANSWER and not profile.read_bytes(), "file write")
        require(set(fixture.rglob("*")) == {
            notes.parent, notes, profile.parent, profile, fixture / "fixture.rpc"
        }, "unexpected persistent data")
    require(not fixture.exists(), "profile retained")
    record = dict(case=name, exit=actual, elapsed_ms=round(1000 * (time.monotonic() - started)),
                  input_sha256=digest(payload), output_sha256=digest(expected), bytes=len(expected))
    if name == "normal":
        require(clue is not None, "missing public clue")
        record.update(permissions=modes, public_template=clue)
    return record


def main():
    require(platform.system() == "Darwin", "J3-P.1 requires macOS")
    bundle = subprocess.check_output([
        "node", "--disable-warning=ExperimentalWarning", "-e",
        'process.stdout.write(require("node:module").stripTypeScriptTypes(require("node:fs").readFileSync(0,"utf8")))',
    ], input=SOURCE.read_bytes())
    report = {
        "scope": "JavaScriptCore fixed-bundle development probe. J3-P.1 and H remain unqualified.",
        "open": ["helper selection", "WKWebView", "memory cap", "owner and Presenter integration",
                 "production sandbox", "arbitrary bundles", "physical display"],
        "process_exec": "Exact helper path for sandbox-exec launch. All stdio marked close-on-exec.",
        "permissions": {"euid": os.geteuid(), "egid": os.getegid(), "helper": permissions(HELPER),
                        "preview": permissions(PREVIEW), "policy": permissions(POLICY),
                        "fixture_source": permissions(SOURCE)},
        "target": [platform.mac_ver()[0], platform.machine(), platform.release()],
        "blood": subprocess.check_output([ROOT / "scripts/blood", "--version"], text=True).strip(),
        "node": subprocess.check_output(["node", "--version"], text=True).strip(),
        "sha256": {"typescript": digest(SOURCE.read_bytes()), "bundle": digest(bundle),
                   "helper": digest(HELPER.read_bytes()), "preview": digest(PREVIEW.read_bytes()),
                   "profile": digest(POLICY.read_bytes())},
        "limits": dict(bundle_bytes=len(bundle), frame_bytes=48, turns=256, cpu_seconds=2,
                       wall_seconds=WALL_SECONDS, stopped_seconds=STALL_SECONDS),
        "required_denials": [
            "campaign read", "profile write", "TCP loopback", "UNIX RPC", "fork", "exec /usr/bin/true",
            "ambient environment and descriptors", "fetch", "WebSocket", "require", "read",
            "picker", "navigation", "clipboard", "process", "campaign RPC", "stage", "publish",
        ],
    }
    # Correctness oracle for all nine buttons uses cell distance, independent of the JS masks.
    actions = bytearray()
    output = bytearray()
    lights = 0
    for turn in range(1, 257):
        cell = turn % 9
        for index in range(9):
            if abs(cell // 3 - index // 3) + abs(cell % 3 - index % 3) <= 1:
                lights ^= 1 << index
        actions.extend(f'{{"turn":{turn},"cell":{cell}}}\n'.encode())
        output.extend(f'{{"turn":{turn},"lights":{lights}}}\n'.encode())
    cases = [
        ("no-profile", b"", b"", 70),
        ("altered-bundle", b"!" + bundle[1:], b"", 65),
        ("normal", bundle + PRESS, CROSS, 0),
        ("full-game", bundle + actions, output, 0),
        ("turn-limit", bundle + actions + b'{"turn":257,"cell":0}\n', output, 64),
        ("replay", bundle + PRESS + PRESS, CROSS, 64),
        ("timeout", bundle + PRESS, CROSS, -signal.SIGKILL, "timeout"),
        ("abrupt-death", bundle + PRESS, CROSS, -signal.SIGKILL, "crash"),
    ]
    for name, bad in [
        ("stage", b'{"method":"presenter.stage"}\n'),
        ("publish", b'{"method":"presenter.publish"}\n'),
        ("malformed", b'{"turn":1,"cell":false}\n'),
        ("duplicate", b'{"turn":1,"cell":2,"cell":3}\n'),
        ("out-of-bounds", b'{"turn":1,"cell":9}\n'),
        ("truncated", PRESS[:-1]), ("utf8", b"\xff\n"), ("oversize", b"x" * 49),
    ]:
        cases.append((name, bundle + bad, b"", 64))
    report["observations"] = [trial(*case) for case in cases]
    output = json.dumps(report, indent=2)
    require(ANSWER not in output.encode(), "answer in report")
    print(output)


if __name__ == "__main__":
    main()
