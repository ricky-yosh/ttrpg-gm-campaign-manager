#!/usr/bin/python3
"""Private synthetic Linux X11, keyboard, AT-SPI and persisted campaign proof.

Both cases use a real pinned host and independent CLI. The unknown imported
default is seeded only into a new disposable package after the host closes.
"""
import hashlib
import json
import os
from pathlib import Path
import select
import sqlite3
import subprocess
import sys
import tempfile
import time

if os.environ.get("CAMPAIGN_SETTINGS_PROXY"):
    child = subprocess.Popen([os.environ["CAMPAIGN_REAL_HOST"], "serve"], stdin=subprocess.PIPE,
                             stdout=subprocess.PIPE, text=True)
    try:
        with open(os.environ["CAMPAIGN_SETTINGS_WIRE"], "w", buffering=1) as log:
            for line in sys.stdin:
                req = json.loads(line)
                log.write(json.dumps({"method": req["method"], "phase": "sent", "params": req["params"]})+"\n")
                child.stdin.write(line)
                child.stdin.flush()
                response = child.stdout.readline()
                if not response:
                    break
                reply = json.loads(response)
                log.write(json.dumps({"method": req["method"], "phase": "ack", "ok": "result" in reply,
                                      "result": reply.get("result")})+"\n")
                sys.stdout.write(response)
                sys.stdout.flush()
    finally:
        child.stdin.close()
        try:
            child.wait(timeout=8)
        except subprocess.TimeoutExpired:
            child.kill()
            child.wait()
    sys.exit()

from gi.repository import Gio, GLib
from presenter_mode_proof import return_gm_after_play

APP = Path(__file__).resolve().parent.parent
HOST = Path(os.environ.get("CAMPAIGN_HOST", APP.parent.parent / "target/debug/campaign")).resolve()
NATIVE = Path(os.environ.get("CAMPAIGN_NATIVE_BIN", APP / "target/debug/campaign-native")).resolve()
OUT = Path(sys.argv[1]).resolve()
CASE = sys.argv[2] if len(sys.argv) == 3 else "known"
assert CASE in ("known", "unknown")
OUT.mkdir(parents=True, exist_ok=True)
PACKAGE = Path(tempfile.mkdtemp(prefix="settings-synthetic-", dir=OUT)) / "synthetic.campaign"
WIRE = OUT / "wire.jsonl"
HASHES = {key: hashlib.sha256(path.read_bytes()).hexdigest() for key,path in (("host",HOST),("native",NATIVE))}
PRIVATE = ["PRIVATE_SETTINGS_CAMPAIGN", "PRIVATE_SETTINGS_NPC_NOTE", "PRIVATE_SETTINGS_FUTURE_DEFAULT"]
PUBLIC = "A fictional guide"
FIELD = {"id":"dnd-5.5e","version":1} if CASE == "known" else {"id":PRIVATE[2],"version":42}

