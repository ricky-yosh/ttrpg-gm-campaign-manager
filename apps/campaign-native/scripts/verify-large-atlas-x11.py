#!/usr/bin/env python3
"""Synthetic large atlas: actual X11 pointer input, player pixels and late Stop.

Requires Pillow/XCB, Xvfb, xdotool and built stable native/CLI binaries.
All packages are synthetic, created in temporary directories; no user input path.
There is no controlled frame-rate, physical monitor or release-budget claim.
"""
from __future__ import annotations

import base64
import hashlib
import importlib.util
import io
import json
import os
from pathlib import Path
import select
import signal
import subprocess
import sys
import tempfile
import time

from PIL import Image, ImageChops, ImageGrab

APP = Path(__file__).resolve().parent.parent
ROOT = APP.parent.parent
SCRIPT = Path(__file__).resolve()
PREFIX = "PRIVATE_BENCH_"
HIDDEN_LABEL = "FOG_HIDDEN_CANARY"
TITLE = "Lantern atlas"
WIDTH, HEIGHT, PIN_COUNT = 4096, 3072, 256
FOG = (20, 22, 27)
# Fixed client-relative controls/viewport of the 1500 × 1260 test GM window.
# Coordinates are checked through actual state changes, not just click success.
GM_BOUNDS = (20, 20, 1520, 1280)
PLAYER_BOUNDS = (1550, 40, 2370, 840)
CANVAS = (276, 559, 1110, 829)
CENTER = (693, 694)
OPEN_PATH, OPEN = (450, 89), (864, 89)
STAGE, PLAY, PAUSE, RESUME, STOP = (1209, 352), (1171, 449), (1233, 449), (1307, 449), (1376, 449)
SAVE, REVEAL_RIGHT, OPEN_LINK, BACK = (1457, 85), (416, 847), (693, 846), (37, 178)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def file_digest(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def benchmark_module():
    spec = importlib.util.spec_from_file_location("atlas_benchmark", ROOT / "scripts/benchmark-headless-map.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def frame_summary(frame):
    if frame is None:
        return None
    if frame.get("kind") != "map":
        return {"kind": frame.get("kind"), "sha256": digest(json.dumps(frame, sort_keys=True).encode())}
    # The fixture's only player-facing map fields. This also prevents a future
    # accidentally expanded DTO from being accepted as proof of privacy.
    assert set(frame) == {"kind", "title", "width", "height", "imageUrl", "markers"}, frame.keys()
    assert frame["title"] == TITLE and (frame["width"], frame["height"]) == (WIDTH, HEIGHT)
    assert frame["imageUrl"].startswith("data:image/webp;base64,")
    for marker in frame["markers"]:
        assert set(marker) == {"kind", "x", "y", "label"}
        assert marker["kind"] == "pin"
        assert marker.get("label") in ("Landmark", HIDDEN_LABEL)
    meta = {k: v for k, v in frame.items() if k != "imageUrl"}
    assert PREFIX not in json.dumps(meta) and "PIN " not in json.dumps(meta)
    return {"kind": "map", "markers": len(frame["markers"]),
            "fogLabel": HIDDEN_LABEL in json.dumps(meta),
            "sha256": digest(json.dumps(frame, sort_keys=True).encode()),
            "rasterSha256": digest(frame["imageUrl"].encode())}


def check_raster(frame, full):
    summary = frame_summary(frame)
    assert summary["markers"] == (32 if full else 16)
    assert summary["fogLabel"] == full
    data = base64.b64decode(frame["imageUrl"].split(",", 1)[1], validate=True)
    with Image.open(io.BytesIO(data)) as source:
        assert source.format == "WEBP" and source.size == (WIDTH, HEIGHT)
        assert source.convert("RGBA").getchannel("A").getextrema() == (255, 255)
        image = source.convert("RGB")
        assert image.getpixel((WIDTH // 4, HEIGHT // 2)) != FOG
        if full:
            r, g, b = image.getpixel((3 * WIDTH // 4, HEIGHT // 2))
            assert r > 150 and g < 70 and b > 100
        else:
            assert image.crop((WIDTH // 2, 0, WIDTH, HEIGHT)).getextrema() == tuple((v, v) for v in FOG)
    return summary


def proxy():
    """Test-only pass-through: delay the *second* stage/resume acknowledgements.

    Every host request and response is forwarded exactly once and unmodified.
    The log contains only fixture-specific metadata and timing, never image bytes.
    """
    real = os.environ["CAMPAIGN_LARGE_ATLAS_REAL_HOST"]
    trace_path = Path(os.environ["CAMPAIGN_LARGE_ATLAS_TRACE"])
    child = subprocess.Popen([real, "serve"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
    counts = {}
    seen_rasters = set()
    try:
        with trace_path.open("x", buffering=1) as log:
            def emit(**row):
                log.write(json.dumps({"monotonic": time.monotonic(), **row}) + "\n")
            emit(phase="host", pid=child.pid)
            for line in sys.stdin:
                request = json.loads(line)
                method = request["method"]
                occurrence = counts.get(method, 0) + 1
                counts[method] = occurrence
                extra = {}
                if method == "workspace.apply":
                    extra["action"] = request["params"]["action"]
                emit(method=method, phase="sent", occurrence=occurrence, **extra)
                child.stdin.write(line)
                child.stdin.flush()
                response = child.stdout.readline()
                if not response:
                    raise RuntimeError("Synthetic real host closed before reply.")
                reply = json.loads(response)
                assert reply["id"] == request["id"]
                result = reply.get("result")
                ack = {"method": method, "phase": "ack", "occurrence": occurrence, "ok": "result" in reply}
                if isinstance(result, dict):
                    for key in ["revision", "presentationRevision", "workspaceRevision"]:
                        if key in result:
                            ack[key] = result[key]
                if method == "presentation.live":
                    ack["public"] = frame_summary(result)
                    if result is not None and result.get("kind") == "map":
                        key = ack["public"]["rasterSha256"]
                        if key not in seen_rasters:
                            check_raster(result, full=ack["public"]["fogLabel"])
                            seen_rasters.add(key)
                elif isinstance(result, dict) and method.startswith("presentation.") and "status" in result:
                    ack["status"] = result["status"]
                    ack["live"] = frame_summary(result.get("live"))
                    ack["next"] = frame_summary(result.get("next"))
                if occurrence == 2 and method in ("presentation.stage", "presentation.resume") and ack["ok"]:
                    emit(method=method, phase="delayed", occurrence=occurrence)
                    time.sleep(8.0)
                sys.stdout.write(response)
                sys.stdout.flush()
                emit(**ack)
    except BrokenPipeError:
        pass
    finally:
        child.stdin.close()
        child.stdout.close()
        try:
            child.wait(timeout=10)
        except subprocess.TimeoutExpired:
            child.kill()
            child.wait(timeout=10)


def seed(host, package):
    bench = benchmark_module()
    with bench.Host(host) as h:
        h.edit("campaign.new", name=PREFIX + "CAMPAIGN")
        ordinary = h.edit("location.create", name=PREFIX + "LOCATION")["location"]["id"]
        linked = h.edit("location.create", name=PREFIX + "UNIQUE_LINK")["location"]["id"]
        h.edit("campaign.save", path=str(package))
        prepared = h.call("asset.prepareImage", base64=base64.b64encode(bench.fixture_png()).decode())
        assert (prepared["width"], prepared["height"]) == (WIDTH, HEIGHT)
        asset = h.call("asset.import", data=prepared["dataUrl"])["url"]
        pins = [{"id": f"{PREFIX}PIN_{i}", "label": f"PIN {i:03}",
                 "x": ((i % 16) + .5) / 16, "y": ((i // 16) + .5) / 16,
                 "locationId": linked if i == 119 else ordinary, "destinationMapId": None}
                for i in range(PIN_COUNT)]
        map_id = h.edit("map.create", name=PREFIX + "ATLAS", kind="World",
                        width=WIDTH, height=HEIGHT, image={"type": "img", "url": asset},
                        pins=pins, party=None)["map"]["id"]
        for i, pin in enumerate(pins[:32]):
            h.edit("map.visibility.set", mapId=map_id, target={"kind": "pin", "pinId": pin["id"]},
                   visible=True, publicLabel=HIDDEN_LABEL if i == 8 else "Landmark")
        h.edit("map.visibility.setTitle", mapId=map_id, publicTitle=TITLE)
        h.edit("map.fog.paint", mapId=map_id, mode="reveal", rects=[
            {"min": bench.point(i/256, 0.), "max": bench.point((i+1)/256, 1.)} for i in range(128)])
        h.edit("campaign.save")
        workspace = h.call("workspace.status")
        h.call("workspace.apply", campaignId=workspace["campaignId"],
               expectedWorkspaceRevision=workspace["workspaceRevision"],
               action={"kind": "open", "destination": {"kind": "record", "recordKind": "map", "recordId": map_id}})
        return map_id, linked, pins


def wait_for(fn, description, timeout=90, interval=.08):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        result = fn()
        if result:
            return result
        time.sleep(interval)
    raise AssertionError(f"Timed out: {description}")


def rows(path):
    if not path.exists():
        return []
    content = path.read_text()
    return [json.loads(line) for line in content.split("\n")[:-1]]


def event(path, method, phase, occurrence=None):
    return next((row for row in reversed(rows(path)) if row.get("method") == method
                 and row.get("phase") == phase and (occurrence is None or row["occurrence"] == occurrence)), None)


def hwm(pid):
    status = Path(f"/proc/{pid}/status")
    try:
        content = status.read_text()
    except FileNotFoundError:
        return None
    for line in content.splitlines():
        if line.startswith("VmHWM:"):
            return int(line.split()[1])
    return None


def private_x11_env():
    env = dict(os.environ)
    # Never let inherited desktop display/auth settings cause this proof
    # to launch into the real desktop rather than the owned private Xvfb.
    for name in ("CAMPAIGN_DEVELOPMENT_FIXTURE_PATH", "DISPLAY", "WAYLAND_DISPLAY", "WAYLAND_SOCKET", "XAUTHORITY"):
        env.pop(name, None)
    env["XDG_SESSION_TYPE"] = "x11"
    return env


def main():
    host = Path(os.environ.get("CAMPAIGN_HOST", ROOT / "target/debug/campaign")).resolve(strict=True)
    binary = Path(os.environ.get("CAMPAIGN_NATIVE_BIN", APP / "target/debug/campaign-native")).resolve(strict=True)
    xvfb = os.environ.get("CAMPAIGN_XVFB", "Xvfb")
    xdotool = os.environ.get("CAMPAIGN_XDOTOOL", "xdotool")
    if len(sys.argv) != 2:
        raise SystemExit("usage: verify-large-atlas-x11.py NEW_EVIDENCE_DIRECTORY")
    out = Path(sys.argv[1]).resolve()
    out.mkdir(parents=True, exist_ok=False)
    trace_path = out / "wire.jsonl"
    with tempfile.TemporaryDirectory(prefix="campaign-large-native-atlas-") as work:
        package = Path(work) / "synthetic.campaign"
        map_id, linked, pins = seed(host, package)
        env = private_x11_env()
        env.update(CAMPAIGN_HOST=str(SCRIPT), CAMPAIGN_LARGE_ATLAS_REAL_HOST=str(host),
                   CAMPAIGN_LARGE_ATLAS_TRACE=str(trace_path), CAMPAIGN_LARGE_ATLAS_PROXY="1")
        with (out / "xvfb.log").open("w") as log:
            server = subprocess.Popen([xvfb, "-displayfd", "1", "-screen", "0", "2400x1400x24",
                                       "-nolisten", "tcp", "-ac"], stdout=subprocess.PIPE,
                                      stderr=log, env=env, text=True)
        native = None
        timing = {}
        try:
            assert select.select([server.stdout], [], [], 15)[0], "Xvfb startup timeout"
            number = server.stdout.readline().strip()
            assert number.isdecimal()
            env["DISPLAY"] = f":{number}"
            with (out / "native.log").open("w") as log:
                native = subprocess.Popen([binary], env=env, stdout=log, stderr=subprocess.STDOUT, start_new_session=True)

            def xdo(*args, required=True):
                return subprocess.run([xdotool, *map(str, args)], env=env, text=True, stdout=subprocess.PIPE,
                                      stderr=subprocess.DEVNULL, check=required).stdout.strip()

            def window(title):
                return next(iter(xdo("search", "--onlyvisible", "--name", f"^{title}$", required=False).splitlines()), None)

            def click(wid, point):
                xdo("mousemove", "--window", wid, *point, "click", 1)

            def grab(bounds):
                return ImageGrab.grab(bbox=bounds, xdisplay=env["DISPLAY"]).convert("RGB")

            def gm_image():
                return grab(GM_BOUNDS)

            def ready():
                # Archive button fill is white while the owned map/location
                # editor is ready, gray while its worker is pending. Wait on
                # actual rendered GUI adoption, not merely the wire ack.
                # Allow the pending indicator itself to be drawn before
                # sampling it; rapid screenshots can otherwise see the
                # previous white button just after a wire acknowledgement.
                time.sleep(.8)
                def stable():
                    if min(gm_image().getpixel((288, 433))) <= 200:
                        return False
                    time.sleep(.35)
                    return min(gm_image().getpixel((288, 433))) > 200
                wait_for(stable, "native worker adopted acknowledged state")

            def save_capture(image, name):
                image.save(out / (name + ".png"))

            def pixels(image):
                return image.get_flattened_data() if hasattr(image, "get_flattened_data") else image.getdata()

            def ink(image):
                # Large synthetic magenta half, not marker text or UI chrome.
                return sum(r > 150 and g < 70 and b > 100 for r, g, b in pixels(image))

            def teal(image):
                return sum(g > 70 and b > 70 and g > r + 25 and b > r + 25 for r, g, b in pixels(image))

            def canvas_image():
                return gm_image().crop(CANVAS)

            def changed(original, crop, fraction=.05):
                current = crop()
                diff = ImageChops.difference(original, current).convert("L")
                return current if sum(diff.histogram()[17:]) >= original.width * original.height * fraction else None

            def ack(method, occurrence=None):
                row = wait_for(lambda: event(trace_path, method, "ack", occurrence), f"{method} acknowledgement")
                assert row["ok"], row
                return row

            def measure_changed(name, command, region, fraction=.05):
                before = region()
                start = time.monotonic()
                command()
                wait_for(lambda: changed(before, region, fraction), f"{name} visual change")
                timing[name + "ObservedMs"] = round((time.monotonic() - start) * 1000, 2)

            gm = wait_for(lambda: window("Campaign Manager"), "GM window")
            xdo("windowsize", gm, 1500, 1260)
            xdo("windowmove", gm, 20, 20)
            xdo("windowfocus", gm)
            time.sleep(1.5)
            click(gm, OPEN_PATH)
            xdo("type", "--delay", 7, package)
            opened_start = time.monotonic()
            click(gm, OPEN)
            ack("campaign.open", 1)
            wait_for(lambda: ink(canvas_image()) > 1000, "large GM raster visible")
            timing["openToCanvasObservedMs"] = round((time.monotonic() - opened_start) * 1000, 2)
            ready()
            time.sleep(.8)
            save_capture(gm_image(), "gm-fit")

            def wheel(count):
                xdo("mousemove", "--window", gm, *CENTER, "click", "--repeat", count, "--delay", 120, 4)

            def accepted_camera():
                for row in reversed(rows(trace_path)):
                    action = row.get("action", {})
                    camera = action.get("position", {}).get("camera")
                    if camera is not None:
                        matching = event(trace_path, "workspace.apply", "ack", row["occurrence"])
                        if matching and matching["ok"]:
                            return camera
                return None

            measure_changed("firstWheel", lambda: wheel(1), canvas_image)
            def zoom_after(previous):
                camera = accepted_camera()
                return camera if camera and camera["zoom"] > previous else None
            zoomed = wait_for(lambda: zoom_after(1), "accepted first wheel zoom")
            ready()
            # Subsequent wheel ticks deliberately wait for the independent
            # workspace checkpoint. Fast burst input may be coalesced while
            # the worker is busy; this is not a sustained-input FPS test.
            gestures, no_advance = 1, 0
            for _ in range(12):
                if zoomed["zoom"] >= 3.4:
                    break
                previous = zoomed["zoom"]
                before_requests = sum(r.get("phase") == "sent" and r.get("method") == "workspace.apply" for r in rows(trace_path))
                wheel(1)
                gestures += 1
                try:
                    zoomed = wait_for(lambda: zoom_after(previous), "accepted wheel zoom", timeout=5)
                except AssertionError:
                    # This is user-level camera input, not retrying a host
                    # mutation. Only send another distinct wheel gesture if
                    # no outstanding request or accepted advancement exists.
                    ready()
                    advanced = zoom_after(previous)
                    if advanced:
                        zoomed = advanced
                    else:
                        after_requests = sum(r.get("phase") == "sent" and r.get("method") == "workspace.apply" for r in rows(trace_path))
                        assert after_requests == before_requests
                        no_advance += 1
                ready()
            assert zoomed["zoom"] >= 3.4
            timing["wheelPointerGestures"] = gestures
            timing["wheelGesturesWithoutAcceptedAdvance"] = no_advance
            time.sleep(.6)
            # Middle-button drag, with a sequence of real pointer movements.
            def pan():
                xdo("mousemove", "--window", gm, *CENTER, "mousedown", 2, "sleep", .12,
                    "mousemove", "--window", gm, 713, 701, "sleep", .10,
                    "mousemove", "--window", gm, 733, 707, "sleep", .10,
                    "mousemove", "--window", gm, 753, 714, "sleep", .12, "mouseup", 2)
            measure_changed("middlePan", pan, canvas_image)
            time.sleep(1.8)
            # Recover the accepted persisted camera from real workspace action
            # evidence so selection is tied to the exact fixture pin ID.
            def panned_camera():
                camera = accepted_camera()
                return camera if camera and camera["zoom"] >= 3.4 and abs(camera["x"]-.5) > .005 and abs(camera["y"]-.5) > .005 else None

            camera = wait_for(panned_camera, "accepted persisted zoom and pan")
            ready()
            px = round(CENTER[0] + (pins[119]["x"] - camera["x"]) * 360 * camera["zoom"])
            py = round(CENTER[1] + (pins[119]["y"] - camera["y"]) * 270 * camera["zoom"])
            assert CANVAS[0] + 15 < px < CANVAS[2] - 15 and CANVAS[1] + 15 < py < CANVAS[3] - 15
            measure_changed("pinSelection", lambda: click(gm, (px, py)),
                            lambda: gm_image().crop((px-15, py-15, px+15, py+15)), .015)
            time.sleep(1.4)
            save_capture(gm_image(), "gm-selected")
            click(gm, OPEN_LINK)
            def linked_open():
                return next((row for row in rows(trace_path) if row.get("action", {}).get("kind") == "open"
                             and row["action"].get("destination", {}).get("recordId") == linked), None)
            link_request = wait_for(linked_open, "selected pin's exact unique linked location")
            ack("workspace.apply", link_request["occurrence"])
            ready()
            time.sleep(1.5)
            save_capture(gm_image(), "gm-linked-location")
            click(gm, BACK)
            wait_for(lambda: ink(canvas_image()) > 10000, "back to large map")
            ready()
            time.sleep(1.5)
            save_capture(gm_image(), "gm-restored-camera")
            # Pan, zoom and selection/navigation were workspace-only.
            assert not any(r.get("method") in ("map.update", "map.fog.paint", "map.visibility.set", "campaign.save", "presentation.stage") for r in rows(trace_path))

            stage_start = time.monotonic()
            click(gm, STAGE)
            first_stage = ack("presentation.stage", 1)
            assert first_stage["next"]["markers"] == 16
            ready()
            timing["stageToReadyObservedMs"] = round((time.monotonic() - stage_start)*1000, 2)
            play_start = time.monotonic()
            click(gm, PLAY)
            ack("presentation.play", 1)

            def player():
                wid = wait_for(lambda: window("Player preview"), "separate player window")
                xdo("windowsize", wid, 820, 800)
                xdo("windowmove", wid, 1550, 40)
                xdo("windowfocus", gm)
                return wid

            player_id = player()
            # Wait for the real live endpoint and actual rendered image. The
            # exact raster bytes are validated by proxy, screenshots separately.
            def live(full, after=0):
                return next((r for r in reversed(rows(trace_path)) if r.get("method") == "presentation.live"
                             and r.get("phase") == "ack" and r["monotonic"] >= after
                             and r.get("public") and r["public"].get("fogLabel") == full), None)

            initial = wait_for(lambda: live(False), "concealed public Live response")
            shown = wait_for(lambda: (img if teal(img := grab(PLAYER_BOUNDS)) > 10000 else None),
                             "visible left atlas raster in separate player window")
            timing["playToPlayerObservedMs"] = round((time.monotonic() - play_start)*1000, 2)
            time.sleep(1.5)
            shown = grab(PLAYER_BOUNDS)
            assert ink(shown) == 0, "concealed magenta terrain appeared in player pixels"
            save_capture(shown, "player-half")
            click(gm, PAUSE)
            paused = ack("presentation.pause", 1)
            assert paused["live"] == initial["public"]
            ready()
            time.sleep(1.5)
            held = grab(PLAYER_BOUNDS)
            assert ImageChops.difference(shown, held).getbbox() is None
            click(gm, REVEAL_RIGHT)
            ack("map.fog.paint", 1)
            ready()
            time.sleep(1.5)
            assert ImageChops.difference(held, grab(PLAYER_BOUNDS)).getbbox() is None
            save_start = time.monotonic()
            click(gm, SAVE)
            save = ack("campaign.save", 1)
            # A post-save status must contain different Next while Live held.
            def held_status():
                return next((r for r in reversed(rows(trace_path)) if r.get("phase") == "ack" and
                             r.get("method") == "presentation.status" and r["monotonic"] >= save["monotonic"]
                             and r.get("next", {}).get("markers") == 32), None)
            updated = wait_for(held_status, "saved Next with full atlas")
            assert updated["live"] == initial["public"] and updated["next"]["fogLabel"]
            ready()
            timing["saveToReadyObservedMs"] = round((time.monotonic() - save_start)*1000, 2)
            time.sleep(2)
            held_after = grab(PLAYER_BOUNDS)
            assert ImageChops.difference(held, held_after).getbbox() is None
            save_capture(held_after, "player-held-after-save")
            save_capture(gm_image(), "gm-next-ready")
            resume_start = time.monotonic()
            click(gm, RESUME)
            resumed = ack("presentation.resume", 1)
            full = wait_for(lambda: live(True, after=resumed["monotonic"]), "fully revealed public Live response")
            assert full["public"]["sha256"] != initial["public"]["sha256"]
            full_image = wait_for(lambda: (img if ink(img := grab(PLAYER_BOUNDS)) > 20000 else None),
                                  "fully revealed actual player pixels")
            timing["resumeToPlayerObservedMs"] = round((time.monotonic() - resume_start)*1000, 2)
            save_capture(full_image, "player-full")
            ready()
            time.sleep(1.5)

            def stop_while_delayed(method, occurrence, action, name, stop_occurrence):
                assert window("Player preview") is not None
                click(gm, action)
                delayed = wait_for(lambda: event(trace_path, method, "delayed", occurrence), f"{method} delayed real reply")
                assert not event(trace_path, method, "ack", occurrence)
                begin = time.monotonic()
                click(gm, STOP)
                wait_for(lambda: window("Player preview") is None, "immediate local player close", timeout=20)
                closed = time.monotonic()
                timing[name + "StopToCloseObservedMs"] = round((closed-begin)*1000, 2)
                save_capture(gm_image(), name + "-stop-before-ack")
                # The worker may still read a public DTO while completing
                # the in-flight operation. This is internal GM-host traffic,
                # not player exposure: verify the separate actual window
                # stays absent across that completion and authoritative Stop.
                def stopped_still_closed():
                    assert window("Player preview") is None
                    return event(trace_path, "presentation.stop", "ack", stop_occurrence)
                stopped = wait_for(stopped_still_closed, "authoritative Stop with player window still closed")
                assert stopped["ok"] and stopped["status"] == "stopped"
                delayed_ack = ack(method, occurrence)
                assert delayed["monotonic"] <= begin <= closed < delayed_ack["monotonic"] < stopped["monotonic"]
                timing[name + "ClosedBeforeAckObservedMs"] = round((delayed_ack["monotonic"]-closed)*1000, 2)
                timing[name + "InternalLiveRepliesBeforeStop"] = sum(
                    r.get("method") == "presentation.live" and r.get("phase") == "ack" and
                    delayed_ack["monotonic"] <= r["monotonic"] <= stopped["monotonic"] and bool(r.get("public"))
                    for r in rows(trace_path))
                ready()
                end = time.monotonic() + 2
                while time.monotonic() < end:
                    assert window("Player preview") is None
                    time.sleep(.08)
                save_capture(gm_image(), name + "-stopped-after-ack")

            stop_while_delayed("presentation.stage", 2, STAGE, "stage", 1)
            click(gm, PLAY)
            ack("presentation.play", 2)
            player()
            ready()
            time.sleep(2)
            click(gm, PAUSE)
            ack("presentation.pause", 2)
            ready()
            time.sleep(1.0)
            stop_while_delayed("presentation.resume", 2, RESUME, "resume", 2)
            native_rss = hwm(native.pid)
            host_pid = wait_for(lambda: next((r["pid"] for r in rows(trace_path) if r.get("phase") == "host"), None), "host pid")
            host_rss = hwm(host_pid)
            assert native_rss and host_rss
            native.terminate()
            native.wait(timeout=20)
            native = None
            wait_for(lambda: window("Campaign Manager") is None, "GM closed")
            wait_for(lambda: hwm(host_pid) is None, "owned host released writer", timeout=20)
            bench = benchmark_module()
            with bench.Host(host) as h:
                opened = h.edit("campaign.open", path=str(package))
                map_record = next(m for m in opened["campaign"]["maps"] if m["id"] == map_id)
                assert map_record["pins"] == pins, "camera/selection must not mutate landmarks"
                assert not opened["dirty"]
                ws = h.call("workspace.status")
                # Workspace state contains exact accepted camera persisted via
                # the real host, not merely the screenshot's displayed zoom.
                def tabs(tree):
                    if tree.get("kind") == "pane":
                        return tree["tabs"]
                    children = tree.get("children", [])
                    if not children:
                        children = [tree[k] for k in ("first", "second") if k in tree]
                    return [tab for child in children for tab in tabs(child)]
                tree = ws["state"]["working"]["tree"]
                map_tab = next(tab for tab in tabs(tree) if tab["destination"].get("recordId") == map_id)
                assert map_tab["position"]["camera"] == camera
                presenter = h.call("presentation.status")
                assert presenter["status"] == "stopped" and h.call("presentation.live") is None
                assert check_raster(presenter["live"], True) == full["public"]
                assert check_raster(presenter["next"], True) == full["public"]
            trace = rows(trace_path)
            sent = lambda m: sum(r.get("method") == m and r.get("phase") == "sent" for r in trace)
            assert sent("map.fog.paint") == 1 and sent("campaign.save") == 1
            assert sent("presentation.stage") == 2 and sent("presentation.resume") == 2 and sent("presentation.stop") == 2
            assert not any(r.get("method") in ("map.update", "map.visibility.set", "token.move", "asset.import") for r in trace)
            for method, name in (("presentation.stage", "initialStage"), ("campaign.save", "save"), ("presentation.resume", "initialResume")):
                start = event(trace_path, method, "sent", 1)
                done = event(trace_path, method, "ack", 1)
                timing[name + "ProxyWireObservedMs"] = round((done["monotonic"] - start["monotonic"]) * 1000, 2)
            report = {"fixture": {"width": WIDTH, "height": HEIGHT, "pins": PIN_COUNT, "visiblePins": 32},
                      "nativeSha256": file_digest(binary), "hostSha256": file_digest(host),
                      "observations": timing, "nativeMaxRssKiB": native_rss, "realHostMaxRssKiB": host_rss,
                      "acceptedCamera": camera, "selectedSyntheticPinIndex": 119,
                      "publicHalf": initial["public"], "publicFull": full["public"],
                      "measurement": "X11 observed pixel-change/window-close polling includes xdotool and screenshot cost; no frame-rate or budget claim; Linux per-process VmHWM excludes Xvfb/proxy"}
            (out / "report.json").write_text(json.dumps(report, indent=2) + "\n")
            print(f"Native large synthetic atlas proof passed: {out}")
        finally:
            if native is not None:
                # This process group contains only this test’s native/proxy/
                # host children. End it on failure before deleting the fixture.
                try:
                    os.killpg(native.pid, signal.SIGTERM)
                except ProcessLookupError:
                    pass
                try:
                    native.wait(timeout=20)
                except subprocess.TimeoutExpired:
                    os.killpg(native.pid, signal.SIGKILL)
                    native.wait(timeout=10)
            server.terminate()
            server.wait(timeout=10)


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Assertions must be enabled.")
    if sys.argv[1:] == ["serve"] and os.environ.get("CAMPAIGN_LARGE_ATLAS_PROXY") == "1":
        proxy()
    else:
        main()
