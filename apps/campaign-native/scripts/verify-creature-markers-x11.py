#!/usr/bin/python3
"""Dynamic actual-X11 creature metadata and private marker proof.

Uses one exact UI dispatch per semantic action. Waits for fresh AT-SPI enabled
controls and matching host-relay acknowledgements; never retries an operation.
"""
from importlib.util import spec_from_file_location, module_from_spec
from pathlib import Path
import base64, hashlib, json, os, select, signal, subprocess, sys, tempfile, time
from PIL import Image

helper_dir = Path(os.environ.get("CAMPAIGN_NATIVE_SCRIPTS", Path(__file__).parent)).resolve()
spec = spec_from_file_location("sibling_proof", helper_dir / "verify-optimized-candidate-x11.py")
common = module_from_spec(spec)
spec.loader.exec_module(common)
from gi.repository import Gio, GLib

# Exact one-shot transparent host relay. Preserve every app request and real
# sibling-host acknowledgement for exact correlation and no-retry assertions.
if os.environ.get("CAMPAIGN_CREATURE_MARKERS_PROXY") == "1":
    wire = Path(os.environ["CAMPAIGN_CREATURE_MARKERS_WIRE"])
    with subprocess.Popen([os.environ["CAMPAIGN_REAL_HOST"], "serve"], stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE, text=True) as child, wire.open("w", buffering=1) as log:
        try:
            for line in sys.stdin:
                request = json.loads(line)
                method = request["method"]
                log.write(json.dumps({"phase":"sent", "id":request.get("id"),
                                      "method":method, "params":request["params"]})+"\n")
                child.stdin.write(line); child.stdin.flush()
                response = child.stdout.readline()
                if not response:
                    break
                reply = json.loads(response)
                assert reply.get("id") == request.get("id"), (request, reply)
                host_reply = json.loads(json.dumps(reply))
                log.write(json.dumps({"phase":"ack", "id":request.get("id"),
                                      "method":request["method"], "ok":"result" in host_reply,
                                      "hostReply":host_reply,
                                      "forwardedReply":reply})+"\n")
                sys.stdout.write(json.dumps(reply, separators=(",", ":"))+"\n"); sys.stdout.flush()
        finally:
            child.stdin.close()
    sys.exit(0)

A, ACTION, COMPONENT, TEXT = common.A, common.ACTION, common.COMPONENT, common.TEXT
PROPERTIES, DBUS, REGISTRY = common.PROPERTIES, common.DBUS, common.REGISTRY
EDITABLE, ENABLED, FOCUSED = common.EDITABLE, common.ENABLED, common.FOCUSED
call, connect, children, states, props, tree, wait, rpc, digest = (
    common.call, common.connect, common.children, common.states, common.props,
    common.tree, common.wait, common.rpc, common.digest)
