#!/usr/bin/python3
"""Dynamic actual-X11 malformed-ACK recovery for a synthetic creature definition.

Uses one exact UI dispatch per semantic action. Waits for fresh AT-SPI enabled
controls and matching host-relay acknowledgements; never retries an operation.
"""
from importlib.util import spec_from_file_location, module_from_spec
from pathlib import Path
import hashlib, json, os, select, signal, subprocess, sys, tempfile, time

helper_dir = Path(os.environ.get("CAMPAIGN_NATIVE_SCRIPTS", Path(__file__).parent)).resolve()
spec = spec_from_file_location("sibling_proof", helper_dir / "verify-optimized-candidate-x11.py")
common = module_from_spec(spec)
spec.loader.exec_module(common)
from gi.repository import Gio, GLib

# Exact one-shot host relay; corrupt only the successful create response after
# the actual sibling host has committed it. Keep both original and forwarded
# payloads so the verifier can prove uncertainty without retrying the mutation.
if os.environ.get("CAMPAIGN_CREATURE_RECOVERY_PROXY") == "1":
    wire = Path(os.environ["CAMPAIGN_CREATURE_RECOVERY_WIRE"])
    probes = Path(os.environ["CAMPAIGN_CREATURE_RECOVERY_PROBES"])
    probe_serial = 900000000
    def history_probe(child, label):
        global probe_serial
        probe_serial += 1
        request = {"jsonrpc":"2.0", "id":probe_serial, "method":"history.status", "params":{}}
        child.stdin.write(json.dumps(request, separators=(",", ":"))+"\n")
        child.stdin.flush()
        response = child.stdout.readline()
        assert response, (label, "host exited before history.status ACK")
        reply = json.loads(response)
        assert reply.get("id") == probe_serial and "result" in reply, (label, request, reply)
        result = reply["result"]
        assert set(result) == {"revision", "history"}, (label, result)
        history = result["history"]
        assert set(history) == {"canUndo", "canRedo", "undoLabel", "redoLabel", "length", "cursor"}, (label, history)
        assert isinstance(result["revision"], int) and isinstance(history["length"], int)
        assert isinstance(history["cursor"], int) and 0 <= history["cursor"] <= history["length"]
        with probes.open("a", buffering=1) as log:
            log.write(json.dumps({"label":label, "id":probe_serial, "ack":reply}, separators=(",", ":"))+"\n")
        return result
    with subprocess.Popen([os.environ["CAMPAIGN_REAL_HOST"], "serve"], stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE, text=True) as child, wire.open("w", buffering=1) as log:
        try:
            for line in sys.stdin:
                request = json.loads(line)
                method = request["method"]
                if method == "creature.definition.create":
                    history_probe(child, "before-create")
                elif method == "campaign.save":
                    history_probe(child, "before-save")
                log.write(json.dumps({"phase":"sent", "id":request.get("id"),
                                      "method":method, "params":request["params"]})+"\n")
                child.stdin.write(line); child.stdin.flush()
                response = child.stdout.readline()
                if not response:
                    break
                reply = json.loads(response)
                assert reply.get("id") == request.get("id"), (request, reply)
                host_reply = json.loads(json.dumps(reply))
                corrupt = method == "creature.definition.create" and "result" in reply
                if corrupt:
                    history_probe(child, "after-create")
                    reply["result"] = {"unsupportedSyntheticAck": True}
                elif method == "campaign.save":
                    if "result" in reply:
                        history_probe(child, "after-save")
                log.write(json.dumps({"phase":"ack", "id":request.get("id"),
                                      "method":request["method"], "ok":"result" in host_reply,
                                      "hostReply":host_reply,
                                      "forwardedReply":reply,
                                      "syntheticAckCorrupted":corrupt})+"\n")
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
CAMPAIGN_NAME = "Synthetic ambiguous creature acknowledgement"
SOURCE_ID = "paper-recovery"
SOURCE_VERSION = "1"
DEFINITION_NAME = "PRIVATE_RETAINED_PAPER"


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
    package = out / "Synthetic uncertain edit.campaign"
    wire_path = out / "recovery-wire.jsonl"
    probes_path = out / "history-probes.jsonl"
    hashes = {str(path): digest(path) for path in (native, host)}
    report = {"candidate": hashes, "scriptSha256": digest(Path(__file__)),
              "helperSha256": digest(Path(common.__file__)), "launches": [],
              "scope": "synthetic fictional creature metadata; private X11; one exact host relay; no player display certification"}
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
            campaign = request("campaign.new", name=CAMPAIGN_NAME, expectedRevision=0)["campaign"]
            request("campaign.save", path=str(package), expectedRevision=revision)
            workspace = request("workspace.status")
            workspace = request("workspace.apply", campaignId=campaign["id"],
                expectedWorkspaceRevision=workspace["workspaceRevision"],
                action={"kind":"open", "destination":{"kind":"directory", "directory":"characters"}})
            workspace = request("workspace.apply", campaignId=campaign["id"],
                expectedWorkspaceRevision=workspace["workspaceRevision"], action={"kind":"saveLayout"})
            baseline = request("campaign.inspect")["campaign"]
            history = request("history.status")
            proc.stdin.close()
            assert proc.wait(timeout=10) == 0
            return campaign["id"], baseline, history
    cid, baseline, history_before = seed()
    assert baseline["name"] == CAMPAIGN_NAME and baseline["creatureDefinitions"] == []
    assert baseline["creatureInstances"] == [] and baseline["maps"] == []
    with tempfile.TemporaryDirectory(prefix="creature-recovery-x11-") as private:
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

            native_env = dict(env, CAMPAIGN_NATIVE_SCRIPTS=str(helper_dir), CAMPAIGN_HOST=str(Path(__file__).resolve()),
                CAMPAIGN_REAL_HOST=str(host), CAMPAIGN_CREATURE_RECOVERY_PROXY="1",
                CAMPAIGN_CREATURE_RECOVERY_WIRE=str(wire_path),
                CAMPAIGN_CREATURE_RECOVERY_PROBES=str(probes_path))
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
                # Only read-side stabilization is retried. Auto-checkpoints
                # may remount a matching key between two fresh trees; wait for
                # the exact same enabled object and closed wire twice before
                # one semantic click. Never dispatch a stale object or replay.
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
                current, index = wait(stable_action, key+" exact stable enabled action and settled wire")
                assert call(access, current, ACTION, "DoAction",
                            GLib.Variant("(i)", (index,)))[0], key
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

            # Open the synthetic saved package. The seeded workspace already
            # focuses the Characters directory; no directory mutation is needed.
            wait(lambda:text_value("open-path") == str(package), "exact seeded package path")
            click("open-campaign")
            wait(lambda:enabled("open-creature-catalog"), "Characters directory and creature catalog entry")
            click("open-creature-catalog")
            wait(lambda:enabled("creature-catalog-new-definition"), "accepted empty fictional creature registry")
            click("creature-catalog-new-definition")
            enter("creature-catalog-source", "Source ID", SOURCE_ID)
            enter("creature-catalog-version", "Source version", SOURCE_VERSION)
            enter("creature-catalog-name", "Name", DEFINITION_NAME)
            no_authoring_mutation()
            report["preReviewWire"] = len(wire_rows())

            # Wait for the actual control to become enabled after any exact
            # auto-checkpoint ACK; dispatch each semantic event exactly once.
            click("creature-catalog-review")
            wait(lambda:enabled("creature-catalog-confirm"), "reviewed create definition confirmation")
            report["preConfirmWire"] = len(wire_rows())
            no_authoring_mutation()
            assert not sends("campaign.save"), "Save must not precede the explicit creature confirmation"
            click("creature-catalog-confirm")
            create_sent = wait(lambda:sends("creature.definition.create"), "one exact creature definition request")
            assert len(create_sent) == 1, create_sent
            create_ack = wait(lambda:acks("creature.definition.create"), "synthetic malformed acknowledgement")
            assert len(create_ack) == 1 and create_ack[0]["id"] == create_sent[0]["id"]
            assert create_ack[0]["syntheticAckCorrupted"] is True
            assert create_ack[0]["hostReply"]["id"] == create_sent[0]["id"]
            assert create_ack[0]["hostReply"]["result"]["definition"]["name"] == DEFINITION_NAME
            assert create_ack[0]["forwardedReply"]["result"] == {"unsupportedSyntheticAck":True}
            assert not sends("campaign.save"), "unreconciled mutation must not be saved"
            wait(lambda:enabled("refresh-host"), "explicit host reconciliation action")
            retained_before = rows(True)
            retained_text = json.dumps(retained_before, ensure_ascii=False)
            assert DEFINITION_NAME in retained_text and "Retained private atlas input" in retained_text
            assert "never retry an uncertain edit" in retained_text.lower()
            assert not sends("creature.definition.create") or len(sends("creature.definition.create")) == 1
            with (out/"uncertain-before-refresh.json").open("w") as stream:
                json.dump(retained_before, stream, ensure_ascii=False, indent=2)
            capture(wid, "uncertain-before-refresh")
            click("refresh-host")
            wait(lambda:not enabled("refresh-host") and enabled("discard-retained-atlas"),
                 "fresh host state plus exact retained creature draft")
            retained_after = rows(True)
            assert DEFINITION_NAME in json.dumps(retained_after, ensure_ascii=False)
            assert len(sends("creature.definition.create")) == 1
            assert not sends("campaign.save")
            click("discard-retained-atlas")
            def retained_surface_gone():
                current = rows(True)
                names = [row.get("name", "") + row.get("text", "") for row in current]
                return (not keyed("discard-retained-atlas")
                    and not any("Retained private atlas input" in name for name in names))
            wait(retained_surface_gone, "retained draft controls and status removed")
            assert len(sends("creature.definition.create")) == 1
            assert not sends("campaign.save")
            click("save-campaign")
            save_sent = wait(lambda:sends("campaign.save"), "one explicit save after draft discard")
            assert len(save_sent) == 1
            wait(lambda:len(acks("campaign.save")) == 1, "campaign save acknowledgement")
            assert exact_pairs(), "all relay requests need unique exact ID-correlated successful ACKs"
            capture(wid, "saved-clean")
            assert window("Player preview") is None
            xdo("windowactivate", "--sync", wid)
            xdo("key", "alt+F4")
            assert proc.wait(timeout=30) == 0, "native app should close cleanly after explicit save"
            wait(lambda:not window("Campaign Manager"), "native app window closed")
            host_pid = report["launch"]["host"]["hostPid"]
            wait(lambda:not os.path.exists(f"/proc/{host_pid}/exe"), "exact sibling host released package")

            # Exact fresh package and session-only history readback after the
            # native process releases its synthetic package lock.
            opened, inspected, definitions, live, fresh_history, description = rpc(host, env, [
                ("campaign.open", {"path":str(package), "expectedRevision":0}),
                ("campaign.inspect", {}), ("creature.definition.list", {}),
                ("presentation.live", {}), ("history.status", {}), ("system.describe", {})])
            assert opened["path"] == str(package) and inspected["path"] == str(package)
            assert not inspected["dirty"] and opened["campaign"] == inspected["campaign"]
            created_definition = create_ack[0]["hostReply"]["result"]["definition"]
            expected_campaign = json.loads(json.dumps(baseline))
            expected_campaign["creatureDefinitions"].append(created_definition)
            expected_campaign["updatedAt"] = inspected["campaign"]["updatedAt"]
            assert inspected["campaign"] == expected_campaign
            assert definitions["definitions"] == [created_definition]
            assert definitions["revision"] == inspected["revision"]
            assert live is None
            assert fresh_history == {"revision":inspected["revision"], "history":{
                "canUndo":False, "canRedo":False, "undoLabel":None, "redoLabel":None,
                "length":0, "cursor":0}}, fresh_history
            assert isinstance(description["mutations"], list)
            assert all(isinstance(method, str) and method for method in description["mutations"])
            assert isinstance(description["queries"], list)
            assert "history.status" in description["queries"]
            assert "history.status" in description["outputSchemas"]
            mutation_catalog = set(description["mutations"])
            assert {"creature.definition.create", "campaign.save", "campaign.open", "campaign.close",
                    "recovery.autoCheckpoint"} <= mutation_catalog
            assert "history.status" not in mutation_catalog
            probe_rows = [json.loads(line) for line in probes_path.read_text().splitlines() if line]
            assert [row["label"] for row in probe_rows] == ["before-create", "after-create",
                "before-save", "after-save"], probe_rows
            probe_history = {row["label"]:row["ack"]["result"] for row in probe_rows}
            assert len({row["id"] for row in probe_rows}) == len(probe_rows)
            before_create = probe_history["before-create"]
            after_create = probe_history["after-create"]
            assert before_create["history"] == {"canUndo":False, "canRedo":False,
                "undoLabel":None, "redoLabel":None, "length":0, "cursor":0}, before_create
            expected_length = before_create["history"]["length"] + 1
            expected_cursor = before_create["history"]["cursor"] + 1
            assert after_create["history"]["length"] == expected_length
            assert after_create["history"]["cursor"] == expected_cursor
            assert after_create["history"]["canUndo"] is True
            assert after_create["history"]["canRedo"] is False
            assert after_create["history"]["undoLabel"] == "Create creature definition"
            assert after_create["history"]["redoLabel"] is None
            # The actual native reconciliation itself requests history.status
            # after the read-only state refresh. Require the exact observed
            # response instead of assuming it also reopens the creature list.
            reconciled_history = [row for row in acks("history.status")
                                  if create_sent[0]["id"] < row["id"] < save_sent[0]["id"]]
            assert len(reconciled_history) == 1, reconciled_history
            assert reconciled_history[0]["hostReply"]["result"] == after_create
            assert reconciled_history[0]["forwardedReply"] == reconciled_history[0]["hostReply"]
            assert before_create["revision"] + 1 == after_create["revision"]
            assert create_sent[0]["params"] == {
                "expectedRevision":before_create["revision"], "name":DEFINITION_NAME,
                "sourceId":SOURCE_ID, "sourceVersion":SOURCE_VERSION,
                "statblock":{"data":{}, "fieldSetId":"dnd-5.5e",
                             "fieldSetVersion":1, "tokenImage":None}}
            assert created_definition["sourceId"] == SOURCE_ID
            assert created_definition["sourceVersion"] == SOURCE_VERSION
            assert created_definition["name"] == DEFINITION_NAME
            assert created_definition["statblock"] == create_sent[0]["params"]["statblock"]
            assert probe_history["before-save"] == after_create
            assert save_sent[0]["params"] == {
                "responseView":"overview", "expectedRevision":after_create["revision"]}
            assert probe_history["after-save"] == {
                "revision":after_create["revision"]+1, "history":after_create["history"]}
            app_request_ids = {row["id"] for row in wire_rows() if row["phase"] == "sent"}
            probe_ids = {row["id"] for row in probe_rows}
            assert app_request_ids.isdisjoint(probe_ids)
            sent_methods = [row["method"] for row in wire_rows() if row["phase"] == "sent"]
            mutations = [method for method in sent_methods if method in mutation_catalog]
            allowed_mutations = {"campaign.open", "creature.definition.create", "campaign.save",
                                 "campaign.close", "recovery.autoCheckpoint"}
            assert set(mutations) <= allowed_mutations, mutations
            assert mutations.count("creature.definition.create") == 1, mutations
            assert mutations.count("campaign.save") == 1, mutations
            assert mutations.count("campaign.open") == 1, mutations
            forbidden = {"creature.instance.create", "creature.instance.update", "creature.instance.remove",
                         "token.create", "token.remove", "presentation.stage", "presentation.play",
                         "presentation.pause", "presentation.resume", "campaign.saveCopy"}
            assert not (set(sent_methods) & forbidden), sent_methods
            assert sent_methods.count("creature.definition.create") == 1
            assert sent_methods.count("campaign.save") == 1
            assert sent_methods.count("campaign.open") == 1
            report.update(passed=True, campaignId=cid, definitionId=created_definition["id"],
                          relayRequestIds=[row["id"] for row in wire_rows() if row["phase"]=="sent"],
                          sentMethods=sent_methods, seedSessionHistory=history_before,
                          inSessionHistoryProbes=probe_rows, reconciledHistoryAck=reconciled_history[0],
                          freshReopenedHistory=fresh_history,
                          readbackCampaign=inspected["campaign"])
            (out/"report.json").write_text(json.dumps(report, ensure_ascii=False, indent=2)+"\n")
            print("PASS dynamic actual X11 creature malformed-ACK recovery", out)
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
