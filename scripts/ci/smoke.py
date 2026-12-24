"""Exercise extracted release binaries without a checkout, SDK or Debug channel."""
from contextlib import contextmanager
import json
import os
from pathlib import Path
import signal
import subprocess
import sys
import tempfile
import time


TIMEOUT = 20
PRIVATE = "synthetic-gm-only"


def check(condition, message):
    if not condition:
        raise SystemExit(message)


@contextmanager
def child(argv, options):
    process = subprocess.Popen(argv, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                               stderr=subprocess.DEVNULL, **options)
    try:
        yield process
    finally:
        if process.poll() is None:
            process.terminate()
            try:
                process.wait(timeout=3)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait(timeout=3)


def has_metal():
    """Only a nil device indicates a runner without Metal. Probe errors must fail."""
    import ctypes as c

    metal = c.CDLL("/System/Library/Frameworks/Metal.framework/Metal")
    metal.MTLCreateSystemDefaultDevice.restype = c.c_void_p
    device = metal.MTLCreateSystemDefaultDevice()
    if not device:
        return False
    objc = c.CDLL("/usr/lib/libobjc.A.dylib")
    objc.objc_release.argtypes = [c.c_void_p]
    objc.objc_release.restype = None
    objc.objc_release(device)
    return True


def launcher(binary, options):
    """Observe only this launcher's AppKit startup. Never open a GM document."""
    import ctypes as c

    c.CDLL("/System/Library/Frameworks/AppKit.framework/AppKit")
    objc = c.CDLL("/usr/lib/libobjc.A.dylib")
    cf = c.CDLL("/System/Library/Frameworks/CoreFoundation.framework/CoreFoundation")
    ptr = c.c_void_p
    mode = ptr.in_dll(cf, "kCFRunLoopDefaultMode")
    cf.CFRunLoopRunInMode.argtypes = [ptr, c.c_double, c.c_bool]
    objc.objc_getClass.restype = objc.sel_registerName.restype = ptr
    app = objc.objc_getClass(b"NSRunningApplication")
    lookup = objc.sel_registerName(b"runningApplicationWithProcessIdentifier:")
    finished = objc.sel_registerName(b"isFinishedLaunching")
    find = c.CFUNCTYPE(ptr, ptr, ptr, c.c_int)(("objc_msgSend", objc))
    ready = c.CFUNCTYPE(c.c_bool, ptr, ptr)(("objc_msgSend", objc))
    with child([binary], options) as process:
        deadline = time.monotonic() + TIMEOUT
        while not ready(find(app, lookup, process.pid), finished):
            check(process.poll() is None, "Launcher exited during startup")
            check(time.monotonic() < deadline, "Launcher did not finish AppKit startup")
            # NSRunningApplication caches these properties until a main run loop turn.
            cf.CFRunLoopRunInMode(mode, 0.1, False)
        check(process.poll() is None, "Launcher exited after startup")
    print("Launcher finished AppKit startup. No document, player or projector exercised.", file=sys.stderr)


