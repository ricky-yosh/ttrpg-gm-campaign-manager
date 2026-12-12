#!/usr/bin/python3
"""Private X11 acceptance for a read-only snapped square multipoint ruler.

Usage: CAMPAIGN_NATIVE_SCRIPTS=/repo/apps/campaign-native/scripts \
  verify-ruler-multipoint-x11.py /exact/sibling/campaign-native /new/evidence
The accepted synthetic square grid/calibration and paused preview are seeded
through the sibling CLI. GUI actions are live AT-SPI/X11 dispatches.
"""
import base64, hashlib, json, math, os, select, subprocess, sys, tempfile, time
from pathlib import Path

# Executed as CAMPAIGN_HOST by the native application. This relay forwards
# each app request exactly once and brackets map.measure with read-only
# snapshots from the same host session.
if os.environ.get("CAMPAIGN_RULER_PROXY") == "1":
    def proxy_call(child, request_id, method, params):
        child.stdin.write(json.dumps(dict(jsonrpc="2.0", id=request_id,
            method=method, params=params), separators=(",", ":")) + "\n")
        child.stdin.flush()
        line = child.stdout.readline()
        assert line, ("host exited before response", method)
        reply = json.loads(line)
        assert reply.get("id") == request_id and "result" in reply, (method, reply)
        return reply["result"]

    def proxy_main():
        real_host = os.environ["CAMPAIGN_REAL_HOST"]
        wire_path = Path(os.environ["CAMPAIGN_RULER_WIRE"])
        observation_path = Path(os.environ["CAMPAIGN_RULER_OBSERVATIONS"])
        child_env = {k:v for k,v in os.environ.items() if not k.startswith("CAMPAIGN_")}
        child = subprocess.Popen([real_host, "serve"], stdin=subprocess.PIPE,
            stdout=subprocess.PIPE, text=True, env=child_env, bufsize=1)
        internal_id = 9_000_000_000_000_000_000
        def observe(map_id):
            nonlocal internal_id
            result = {}
            for method, params in (
                ("campaign.inspect", {}), ("map.get", {"mapId":map_id}),
                ("workspace.status", {}), ("history.status", {}),
                ("presentation.status", {}), ("presentation.live", {}),
            ):
                internal_id -= 1
                result[method] = proxy_call(child, internal_id, method, params)
            return result
        try:
            with wire_path.open("w", buffering=1) as wire:
                for line in sys.stdin:
                    request = json.loads(line)
                    method, params = request["method"], request.get("params", {})
                    wire.write(json.dumps(dict(phase="sent", id=request.get("id"),
                        method=method, params=params), ensure_ascii=False) + "\n")
                    before = None
                    if method == "map.measure":
                        assert not observation_path.exists(), "second map.measure dispatch"
                        before = observe(params["mapId"])
                    child.stdin.write(line)
                    child.stdin.flush()
                    response_line = child.stdout.readline()
                    if not response_line:
                        break
                    reply = json.loads(response_line)
                    assert request.get("id") is not None and reply.get("id")==request["id"], (method, reply)
                    ack = dict(phase="ack", id=reply["id"], method=method, ok="result" in reply)
                    if method == "map.measure" and "result" in reply:
                        ack["result"] = reply["result"]
                    if "error" in reply:
                        ack["error"] = reply["error"]
                    wire.write(json.dumps(ack, ensure_ascii=False) + "\n")
                    if method == "map.measure":
                        assert "result" in reply, reply
                        after = observe(params["mapId"])
                        observation_path.write_text(json.dumps(dict(request=request,
                            response=reply, before=before, after=after),
                            indent=2, ensure_ascii=False) + "\n")
                    sys.stdout.write(response_line)
                    sys.stdout.flush()
        finally:
            try:
                child.stdin.close()
                child.wait(timeout=8)
            except (BrokenPipeError, subprocess.TimeoutExpired):
                child.terminate()
                try: child.wait(timeout=3)
                except subprocess.TimeoutExpired: child.kill(); child.wait()
    if len(sys.argv) > 1 and sys.argv[1] == "serve":
        proxy_main()
        raise SystemExit(0)

