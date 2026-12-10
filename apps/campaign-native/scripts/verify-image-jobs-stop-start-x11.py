#!/usr/bin/env python3
"""Dynamically gated private X11 proof for Stop during a held image Start.

Only synthetic campaign data is used. One Start is held at the transparent
host relay, one semantic Stop is admitted after observed immediate clearing,
and every host request/ack is correlated by the relay's unique wireId.
"""
import json
import os
from pathlib import Path
import select
import subprocess
import sys
import tempfile
import time
from importlib.util import module_from_spec, spec_from_file_location

from gi.repository import Gio, GLib
from presenter_mode_proof import return_gm_after_play

out, package, artwork, wire = map(Path, sys.argv[1:5])
binary = Path(os.environ["CAMPAIGN_NATIVE_BIN"]).resolve(strict=True)
host = Path(os.environ["CAMPAIGN_REAL_HOST"]).resolve(strict=True)
proxy = Path(os.environ["IMAGE_JOB_PROXY_SCRIPT"]).resolve(strict=True)
release = out / "release-start"
assert not release.exists() and not wire.exists()

spec = spec_from_file_location("sibling_proof", Path(__file__).with_name("verify-optimized-candidate-x11.py"))
common = module_from_spec(spec)
spec.loader.exec_module(common)
A, ACTION, COMPONENT, TEXT = common.A, common.ACTION, common.COMPONENT, common.TEXT
PROPERTIES, DBUS, REGISTRY = common.PROPERTIES, common.DBUS, common.REGISTRY
ENABLED, FOCUSED, EDITABLE = common.ENABLED, common.FOCUSED, common.EDITABLE

procs, logs, admissions = [], [], []


