#!/usr/bin/env python3
"""Synthetic Scene: actual X11 Stop during a deliberately late Resume reply.

Requires a native build, compatible CLI, Xvfb, xdotool, and Pillow/XCB.
Creates only a new synthetic package in the new evidence directory. The
35-second pass-through delay is a transport test, not a rendering benchmark.
"""
import hashlib
import json
import os
from pathlib import Path
import select
import signal
import subprocess
import sys
import time

APP = Path(__file__).resolve().parent.parent
ROOT = APP.parent.parent
SCRIPT = Path(__file__).resolve()
DELAY_SECONDS = 35
PNG = "iVBORw0KGgoAAAANSUhEUgAAAAQAAAAECAYAAACp8Z5+AAAAFklEQVR4nGOQS9nyH4T/MzCAMQPpAgBxxCGZy1uojAAAAABJRU5ErkJggg=="
PUBLIC_TITLE = "Lantern above the harbor"


def proxy():
    """Unmodified, serial pass-through of synthetic fixture host responses."""
    child = subprocess.Popen([os.environ["CAMPAIGN_LONG_DEADLINE_REAL_HOST"], "serve"],
                             stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
    try:
        with Path(os.environ["CAMPAIGN_LONG_DEADLINE_TRACE"]).open("x", buffering=1) as log:
            def emit(method, phase, **extra):
                log.write(json.dumps(dict(method=method, phase=phase, monotonic=time.monotonic(), **extra)) + "\n")
            for line in sys.stdin:
                request = json.loads(line)
                method = request["method"]
                emit(method, "sent")
                child.stdin.write(line)
                child.stdin.flush()
                response = child.stdout.readline()
                assert response, "Real synthetic host closed without acknowledgement."
                reply = json.loads(response)
                assert reply["id"] == request["id"]
                if method == "presentation.resume" and "result" in reply:
                    emit(method, "delayed")
                    time.sleep(DELAY_SECONDS)
                sys.stdout.write(response)
                sys.stdout.flush()
                extra = {"ok": "result" in reply}
                if method == "presentation.stop" and extra["ok"]:
                    extra["status"] = reply["result"]["status"]
                emit(method, "ack", **extra)
    except BrokenPipeError:
        pass
    finally:
        child.stdin.close()
        child.stdout.close()
        try:
            child.wait(timeout=5)
        except subprocess.TimeoutExpired:
            child.kill()
            child.wait(timeout=5)


class Host:
    def __init__(self, binary):
        self.child = subprocess.Popen([binary, "serve"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
        self.serial = self.revision = 0

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.child.stdin.close()
        self.child.stdout.close()
        try:
            assert self.child.wait(timeout=10) == 0
        except subprocess.TimeoutExpired:
            self.child.kill()
            self.child.wait(timeout=10)
            raise

    def call(self, method, **params):
        self.serial += 1
        self.child.stdin.write(json.dumps(dict(jsonrpc="2.0", id=self.serial, method=method, params=params)) + "\n")
        self.child.stdin.flush()
        line = self.child.stdout.readline()
        assert line, f"Fixture host ended before {method}."
        reply = json.loads(line)
        assert reply["id"] == self.serial and "result" in reply, reply
        result = reply["result"]
        if isinstance(result, dict):
            self.revision = result.get("revision", self.revision)
        return result

    def edit(self, method, **params):
        return self.call(method, expectedRevision=self.revision, **params)


def seed(host, path):
    with Host(host) as cli:
        cli.edit("campaign.new", name="Synthetic long deadline Scene proof")
        image = cli.call("asset.prepareImage", base64=PNG)
        scene = cli.edit("scene.create", gmName="PRIVATE_SCENE_CANARY", publicTitle=PUBLIC_TITLE,
                         imageUrl=image["dataUrl"])["scene"]
        cli.edit("campaign.save", path=str(path))
        status = cli.call("presentation.status")
        cli.call("presentation.tabs.apply", campaignId=status["campaignId"],
                 expectedPresentationRevision=status["presentationRevision"],
                 action={"kind":"open", "selection":{"kind":"scene", "sceneId":scene["id"]}})


def wait_for(fn, description, seconds=15):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        result = fn()
        if result:
            return result
        time.sleep(.07)
    raise AssertionError(f"Timed out waiting for {description}.")


def trace(path):
    content = path.read_text()
    # The proxy writes one newline-delimited record at a time. Avoid parsing
    # an incomplete final line while it is still being written.
    return [json.loads(line) for line in content.split("\n")[:-1]]


def digest(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def terminate_group(process):
    # The native launch created a separate process group; never signal any
    # process belonging to the user's desktop or another test.
    try:
        os.killpg(process.pid, signal.SIGTERM)
    except ProcessLookupError:
        return
    try:
        process.wait(timeout=10)
    except subprocess.TimeoutExpired:
        os.killpg(process.pid, signal.SIGKILL)
        process.wait(timeout=10)


def main():
    from PIL import ImageGrab

    if len(sys.argv) != 2:
        raise SystemExit("usage: verify-long-deadline-x11.py NEW_EVIDENCE_DIRECTORY")
    host = Path(os.environ.get("CAMPAIGN_HOST", ROOT / "target/debug/campaign")).resolve(strict=True)
    binary = Path(os.environ.get("CAMPAIGN_NATIVE_BIN", APP / "target/debug/campaign-native")).resolve(strict=True)
    out = Path(sys.argv[1]).resolve()
    out.mkdir(parents=True, exist_ok=False)
    path = out / "synthetic.campaign"
    wire = out / "wire.jsonl"
    seed(host, path)
    env = dict(os.environ)
    for name in ("DISPLAY", "WAYLAND_DISPLAY", "WAYLAND_SOCKET", "XAUTHORITY", "CAMPAIGN_DEVELOPMENT_FIXTURE_PATH"):
        env.pop(name, None)
    env.update(XDG_SESSION_TYPE="x11", CAMPAIGN_HOST=str(SCRIPT), CAMPAIGN_LONG_DEADLINE_PROXY="1",
               CAMPAIGN_LONG_DEADLINE_REAL_HOST=str(host), CAMPAIGN_LONG_DEADLINE_TRACE=str(wire))
    xvfb = os.environ.get("CAMPAIGN_XVFB", "Xvfb")
    xdotool = os.environ.get("CAMPAIGN_XDOTOOL", "xdotool")
    with (out / "xvfb.log").open("w") as log:
        server = subprocess.Popen([xvfb, "-displayfd", "1", "-screen", "0", "2100x1250x24", "-nolisten", "tcp", "-ac"],
                                  env=env, stdout=subprocess.PIPE, stderr=log, text=True)
    native = None
    try:
        assert select.select([server.stdout], [], [], 15)[0], "Private Xvfb startup timeout."
        number = server.stdout.readline().strip()
        assert number.isdecimal()
        env["DISPLAY"] = ":" + number
        def xdo(*args, required=True):
            return subprocess.run([xdotool, *map(str, args)], env=env, text=True, stdout=subprocess.PIPE,
                                  stderr=subprocess.DEVNULL, check=required).stdout.strip()
        def window(title):
            return next(iter(xdo("search", "--onlyvisible", "--name", f"^{title}$", required=False).splitlines()), None)
        def click(gm, x, y, settle=.1):
            xdo("mousemove", "--window", gm, x, y, "click", 1)
            time.sleep(settle)
        def capture(name):
            ImageGrab.grab(xdisplay=env["DISPLAY"]).save(out / f"{name}.png")
        def event(method, phase):
            if not wire.exists():
                return None
            return next((r for r in trace(wire) if r["method"] == method and r["phase"] == phase), None)
        with (out / "native.log").open("w") as log:
            native = subprocess.Popen([binary], env=env, stdout=log, stderr=subprocess.STDOUT, start_new_session=True)
        gm = wait_for(lambda: window("Campaign Manager"), "GM window")
        xdo("windowmove", gm, 20, 20)
        xdo("windowsize", gm, 1280, 1180)
        xdo("windowfocus", gm)
        time.sleep(1)
        click(gm, 454, 89, .2)
        xdo("type", "--delay", 7, path)
        click(gm, 730, 89, 2.5)
        assert wait_for(lambda: event("campaign.open", "ack"), "campaign Open")["ok"]
        capture("opened")
        # Fixed native layout from the synthetic Presenter tabs proof.
        click(gm, 950, 449)
        player = wait_for(lambda: window("Player preview"), "Player window")
        xdo("windowmove", player, 1330, 50)
        xdo("windowfocus", gm)
        time.sleep(2)
        assert wait_for(lambda: event("presentation.play", "ack"), "Play")["ok"]
        capture("scene-live")
        click(gm, 1013, 449, 1.5)
        assert wait_for(lambda: event("presentation.pause", "ack"), "Pause")["ok"]
        assert window("Player preview") == player
        capture("held")
        click(gm, 1087, 449)
        delayed = wait_for(lambda: event("presentation.resume", "delayed"), "delayed real Resume reply")
        assert not event("presentation.resume", "ack") and window("Player preview") == player
        begin = time.monotonic()
        click(gm, 1156, 449, .05)
        wait_for(lambda: not window("Player preview"), "local Stop closing player", seconds=5)
        closed = time.monotonic()
        capture("stop-before-long-ack")
        def stopped_still_closed():
            assert not window("Player preview"), "Player window resurrected."
            return event("presentation.stop", "ack")
        stopped = wait_for(stopped_still_closed, "authoritative Stop", seconds=60)
        ack = event("presentation.resume", "ack")
        assert ack and ack["ok"] and stopped["ok"] and stopped["status"] == "stopped"
        assert ack["monotonic"] - delayed["monotonic"] > 30
        assert delayed["monotonic"] <= begin <= closed < ack["monotonic"] < stopped["monotonic"]
        for method in ("presentation.resume", "presentation.stop"):
            assert sum(r["method"] == method and r["phase"] == "sent" for r in trace(wire)) == 1
        end = time.monotonic() + 2
        while time.monotonic() < end:
            assert not window("Player preview")
            time.sleep(.07)
        capture("stopped-after-ack")
        native.terminate()
        native.wait(timeout=10)
        wait_for(lambda: not window("Campaign Manager"), "GM exit")
        # The native pipe has closed; independently reopen the exact package.
        time.sleep(1)
        with Host(host) as cli:
            cli.edit("campaign.open", path=str(path))
            saved = cli.call("presentation.status")
            live = cli.call("presentation.live")
            assert saved["status"] == "stopped" and live is None
            assert saved["live"]["kind"] == "scene" and saved["live"]["title"] == PUBLIC_TITLE
            assert "PRIVATE_" not in json.dumps(saved["live"])
        native = None  # successful fresh reopen proves the writer was released
        (out / "readback.json").write_text(json.dumps({"checkpoint": saved, "playerEndpoint": live}))
        report = {
            "nativeSha256": digest(binary), "hostSha256": digest(host),
            "resumeDelayMs": (ack["monotonic"] - delayed["monotonic"]) * 1000,
            "localStopCloseMs": (closed - begin) * 1000,
            "closedBeforeAckMs": (ack["monotonic"] - closed) * 1000,
            "stopped": saved["status"], "liveEndpointNull": live is None,
        }
        (out / "report.json").write_text(json.dumps(report, indent=2) + "\n")
        print(f"Native long-deadline X11 synthetic proof passed: {out}")
    finally:
        if native is not None:
            terminate_group(native)
        server.terminate()
        server.wait(timeout=10)


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Assertions must be enabled.")
    if sys.argv[1:] == ["serve"] and os.environ.get("CAMPAIGN_LONG_DEADLINE_PROXY") == "1":
        proxy()
    else:
        main()