from gi.repository import Gio, GLib
from PIL import Image
from importlib.util import spec_from_file_location, module_from_spec

SCRIPTS = Path(os.environ.get("CAMPAIGN_NATIVE_SCRIPTS", Path(__file__).parent)).resolve()
assert SCRIPTS.is_dir(), "Set CAMPAIGN_NATIVE_SCRIPTS to apps/campaign-native/scripts"
sys.path.insert(0, str(SCRIPTS))
spec = spec_from_file_location("ruler_common", SCRIPTS / "verify-optimized-candidate-x11.py")
common = module_from_spec(spec)
spec.loader.exec_module(common)
A, ACTION, COMPONENT, TEXT = common.A, common.ACTION, common.COMPONENT, common.TEXT
PROPERTIES, DBUS, REGISTRY = common.PROPERTIES, common.DBUS, common.REGISTRY
ENABLED, FOCUSED = common.ENABLED, common.FOCUSED


def digest(path):
    with Path(path).open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def canonical(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":"), ensure_ascii=False)


def image_hashes(status):
    hashes = {}
    for name in ("live", "next"):
        frame = status.get(name)
        assert isinstance(frame, dict), (name, frame)
        url = frame.get("imageUrl")
        assert isinstance(url, str) and url.startswith("data:image/"), (name, frame.keys())
        pixels = base64.b64decode(url.split(",", 1)[1], validate=True)
        hashes[name] = dict(pixelSha256=hashlib.sha256(pixels).hexdigest(),
                            serializedSha256=hashlib.sha256(canonical(frame).encode()).hexdigest())
    return hashes


def stable_presenter_status(value):
    # Paused playback heartbeats can advance only elapsedMs. Keep all held
    # selections and frame DTOs exact.
    return {key:item for key,item in value.items() if key != "elapsedMs"}


def rect_for(access, gm):
    rows = [row for row in common.tree(access, gm, True)
            if row["id"] == "gm-map-canvas-image"]
    assert len(rows) == 1, rows
    row = rows[0]
    bounds = common.call(access, tuple(row["ref"]), COMPONENT, "GetExtents", GLib.Variant("(u)", (0,)))[0]
    x, y, width, height = bounds
    assert width > 300 and height > 200, bounds
    return tuple(bounds)


def locate(rows, key):
    matches = [row for row in rows if row.get("id") == key]
    assert len(matches) <= 1, (key, matches)
    return matches[0] if matches else None


def row_text(row):
    return (row.get("text") or row.get("name") or "") if row else ""


def rpc(host, env, requests):
    raw = "".join(json.dumps(dict(method=method, params=params), ensure_ascii=False) + "\n"
                   for method, params in requests)
    result = subprocess.run([str(host), "run"], input=raw, text=True, capture_output=True,
                            env=env, timeout=90, check=True)
    rows = [json.loads(line) for line in result.stdout.splitlines()]
    assert len(rows) == len(requests) and all("result" in row for row in rows), rows
    return [row["result"] for row in rows]