def campaign(binaries, options):
    package = options["cwd"] / "Table.campaign"
    cli = binaries / "campaign"

    def run(*args, data=b""):
        result = subprocess.run([cli, *args], input=data, capture_output=True,
                                timeout=TIMEOUT, **options)
        operation = args[2] if args[0] == "--package" else args[0]
        check(result.returncode == 0, f"CLI {operation} failed with exit {result.returncode}")
        check(PRIVATE.encode() not in result.stderr, "Private field leaked on stderr")
        return result.stdout

    check(json.loads(run("create", package, "--json")) == {"ok": True}, "Create failed")
    info = package.stat()
    runtime = Path("/tmp").resolve() / f"cgm-{os.geteuid()}"
    identity = f"{info.st_dev}-{info.st_ino}"
    gate = runtime / (identity + ".lock")
    socket = runtime / (identity + ".sock")

    def session(*args, data=b""):
        # Own the process explicitly for each synthetic reopen. The normal CLI
        # auto-starts a detached owner, which a timeout could leave behind.
        with child([binaries / "campaign-owner", package], options) as owner:
            deadline = time.monotonic() + TIMEOUT
            while True:
                check(owner.poll() is None, f"Owner exited before advertising ({owner.returncode})")
                if socket.is_socket() and gate.is_file():
                    fields = gate.read_bytes().split()
                    if len(fields) == 4 and fields[1] == str(owner.pid).encode():
                        break
                check(time.monotonic() < deadline, "Owner did not advertise")
                time.sleep(0.02)
            output = run("--package", package, *args, data=data)
            check(owner.wait(timeout=TIMEOUT) == 0 and not socket.exists(), "Owner failed to close")
            return output

    def exchange(*calls, restricted=False):
        # stdio reaches owner authorization even for methods hidden by CLI discovery.
        frames = [dict(jsonrpc="2.0", id=str(i), method=name, params=params)
                  for i, (name, params, _) in enumerate(calls)]
        data = "".join(json.dumps(frame) + "\n" for frame in frames).encode()
        scope = ["--capability", "catalog"] if restricted else []
        output = session(*scope, "stdio", data=data)
        if restricted:
            check(PRIVATE.encode() not in output, "Private field leaked to catalog client")
        replies = output.splitlines()
        check(len(replies) == len(calls), "Unexpected number of owner replies")
        for i, (name, _, expected) in enumerate(calls):
            reply = json.loads(replies[i])
            check(reply["jsonrpc"] == "2.0" and reply["id"] == str(i), "Uncorrelated owner reply")
            if isinstance(expected, str):
                check("result" not in reply and reply["error"]["data"]["kind"] == expected,
                      f"{name} should fail with {expected}")
            else:
                check("error" not in reply and reply["result"] == expected, f"Unexpected {name} result")

    head = json.loads(session("head", "--json"))
    check(head["revision"] == "0" and head["campaign"] and head["epoch"], "Invalid new campaign")
    row = dict(id="npc:oak", body=dict(name="Oak", text=PRIVATE))
    saved = dict(row["body"], links=[], publicLabel="", publicDescription="", visibility="private", shared=[])
    edit = dict(campaign=head["campaign"], epoch=head["epoch"], key="save",
                expected={row["id"]: "0"}, rows=[row])
    receipt = dict(key="save", revision="1", versions={row["id"]: "1"}, undoable=True)
    exchange(("campaign.edit", edit, receipt),
             ("campaign.edit", dict(edit, key="stale"), "conflict.version"),
             ("campaign.edit", dict(edit, key="foreign", epoch="wrong"), "access.denied"),
             ("puzzle.start", {}, "access.denied"),
             ("puzzle.status", {}, "access.denied"),
             ("presenter.publish", {}, "access.denied"),
             ("presenter.resume", {}, "access.denied"),
             ("debug.arm", {}, "method.not_found"))
    exchange(("catalog.methods", {}, ["catalog.methods", "catalog.describe"]),
             ("record.get", {"id": row["id"]}, "access.denied"),
             ("campaign.edit", edit, "access.denied"), restricted=True)
    exchange(("state.head", {}, dict(head, revision="1")),
             ("record.get", {"id": row["id"]}, dict(row, version="1", body=saved)),
             ("receipt.get", {"key": "save"}, {"receipt": receipt}),
             ("receipt.get", {"key": "stale"}, {"receipt": None}))
    print("Owner and CLI passed create, save, stale edit, close, reopen, private read and publish/Debug denials.",
          file=sys.stderr)


def main(binaries):
    arguments = startup = "not-applicable"
    with tempfile.TemporaryDirectory(prefix="cgm-", dir="/tmp") as tmp:
        root = Path(tmp).resolve()
        state = root / "state"
        state.mkdir(mode=0o700)
        env = dict(PATH="/usr/bin:/bin", HOME=str(root), TMPDIR=str(root),
                   CGM_STATE_DIR=str(state), CGM_DIAGNOSTICS="0")
        options = dict(cwd=root, env=env)
        if sys.platform == "darwin":
            binary = binaries / "campaign-launcher"
            # Two arguments must return 2 before opening any window.
            result = subprocess.run([binary, "invalid", "arguments"], stdin=subprocess.DEVNULL,
                                    capture_output=True, timeout=TIMEOUT, **options)
            check(result.returncode == 2, "Launcher did not reject invalid arguments")
            arguments = "passed"
            if has_metal():
                launcher(binary, options)
                startup = "passed"
            else:
                print("No default Metal device. AppKit startup remains unverified.", file=sys.stderr)
                startup = "unverified-no-metal"
        campaign(binaries, options)
    return dict(ownerCli="passed", launcherArguments=arguments, appKitStartup=startup)


if __name__ == "__main__":
    signal.signal(signal.SIGTERM, lambda *_: sys.exit("Package smoke cancelled"))
    print(json.dumps(main(Path(sys.argv[1]).resolve(strict=True))))