def seed():
    with subprocess.Popen([HOST,"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True) as p:
        rev=serial=0
        def call(method,**params):
            nonlocal rev,serial
            serial+=1
            p.stdin.write(json.dumps(dict(jsonrpc="2.0",id=serial,method=method,params=params))+"\n")
            p.stdin.flush()
            row=json.loads(p.stdout.readline())
            assert row["id"]==serial and "result" in row,row
            r=row["result"]
            rev=r.get("revision",rev) if isinstance(r,dict) else rev
            return r
        def edit(method,**params):return call(method,expectedRevision=rev,**params)
        cid=edit("campaign.new",name=PRIVATE[0])["campaign"]["id"]
        npc=edit("npc.create",name=PUBLIC)["npc"]
        npc["presentation"]["playerDescription"]="Public fictional description."
        npc["notes"]=[{"type":"p","children":[{"text":PRIVATE[1]}]}]
        # Intentionally different record tag in *both* cases: settings is the
        # campaign default, not the selected record's statblock.
        npc["presentation"]["statblock"]["fieldSetId"]="other-record-tag"
        npc["presentation"]["statblock"]["fieldSetVersion"]=7
        npc=edit("npc.update",npcId=npc["id"],presentation=npc["presentation"],notes=npc["notes"])["npc"]
        edit("campaign.save",path=str(PACKAGE))
        ws=call("workspace.status")
        def act(action):
            nonlocal ws
            ws=call("workspace.apply",campaignId=cid,expectedWorkspaceRevision=ws["workspaceRevision"],action=action)
        act(dict(kind="open",destination=dict(kind="record",recordKind="npc",recordId=npc["id"]),paneId=None))
        act(dict(kind="saveLayout"))
        p.stdin.close()
        assert p.wait(timeout=8)==0
    if CASE == "unknown":
        # Explicitly simulate already-imported historical metadata, never a
        # public mutation route or migration of a real campaign.
        db=sqlite3.connect(PACKAGE/"campaign.sqlite")
        try:
            assert db.execute("SELECT campaign_id FROM campaign_settings").fetchall()==[(cid,)]
            assert db.execute("UPDATE campaign_settings SET statblock_field_set_json=? WHERE campaign_id=?",
                              (json.dumps(FIELD),cid)).rowcount==1
            db.commit()
        finally:
            db.close()
    return cid,npc
CID,NPC=seed()

def independent():
    requests=[("campaign.open",dict(path=str(PACKAGE),expectedRevision=0)),("workspace.status",{}),
              ("presentation.status",{}),("presentation.live",{}),("history.status",{})]
    replies=[json.loads(line) for line in subprocess.check_output([HOST,"run"],input="".join(
        json.dumps(dict(method=m,params=p))+"\n" for m,p in requests),text=True).splitlines()]
    assert all("result" in row for row in replies),replies
    return [row["result"] for row in replies]
BASELINE=independent()
assert BASELINE[0]["campaign"]["statblockFieldSet"]==FIELD
assert BASELINE[0]["campaign"]["npcs"]==[NPC]

A = "org.a11y.atspi.Accessible"
ACTION = "org.a11y.atspi.Action"
COMPONENT = "org.a11y.atspi.Component"
TEXT = "org.a11y.atspi.Text"
EDITABLE_TEXT = "org.a11y.atspi.EditableText"
PROPERTIES = "org.freedesktop.DBus.Properties"
DBUS_NAME = "org.freedesktop.DBus"
DBUS_PATH = "/org/freedesktop/DBus"
REGISTRY = ("org.a11y.atspi.Registry", "/org/a11y/atspi/accessible/root")
# AT-SPI StateType enum positions, not Rune-specific flags.
EDITABLE, ENABLED, FOCUSABLE, FOCUSED, SENSITIVE = 7, 8, 11, 12, 24
FRAME, LABEL, BUTTON, TEXT_ENTRY = 23, 29, 43, 79
PROCESSES = []
LOGS = []


def connect(address):
    flags = Gio.DBusConnectionFlags.AUTHENTICATION_CLIENT | Gio.DBusConnectionFlags.MESSAGE_BUS_CONNECTION
    return Gio.DBusConnection.new_for_address_sync(address, flags, None, None)


def call(connection, ref, interface, method, args=None, timeout=3000):
    return connection.call_sync(*ref, interface, method, args, None,
                                Gio.DBusCallFlags.NONE, timeout, None).unpack()


def properties(connection, ref, interface):
    return call(connection, ref, PROPERTIES, "GetAll", GLib.Variant("(s)", (interface,)))[0]


def set_property(connection, ref, interface, key, value):
    return call(connection, ref, PROPERTIES, "Set", GLib.Variant("(ssv)", (interface, key, value)))


def children(connection, ref):
    return [tuple(x) for x in call(connection, ref, A, "GetChildren")[0]]


def state(connection, ref):
    words = call(connection, ref, A, "GetState")[0]
    return [32 * w + bit for w, word in enumerate(words) for bit in range(32) if word & (1 << bit)]


def node(connection, ref):
    props = properties(connection, ref, A)
    interfaces = call(connection, ref, A, "GetInterfaces")[0]
    row = dict(ref=list(ref), name=props.get("Name", ""), description=props.get("Description", ""),
               id=props.get("AccessibleId", ""), role=call(connection, ref, A, "GetRole")[0],
               states=state(connection, ref), interfaces=interfaces,
               attributes=call(connection, ref, A, "GetAttributes")[0])
    if ACTION in interfaces:
        n = properties(connection, ref, ACTION)["NActions"]
        assert 0 <= n <= 32, n
        row["actions"] = [call(connection, ref, ACTION, "GetName", GLib.Variant("(i)", (i,)))[0]
                          for i in range(n)]
    if TEXT in interfaces:
        row["text"] = call(connection, ref, TEXT, "GetText", GLib.Variant("(ii)", (0, -1)))[0]
    if "org.a11y.atspi.Value" in interfaces:
        row["value"] = properties(connection, ref, "org.a11y.atspi.Value")
    return row


def walk(connection, ref):
    result, seen = [], set()

    def descend(current, depth):
        assert current not in seen and depth < 80 and len(seen) < 2500
        seen.add(current)
        row = node(connection, current)
        row["depth"] = depth
        result.append(row)
        for child in children(connection, current):
            descend(child, depth + 1)

    descend(ref, 0)
    return result


def pick(rows, accessible_id):
    found = [row for row in rows if row["id"] == accessible_id]
    assert len(found) == 1, (accessible_id, found)
    return found[0]


def do_click(connection, row):
    assert row["name"], row
    assert row["role"] in (BUTTON,37,62) and ENABLED in row["states"] and "click" in row.get("actions", []), row
    index = row["actions"].index("click")
    assert call(connection, tuple(row["ref"]), ACTION, "DoAction", GLib.Variant("(i)", (index,)))[0]


def snapshot(connection, ref, name):
    rows = wait(lambda: walk(connection, ref))
    (OUT / (name + ".json")).write_text(json.dumps(rows, indent=2, ensure_ascii=False) + "\n")
    return rows


def wait(fn, seconds=15):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        try:
            if value := fn(): return value
        except (GLib.Error, AssertionError, KeyError, IndexError, json.JSONDecodeError): pass
        time.sleep(.1)
    raise AssertionError("Timed out waiting for native accessibility/UI transition")


def wire_count(method, *, sent=False):
    if not WIRE.exists():
        return 0
    return sum(row["method"] == method and
               (row["phase"] == "sent" if sent else row["phase"] == "ack" and row.get("ok"))
               for row in (json.loads(x) for x in WIRE.read_text().splitlines() if x.endswith("}")))


def launch(env, argv, **kwargs):
    p = subprocess.Popen(argv, env=env, **kwargs)
    PROCESSES.append(p)
    return p


def startup_line(process):
    ready, _, _ = select.select([process.stdout], [], [], 10)
    assert ready, f"Startup timed out: {process.args[0]}"
    line = process.stdout.readline().strip()
    assert line, f"Startup output missing: {process.args[0]}"
    return line


def open_log(name):
    f = (OUT / name).open("w")
    LOGS.append(f)
    return f


def run(env, *argv, required=True):
    return subprocess.run([str(a) for a in argv], env=env, text=True, stdout=subprocess.PIPE,
                          stderr=subprocess.DEVNULL, check=required, timeout=15).stdout.strip()


def native_windows(connection, app_ref):
    return {properties(connection, ref, A)["Name"]: ref for ref in children(connection, app_ref)}


def proof():
    # Private temporary XDG dirs and bus; no global accessibility setting or user profile changes.
    with tempfile.TemporaryDirectory(prefix="campaign-a11y-") as private:
        runtime = Path(private)
        for name in ("runtime", "cache", "config", "data"):
            (runtime / name).mkdir(mode=0o700)
        env = dict(os.environ, XDG_RUNTIME_DIR=str(runtime / "runtime"),
                   XDG_CACHE_HOME=str(runtime / "cache"), XDG_CONFIG_HOME=str(runtime / "config"),
                   XDG_DATA_HOME=str(runtime / "data"), GSETTINGS_BACKEND="memory", NO_AT_BRIDGE="0")
        for name in ("DISPLAY", "WAYLAND_DISPLAY", "WAYLAND_SOCKET", "XAUTHORITY",
                     "AT_SPI_BUS_ADDRESS", "DBUS_SESSION_BUS_ADDRESS", "DBUS_STARTER_ADDRESS",
                     "DBUS_STARTER_BUS_TYPE", "CAMPAIGN_DEVELOPMENT_FIXTURE_PATH"):
            env.pop(name, None)
        xvfb = os.environ.get("CAMPAIGN_XVFB", "Xvfb")
        xdotool = os.environ.get("CAMPAIGN_XDOTOOL", "xdotool")
        wm = os.environ.get("CAMPAIGN_X11_WM", "xfwm4")

        def xdo(*args, required=True):
            return run(env, xdotool, *args, required=required)

        def window(title):
            return next(iter(xdo("search", "--onlyvisible", "--name", f"^{title}$", required=False).splitlines()), None)

        def capture(wid, name):
            run(env, "import", "-window", wid, str(OUT / (name + ".png")))

        try:
            x = launch(env, [xvfb, "-displayfd", "1", "-screen", "0", "2500x1640x24", "-nolisten", "tcp", "-ac"],
                       stdout=subprocess.PIPE, stderr=open_log("xvfb.log"), text=True)
            display = startup_line(x)
            assert display.isdigit(), "Xvfb did not allocate a private display"
            env["DISPLAY"] = ":" + display
            b = launch(env, ["dbus-daemon", "--session", "--nofork", "--print-address=1"],
                       stdout=subprocess.PIPE, stderr=open_log("dbus.log"), text=True)
            env["DBUS_SESSION_BUS_ADDRESS"] = startup_line(b)
            session = connect(env["DBUS_SESSION_BUS_ADDRESS"])
            bus_ref = ("org.a11y.Bus", "/org/a11y/bus")
            set_property(session, bus_ref, "org.a11y.Status", "IsEnabled", GLib.Variant("b", True))
            env["AT_SPI_BUS_ADDRESS"] = call(session, bus_ref, "org.a11y.Bus", "GetAddress")[0]
            access = connect(env["AT_SPI_BUS_ADDRESS"])
            # Activate the registry before launching the native adapter.
            children(access, REGISTRY)
            launch(env, [wm, "--compositor=off", "--replace"], stdout=open_log("wm.log"), stderr=subprocess.STDOUT)
            wait(lambda: "# 0x" in run(env, "xprop", "-root", "_NET_SUPPORTING_WM_CHECK", required=False))
            env.update(CAMPAIGN_HOST=str(Path(__file__).resolve()), CAMPAIGN_REAL_HOST=str(HOST),
                       CAMPAIGN_SETTINGS_PROXY="1", CAMPAIGN_SETTINGS_WIRE=str(WIRE))
            native = launch(env, [NATIVE, str(PACKAGE)], stdout=open_log("native.log"), stderr=subprocess.STDOUT)
            gm_wid = wait(lambda: window("Campaign Manager"))
            xdo("windowsize", gm_wid, 1600, 1500)
            xdo("windowmove", gm_wid, 10, 10)
            xdo("windowactivate", "--sync", gm_wid)

            def registered():
                # Ignore WM or other helper accessibles; inspect only the exact native process.
                for ref in children(access, REGISTRY):
                    pid = call(access, (DBUS_NAME, DBUS_PATH), DBUS_NAME, "GetConnectionUnixProcessID",
                               GLib.Variant("(s)", (ref[0],)))[0]
                    if pid == native.pid:
                        return ref
                return None

            app_ref = wait(registered)
            gm_ref = wait(lambda: native_windows(access, app_ref).get("Campaign Manager"))
            def rows():return wait(lambda:walk(access,gm_ref))
            def keyed(key):return wait(lambda:pick(walk(access,gm_ref),key))
            def click(key):
                r=wait(lambda:r if (r:=keyed(key)) and ENABLED in r["states"] else None)
                do_click(access,r)
            def exists(key): return any(r["id"]==key for r in rows())
            def enabled(key): return exists(key) and ENABLED in keyed(key)["states"]
            def wire():return [json.loads(x) for x in WIRE.read_text().splitlines() if x.endswith("}")]
            def focus(key):
                assert call(access,tuple(keyed(key)["ref"]),COMPONENT,"GrabFocus")[0]
                wait(lambda:FOCUSED in keyed(key)["states"])
            def focused(key): return exists(key) and FOCUSED in keyed(key)["states"]
            def text_of(key):
                r=keyed(key); return r.get("text") or r["name"]
            def held_capture(name):
                xdo("windowraise",player_wid)
                xdo("windowactivate","--sync",player_wid)
                wait(lambda:pick(walk(access,player_ref),"public-name")["name"]==PUBLIC)
                time.sleep(.2)
                capture(player_wid,name)
                assert int(run(env,"identify","-format","%k",OUT/(name+".png")))>16
                xdo("windowactivate","--sync",gm_wid)
            def open_settings():
                wait(lambda:enabled("settings-open"))
                click("settings-open")
                wait(lambda:exists("settings-close") and focused("settings-close"))
                assert text_of("settings-field-id")==f"Field-set ID: {FIELD['id']}"
                assert text_of("settings-field-version")==f"Version: {FIELD['version']}"
                expected="D&D 5.5e" if CASE=="known" else "Unrecognized field set (preserved as imported)"
                assert text_of("settings-field-name")==expected
                rs=rows()
                assert not any(EDITABLE in r["states"] for r in rs)
                assert {r["id"] for r in rs if "click" in r.get("actions",[])}=={"settings-stop","settings-close"}
                assert "other-record-tag" not in json.dumps(rs)
            wait(lambda:enabled("open-campaign"))
            click("open-campaign")
            wait(lambda:wire_count("campaign.open")==1 and enabled("settings-open"))
            # Help still routes keyboard independently; settings does not claim F1.
            focus("shell-mode-gm")
            xdo("key","F1")
            wait(lambda:exists("keyboard-help-close"))
            snapshot(access,gm_ref,"keyboard-help")
            xdo("key","Escape")
            wait(lambda:enabled("settings-open"))
            # Dirty description is kept in its original editor, not committed.
            click("npc-edit");wait(lambda:enabled("description-field"));focus("description-field")
            xdo("key","End")
            xdo("type"," PRIVATE_LOCAL_DIRTY")
            wait(lambda:"PRIVATE_LOCAL_DIRTY" in text_of("description-field") and not enabled("settings-open"))
            snapshot(access,gm_ref,"dirty-settings-disabled")
            click("discard")
            wait(lambda:enabled("settings-open") and "PRIVATE_LOCAL_DIRTY" not in text_of("description-read") and not exists("description-field"))
            click("stage-npc")
            wait(lambda:wire_count("presentation.stage")==1)
            click("play")
            wait(lambda:wire_count("presentation.play")==1)
            player_wid=wait(lambda:window("Player preview"))
            player_ref=wait(lambda:native_windows(access,app_ref).get("Player preview"))
            xdo("windowmove",player_wid,1720,30)
            xdo("windowactivate","--sync",gm_wid)
            return_gm_after_play(access,gm_ref)
            click("pause")
            wait(lambda:wire_count("presentation.pause")==1 and enabled("settings-open"))
            held_capture("held-before")
            open_settings()
            snapshot(access,gm_ref,"settings")
            capture(gm_wid,"settings")
            # Workspace/history commands and F1 do not run underneath.
            for chord in ("ctrl+w","ctrl+k","F1","alt+Left"):
                xdo("key",chord)
            assert exists("settings-close")
            xdo("key","Escape")
            wait(lambda:enabled("settings-open") and focused("settings-open"))
            open_settings()
            click("settings-close")
            wait(lambda:enabled("settings-open") and focused("settings-open"))
            held_capture("held-after")
            same=subprocess.run(["compare","-metric","AE",str(OUT/"held-before.png"),str(OUT/"held-after.png"),"null:"],
                                env=env,text=True,capture_output=True)
            assert same.returncode==0,(same.stdout,same.stderr)
            public=snapshot(access,player_ref,"held-player-tree")
            assert all(c not in json.dumps(public) for c in PRIVATE+[CID,str(PACKAGE),"other-record-tag"])
            # Stop remains separately accessible while the surface is open.
            open_settings()
            click("settings-stop")
            wait(lambda:wire_count("presentation.stop")==1 and not window("Player preview"))
            wait(lambda:enabled("settings-open"))
            open_settings()
            # Real WM close must take the existing clean exit policy, not
            # silently swallow the close because the local surface is open.
            xdo("key","alt+F4")
            wait(lambda:native.poll() is not None)
            assert native.returncode==0,native.returncode
        finally:
            for p in reversed(PROCESSES):
                if p.poll() is None:p.terminate()
            for p in reversed(PROCESSES):
                try:p.wait(timeout=8)
                except subprocess.TimeoutExpired:p.kill();p.wait()
            for f in LOGS:f.close()

proof()
AFTER=independent()
assert AFTER[0]["campaign"]==BASELINE[0]["campaign"]
assert AFTER[1]==BASELINE[1],(AFTER[1],BASELINE[1])
assert AFTER[4]==BASELINE[4]
assert AFTER[2]["status"]=="stopped" and AFTER[3] is None
rows=[json.loads(x) for x in WIRE.read_text().splitlines()]
pairs=list(zip(rows[::2],rows[1::2],strict=True))
assert all(a["phase"]=="sent" and b["phase"]=="ack" and a["method"]==b["method"] and b["ok"] for a,b in pairs)
for a,b in pairs:
    if a["method"]=="recovery.autoCheckpoint":
        assert b["result"]["capturedRevision"]==a["params"]["expectedRevision"]
        assert b["result"].get("draftFieldCount",0)==len(a["params"]["draftFields"])
methods=[a["method"] for a,b in pairs]
q=json.loads(subprocess.check_output([HOST,"run"],input=json.dumps({"method":"system.describe","params":{}})+"\n",text=True))["result"]
allowed={"campaign.open","campaign.close","presentation.stage","presentation.play","presentation.pause","presentation.stop","presentation.heartbeat","recovery.autoCheckpoint"}
assert set(methods)<=set(q["queries"])|allowed,set(methods)-set(q["queries"])-allowed
assert all(methods.count(m)==1 for m in ("campaign.open","presentation.stage","presentation.play","presentation.pause","presentation.stop")),methods
(OUT/"readback.json").write_text(json.dumps({"before":BASELINE,"after":AFTER},indent=2)+"\n")
(OUT/"result.json").write_text(json.dumps({"case":CASE,"hashes":HASHES,"fieldSet":FIELD,"heldPixelDifference":0,"wireMethods":methods},indent=2)+"\n")
print(f"PASS {CASE}: exact field-set, dirty/help/Escape/Stop/close, held pixels and independent campaign/workspace readback")