def direct_seed(host, env, package, map_id):
    with subprocess.Popen([str(host), "serve"], env=env, stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE, text=True, bufsize=1) as child:
        serial = revision = 0
        def request(method, **params):
            nonlocal serial, revision
            serial += 1
            child.stdin.write(json.dumps(dict(jsonrpc="2.0", id=serial,
                method=method, params=params), separators=(",", ":")) + "\n")
            child.stdin.flush()
            assert select.select([child.stdout], [], [], 40)[0], method
            response = json.loads(child.stdout.readline())
            assert response.get("id") == serial and "result" in response, (method, response)
            result = response["result"]
            if isinstance(result, dict):
                revision = result.get("revision", revision)
            return result
        opened = request("campaign.open", path=str(package), expectedRevision=0)
        campaign_id = opened["campaign"]["id"]
        changed = request("map.configure", mapId=map_id, expectedRevision=revision,
            grid=dict(mode="square", visible=True, size=50.0, offsetX=0.0,
                      offsetY=0.0, orientation="pointy"), snap=True)
        revision = changed["revision"]
        calibrated = request("map.calibrate", mapId=map_id, expectedRevision=revision,
            pointA=dict(x=.25, y=.25), pointB=dict(x=.625, y=.5),
            knownDistance=13.25, units="metres")
        revision = calibrated["revision"]
        saved = request("campaign.save", path=str(package), expectedRevision=revision)
        revision = saved.get("revision", revision)

        workspace = request("workspace.status")
        for destination in (dict(kind="directory", directory="maps"),
                            dict(kind="record", recordKind="map", recordId=map_id)):
            workspace = request("workspace.apply", campaignId=campaign_id,
                expectedWorkspaceRevision=workspace["workspaceRevision"],
                action=dict(kind="open", destination=destination))
        workspace = request("workspace.apply", campaignId=campaign_id,
            expectedWorkspaceRevision=workspace["workspaceRevision"], action=dict(kind="saveLayout"))

        status = request("presentation.status")
        selection = dict(kind="map", mapId=map_id)
        status = request("presentation.stage", campaignId=campaign_id,
            expectedPresentationRevision=status["presentationRevision"], selection=selection)
        status = request("presentation.status")
        status = request("presentation.play", campaignId=campaign_id,
            expectedPresentationRevision=status["presentationRevision"])
        status = request("presentation.status")
        status = request("presentation.pause", campaignId=campaign_id,
            expectedPresentationRevision=status["presentationRevision"])
        request("campaign.save", path=str(package), expectedRevision=revision)
        baseline, map_result, workspace, history, presenter, live = [
            request("campaign.inspect"), request("map.get", mapId=map_id),
            request("workspace.status"), request("history.status"),
            request("presentation.status"), request("presentation.live")]
        child.stdin.close()
        assert child.wait(timeout=20) == 0
    assert opened["path"] == str(package)
    assert baseline["campaign"]["id"] == campaign_id
    assert map_result["map"]["grid"] == dict(mode="square", visible=True, size=50.0,
        offsetX=0.0, offsetY=0.0, orientation="pointy")
    assert map_result["map"]["snap"] is True
    assert map_result["map"]["calibration"]["units"] == "metres"
    assert presenter["checkpointPaused"] is True and presenter["status"] == "paused", presenter
    assert isinstance(live, dict) and live.get("kind") == "map", live
    return dict(campaign=baseline, map=map_result, workspace=workspace,
                history=history, presenter=presenter, live=live), campaign_id


def observation_equal(before, after):
    for key in ("campaign.inspect", "map.get", "workspace.status", "history.status", "presentation.live"):
        assert before[key] == after[key], (key, before[key], after[key])
    assert stable_presenter_status(before["presentation.status"]) == stable_presenter_status(after["presentation.status"])
    assert before["presentation.live"] is None
    hashes = image_hashes(before["presentation.status"])
    assert hashes == image_hashes(after["presentation.status"])
    return hashes


