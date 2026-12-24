"""Mac-only J3-P.1 reference trial for the compiled Blood games.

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
LOCK = ROOT / "scripts/puzzles.lock.json"
LAUNCHER = ROOT / "pkg/puzzlerun/process.c"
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


def sandbox_policy():
    # Decode the launcher's adjacent C string literals, each a JSON string.
    _, body = LAUNCHER.read_text().split("static const char profile[] =\n")
    profile = "".join(json.loads(line) for line in body.split(";\n", 1)[0].splitlines())
    require(profile.startswith("(version 1)(deny default)"), "unexpected launcher profile")
    return profile


def init_frame(pin, setting=0):
    return f'{{"digest":"{pin}","setting":{setting}}}\n'.encode()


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
    invalid = [b'{"turn":1,"lights":512}\n', b'{"turn":1,"lights":186,"answer":"x"}\n',
               CROSS + CROSS, b"x" * 49]
    for bad in invalid:
        rejected = subprocess.run([PREVIEW], input=bad, capture_output=True, timeout=WALL_SECONDS, env={})
        require(rejected.returncode == 64 and not rejected.stdout and not rejected.stderr,
                "preview failed to reject invalid scene cleanly")
    return dict(clue="amber cross", width=24, height=24, rgb8_hex_sha256=digest(pixels), rejected=len(invalid))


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
                while True:
                    pid, status = os.waitpid(child.pid, os.WUNTRACED | os.WNOHANG)
                    if pid:
                        require(os.WIFSTOPPED(status) and os.WSTOPSIG(status) == signal.SIGSTOP,
                                "game exited before stop")
                        break
                    require(time.monotonic() < deadline, "missing stop")
                    time.sleep(0.001)
                child.stdin.write(b'{"turn":2,"cell":1}\n')
                child.stdin.flush()
                require(not select.select([child.stdout], [], [], STALL_SECONDS)[0], "late reply")
            os.killpg(child.pid, signal.SIGKILL)
            fault = None
    require(received == expected and not fault, "missing scene or fault")
    result = child.wait(timeout=max(0, deadline - time.monotonic()))
    require(select.select([child.stderr], [], [], max(0, deadline - time.monotonic()))[0]
            and not child.stderr.read(1), "unexpected helper diagnostics or missing EOF")
    return result, clue


def trial(command, name, payload, expected, status, fault=None):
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
            env = {"CGM_PROBE_PORT": str(net.getsockname()[1])}
            if name == "no-profile":
                command = [str(HELPER)]
            if name == "ambient":
                env["CGM_CONTROL"] = "synthetic"
            handles = (control.fileno(),) if name == "descriptor" else ()
            require(ANSWER not in payload + expected + repr((command, env)).encode(), "private input")
            with subprocess.Popen(
                command, cwd=directory, env=env, start_new_session=True, close_fds=True, pass_fds=handles,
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
    subprocess.run([sys.executable, "-B", ROOT / "scripts/puzzles.py", "--check"], check=True)
    lock = json.loads(LOCK.read_bytes())
    lanterns = lock["nine-lanterns@1"]["digest"]
    pairs = lock["rune-pairs@1"]["digest"]
    require(lanterns != pairs, "duplicate game pin")
    profile = sandbox_policy()
    command = ["/usr/bin/sandbox-exec", "-D", f"HELPER={HELPER}", "-p", profile, str(HELPER)]
    report = {
        "scope": "Native Blood development probe. J3-P.1 and H remain unqualified.",
        "open": ["shipping helper launch", "memory cap", "owner and Presenter integration", "physical display"],
        "process_exec": "Exact helper path for sandbox-exec launch. All stdio marked close-on-exec.",
        "permissions": {"euid": os.geteuid(), "egid": os.getegid(), "helper": permissions(HELPER),
                        "preview": permissions(PREVIEW), "policy": permissions(LAUNCHER),
                        "fixture_source": permissions(LOCK)},
        "target": [platform.mac_ver()[0], platform.machine(), platform.release()],
        "blood": subprocess.check_output([ROOT / "scripts/blood", "--version"], text=True).strip(),
        "sha256": {"lanterns": lanterns, "pairs": pairs, "lock": digest(LOCK.read_bytes()),
                   "helper": digest(HELPER.read_bytes()), "preview": digest(PREVIEW.read_bytes()),
                   "profile": digest(profile.encode())},
        "limits": dict(init_bytes=96, frame_bytes=48, turns=256, cpu_seconds=2,
                       wall_seconds=WALL_SECONDS, stopped_seconds=STALL_SECONDS),
        "required_denials": [
            "campaign read", "profile write", "TCP loopback", "UNIX RPC", "fork", "exec /usr/bin/true",
            "ambient environment and descriptors", "picker lookup", "navigation lookup",
            "clipboard lookup", "campaign RPC", "stage", "publish",
        ],
    }
    # Correctness oracle for all nine buttons uses cell distance, independent of the game.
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
    init = init_frame(lanterns)
    changed = ("1" if lanterns[0] == "0" else "0") + lanterns[1:]
    cases = [
        ("no-profile", b"", b"", 70),
        ("ambient", b"", b"", 71),
        ("descriptor", b"", b"", 72),
        ("altered-bundle", init_frame(changed), b"", 65),
        ("missing-init", b"", b"", 64),
        ("truncated-init", init[:-1], b"", 64),
        ("oversize-init", b"x" * 97, b"", 64),
        ("invalid-setting", init_frame(lanterns, 2), b"", 65),
        ("extra-init", init.replace(b"}", b',"x":1}'), b"", 65),
        ("normal", init + PRESS, CROSS, 0),
        ("corners", init_frame(lanterns, 1) + PRESS, b'{"turn":1,"lights":511}\n', 0),
        ("pairs", init_frame(pairs) + b'{"turn":1,"cell":0}\n{"turn":2,"cell":5}\n',
         b'{"turn":1,"lights":1}\n{"turn":2,"lights":38885}\n', 0),
        ("pair-bounds", init_frame(pairs) + b'{"turn":1,"cell":8}\n', b"", 64),
        ("full-game", init + actions, output, 0),
        ("turn-limit", init + actions + b'{"turn":257,"cell":0}\n', output, 64),
        ("replay", init + PRESS + PRESS, CROSS, 64),
        ("timeout", init + PRESS, CROSS, -signal.SIGKILL, "timeout"),
        ("abrupt-death", init + PRESS, CROSS, -signal.SIGKILL, "crash"),
    ]
    for name, bad in [
        ("stage", b'{"method":"presenter.stage"}\n'),
        ("publish", b'{"method":"presenter.publish"}\n'),
        ("campaign", b'{"method":"campaign.edit"}\n'),
        ("malformed", b'{"turn":1,"cell":false}\n'),
        ("duplicate", b'{"turn":1,"cell":2,"cell":3}\n'),
        ("out-of-bounds", b'{"turn":1,"cell":9}\n'),
        ("truncated", PRESS[:-1]), ("utf8", b"\xff\n"), ("oversize", b"x" * 49),
        ("extra-field", b'{"turn":1,"cell":4,"stage":true}\n' + PRESS),
    ]:
        cases.append((name, init + bad, b"", 64))
    cases.append(("restart", init + PRESS + init_frame(pairs), CROSS, 64))
    report["observations"] = [trial(command, *case) for case in cases]
    output = json.dumps(report, indent=2)
    require(ANSWER not in output.encode(), "answer in report")
    print(output)


if __name__ == "__main__":
    main()