CAMPAIGN_NAME = "Synthetic fictional marker collection"
SOURCE_ID = "paper-ui"
SOURCE_VERSION = "3"
DEFINITION_NAME = "Paper Bird"
INSTANCE_NAME = "Paper Fox Revised"
PRIVATE_NOTES = "PRIVATE_LOCAL_NOTES"
OPAQUE = {"fieldSetId":"custom-fictional", "fieldSetVersion":2, "tokenImage":None,
          "data":{"future":{"palette":["lavender",None], "private":"PRIVATE_OPAQUE_CANARY"}}}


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
    work = out / "synthetic-creature-marker-work"
    work.mkdir(mode=0o700)
    package = work / "Fictional collection.campaign"
    artwork = work / "art.png"
    Image.new("RGB", (400, 300), "#59736b").save(artwork)
    wire_path = out / "marker-wire.jsonl"
    hashes = {str(path): digest(path) for path in (native, host)}
    report = {"candidate": hashes, "scriptSha256": digest(Path(__file__)),
              "helperSha256": digest(Path(common.__file__)), "launches": [],
              "scope": "synthetic fictional creature metadata and decorative artwork markers; private X11; exact transparent host relay; no player display certification"}
    env = {key:value for key,value in os.environ.items() if not key.startswith("CAMPAIGN_")}
    for key in ("DISPLAY", "WAYLAND_DISPLAY", "WAYLAND_SOCKET", "XAUTHORITY", "AT_SPI_BUS_ADDRESS",
                "DBUS_SESSION_BUS_ADDRESS", "DBUS_STARTER_ADDRESS", "DBUS_STARTER_BUS_TYPE",
                "DESKTOP_STARTUP_ID", "XDG_ACTIVATION_TOKEN"):
        env.pop(key, None)
    processes, logs = [], []
    def log(name):
        stream = (out/name).open("w")
        logs.append(stream)
        return stream
    def launch(argv, **kwargs):
        proc = subprocess.Popen(argv, env=env, **kwargs)
        processes.append(proc)
        return proc
    def run(*argv, required=True):
        return subprocess.run([str(value) for value in argv], env=env, text=True,
                              capture_output=True, check=required, timeout=25).stdout.strip()
    def xdo(*argv, required=True):
        return run(os.environ.get("CAMPAIGN_XDOTOOL", "xdotool"), *argv, required=required)
    def window(title):
        found = xdo("search", "--onlyvisible", "--name", f"^{title}$", required=False).splitlines()
        assert len(found) <= 1, (title, found)
        return found[0] if found else None
    def capture(wid, name):
        run("import", "-window", wid, out/(name+".png"))
    def firstline(proc):
        assert select.select([proc.stdout], [], [], 15)[0], proc.args
        result = proc.stdout.readline().strip()
        assert result, proc.args
        return result
    def seed():
        with subprocess.Popen([host, "serve"], env=env, stdin=subprocess.PIPE,
                              stdout=subprocess.PIPE, text=True) as proc:
            serial = revision = 0
            def request(method, **params):
                nonlocal serial, revision
                serial += 1
                proc.stdin.write(json.dumps({"jsonrpc":"2.0", "id":serial,
                                             "method":method, "params":params})+"\n")
                proc.stdin.flush()
                assert select.select([proc.stdout], [], [], 30)[0], method
                reply = json.loads(proc.stdout.readline())
                assert reply.get("id") == serial and "result" in reply, reply
                result = reply["result"]
                if isinstance(result, dict):
                    revision = result.get("revision", revision)
                return result
            def edit(method, **params):
                return request(method, expectedRevision=revision, **params)
            campaign = request("campaign.new", name=CAMPAIGN_NAME, expectedRevision=0)["campaign"]
            npc = edit("npc.create", name="Paper Guide")["npc"]
            definition = edit("creature.definition.create", sourceId="paper", sourceVersion="1",
                                 name="Paper Fox", statblock=OPAQUE)["definition"]
            archived_definition = edit("creature.definition.create", sourceId="paper", sourceVersion="2",
                                          name="Archived fox", statblock=OPAQUE)["definition"]
            historical = edit("creature.instance.create", definitionId=archived_definition["id"],
                                 name="HISTORICAL_PRIVATE")["instance"]
            prepared = request("asset.prepareImage", base64=base64.b64encode(artwork.read_bytes()).decode())
            map_record = edit("map.create", name="Illustrated garden", kind="City",
                image={"type":"img", "url":prepared["dataUrl"]}, width=400, height=300,
                locationIds=[], pins=[], party=None)["map"]
            old_marker = edit("token.create", mapId=map_record["id"], sourceKind="creature",
                sourceId=historical["id"], x=.25, y=.25, snap=False, anchor="center", footprint=1)["token"]
            edit("record.archive", target={"kind":"creatureInstance", "id":historical["id"]})
            edit("record.archive", target={"kind":"creatureDefinition", "id":archived_definition["id"]})
            request("campaign.save", path=str(package), expectedRevision=revision)
            workspace = request("workspace.status")
            workspace = request("workspace.apply", campaignId=campaign["id"],
                expectedWorkspaceRevision=workspace["workspaceRevision"],
                action={"kind":"open", "destination":{"kind":"directory", "directory":"characters"}})
            workspace = request("workspace.apply", campaignId=campaign["id"],
                expectedWorkspaceRevision=workspace["workspaceRevision"], action={"kind":"saveLayout"})
            baseline = request("campaign.inspect")["campaign"]
            proc.stdin.close()
            assert proc.wait(timeout=10) == 0
            return campaign["id"], baseline, npc, definition, historical, map_record, old_marker
    cid, baseline, npc, definition, historical, map_record, old_marker = seed()
    assert baseline["name"] == CAMPAIGN_NAME and len(baseline["creatureDefinitions"]) == 2
    assert len(baseline["creatureInstances"]) == 1 and len(baseline["maps"]) == 1
    assert baseline["creatureDefinitions"][0] == definition
    assert baseline["creatureInstances"][0] == historical
    assert len(baseline["maps"][0]["tokens"]) == 1
    assert baseline["maps"][0]["tokens"][0]["id"] == old_marker["id"]
    assert baseline["maps"][0]["tokens"][0]["sourceId"] == historical["id"]
    with tempfile.TemporaryDirectory(prefix="creature-markers-x11-") as private:
        private = Path(private)
        for name in ("runtime", "cache", "config", "data", "state", "home", "caller"):
            (private/name).mkdir(mode=0o700)
        env.update(XDG_RUNTIME_DIR=str(private/"runtime"), XDG_CACHE_HOME=str(private/"cache"),
                   XDG_CONFIG_HOME=str(private/"config"), XDG_DATA_HOME=str(private/"data"),
                   XDG_STATE_HOME=str(private/"state"), HOME=str(private/"home"),
                   GSETTINGS_BACKEND="memory", NO_AT_BRIDGE="0")
        access = None
        try:
            display = launch([os.environ.get("CAMPAIGN_XVFB", "Xvfb"), "-displayfd", "1",
                              "-screen", "0", "3200x2300x24", "-nolisten", "tcp", "-ac"],
                             stdout=subprocess.PIPE, stderr=log("xvfb.log"), text=True)
            number = firstline(display)
            assert number.isdigit()
            env["DISPLAY"] = ":"+number
            bus = launch(["dbus-daemon", "--session", "--nofork", "--print-address=1"],
                         stdout=subprocess.PIPE, stderr=log("dbus.log"), text=True)
            env["DBUS_SESSION_BUS_ADDRESS"] = firstline(bus)
            session = connect(env["DBUS_SESSION_BUS_ADDRESS"])
            bus_ref = ("org.a11y.Bus", "/org/a11y/bus")
            call(session, bus_ref, PROPERTIES, "Set",
                 GLib.Variant("(ssv)", ("org.a11y.Status", "IsEnabled", GLib.Variant("b", True))))
            env["AT_SPI_BUS_ADDRESS"] = call(session, bus_ref, "org.a11y.Bus", "GetAddress")[0]
            access = connect(env["AT_SPI_BUS_ADDRESS"])
            children(access, REGISTRY)
            launch([os.environ.get("CAMPAIGN_X11_WM", "xfwm4"), "--compositor=off", "--replace"],
                   stdout=log("wm.log"), stderr=subprocess.STDOUT)
            wait(lambda:"# 0x" in run("xprop", "-root", "_NET_SUPPORTING_WM_CHECK", required=False),
                 "private X11 window manager")

            native_env = dict(env, CAMPAIGN_HOST=str(Path(__file__).resolve()),
                CAMPAIGN_REAL_HOST=str(host), CAMPAIGN_CREATURE_MARKERS_PROXY="1",
                CAMPAIGN_NATIVE_SCRIPTS=str(helper_dir),
                CAMPAIGN_CREATURE_MARKERS_WIRE=str(wire_path))
            proc = subprocess.Popen([str(native), str(package)], env=native_env, cwd=private/"caller",
                                    stdout=log("native.log"), stderr=subprocess.STDOUT)
            processes.append(proc)
            assert os.path.samefile(f"/proc/{proc.pid}/exe", native)
            wid = wait(lambda:window("Campaign Manager"), "Campaign Manager window")
            xdo("windowsize", wid, 1900, 2100)
            xdo("windowmove", wid, 10, 10)
            xdo("windowactivate", "--sync", wid)
            def registered():
                for ref in children(access, REGISTRY):
                    pid = call(access, (DBUS, "/org/freedesktop/DBus"), DBUS,
                               "GetConnectionUnixProcessID", GLib.Variant("(s)", (ref[0],)))[0]
                    if pid == proc.pid:
                        return ref
            app_ref = wait(registered, "exact native AT-SPI process")
            def native_ref(title):
                matches = [child for child in children(access, app_ref)
                           if props(access, child).get("Name") == title]
                assert len(matches) <= 1, (title, matches)
                return matches[0] if matches else None
            gm = wait(lambda:native_ref("Campaign Manager"), "Campaign Manager AT-SPI tree")
            def sibling_host():
                for relay_pid in run("ps", "-o", "pid=", "--ppid", proc.pid, required=False).split():
                    try:
                        argv = Path(f"/proc/{relay_pid}/cmdline").read_bytes().rstrip(b"\0").split(b"\0")
                        if os.fsencode(Path(__file__).resolve()) not in argv:
                            continue
                        for host_pid in run("ps", "-o", "pid=", "--ppid", relay_pid, required=False).split():
                            try:
                                if os.path.samefile(f"/proc/{host_pid}/exe", host):
                                    child_argv = Path(f"/proc/{host_pid}/cmdline").read_bytes().rstrip(b"\0").split(b"\0")
                                    assert child_argv == [os.fsencode(host), b"serve"], child_argv
                                    return {"relayPid":int(relay_pid), "hostPid":int(host_pid),
                                            "hostArgv":[os.fsdecode(x) for x in child_argv]}
                            except FileNotFoundError:
                                pass
                    except FileNotFoundError:
                        pass
                return None
            report["launch"] = {"pid":proc.pid, "argv":[str(native), str(package)],
                                 "host":wait(sibling_host, "exact sibling host through verifier relay")}
            def rows(full=False):
                return tree(access, gm, full)
            def keyed(key):
                matches = [row for row in rows() if row["id"] == key]
                assert len(matches) <= 1, (key, matches)
                return tuple(matches[0]["ref"]) if matches else None
            def enabled(key):
                ref = keyed(key)
                return bool(ref and ENABLED in states(access, ref))
            def text_value(key):
                ref = keyed(key)
                if not ref:
                    return None
                interfaces = call(access, ref, A, "GetInterfaces")[0]
                if TEXT in interfaces:
                    return call(access, ref, TEXT, "GetText", GLib.Variant("(ii)", (0, -1)))[0]
                return props(access, ref).get("Name")
            def click(key):
                # Retry only read-side stabilization. Require the same fresh
                # enabled object, action surface, and settled request/ACK wire
                # twice, then issue one semantic click and never replay it.
                previous = None
                def stable_action():
                    nonlocal previous
                    current = keyed(key)
                    if not current or ENABLED not in states(access, current) or not exact_pairs():
                        previous = None
                        return None
                    actions = tuple(call(access, current, ACTION, "GetName", GLib.Variant("(i)", (i,)))[0]
                                    for i in range(props(access, current, ACTION)["NActions"]))
                    if actions.count("click") != 1:
                        previous = None
                        return None
                    wire = wire_rows()
                    if len(wire) % 2 or not exact_pairs():
                        previous = None
                        return None
                    observation = (current, props(access, current).get("Name"), actions,
                                   tuple((row["phase"], row["id"], row["method"]) for row in wire))
                    if observation != previous:
                        previous = observation
                        return None
                    return current, actions.index("click")
                current, index = wait(stable_action,
                    key+" exact stable enabled action and settled wire")
                assert call(access, current, ACTION, "DoAction",
                            GLib.Variant("(i)", (index,)))[0], key
            def physical_click(key, expected_name):
                previous = None
                def stable_target():
                    nonlocal previous
                    ref = keyed(key)
                    if not ref or props(access, ref).get("Name") != expected_name or not exact_pairs():
                        previous = None
                        return None
                    box = tuple(call(access, ref, COMPONENT, "GetExtents",
                                     GLib.Variant("(u)", (0,)))[0])
                    observation = (ref, expected_name, box,
                                   tuple((row["phase"], row["id"], row["method"]) for row in wire_rows()))
                    if observation != previous:
                        previous = observation
                        return None
                    return box
                x, y, width, height = wait(stable_target,
                    key+" exact stable physical target and settled wire")
                xdo("mousemove", "--sync", str(round(x+width/2)), str(round(y+height/2)))
                xdo("click", "1")
            def enter(key, label, value):
                def admitted():
                    ref = keyed(key)
                    if not ref:
                        return None
                    p = props(access, ref)
                    current = states(access, ref)
                    return ref if p.get("Name") == label and EDITABLE in current and ENABLED in current else None
                ref = wait(admitted, key+" exact editable field")
                assert call(access, ref, COMPONENT, "GrabFocus")[0]
                wait(lambda:(r:=admitted()) and FOCUSED in states(access, r), key+" focused")
                xdo("key", "--clearmodifiers", "ctrl+a")
                xdo("type", "--clearmodifiers", "--delay", "35", value)
                wait(lambda:(r:=admitted()) and FOCUSED in states(access, r)
                     and call(access, r, TEXT, "GetText", GLib.Variant("(ii)", (0, -1)))[0] == value,
                     key+" exact typed value")
            def wire_rows():
                if not wire_path.exists():
                    return []
                return [json.loads(line) for line in wire_path.read_text().splitlines() if line]
            def sends(method):
                return [row for row in wire_rows() if row.get("phase") == "sent" and row.get("method") == method]
            def acks(method):
                return [row for row in wire_rows() if row.get("phase") == "ack" and row.get("method") == method]
            def exact_pairs():
                trace = wire_rows()
                if len(trace) % 2:
                    return False
                ids = set()
                for sent, ack in zip(trace[::2], trace[1::2]):
                    if (sent.get("phase") != "sent" or ack.get("phase") != "ack"
                        or sent.get("id") != ack.get("id") or sent.get("id") in ids
                        or sent.get("method") != ack.get("method") or not ack.get("ok")):
                        return False
                    ids.add(sent["id"])
                return True
            def no_authoring_mutation():
                assert not sends("creature.definition.create")
                assert not sends("campaign.save")
                assert not sends("creature.instance.create")
                assert not sends("creature.instance.update")

            def content():
                return json.dumps(rows(True), ensure_ascii=False)
            def exact_ack(method):
                sent = wait(lambda:sends(method), method+" sent once")
                assert len(sent) == 1, sent
                ack = wait(lambda:acks(method), method+" real host ACK")
                assert len(ack) == 1 and ack[0]["id"] == sent[0]["id"]
                assert ack[0]["ok"] is True and ack[0]["hostReply"]["id"] == sent[0]["id"]
                assert ack[0]["forwardedReply"] == ack[0]["hostReply"]
                return ack[0]["hostReply"]["result"]
            def canvas_click(nx=.5, ny=.5):
                ref = wait(lambda:keyed("gm-map-canvas"), "visible map canvas")
                x, y, width, height = call(access, ref, COMPONENT, "GetExtents",
                                           GLib.Variant("(u)", (0,)))[0]
                artw = min(width, height*400/300)
                arth = min(height, width*300/400)
                px = round(x+(width-artw)/2+artw*nx)
                py = round(y+(height-arth)/2+arth*ny)
                xdo("mousemove", "--sync", str(px), str(py))
                xdo("click", "1")

            # Open synthetic saved data; the app's X11 window and exact host
            # child were identified before these actual AT-SPI/X11 actions.
            wait(lambda:text_value("open-path") == str(package), "exact seeded package path")
            click("open-campaign")
            wait(lambda:enabled("open-creature-catalog"), "Characters directory and creature catalog entry")
            click("open-creature-catalog")
            wait(lambda:enabled("creature-catalog-new-definition"), "accepted synthetic creature registry")
            click("creature-catalog-new-definition")
            enter("creature-catalog-source", "Source ID", SOURCE_ID)
            enter("creature-catalog-version", "Source version", SOURCE_VERSION)
            enter("creature-catalog-name", "Name", DEFINITION_NAME)
            no_authoring_mutation()
            click("creature-catalog-review")
            wait(lambda:enabled("creature-catalog-confirm"), "reviewed create definition confirmation")
            no_authoring_mutation()
            # The original proof deliberately tries Save while Review is
            # pending. A single physical control click must not reach the host.
            physical_click("save-campaign", "Save")
            wait(lambda:enabled("creature-catalog-confirm"), "review still present after premature Save attempt")
            assert not sends("campaign.save"), "premature Save during Review must produce no host RPC"
            click("creature-catalog-confirm")
            new_definition_result = exact_ack("creature.definition.create")
            new_definition = new_definition_result["definition"]
            assert new_definition["sourceId"] == SOURCE_ID and new_definition["sourceVersion"] == SOURCE_VERSION
            assert new_definition["name"] == DEFINITION_NAME
            assert new_definition["statblock"] == {"fieldSetId":"dnd-5.5e", "fieldSetVersion":1,
                "tokenImage":None, "data":{}}
            assert not sends("campaign.save"), "no save until every explicit review is confirmed"

            # Instantiate from the original Paper Fox definition, preserving
            # its opaque custom statblock, name and notes; then update only
            # its name while retaining the original private notes.
            definition_row = wait(lambda:keyed("creature-catalog-definition-0"),
                                  "first exact active definition row")
            assert "Paper Fox" in props(access, definition_row).get("Name", "")
            assert definition["id"] in props(access, definition_row).get("Name", "")
            click("creature-catalog-definition-0")
            wait(lambda:enabled("creature-catalog-review"), "new instance form")
            enter("creature-catalog-name", "Name", "Paper Fox One")
            enter("creature-catalog-notes", "Private notes", PRIVATE_NOTES)
            click("creature-catalog-review")
            wait(lambda:enabled("creature-catalog-confirm"), "reviewed Paper Fox instance")
            assert not sends("campaign.save")
            click("creature-catalog-confirm")
            created_instance_result = exact_ack("creature.instance.create")
            created_instance = created_instance_result["instance"]
            assert created_instance["definitionId"] == definition["id"]
            assert created_instance["name"] == "Paper Fox One" and created_instance["notes"] == PRIVATE_NOTES
            assert created_instance["statblock"] == OPAQUE
            assert not sends("campaign.save")

            click("creature-catalog-instance-0")
            enter("creature-catalog-name", "Name", INSTANCE_NAME)
            click("creature-catalog-review")
            wait(lambda:enabled("creature-catalog-confirm"), "reviewed private instance update")
            assert not sends("campaign.save")
            click("creature-catalog-confirm")
            updated_instance_result = exact_ack("creature.instance.update")
            updated_instance = updated_instance_result["instance"]
            assert updated_instance["id"] == created_instance["id"]
            assert updated_instance["name"] == INSTANCE_NAME and updated_instance["notes"] == PRIVATE_NOTES
            assert updated_instance["statblock"] == OPAQUE
            assert not sends("campaign.save")

            click("close-creature-catalog")
            click("workspace-maps")
            map_row = wait(lambda:keyed("directory-2-map-0"), "exact synthetic map row")
            assert "Illustrated garden" in props(access, map_row).get("Name", "")
            click("directory-2-map-0")
            click("map-markers")
            click("map-fit")
            marker_source = wait(lambda:keyed("marker-source-1"), "NPC plus exact active creature marker source")
            assert props(access, marker_source).get("Name", "") == (
                f"creature · {INSTANCE_NAME} · {updated_instance['id']}")

            # Cancel an armed placement after a real artwork click: local ghost
            # only, no token.create dispatch. Then repeat and confirm once.
            click("marker-source-1")
            wait(lambda:"Click the artwork to stage a marker ghost." in content(), "armed marker placement")
            canvas_click(.5, .5)
            wait(lambda:"Place creature" in content() and "0.500, 0.500" in content(),
                 "displayed exact normalized center placement review")
            click("marker-cancel")
            wait(lambda:not keyed("marker-confirm") and not keyed("marker-cancel"), "canceled marker draft cleared")
            assert not sends("token.create") and not sends("token.remove") and not sends("campaign.save")

            click("marker-source-1")
            wait(lambda:"Click the artwork to stage a marker ghost." in content(), "second armed marker placement")
            canvas_click(.5, .5)
            wait(lambda:"Place creature" in content() and "0.500, 0.500" in content(),
                 "displayed exact normalized center placement review")
            click("marker-confirm")
            token_create_result = exact_ack("token.create")
            created_token = token_create_result["token"]
            assert created_token["sourceId"] == updated_instance["id"]
            assert created_token["sourceKind"] == "creature"
            assert created_token["x"] == .5 and created_token["y"] == .5
            assert created_token["anchor"] == "center" and created_token["footprint"] == 1
            assert created_token["id"] != old_marker["id"]
            assert not sends("campaign.save")

            # Existing map row 0 is the archived historical marker from the
            # seed. Review and explicitly remove it; retain the new active token.
            click("marker-remove-0")
            wait(lambda:f"Remove marker {old_marker['id']} from this map only" in content(),
                 "exact historical marker removal review")
            click("marker-confirm")
            remove_result = exact_ack("token.remove")
            assert set(remove_result) == {"revision", "removed", "token"}, remove_result
            assert remove_result.get("removed") is True
            assert remove_result["token"]["id"] == old_marker["id"]
            assert not sends("campaign.save")
            click("save-campaign")
            save_result = exact_ack("campaign.save")
            assert exact_pairs(), "all relay requests need unique exact ID-correlated successful ACKs"
            capture(wid, "saved-markers")
            assert window("Player preview") is None
            xdo("windowactivate", "--sync", wid)
            xdo("key", "alt+F4")
            assert proc.wait(timeout=30) == 0, "native app should close cleanly after explicit save"
            wait(lambda:not window("Campaign Manager"), "native app window closed")
            host_pid = report["launch"]["host"]["hostPid"]
            wait(lambda:not os.path.exists(f"/proc/{host_pid}/exe"), "exact sibling host released package")

            # Exact fresh package readback after the sibling host releases it.
            opened, inspected, live, description = rpc(host, env, [
                ("campaign.open", {"path":str(package), "expectedRevision":0}),
                ("campaign.inspect", {}), ("presentation.live", {}), ("system.describe", {})])
            assert opened["path"] == str(package) and inspected["path"] == str(package)
            assert not inspected["dirty"] and opened["campaign"] == inspected["campaign"]
            expected_campaign = json.loads(json.dumps(baseline))
            expected_campaign["creatureDefinitions"].append(new_definition)
            expected_campaign["creatureInstances"].append(updated_instance)
            created_map_token = {key:created_token[key] for key in
                                 ("id", "sourceKind", "sourceId", "x", "y", "anchor", "footprint")}
            expected_campaign["maps"][0]["tokens"] = [created_map_token]
            expected_campaign["updatedAt"] = inspected["campaign"]["updatedAt"]
            assert inspected["campaign"] == expected_campaign
            assert inspected["campaign"]["creatureInstances"][0] == historical
            assert old_marker["id"] not in {token["id"] for token in inspected["campaign"]["maps"][0]["tokens"]}
            assert live is None
            assert isinstance(description["mutations"], list)
            mutation_catalog = set(description["mutations"])
            assert {"creature.definition.create", "creature.instance.create", "creature.instance.update",
                    "token.create", "token.remove", "campaign.save", "campaign.open",
                    "workspace.apply"} <= mutation_catalog
            sent_methods = [row["method"] for row in wire_rows() if row["phase"] == "sent"]
            expected_counts = {"creature.definition.create":1, "creature.instance.create":1,
                "creature.instance.update":1, "token.create":1, "token.remove":1,
                "campaign.save":1, "campaign.open":1}
            for method, expected_count in expected_counts.items():
                assert len(sends(method)) == expected_count, (method, sends(method))
                assert len(acks(method)) == expected_count
            create_params = sends("creature.definition.create")[0]["params"]
            assert {key:create_params[key] for key in ("sourceId", "sourceVersion", "name")} == {
                "sourceId":SOURCE_ID, "sourceVersion":SOURCE_VERSION, "name":DEFINITION_NAME}
            instance_create_params = sends("creature.instance.create")[0]["params"]
            assert instance_create_params["definitionId"] == definition["id"]
            assert instance_create_params["name"] == "Paper Fox One"
            assert instance_create_params["notes"] == PRIVATE_NOTES
            instance_update_params = sends("creature.instance.update")[0]["params"]
            assert instance_update_params["instanceId"] == created_instance["id"]
            assert instance_update_params["name"] == INSTANCE_NAME
            assert instance_update_params["notes"] == PRIVATE_NOTES
            token_create_params = sends("token.create")[0]["params"]
            assert token_create_params["mapId"] == map_record["id"]
            assert token_create_params["sourceKind"] == "creature"
            assert token_create_params["sourceId"] == updated_instance["id"]
            assert token_create_params["x"] == .5 and token_create_params["y"] == .5
            token_remove_params = sends("token.remove")[0]["params"]
            assert token_remove_params["mapId"] == map_record["id"]
            assert token_remove_params["tokenId"] == old_marker["id"]
            forbidden = {"token.move", "presentation.stage", "presentation.play", "presentation.pause",
                         "presentation.resume", "campaign.saveCopy", "creature.instance.remove"}
            assert not (set(sent_methods) & forbidden), sent_methods
            app_mutations = [method for method in sent_methods if method in mutation_catalog]
            allowed_mutations = {"campaign.open", "campaign.save", "workspace.apply",
                "creature.definition.create", "creature.instance.create", "creature.instance.update",
                "token.create", "token.remove", "campaign.close", "recovery.autoCheckpoint"}
            assert set(app_mutations) <= allowed_mutations, app_mutations
            assert not any(row["method"] == "campaign.save" for row in wire_rows()
                           if row["phase"] == "sent" and row["id"] != sends("campaign.save")[0]["id"])
            report.update(passed=True, campaignId=cid, definitionId=new_definition["id"],
                          historicalInstanceId=historical["id"], activeInstanceId=updated_instance["id"],
                          removedHistoricalMarkerId=old_marker["id"], newMarkerId=created_token["id"],
                          relayRequestIds=[row["id"] for row in wire_rows() if row["phase"]=="sent"],
                          sentMethods=sent_methods, saveResult=save_result,
                          readbackCampaign=inspected["campaign"])
            (out/"report.json").write_text(json.dumps(report, ensure_ascii=False, indent=2)+"\n")
            print("PASS dynamic actual X11 creature metadata and private marker lifecycle", out)
        except Exception as error:
            report.update(passed=False, error=repr(error))
            try:
                if current := window("Campaign Manager"):
                    capture(current, "failed-gm")
                (out/"failed-tree.json").write_text(json.dumps(rows(True), ensure_ascii=False, indent=2)+"\n")
            except Exception:
                pass
            raise
        finally:
            for proc in reversed(processes):
                if proc.poll() is None:
                    proc.terminate()
            for proc in reversed(processes):
                try:
                    proc.wait(timeout=8)
                except subprocess.TimeoutExpired:
                    proc.kill(); proc.wait()
            for stream in logs:
                stream.close()
            report["candidateAfter"] = {str(path):digest(path) for path in (native, host)}
            (out/"run-report.json").write_text(json.dumps(report, ensure_ascii=False, indent=2)+"\n")
            assert report["candidateAfter"] == hashes


if __name__ == "__main__":
    main()