def main():
    import argparse
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("native", type=Path)
    parser.add_argument("evidence", type=Path)
    args = parser.parse_args()
    native = args.native.absolute()
    host = native.with_name("campaign")
    assert native.name == "campaign-native" and native.is_file() and host.is_file()
    assert not native.is_symlink() and not host.is_symlink()
    assert os.access(native, os.X_OK) and os.access(host, os.X_OK)
    out = args.evidence.absolute()
    out.mkdir(parents=True, exist_ok=False)
    fixture_script = SCRIPTS / "map-fixture.py"
    hashes = dict(native=digest(native), host=digest(host), verifier=digest(Path(__file__)),
        optimizedHelper=digest(SCRIPTS/"verify-optimized-candidate-x11.py"),
        mapFixture=digest(fixture_script))
    report = dict(candidate=hashes, launches=[], scope="private Xvfb/AT-SPI synthetic acceptance; no physical monitor certification")
    processes, logs = [], []

    def log(name):
        stream = (out/name).open("w")
        logs.append(stream)
        return stream

    def launch(argv, env, **kwargs):
        process = subprocess.Popen(argv, env=env, **kwargs)
        processes.append(process)
        return process

    def firstline(process):
        assert select.select([process.stdout], [], [], 15)[0], process.args
        line = process.stdout.readline().strip()
        assert line, process.args
        return line

    def run(env, *argv, required=True):
        return subprocess.run([str(arg) for arg in argv], env=env, text=True,
            capture_output=True, check=required, timeout=25).stdout.strip()

    with tempfile.TemporaryDirectory(prefix="native-ruler-private-") as private_name:
        private = Path(private_name)
        for name in ("runtime", "cache", "config", "data", "state", "home", "caller"):
            (private/name).mkdir(mode=0o700)
        env = {k:v for k,v in os.environ.items() if not k.startswith("CAMPAIGN_")}
        for name in ("DISPLAY", "WAYLAND_DISPLAY", "WAYLAND_SOCKET", "XAUTHORITY",
                     "AT_SPI_BUS_ADDRESS", "DBUS_SESSION_BUS_ADDRESS", "DBUS_STARTER_ADDRESS",
                     "DBUS_STARTER_BUS_TYPE", "DESKTOP_STARTUP_ID", "XDG_ACTIVATION_TOKEN"):
            env.pop(name, None)
        env.update(HOME=str(private/"home"), XDG_RUNTIME_DIR=str(private/"runtime"),
            XDG_CACHE_HOME=str(private/"cache"), XDG_CONFIG_HOME=str(private/"config"),
            XDG_DATA_HOME=str(private/"data"), XDG_STATE_HOME=str(private/"state"),
            GSETTINGS_BACKEND="memory", NO_AT_BRIDGE="0")
        xdotool = os.environ.get("CAMPAIGN_XDOTOOL", "xdotool")
        xvfb = os.environ.get("CAMPAIGN_XVFB", "Xvfb")
        wm = os.environ.get("CAMPAIGN_X11_WM", "xfwm4")
        access = None
        app_process = None
        try:
            display = launch([xvfb, "-displayfd", "1", "-screen", "0", "3200x2300x24",
                "-nolisten", "tcp", "-ac"], env, stdout=subprocess.PIPE,
                stderr=log("xvfb.log"), text=True)
            display_number = firstline(display)
            assert display_number.isdigit(), display_number
            env["DISPLAY"] = ":" + display_number
            bus = launch(["dbus-daemon", "--session", "--nofork", "--print-address=1"], env,
                stdout=subprocess.PIPE, stderr=log("dbus.log"), text=True)
            env["DBUS_SESSION_BUS_ADDRESS"] = firstline(bus)
            session = common.connect(env["DBUS_SESSION_BUS_ADDRESS"])
            bus_ref = ("org.a11y.Bus", "/org/a11y/bus")
            common.call(session, bus_ref, PROPERTIES, "Set",
                GLib.Variant("(ssv)", ("org.a11y.Status", "IsEnabled", GLib.Variant("b", True))))
            env["AT_SPI_BUS_ADDRESS"] = common.call(session, bus_ref, "org.a11y.Bus", "GetAddress")[0]
            access = common.connect(env["AT_SPI_BUS_ADDRESS"])
            common.children(access, REGISTRY)
            launch([wm, "--compositor=off", "--replace"], env,
                stdout=log("wm.log"), stderr=subprocess.STDOUT)
            common.wait(lambda: "# 0x" in run(env, "xprop", "-root", "_NET_SUPPORTING_WM_CHECK", required=False),
                        "private window manager")

            package = out / "synthetic.campaign"
            fixture_output = subprocess.check_output([sys.executable, str(fixture_script), str(package)],
                env=dict(env, CAMPAIGN_HOST=str(host)), text=True, timeout=90)
            ids = json.loads(fixture_output)
            baseline, campaign_id = direct_seed(host, env, package, ids["map"])
            (out/"baseline.json").write_text(json.dumps(baseline, indent=2, ensure_ascii=False)+"\n")
            report["fixture"] = dict(package=str(package), mapId=ids["map"], campaignId=campaign_id,
                                     revision=baseline["map"]["revision"])

            wire_path = out/"wire.jsonl"
            observation_path = out/"measure-observations.json"
            native_env = dict(env, CAMPAIGN_HOST=str(Path(__file__).resolve()),
                CAMPAIGN_REAL_HOST=str(host), CAMPAIGN_RULER_PROXY="1",
                CAMPAIGN_RULER_WIRE=str(wire_path), CAMPAIGN_RULER_OBSERVATIONS=str(observation_path))
            app_process = launch([str(native), str(package)], native_env, cwd=private/"caller",
                stdout=log("native.log"), stderr=subprocess.STDOUT)
            assert os.path.samefile(f"/proc/{app_process.pid}/exe", native)
            report["launches"].append(dict(argv=app_process.args, pid=app_process.pid,
                                             cwd=str(private/"caller")))
            def window(title):
                found = run(env, xdotool, "search", "--onlyvisible", "--name", f"^{title}$", required=False).splitlines()
                assert len(found) <= 1, (title, found)
                return found[0] if found else None
            wid = common.wait(lambda: window("Campaign Manager"), "private native window")
            run(env, xdotool, "windowsize", wid, "1900", "2100")
            run(env, xdotool, "windowmove", wid, "10", "10")
            run(env, xdotool, "windowactivate", "--sync", wid)
            def registered():
                for ref in common.children(access, REGISTRY):
                    pid = common.call(access, (DBUS, "/org/freedesktop/DBus"), DBUS,
                        "GetConnectionUnixProcessID", GLib.Variant("(s)", (ref[0],)))[0]
                    if pid == app_process.pid:
                        return ref
            app_ref = common.wait(registered, "exact native AT-SPI application")
            gm = common.wait(lambda: next((ref for ref in common.children(access, app_ref)
                if common.props(access, ref).get("Name") == "Campaign Manager"), None), "native GM tree")

            def rows():
                return common.tree(access, gm, True)
            def keyed(key):
                return locate(rows(), key)
            def exact_click(key):
                def admitted():
                    row = keyed(key)
                    if not row or ENABLED not in row["states"] or ACTION not in row["interfaces"]:
                        return None
                    ref=tuple(row["ref"])
                    count=common.props(access,ref,ACTION)["NActions"]
                    assert 0 <= count <= 32
                    actions=[common.call(access,ref,ACTION,"GetName",
                        GLib.Variant("(i)",(index,)))[0] for index in range(count)]
                    return (row, actions.index("click")) if actions.count("click") == 1 else None
                row, index = common.wait(admitted, key+" unique enabled action")
                time.sleep(.15)
                current = keyed(key)
                assert current and current["ref"] == row["ref"]
                assert ENABLED in current["states"] and ACTION in current["interfaces"]
                current_ref=tuple(current["ref"])
                current_actions=[common.call(access,current_ref,ACTION,"GetName",
                    GLib.Variant("(i)",(i,)))[0]
                    for i in range(common.props(access,current_ref,ACTION)["NActions"])]
                assert current_actions.count("click")==1 and current_actions.index("click")==index
                assert common.call(access, tuple(current["ref"]), ACTION, "DoAction",
                    GLib.Variant("(i)", (index,)))[0], key
                return current
            def click_point(x, y):
                actual=(round(x),round(y))
                run(env, xdotool, "mousemove", "--sync", str(actual[0]), str(actual[1]))
                run(env, xdotool, "click", "1")
                return actual
            def wait_point_count(count):
                def found():
                    text = "\n".join(row_text(row) for row in rows())
                    return f"{count} / 256" in text
                common.wait(found, f"exact {count}-point local ruler path")
            def snapshot(label):
                tree = {"elements":rows()}
                (out/(label+".json")).write_text(json.dumps(tree, indent=2, ensure_ascii=False)+"\n")
                return tree
            def save_window(label):
                path = out/(label+".png")
                run(env, "import", "-window", wid, str(path))
                return path

            # Use an app-supplied package path; action admission and later map
            # mount observation prove the exact campaign has been opened.
            if keyed("open-campaign"):
                exact_click("open-campaign")
            common.wait(lambda:any(row.get("method")=="campaign.open" and row.get("phase")=="ack"
                for row in (json.loads(line) for line in wire_path.read_text().splitlines() if line)),
                "campaign open acknowledgement", 45)
            if not keyed("gm-map-canvas-image"):
                exact_click("workspace-maps")
                exact_click("directory-2-map-0")
            common.wait(lambda:keyed("gm-map-canvas-image") is not None, "accepted map canvas")
            if not keyed("map-tools-tools"):
                exact_click("toggle-map-tools")
            common.wait(lambda:keyed("map-tools-ruler") is not None, "map display tools mounted")
            exact_click("map-tools-ruler")
            exact_click("map-tools-metric-square-alternating-diagonals")
            exact_click("map-tools-snap-measurement")
            def stable_rect():
                first = rect_for(access, gm)
                time.sleep(.15)
                second = rect_for(access, gm)
                return first if first == second else None
            rect = common.wait(stable_rect, "stable accepted artwork extents")
            x0, y0, width, height = rect
            assert width > 300 and height > 200, rect
            points_px = ((100,100),(150,150),(200,100))
            point_events=[]
            for index, (px, py) in enumerate(points_px, 1):
                current_rect=common.wait(stable_rect,"stable current map artwork extents")
                assert current_rect==rect,(current_rect,rect)
                screen=click_point(x0+px/400*width, y0+py/300*height)
                point_events.append(dict(imagePixel=[px,py],screenPixel=screen,rect=rect))
                wait_point_count(index)
            ready_tree = snapshot("ruler-ready")
            ready_measure = [r for r in ready_tree["elements"] if r.get("id")=="map-tools-measure"]
            assert len(ready_measure)==1 and ENABLED in ready_measure[0]["states"]
            assert rect_for(access, gm)==rect
            exact_click("map-tools-measure")
            def accepted_result():
                tree = rows()
                result = locate(tree, "map-tools-ruler-result")
                return tree if result and "square-alternating-diagonals" in row_text(result) else None
            measured_rows = common.wait(accepted_result, "host-accepted multi-segment ruler result", 45)
            measured_tree={"elements":measured_rows}
            (out/"ruler-measured-tree.json").write_text(json.dumps(measured_tree,indent=2,ensure_ascii=False)+"\n")
            save_window("ruler-measured")
            measured_text="\n".join(row_text(row) for row in measured_rows)

            wire=[json.loads(line) for line in wire_path.read_text().splitlines() if line.endswith("}")]
            assert len(wire)%2==0
            for sent, ack in zip(wire[::2],wire[1::2],strict=True):
                assert sent["phase"]=="sent" and ack["phase"]=="ack" and sent["method"]==ack["method"] and sent["id"]==ack["id"] and ack["ok"],(sent,ack)
            sent_measure=[row for row in wire if row.get("phase")=="sent" and row.get("method")=="map.measure"]
            ack_measure=[row for row in wire if row.get("phase")=="ack" and row.get("method")=="map.measure"]
            assert len(sent_measure)==len(ack_measure)==1
            params=sent_measure[0]["params"]
            assert params.keys()=={"mapId","points","metric","snap"}
            assert params["mapId"]==ids["map"] and params["metric"]=="square-alternating-diagonals" and params["snap"] is True
            assert len(params["points"])==3 and len({(p["x"],p["y"]) for p in params["points"]})==3
            expected=[(.25,100/300),(.375,.5),(.5,100/300)]
            for got,want in zip(params["points"],expected,strict=True):
                assert abs(got["x"]-want[0])<.006 and abs(got["y"]-want[1])<.006,(got,want)
            assert observation_path.is_file()
            observation=json.loads(observation_path.read_text())
            result=observation["response"]["result"]
            before,after=observation["before"],observation["after"]
            held_hashes=observation_equal(before,after)
            assert result["revision"]==before["map.get"]["revision"] and result["mapId"]==ids["map"]
            assert result["metric"]==params["metric"] and result["units"]=="cells"
            assert result["snapRequested"] is True and result["snapped"] is True
            raw_grid=before["map.get"]["map"]["grid"]
            expected_grid=dict(mode=raw_grid["mode"],visible=raw_grid["visible"],
                orientation=raw_grid["orientation"],size=raw_grid["size"],sizeUnit="imagePixels",
                sizeMeaning="squareSideLength",centerSpacing=dict(x=raw_grid["size"],y=raw_grid["size"]),
                offset=dict(x=raw_grid["offsetX"],y=raw_grid["offsetY"]),offsetUnit="imagePixels",
                offsetMeaning="centerOfCellZeroZero")
            assert result["grid"]==expected_grid and raw_grid["mode"]=="square" and raw_grid["size"]==50.0
            assert result["calibration"]==before["map.get"]["map"]["calibration"]
            assert result["calibration"]["units"]=="metres"
            points=result["points"]
            expected_effective=[{"x":.25,"y":100/300},{"x":.375,"y":.5},{"x":.5,"y":100/300}]
            assert len(points)==3 and points==expected_effective,(points,expected_effective)
            segments=result["segments"]
            assert len(segments)==2
            for index, segment in enumerate(segments):
                assert segment["from"]==points[index] and segment["to"]==points[index+1]
                assert segment["units"]=="cells" and segment["fromCell"] is not None and segment["toCell"] is not None
                assert segment["diagonalSteps"]==1
                assert math.isfinite(segment["imageDistance"]) and segment["imageDistance"]>0
                assert math.isfinite(segment["distance"]) and segment["distance"]>=0
            assert segments[0]["toCell"]==segments[1]["fromCell"]
            assert [s["distance"] for s in segments]==[1.0,2.0]
            assert [s["nextDiagonalCost"] for s in segments]==[2,1]
            assert math.isclose(sum(s["imageDistance"] for s in segments),result["imageTotal"],rel_tol=1e-12,abs_tol=1e-12)
            assert sum(s["distance"] for s in segments)==result["total"]==3.0
            assert f"square-alternating-diagonals · {result['total']:.3f} cells · snapped: true" in measured_text
            assert f"Segment 1: {segments[0]['distance']:.3f} cells" in measured_text
            assert f"Segment 2: {segments[1]['distance']:.3f} cells" in measured_text

            # Local Cancel is observed after the in-memory/raw/held comparison.
            exact_click("map-tools-discard")
            common.wait(lambda:locate(rows(),"map-tools-ruler-result") is None,
                        "local ruler Cancel clears result")
            cancelled=snapshot("ruler-cancelled")
            assert "Display-tool draft discarded" in "\n".join(row_text(r) for r in cancelled["elements"])
            methods=[row["method"] for row in wire if row["phase"]=="sent"]
            mindex=methods.index("map.measure")
            assert methods.count("map.measure")==1
            assert methods.count("campaign.save")==0
            assert not set(methods[mindex+1:]) & {"map.configure","map.calibrate","map.fog.paint",
                "campaign.save","campaign.saveCopy","presentation.stage","presentation.resume"}
            mutation_methods=set(rpc(host,env,[("system.describe",{})])[0]["mutations"])
            post_measure=[m for m in methods[mindex+1:] if m in mutation_methods and m!="presentation.heartbeat"]
            assert not post_measure, post_measure

            # Reopen preserves a stopped paused checkpoint, never starts
            # the Player output. A second Stop would be a local no-op.
            assert before["presentation.status"]["status"]=="stopped"
            assert before["presentation.status"]["checkpointPaused"] is True
            run(env,xdotool,"windowactivate","--sync",wid)
            run(env,xdotool,"key","alt+F4")
            assert app_process.wait(timeout=30)==0
            closed_wire=[json.loads(line) for line in wire_path.read_text().splitlines()]
            assert len(closed_wire)%2==0
            for sent,ack in zip(closed_wire[::2],closed_wire[1::2],strict=True):
                assert sent["phase"]=="sent" and ack["phase"]=="ack" and sent["method"]==ack["method"] and sent["id"]==ack["id"] and ack["ok"]
            closed_methods=[row["method"] for row in closed_wire if row["phase"]=="sent"]
            assert closed_methods.count("map.measure")==1 and closed_methods.count("campaign.save")==0
            assert not set(closed_methods[mindex+1:]) & mutation_methods

            final=rpc(host,env,[("campaign.open",dict(path=str(package),expectedRevision=0)),
                ("campaign.inspect",{}),("map.get",dict(mapId=ids["map"])),
                ("workspace.status",{}),("history.status",{}),
                ("presentation.status",{}),("presentation.live",{})])
            assert final[0]["path"]==str(package)
            final_state=dict(zip(("campaign.inspect","map.get","workspace.status","history.status",
                                  "presentation.status","presentation.live"),final[1:],strict=True))
            (out/"stopped-readback.json").write_text(json.dumps(final_state,indent=2,ensure_ascii=False)+"\n")
            for key in ("campaign.inspect","map.get","history.status"):
                assert final_state[key]==before[key],("stopped readback",key)
            # Workspace tokens are session-local. The exact working/saved
            # layout and all other fields must survive the independent open.
            workspace_before=before["workspace.status"]
            workspace_after=final_state["workspace.status"]
            assert workspace_after["workspaceRevision"]==1
            assert {k:v for k,v in workspace_after.items() if k!="workspaceRevision"}=={k:v for k,v in workspace_before.items() if k!="workspaceRevision"}
            assert final_state["presentation.status"]["status"]=="stopped"
            assert final_state["presentation.live"] is None
            assert final_state["presentation.status"]["checkpointPaused"] is True
            assert image_hashes(final_state["presentation.status"])==held_hashes
            assert final_state["map.get"]["map"]==baseline["map"]["map"]
            assert hashes==dict(native=digest(native),host=digest(host),verifier=digest(Path(__file__)),
                optimizedHelper=digest(SCRIPTS/"verify-optimized-candidate-x11.py"),
                mapFixture=digest(fixture_script))
            report.update(passed=True,result=result,request=params,pausedCheckpointFrameHashes=held_hashes,
                rawCampaignHistoryWorkspaceUnchanged=True,stoppedReadback=True,
                applicationMethods=closed_methods,postMeasureMutations=post_measure,
                artworkRect=rect,pointEvents=point_events,
                measuredScreenshotSha256=digest(out/"ruler-measured.png"))
        except Exception as error:
            report.update(passed=False,error=repr(error))
            if access is not None and app_process is not None and app_process.poll() is None:
                try:
                    rows=common.tree(access,gm,True)
                    (out/"failed-tree.json").write_text(json.dumps(rows,indent=2,ensure_ascii=False)+"\n")
                    run(env,"import","-window",wid,str(out/"failed-window.png"),required=False)
                except Exception: pass
            raise
        finally:
            report["candidateAfter"]={"native":digest(native),"host":digest(host)}
            (out/"report.json").write_text(json.dumps(report,indent=2,ensure_ascii=False)+"\n")
            for process in reversed(processes):
                if process.poll() is None: process.terminate()
            for process in reversed(processes):
                try: process.wait(timeout=8)
                except subprocess.TimeoutExpired: process.kill(); process.wait()
            for stream in logs: stream.close()
    assert report.get("candidateAfter")==dict(native=hashes["native"],host=hashes["host"])
    print("PASS private X11 square multipoint ruler, one host measure, local Cancel, held/raw equality, stopped readback")


if __name__ == "__main__":
    main()