def main():
    env = {k: v for k, v in os.environ.items() if not k.startswith("CAMPAIGN_")}
    for key in ("DISPLAY", "WAYLAND_DISPLAY", "WAYLAND_SOCKET", "XAUTHORITY", "AT_SPI_BUS_ADDRESS",
                "DBUS_SESSION_BUS_ADDRESS", "DBUS_STARTER_ADDRESS", "DBUS_STARTER_BUS_TYPE",
                "DESKTOP_STARTUP_ID", "XDG_ACTIVATION_TOKEN", "CAMPAIGN_DEVELOPMENT_FIXTURE_PATH"):
        env.pop(key, None)

    def log(path):
        stream = path.open("w")
        logs.append(stream)
        return stream

    def launch(argv, *, child_env=env, **kwargs):
        process = subprocess.Popen([str(x) for x in argv], env=child_env, **kwargs)
        procs.append(process)
        return process

    def run(*argv, required=True, timeout=20):
        return subprocess.run([str(x) for x in argv], env=env, text=True, capture_output=True,
                              check=required, timeout=timeout).stdout.strip()

    xdotool = os.environ.get("CAMPAIGN_XDOTOOL", "xdotool")

    def xdo(*argv, required=True):
        return run(xdotool, *argv, required=required)

    def window(title):
        matches = xdo("search", "--onlyvisible", "--name", f"^{title}$", required=False).splitlines()
        assert len(matches) <= 1, (title, matches)
        return matches[0] if matches else None

    def child_pids(parent):
        return [int(value) for value in run("ps", "-o", "pid=", "--ppid", str(parent), required=False).split()]

    def argv(pid):
        try:
            return [os.fsdecode(arg) for arg in Path(f"/proc/{pid}/cmdline").read_bytes().rstrip(b"\0").split(b"\0")]
        except FileNotFoundError:
            return []

    def proxy_child():
        for pid in child_pids(native.pid):
            args = argv(pid)
            if str(proxy) in args and args[-1:] == ["serve"]:
                return pid, args
        return None

    def exact_host_child():
        child = proxy_child()
        if not child:
            return None
        for pid in child_pids(child[0]):
            try:
                if os.path.samefile(f"/proc/{pid}/exe", host) and argv(pid) == [str(host), "serve"]:
                    return dict(proxyPid=child[0], proxyArgv=child[1], hostPid=pid, hostArgv=argv(pid))
            except FileNotFoundError:
                continue
        return None

    def startup(process):
        assert select.select([process.stdout], [], [], 15)[0], "private service startup timeout"
        value = process.stdout.readline().strip()
        assert value
        return value

    def connect(address):
        flags = Gio.DBusConnectionFlags.AUTHENTICATION_CLIENT | Gio.DBusConnectionFlags.MESSAGE_BUS_CONNECTION
        return Gio.DBusConnection.new_for_address_sync(address, flags, None, None)

    def wait(observe, description, seconds=30):
        deadline = time.monotonic() + seconds
        while time.monotonic() < deadline:
            try:
                result = observe()
                if result:
                    return result
            except (GLib.Error, OSError, KeyError, IndexError, StopIteration):
                pass
            time.sleep(.08)
        raise AssertionError("Timed out: " + description)

    def wire_rows():
        if not wire.exists():
            return []
        rows = []
        for line in wire.read_text().splitlines():
            try:
                rows.append(json.loads(line))
            except json.JSONDecodeError:
                continue
        return rows

    def correlated():
        rows = wire_rows()
        sent = [r for r in rows if r["phase"] == "sent"]
        ack = [r for r in rows if r["phase"] == "ack"]
        return {r["wireId"]: r for r in sent}, {r["wireId"]: r for r in ack}

    def settled_wire():
        sent, ack = correlated()
        return len(sent) == len(ack) and set(sent) == set(ack)

    def one_wire(method, phase, predicate=lambda row: True):
        found = [r for r in wire_rows() if r["method"] == method and r["phase"] == phase and predicate(r)]
        assert len(found) <= 1, (method, phase, found)
        return found[0] if found else None

    def text_of(row):
        return row.get("text") or row.get("name", "")

    def snapshot_rows(access, gm):
        return common.tree(access, gm, True)

    def create_tree(rows):
        return {"elements": [{"text": text_of(row)} for row in rows if text_of(row)]}

    with tempfile.TemporaryDirectory(prefix="image-job-stop-x11-") as private_dir:
        private = Path(private_dir)
        for name in ("runtime", "cache", "config", "data", "state", "home", "caller"):
            (private / name).mkdir(mode=0o700)
        env.update(XDG_RUNTIME_DIR=str(private / "runtime"), XDG_CACHE_HOME=str(private / "cache"),
                   XDG_CONFIG_HOME=str(private / "config"), XDG_DATA_HOME=str(private / "data"),
                   XDG_STATE_HOME=str(private / "state"), HOME=str(private / "home"),
                   GSETTINGS_BACKEND="memory", NO_AT_BRIDGE="0")
        trace = {"candidate": {"campaign-native": common.digest(binary), "campaign": common.digest(host)},
                 "actions": [], "checks": [], "wireIds": []}
        native = None
        try:
            xvfb = launch([os.environ.get("CAMPAIGN_XVFB", "Xvfb"), "-displayfd", "1", "-screen", "0",
                           "3000x2000x24", "-nolisten", "tcp", "-ac"], stdout=subprocess.PIPE,
                          stderr=log(out / "stop-start-xvfb.log"), text=True)
            display = startup(xvfb)
            assert display.isdigit()
            env["DISPLAY"] = ":" + display
            bus = launch(["dbus-daemon", "--session", "--nofork", "--print-address=1"], stdout=subprocess.PIPE,
                         stderr=log(out / "stop-start-dbus.log"), text=True)
            env["DBUS_SESSION_BUS_ADDRESS"] = startup(bus)
            session = connect(env["DBUS_SESSION_BUS_ADDRESS"])
            bus_ref = ("org.a11y.Bus", "/org/a11y/bus")
            common.call(session, bus_ref, PROPERTIES, "Set",
                        GLib.Variant("(ssv)", ("org.a11y.Status", "IsEnabled", GLib.Variant("b", True))))
            env["AT_SPI_BUS_ADDRESS"] = common.call(session, bus_ref, "org.a11y.Bus", "GetAddress")[0]
            access = connect(env["AT_SPI_BUS_ADDRESS"])
            common.children(access, REGISTRY)
            wm = launch([os.environ.get("CAMPAIGN_X11_WM", "xfwm4"), "--compositor=off", "--replace"],
                        stdout=log(out / "stop-start-wm.log"), stderr=subprocess.STDOUT)
            wait(lambda: "# 0x" in run("xprop", "-root", "_NET_SUPPORTING_WM_CHECK", required=False),
                 "private window manager")

            child_env = dict(env, CAMPAIGN_HOST=str(proxy), CAMPAIGN_REAL_HOST=str(host),
                             CAMPAIGN_NATIVE_BIN=str(binary), IMAGE_JOB_PROXY_MODE="stop-start-dynamic",
                             IMAGE_JOB_WIRE=str(wire), IMAGE_JOB_RELEASE=str(release))
            native = launch([binary, package], child_env=child_env, cwd=private / "caller",
                            stdout=log(out / "stop-start-native.log"), stderr=subprocess.STDOUT)
            assert os.path.samefile(f"/proc/{native.pid}/exe", binary)
            gm_window = wait(lambda: window("Campaign Manager"), "exact GM window")
            xdo("windowsize", gm_window, "1700", "1600")
            xdo("windowmove", gm_window, "10", "10")
            xdo("windowactivate", "--sync", gm_window)
            app_ref = wait(lambda: next((ref for ref in common.children(access, REGISTRY)
                if common.call(access, (DBUS, "/org/freedesktop/DBus"), DBUS, "GetConnectionUnixProcessID",
                               GLib.Variant("(s)", (ref[0],)))[0] == native.pid), None),
                "native process AT-SPI registration")
            gm = wait(lambda: next((ref for ref in common.children(access, app_ref)
                if common.props(access, ref).get("Name") == "Campaign Manager"), None), "GM tree")

            def rows():
                return snapshot_rows(access, gm)

            def keyed(key):
                found = [row for row in rows() if row["id"] == key]
                assert len(found) <= 1, (key, found)
                return found[0] if found else None

            def value(key):
                row = keyed(key)
                if not row:
                    return None
                if "text" in row:
                    return row["text"]
                if TEXT in row["interfaces"]:
                    return common.call(access, tuple(row["ref"]), TEXT, "GetText", GLib.Variant("(ii)", (0, -1)))[0]
                return row["name"]

            def has_text(expected):
                return any(text_of(row) == expected for row in rows())

            def click(key, precondition=lambda: True):
                def ready():
                    if not precondition():
                        return None
                    first = keyed(key)
                    if not first or ENABLED not in first["states"] or ACTION not in first["interfaces"]:
                        return None
                    actions = [common.call(access, tuple(first["ref"]), ACTION, "GetName",
                                           GLib.Variant("(i)", (i,)))[0]
                               for i in range(common.props(access, tuple(first["ref"]), ACTION)["NActions"])]
                    if actions.count("click") != 1:
                        return None
                    current = keyed(key)
                    if (not current or current["ref"] != first["ref"] or current["name"] != first["name"]
                            or ENABLED not in current["states"] or ACTION not in current["interfaces"]
                            or not precondition()):
                        return None
                    actions_now = [common.call(access, tuple(current["ref"]), ACTION, "GetName",
                                               GLib.Variant("(i)", (i,)))[0]
                                   for i in range(common.props(access, tuple(current["ref"]), ACTION)["NActions"])]
                    if actions_now != actions:
                        return None
                    return current, actions
                control, actions = wait(ready, "current unique enabled " + key)
                ref = tuple(control["ref"])
                entry = {"key": key, "ref": list(ref), "name": control["name"], "states": control["states"],
                         "actionNames": actions, "dispatchResult": None}
                admissions.append(entry)
                result = common.call(access, ref, ACTION, "DoAction",
                                     GLib.Variant("(i)", (actions.index("click"),)))[0]
                entry["dispatchResult"] = bool(result)
                trace["actions"].append(entry)
                (out / "stop-start-diagnostic.json").write_text(json.dumps(trace, indent=2) + "\n")
                assert result, (key, entry)
                return entry

            def set_field(key, text):
                # Rune empty fields can omit Text/EditableText interfaces
                # until the first literal. Require exact label, role, local
                # enabled/editable state and known-empty contents, then
                # one focus and one literal input; no semantic retry.
                names = {"new-map-name":"Map name", "map-image-path":"Artwork file path"}
                editable_text = "org.a11y.atspi.EditableText"
                def editable_empty():
                    row = keyed(key)
                    if not row or row["name"] != names[key] or EDITABLE not in row["states"] or ENABLED not in row["states"]:
                        return None
                    if common.call(access, tuple(row["ref"]), A, "GetRole")[0] != 79:
                        return None
                    interfaces = set(row["interfaces"])
                    if interfaces & {TEXT, editable_text}:
                        if not {TEXT, editable_text} <= interfaces or value(key) != "":
                            return None
                    elif row.get("text") not in (None, ""):
                        return None
                    return row
                xdo("windowactivate", "--sync", gm_window)
                row = wait(editable_empty, "exact empty editable field " + key)
                ref = tuple(row["ref"])
                assert common.call(access, ref, COMPONENT, "GrabFocus")[0]
                wait(lambda: (r := editable_empty()) and FOCUSED in r["states"]
                     and int(xdo("getwindowfocus"), 0) == int(gm_window, 0), key + " exact focused empty field")
                xdo("type", "--clearmodifiers", "--delay", "35", text)
                wait(lambda: (r := keyed(key)) and r["name"] == names[key]
                     and EDITABLE in r["states"] and {TEXT, editable_text} <= set(r["interfaces"])
                     and value(key) == text, "exact literal in " + key)

            def ack_rows():
                sent, ack = correlated()
                return sent, ack

            def get_reply(wire_id):
                sent, ack = ack_rows()
                if wire_id not in sent or wire_id not in ack:
                    return None
                return sent[wire_id], ack[wire_id]

            def exactly_one(method, phase):
                return [row for row in wire_rows() if row["method"] == method and row["phase"] == phase]

            # Open campaign and stage a public NPC to create a genuine live
            # Player window before authoring the explicit map image draft.
            click("open-campaign")
            wait(lambda: exactly_one("campaign.open", "ack"), "campaign open ack")
            exact_sibling = wait(exact_host_child, "exact campaign sibling behind transparent relay")
            trace["checks"].append({"exactHostChild": exact_sibling,
                                    "nativeArgv": argv(native.pid)})
            wait(lambda: keyed("npc-0"), "synthetic NPC row")
            click("npc-0")
            wait(lambda: value("selected-npc") == "Public Guide" or has_text("Public Guide"), "selected synthetic NPC")
            click("stage-npc")
            stage_ack = wait(lambda: one_wire("presentation.stage", "ack", lambda row: row.get("ok") is True), "one successful stage ack")
            stage_request = one_wire("presentation.stage", "sent")
            assert stage_request and stage_request["jsonRpcId"] == stage_ack["jsonRpcId"]
            assert stage_request["params"]["selection"]["kind"] == "npc"
            click("play")
            play_ack = wait(lambda: one_wire("presentation.play", "ack", lambda row: row.get("ok") is True), "one successful Play ack")
            play_request = one_wire("presentation.play", "sent")
            assert play_request and play_request["jsonRpcId"] == play_ack["jsonRpcId"]
            assert play_request["params"]["campaignId"] == stage_request["params"]["campaignId"]
            player = wait(lambda: window("Player preview"), "separate Player window")
            xdo("windowmove", player, "1800", "30")
            xdo("windowactivate", "--sync", gm_window)
            return_gm_after_play(access, gm)
            wait(lambda: 20 in keyed("shell-mode-gm")["states"], "exact GM mode after Play")

            # Navigate Maps once; wait for its exact workspace request/ack and
            # mounted map-create control before beginning any image operation.
            wait(settled_wire, "all current host requests settled")
            def pane_by_id(node, pane_id):
                if node.get("kind") == "pane":
                    return node if node.get("id") == pane_id else None
                if node.get("kind") == "split":
                    return pane_by_id(node.get("first", {}), pane_id) or pane_by_id(node.get("second", {}), pane_id)
                return None

            def active_focused_tab(result):
                working = result.get("state", {}).get("working", {})
                pane_id = working.get("focusedPane")
                node = pane_by_id(working.get("tree", {}), pane_id)
                if not node or node.get("activeTab") is None:
                    return None, pane_id
                matches = [tab for tab in node.get("tabs", []) if tab.get("id") == node["activeTab"]]
                return (matches[0] if len(matches) == 1 else None), pane_id

            def current_workspace_status():
                rows_wire = wire_rows()
                sent = {r.get("wireId"): r for r in rows_wire
                        if r.get("method") in ("workspace.status", "workspace.apply") and r.get("phase") == "sent"}
                for row in reversed(rows_wire):
                    if row.get("method") not in ("workspace.status", "workspace.apply") or row.get("phase") != "ack" or not row.get("ok"):
                        continue
                    request = sent.get(row.get("wireId"))
                    result = row.get("result", {})
                    if (request and request.get("method") == row.get("method")
                            and request.get("jsonRpcId") == row.get("jsonRpcId")
                            and result.get("campaignId") and isinstance(result.get("workspaceRevision"), int)):
                        working = result.get("state", {}).get("working", {})
                        focused = working.get("focusedPane")
                        pane = pane_by_id(working.get("tree", {}), focused)
                        if pane:
                            return row, pane, focused
                return None

            before_status = wait(current_workspace_status, "current focused workspace status")
            before_map = len(wire_rows())
            click("workspace-maps", lambda: settled_wire() and current_workspace_status() == before_status)

            def maps_ack():
                records = wire_rows()[before_map:]
                sent_ids = {r["wireId"]: r for r in records if r["phase"] == "sent"}
                for row in records:
                    if row["phase"] != "ack" or row["method"] != "workspace.apply":
                        continue
                    request = sent_ids.get(row["wireId"])
                    if not request or request.get("jsonRpcId") != row.get("jsonRpcId"):
                        continue
                    if not row.get("ok") or row.get("error"):
                        continue
                    action = request.get("params", {}).get("action", {})
                    if action != {"kind": "open", "destination": {"kind": "directory", "directory": "maps"},
                                  "paneId": None}:
                        continue
                    expected_revision = request.get("params", {}).get("expectedWorkspaceRevision")
                    campaign_id = request.get("params", {}).get("campaignId")
                    if not campaign_id or not isinstance(expected_revision, int):
                        continue
                    pre_status, pre_pane, pre_focused = before_status
                    pre_result = pre_status.get("result", {})
                    if (pre_result.get("campaignId") != campaign_id
                            or pre_result.get("workspaceRevision") != expected_revision
                            or pre_focused != pre_pane.get("id")):
                        continue
                    post = row.get("result", {})
                    tab, focused = active_focused_tab(post)
                    if (post.get("campaignId") == campaign_id and focused == pre_focused
                            and post.get("workspaceRevision") == expected_revision + 1 and tab
                            and tab.get("destination") == {"kind": "directory", "directory": "maps"}):
                        return request, row, tab, pre_status
                return None

            map_open = wait(maps_ack, "exact Maps workspace request/ack", 45)
            trace["checks"].append({"mapsRequest": map_open[0], "mapsAck": map_open[1],
                                    "activeTab": map_open[2], "preApplyWorkspaceStatus": map_open[3]})
            wait(lambda: (row := keyed("new-map")) and ENABLED in row["states"], "settled New map control")
            click("new-map")
            wait(lambda:keyed("new-map-name") and keyed("map-image-path"), "map draft fields")
            set_field("new-map-name", "Prepared map")
            set_field("map-image-path", str(artwork))
            wait(lambda: has_text("No prepared image") and value("new-map-name") == "Prepared map"
                 and value("map-image-path") == str(artwork), "exact local image draft path/name")
            assert not exactly_one("operation.start", "sent")

            # Exactly one Start dispatch. The relay forwards it to the exact
            # candidate sibling, receives the successful Running receipt, and
            # then holds that one response until immediate Stop is proven.
            click("new-map-image", lambda: value("new-map-name") == "Prepared map"
                  and value("map-image-path") == str(artwork) and has_text("No prepared image"))
            delayed_start = wait(lambda: one_wire("operation.start", "delayed"), "held successful image Start", 30)
            start_wire_id = delayed_start["wireId"]
            start_identity = delayed_start["identity"]
            assert start_identity and start_wire_id
            start_request = one_wire("operation.start", "sent")
            assert start_request and start_request["wireId"] == start_wire_id
            assert not one_wire("operation.start", "ack")
            assert has_text("Preparing image… no record or asset has changed.")
            cancel_button = keyed("new-map-cancel-image")
            assert cancel_button and ENABLED in cancel_button["states"]
            assert window("Player preview")
            early_rows = rows()
            early_tree = create_tree(early_rows)
            assert any("Preparing image… no record or asset has changed." in x["text"] for x in early_tree["elements"])
            assert not one_wire("presentation.stop", "sent") and not one_wire("operation.cancel", "sent")

            # One Stop while Start is still unacknowledged. Observe immediate
            # Player closure and local status before releasing the held reply.
            click("stop", lambda: not one_wire("operation.start", "ack")
                  and not one_wire("presentation.stop", "sent") and window("Player preview") is not None)
            wait(lambda: not window("Player preview"), "Player cleared immediately")
            wait(lambda: any("Player cleared immediately. Waiting for authoritative Stop" in text_of(r)
                             for r in rows()), "exact immediate Stop status")
            assert not one_wire("operation.start", "ack")
            assert not one_wire("presentation.stop", "sent")
            assert not one_wire("operation.cancel", "sent")
            held_rows = rows()
            held_tree = create_tree(held_rows)
            assert any("Player cleared immediately. Waiting for authoritative Stop" in x["text"]
                       for x in held_tree["elements"])
            (out / "stop-start.0.json").write_text(json.dumps(held_tree, indent=2, ensure_ascii=False) + "\n")
            run("import", "-window", gm_window, out / "stop-start.0.png")
            (out / "stop-start-held-wire.jsonl").write_text("".join(json.dumps(row) + "\n" for row in wire_rows()))
            trace["checks"].append({"heldStartWireId": start_wire_id, "identity": start_identity,
                                    "earlyTree": "stop-start.0.json", "playerGone": True,
                                    "startAckBeforeRelease": False, "stopBeforeRelease": False,
                                    "operationCancel": False})
            (out / "stop-start-diagnostic.json").write_text(json.dumps(trace, indent=2) + "\n")
            release.touch(exist_ok=False)

            def start_ack():
                value = get_reply(start_wire_id)
                if not value:
                    return None
                request, ack = value
                if ack["method"] != "operation.start" or not ack["ok"]:
                    return None
                assert ack.get("identity") == start_identity
                return request, ack

            start_pair = wait(start_ack, "exact held Start ack after release", 45)
            trace["checks"].append({"releasedStartRequest": start_pair[0], "releasedStartAck": start_pair[1]})

            def stop_ack():
                sent = [row for row in wire_rows() if row["method"] == "presentation.stop" and row["phase"] == "sent"]
                ack = [row for row in wire_rows() if row["method"] == "presentation.stop" and row["phase"] == "ack"]
                if len(sent) == 1 and len(ack) == 1:
                    assert sent[0]["wireId"] == ack[0]["wireId"]
                    return sent[0], ack[0]
                assert len(sent) <= 1 and len(ack) <= 1, (sent, ack)
                return None

            stop_pair = wait(stop_ack, "single ordered presentation Stop request/ack", 45)
            rows_wire = wire_rows()
            start_ack_index = next(i for i, row in enumerate(rows_wire)
                                   if row.get("wireId") == start_wire_id and row["phase"] == "ack")
            stop_sent_index = next(i for i, row in enumerate(rows_wire)
                                   if row.get("wireId") == stop_pair[0]["wireId"] and row["phase"] == "sent")
            assert stop_sent_index > start_ack_index, (start_ack_index, stop_sent_index)
            assert stop_pair[0]["params"]["campaignId"] == stage_request["params"]["campaignId"]
            assert stop_pair[0]["jsonRpcId"] == stop_pair[1]["jsonRpcId"] and stop_pair[1]["ok"] is True
            assert stop_pair[1]["result"]["status"] == "stopped"
            sent_methods = [row["method"] for row in rows_wire if row["phase"] == "sent"]
            before_stop = sent_methods[sent_methods.index("operation.start") + 1:sent_methods.index("presentation.stop")]
            assert all(method == "presentation.status" for method in before_stop), sent_methods
            assert not one_wire("operation.cancel", "sent")
            assert not one_wire("operation.start", "ack") is None
            wait(lambda: not window("Player preview"), "Player remains cleared after Stop ack")
            trace["checks"].append({"stopRequest": stop_pair[0], "stopAck": stop_pair[1],
                                    "orderedAfterStartAck": True, "preStopMethods": before_stop})
            (out / "stop-start-diagnostic.json").write_text(json.dumps(trace, indent=2) + "\n")

            # Image preparation is not canceled by presentation Stop. Let its
            # exact Start identity finish through status/takeResult, then
            # explicitly discard the local map draft. No map or asset is made.
            def image_taken():
                takes = [r for r in wire_rows() if r["method"] == "operation.takeResult" and r["phase"] == "ack"]
                if len(takes) == 1:
                    assert takes[0].get("identity") == start_identity
                    return takes[0]
                assert len(takes) <= 1, takes
                return None

            take_ack = wait(image_taken, "one exact prepared image take result", 60)
            assert not one_wire("operation.cancel", "sent")
            wait(lambda: has_text("Prepared artwork for this local draft. No asset or map created; Confirm Create explicitly.")
                 and value("new-map-name") == "Prepared map" and value("map-image-path") == str(artwork),
                 "prepared image retained as local draft", 45)
            create_button = keyed("new-map-create")
            assert create_button and ENABLED in create_button["states"]
            click("new-map-discard", lambda: value("new-map-name") == "Prepared map"
                  and value("map-image-path") == str(artwork) and has_text("Prepared artwork · 53 × 37"))
            wait(lambda: keyed("new-map") and not keyed("map-image-path"), "explicit map draft discard")
            assert not has_text("Prepared artwork · 53 × 37")
            assert not any("Prepared map" == text_of(r) for r in rows())
            assert not one_wire("operation.cancel", "sent")
            assert not one_wire("operation.cancel", "ack")
            assert not one_wire("map.create", "sent") and not one_wire("campaign.save", "sent")
            assert not one_wire("asset.prepareImage", "sent")
            wait(settled_wire, "all native requests closed after local discard")
            final_wire = wire_rows()
            for phase in ("sent", "ack"):
                phase_rows = [row for row in final_wire if row["phase"] == phase]
                for field in ("wireId", "jsonRpcId"):
                    ids = [row[field] for row in phase_rows]
                    assert len(ids) == len(set(ids)), (phase, field, ids)
            sent_ids, ack_ids = correlated()
            assert set(sent_ids) == set(ack_ids), (set(sent_ids) - set(ack_ids), set(ack_ids) - set(sent_ids))
            assert all(sent_ids[key]["method"] == ack_ids[key]["method"]
                       and sent_ids[key]["jsonRpcId"] == ack_ids[key]["jsonRpcId"]
                       and ack_ids[key]["ok"] is True for key in sent_ids)
            for row in wire_rows():
                if row["method"] in ("operation.start", "operation.status", "operation.cancel", "operation.takeResult"):
                    if row["phase"] == "ack":
                        assert row.get("identity") == start_identity, row
                    elif row["phase"] == "sent" and row["method"] != "operation.start":
                        assert row.get("identity") == start_identity, row
            final_rows = rows()
            final_tree = create_tree(final_rows)
            (out / "stop-start.json").write_text(json.dumps(final_tree, indent=2, ensure_ascii=False) + "\n")
            run("import", "-window", gm_window, out / "stop-start.png")
            trace["checks"].append({"takeResultAck": take_ack, "explicitLocalDiscard": True,
                                    "noOperationCancel": True, "noAssetOrMapMutation": True,
                                    "allWireIdsPaired": True})
            trace["wireIds"] = [row["wireId"] for row in wire_rows() if row["phase"] == "sent"]
            (out / "stop-start-diagnostic.json").write_text(json.dumps(trace, indent=2) + "\n")

            # Close the exact GUI. The caller then reopens and independently
            # compares raw campaign data, maps, and live presentation state.
            xdo("windowactivate", "--sync", gm_window)
            xdo("key", "alt+F4")
            assert native.wait(timeout=30) == 0, "normal native exit"
            wait(lambda: not window("Campaign Manager"), "native window closed")
        except Exception as error:
            trace["error"] = repr(error)
            try:
                if "gm" in locals() and "access" in locals():
                    failure_rows = rows()
                    (out / "stop-start-failed-atspi.json").write_text(
                        json.dumps(failure_rows, indent=2, ensure_ascii=False) + "\n")
                    if "gm_window" in locals() and window("Campaign Manager"):
                        run("import", "-window", gm_window, out / "stop-start-failed.png")
            except Exception as capture_error:
                trace["captureError"] = repr(capture_error)
            try:
                trace["wireTail"] = wire_rows()[-30:]
                (out / "stop-start-diagnostic.json").write_text(json.dumps(trace, indent=2) + "\n")
            except Exception:
                pass
            raise
        finally:
            if not release.exists():
                # Never release a held Start after a failed immediate-stop
                # proof while the live client is still active.
                if native is not None and native.poll() is None:
                    native.terminate()
                    try:
                        native.wait(timeout=5)
                    except subprocess.TimeoutExpired:
                        native.kill(); native.wait()
                release.touch()
            for process in reversed(procs):
                if process.poll() is None:
                    process.terminate()
            for process in reversed(procs):
                try:
                    process.wait(timeout=8)
                except subprocess.TimeoutExpired:
                    process.kill(); process.wait()
            for stream in logs:
                stream.close()

    trace_rows = wire_rows()
    starts = [r for r in trace_rows if r["method"] == "operation.start" and r["phase"] == "sent"]
    start_acks = [r for r in trace_rows if r["method"] == "operation.start" and r["phase"] == "ack"]
    stops = [r for r in trace_rows if r["method"] == "presentation.stop" and r["phase"] == "sent"]
    stop_acks = [r for r in trace_rows if r["method"] == "presentation.stop" and r["phase"] == "ack"]
    assert len(starts) == len(start_acks) == len(stops) == len(stop_acks) == 1
    assert starts[0]["wireId"] == start_acks[0]["wireId"]
    assert stops[0]["wireId"] == stop_acks[0]["wireId"]
    assert starts[0]["jsonRpcId"] == start_acks[0]["jsonRpcId"]
    assert stops[0]["jsonRpcId"] == stop_acks[0]["jsonRpcId"]
    assert all(row.get("jsonRpcId") is not None for row in trace_rows if row["phase"] in ("sent", "ack"))
    assert not [r for r in trace_rows if r["method"] == "operation.cancel"]
    print("dynamic actual-X11 held Start / immediate Stop PASS", out, flush=True)


if __name__ == "__main__":
    main()
