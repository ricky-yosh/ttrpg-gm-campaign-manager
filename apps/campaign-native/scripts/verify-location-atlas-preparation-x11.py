#!/usr/bin/python3
"""Actual fictional Location atlas preparation: scoped import, attachment draft, and unarmed new-pin handoff."""
import base64, hashlib, io, json, os, select, shutil, subprocess, sys, tempfile, time
from pathlib import Path
from compact_evidence import capture_full_readback, exact_result
if os.environ.get("CAMPAIGN_DOSSIER_ART_PROXY"):
    with subprocess.Popen([os.environ["CAMPAIGN_REAL_HOST"],"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True) as child, open(os.environ["CAMPAIGN_DOSSIER_ART_WIRE"],"w",buffering=1) as log:
        try:
            for line in sys.stdin:
                req=json.loads(line)
                log.write(json.dumps(dict(method=req["method"],phase="sent",params=req["params"]))+"\n")
                child.stdin.write(line);child.stdin.flush()
                response=child.stdout.readline()
                if not response:break
                row=json.loads(response)
                log.write(json.dumps(dict(method=req["method"],phase="ack",ok="result" in row,result=row.get("result"),
                    **capture_full_readback(child, req, row, ('campaign.open', 'campaign.inspect'))))+"\n")
                sys.stdout.write(response);sys.stdout.flush()
        finally:
            child.stdin.close()
    sys.exit()

from gi.repository import Gio, GLib
from presenter_mode_proof import return_gm_after_play
from PIL import Image, ImageChops

APP = Path(__file__).resolve().parent.parent
HOST = Path(os.environ.get("CAMPAIGN_HOST", APP.parent.parent / "target/debug/campaign")).resolve()
NATIVE = Path(os.environ.get("CAMPAIGN_NATIVE_BIN", APP / "target/debug/campaign-native")).resolve()
OUT = Path(sys.argv[1]).resolve() if len(sys.argv) >= 2 else Path(tempfile.mkdtemp(prefix="native-a11y-proof-"))
AUDIT_ONLY=sys.argv[2:]==["--audit-existing"]
assert len(sys.argv)<=2 or AUDIT_ONLY
if AUDIT_ONLY:
    packages=list(OUT.glob("synthetic-*/synthetic.campaign"))
    assert len(packages)==1 and packages[0].resolve().is_relative_to(OUT)
    PACKAGE=packages[0]
else:
    OUT.mkdir(parents=True, exist_ok=True)
    PACKAGE = Path(tempfile.mkdtemp(prefix="synthetic-", dir=OUT)) / "synthetic.campaign"
WIRE = OUT / "wire.jsonl"
HASHES={"host":hashlib.sha256(HOST.read_bytes()).hexdigest(),"native":hashlib.sha256(NATIVE.read_bytes()).hexdigest()}
MEASUREMENTS={}


# Distinct, high-contrast synthetic raster fixtures; no user artwork.
def seed():
    with subprocess.Popen([HOST,"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True) as p:
        rev=serial=0
        def call(method,**params):
            nonlocal rev,serial
            serial+=1;p.stdin.write(json.dumps(dict(jsonrpc="2.0",id=serial,method=method,params=params))+"\n");p.stdin.flush()
            row=json.loads(p.stdout.readline());assert row["id"]==serial and "result" in row,row
            r=row["result"];rev=r.get("revision",rev) if isinstance(r,dict) else rev;return r
        def edit(method,**params):return call(method,expectedRevision=rev,**params)
        cid=edit("campaign.new",name="PRIVATE synthetic hierarchy")["campaign"]["id"]
        npc=edit("npc.create",name="Held synthetic guide")["npc"]
        npc["presentation"]["playerDescription"]="Public held guide."
        npc=edit("npc.update",npcId=npc["id"],presentation=npc["presentation"],notes=[{"type":"p","children":[{"text":"PRIVATE HELD NOTE"}]}])["npc"]
        records={"held":npc}
        records["owner"]=edit("location.create",name="Twin harbor")["location"]
        records["other"]=edit("location.create",name="Twin harbor")["location"]
        owner=records["owner"]["id"];other=records["other"]["id"]
        artwork=Image.new("RGB",(400,300),"#8ab5b8")
        buf=io.BytesIO();artwork.save(buf,format="PNG")
        prepared=call("asset.prepareImage",base64=base64.b64encode(buf.getvalue()).decode())
        for label,attached in (("map-a",[owner]),("map-b",[other]),("map-archive",[])):
            records[label]=edit("map.create",name="Twin chart",kind="City",image=dict(type="img",url=prepared["dataUrl"]),width=400,height=300,
                locationIds=attached,pins=[dict(id="same pin",x=.5,y=.5,locationId=other,label="Twin gate",destinationMapId=None)],party=None)["map"]
        edit("record.archive",target=dict(kind="map",id=records["map-archive"]["id"]))
        Image.new("RGB",(73,49),"#a05ea0").save(OUT/"import-art.png")
        edit("campaign.save",path=str(PACKAGE))
        ws=call("workspace.status")
        def act(action):
            nonlocal ws
            ws=call("workspace.apply",campaignId=cid,expectedWorkspaceRevision=ws["workspaceRevision"],action=action)
            return ws
        tabs={}
        for label,dest in [(label,dict(kind="record",recordKind=kind,recordId=records[label]["id"])) for label,kind in (("held","npc"),("map-a","map"),("map-b","map"),("owner","location"))]:
            act(dict(kind="open",destination=dest));tabs[label]=ws["state"]["working"]["tree"]["activeTab"]
        act(dict(kind="focus",tabId=tabs["held"]));act(dict(kind="saveLayout"))
        baseline=call("campaign.inspect")["campaign"]
        p.stdin.close();assert p.wait(timeout=8)==0
        return cid,tabs,baseline,{k:r["id"] for k,r in records.items()}
if AUDIT_ONLY:
    evidence=json.loads((OUT/"measurements.json").read_text())
    assert {k:evidence[k] for k in HASHES}==HASHES
    IDS=evidence["ids"];TABS=evidence["tabs"]
    BASELINE=next(exact_result(r)["campaign"] for r in map(json.loads,WIRE.read_text().splitlines())
                  if r["phase"]=="ack" and r["method"]=="campaign.open")
    CID=BASELINE["id"]
else:
    CID,TABS,BASELINE,IDS=seed()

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


def pick(rows, accessible_id):
    found = [row for row in rows if row["id"] == accessible_id]
    assert len(found) == 1, (accessible_id, found)
    return found[0]


def do_click(connection, row):
    assert row["name"], row
    assert row["role"] in (BUTTON,37,62) and ENABLED in row["states"] and "click" in row.get("actions", []), row
    index = row["actions"].index("click")
    assert call(connection, tuple(row["ref"]), ACTION, "DoAction", GLib.Variant("(i)", (index,)))[0]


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
    with tempfile.TemporaryDirectory(prefix="campaign-a11y-",ignore_cleanup_errors=True) as private:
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
            x = launch(env, [xvfb, "-displayfd", "1", "-screen", "0", "3000x2700x24", "-nolisten", "tcp", "-ac"],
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
            env.update(CAMPAIGN_HOST=str(Path(__file__).resolve()), CAMPAIGN_REAL_HOST=str(HOST), CAMPAIGN_DOSSIER_ART_PROXY="1", CAMPAIGN_DOSSIER_ART_WIRE=str(WIRE))
            native = launch(env, [NATIVE, str(PACKAGE)], stdout=open_log("native.log"), stderr=subprocess.STDOUT)
            gm_wid = wait(lambda: window("Campaign Manager"))
            xdo("windowsize", gm_wid, 1600, 2500)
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
            def light_rows():
                found=[]
                def descend(ref):
                    props=properties(access,ref,A)
                    found.append(dict(ref=ref,id=props.get("AccessibleId",""),name=props.get("Name","")))
                    for child in children(access,ref):descend(child)
                descend(gm_ref)
                return found
            def rows():return wait(light_rows)
            def keyed(key):return wait(lambda:node(access,tuple(pick(rows(),key)["ref"])))
            def click(key):
                r=wait(lambda:r if (r:=keyed(key)) and ENABLED in r["states"] else None)
                do_click(access,r)
            def exists(key): return any(r["id"]==key for r in rows())
            def enabled(key): return exists(key) and ENABLED in keyed(key)["states"]
            def wire():
                return [json.loads(l) for l in WIRE.read_text().splitlines() if l.endswith("}")]
            def workspace():
                for r in reversed(wire()):
                    if r["phase"]=="ack" and r["method"] in ("workspace.status","workspace.apply") and r["ok"]:return r["result"]
            def active():
                w=workspace();tree=w["state"]["working"]["tree"]
                assert tree["kind"]=="pane",tree
                return next(t for t in tree["tabs"] if t["id"]==tree["activeTab"])
            def destination(kind,label):return dict(kind="record",recordKind=kind,recordId=IDS[label])
            def navigate(key,expected):
                before=active()["destination"];count=wire_count("workspace.apply",sent=True)
                click(key)
                try:wait(lambda:active()["destination"]==expected,4)
                except AssertionError:
                    # A local action may race a heartbeat inert frame. Only a
                    # fresh explicit click after proving no request was sent,
                    # same accepted destination and current enabled row.
                    assert active()["destination"]==before and wire_count("workspace.apply",sent=True)==count and enabled(key)
                    click(key);wait(lambda:active()["destination"]==expected)
            def local_click(key,transition):
                before=wire_count("workspace.apply",sent=True)
                click(key)
                try:wait(transition,3)
                except AssertionError:
                    assert enabled(key) and wire_count("workspace.apply",sent=True)==before
                    click(key);wait(transition)
                assert wire_count("workspace.apply",sent=True)==before
            def screenshot(name):capture(gm_wid,name)
            wait(lambda:enabled("open-campaign"));click("open-campaign")
            wait(lambda:wire_count("campaign.open")==1 and enabled("stage-npc"))
            click("stage-npc");wait(lambda:wire_count("presentation.stage")==1)
            click("play");wait(lambda:wire_count("presentation.play")==1)
            player=wait(lambda:window("Player preview"));xdo("windowmove",player,1700,30)
            xdo("windowactivate","--sync",gm_wid);return_gm_after_play(access,gm_ref);click("pause");wait(lambda:wire_count("presentation.pause")==1)
            capture(player,"held-before")
            owner=destination("location","owner")
            maps=dict(kind="directory",directory="maps")
            map_a=destination("map","map-a");map_b=destination("map","map-b")
            def back():
                navigate("workspace-back",owner)
                wait(lambda:enabled("location-atlas-import"))
            def choose():
                wait(lambda:enabled("location-atlas-choose"))
                if not exists("location-atlas-attach-0"):
                    local_click("location-atlas-choose",lambda:exists("location-atlas-attach-0"))
                assert IDS["map-a"] in keyed("location-atlas-attach-0")["name"] and not enabled("location-atlas-attach-0")
                assert IDS["map-b"] in keyed("location-atlas-attach-1")["name"] and enabled("location-atlas-attach-1")
                assert IDS["map-archive"] in keyed("location-atlas-attach-2")["name"] and not enabled("location-atlas-attach-2")
                assert enabled("location-atlas-place-0") and not enabled("location-atlas-place-2")
            def replace(key,value):
                r=keyed(key);assert EDITABLE in r["states"],r
                assert call(access,tuple(r["ref"]),COMPONENT,"GrabFocus")[0]
                wait(lambda:FOCUSED in keyed(key)["states"])
                xdo("key","ctrl+a");time.sleep(.15);xdo("type","--clearmodifiers",value)
                wait(lambda:keyed(key).get("text","")==value)
            def no_owner_write():
                assert wire_count("map.create",sent=True)==0 and wire_count("map.update",sent=True)==0 and wire_count("campaign.save",sent=True)==0
            navigate(f"t-tab-{TABS['owner']}",owner)
            choose();screenshot("atlas-choices")
            # Existing map already attached or archived must not be offered as an active attach.
            local_click("location-atlas-choose",lambda:not exists("location-atlas-attach-0"))
            navigate("location-atlas-import",maps)
            wait(lambda:enabled("new-map-discard") and exists("new-map-location-0"))
            assert not enabled("new-map-create");no_owner_write()
            screenshot("atlas-import-draft")
            local_click("new-map-discard",lambda:exists("new-map") and not exists("new-map-discard"));no_owner_write()
            back();choose()
            navigate("location-atlas-attach-1",map_b)
            wait(lambda:enabled("map-edit-apply-metadata"))
            screenshot("atlas-attach-draft")
            local_click("save-campaign",lambda:any("prepared Location atlas draft before Save" in r["name"] for r in rows()))
            no_owner_write()
            local_click("map-edit-discard",lambda:not enabled("map-edit-apply-metadata"));no_owner_write()
            back();choose()
            navigate("location-atlas-attach-1",map_b)
            wait(lambda:enabled("map-edit-apply-metadata"));no_owner_write()
            click("map-edit-apply-metadata");wait(lambda:wire_count("map.update")==1 and not enabled("map-edit-apply-metadata"))
            # Ordinary exact campaign Undo/Redo; explicit Save only afterward.
            wait(lambda:enabled("map-undo"));click("map-undo");wait(lambda:wire_count("history.undo")==1 and enabled("map-redo"))
            click("map-redo");wait(lambda:wire_count("history.redo")==1 and enabled("save-campaign"))
            click("save-campaign");wait(lambda:wire_count("campaign.save")==1)
            back()
            wait(lambda:enabled("location-atlas-choose"))
            if not exists("location-atlas-attach-0"):
                local_click("location-atlas-choose",lambda:exists("location-atlas-attach-0"))
            assert not enabled("location-atlas-attach-1") and enabled("location-atlas-place-0")
            navigate("location-atlas-place-0",map_a)
            wait(lambda:enabled("map-edit-arm-pin") and enabled("map-edit-discard"))
            assert not enabled("map-edit-confirm-placement") and not exists("map-edit-ghost")
            assert not enabled("map-edit-apply-metadata")
            assert wire_count("map.update",sent=True)==1 and wire_count("campaign.save",sent=True)==1
            screenshot("atlas-unarmed-pin-form")
            local_click("map-edit-discard",lambda:not enabled("map-edit-arm-pin"))
            back()
            # Explicit import via normal map draft/art preparation, never automatic.
            navigate("location-atlas-import",maps)
            wait(lambda:enabled("new-map-discard"))
            replace("new-map-name","Imported fictional map")
            replace("map-image-path",str(OUT/"import-art.png"))
            click("new-map-image");wait(lambda:enabled("new-map-create"),60)
            screenshot("atlas-import-ready")
            click("new-map-create");wait(lambda:wire_count("map.create")==1)
            def imported():
                for r in reversed(wire()):
                    if r["phase"]=="ack" and r["method"]=="map.create" and r["ok"]:
                        return r["result"]["map"]["id"]
            wait(lambda:imported() and active()["destination"]==dict(kind="record",recordKind="map",recordId=imported()) and enabled("save-campaign"))
            click("save-campaign");wait(lambda:wire_count("campaign.save")==2)
            screenshot("atlas-import-saved")
            capture(player,"held-after")
            assert (OUT/"held-before.png").read_bytes()==(OUT/"held-after.png").read_bytes()
            click("stop");wait(lambda:wire_count("presentation.stop")==1 and not window("Player preview"))
            (OUT/"measurements.json").write_text(json.dumps(dict(**HASHES,ids=IDS,tabs=TABS),indent=2))
        finally:
            for p in reversed(PROCESSES):
                if p.poll() is None:p.terminate()
            for p in reversed(PROCESSES):
                try:p.wait(timeout=8)
                except subprocess.TimeoutExpired:p.kill();p.wait()
            for f in LOGS:f.close()

if not AUDIT_ONLY:proof()
requests=[("campaign.open",dict(path=str(PACKAGE),expectedRevision=0)),("campaign.inspect",{}),("workspace.status",{}),("presentation.status",{}),("presentation.live",{})]
fresh=[json.loads(x) for x in subprocess.check_output([HOST,"run"],text=True,input="".join(json.dumps(dict(method=m,params=p))+"\n" for m,p in requests)).splitlines()]
assert all("result" in r for r in fresh),fresh
assert fresh[3]["result"]["status"]=="stopped" and fresh[4]["result"] is None
wire=[json.loads(l) for l in WIRE.read_text().splitlines()]
assert len(wire)%2==0
pairs=list(zip(wire[::2],wire[1::2]))
assert all(a["phase"]=="sent" and b["phase"]=="ack" and a["method"]==b["method"] and b["ok"] for a,b in pairs)
assert (OUT/"held-before.png").read_bytes()==(OUT/"held-after.png").read_bytes()
description=json.loads(subprocess.check_output([HOST,"run"],input=json.dumps(dict(method="system.describe",params={}))+ "\n",text=True))["result"]
mutations=[q["method"] for q,a in pairs if q["method"] in description["mutations"]]
assert set(mutations)<={"campaign.open","workspace.apply","presentation.stage","presentation.play","presentation.pause","presentation.stop","presentation.heartbeat","map.update","map.create","history.undo","history.redo","campaign.save","operation.start","operation.takeResult","recovery.autoCheckpoint"},mutations
for m,n in (("campaign.open",1),("presentation.stage",1),("presentation.play",1),("presentation.pause",1),("presentation.stop",1),("map.update",1),("map.create",1),("history.undo",1),("history.redo",1),("campaign.save",2),("operation.start",1),("operation.takeResult",1)):assert mutations.count(m)==n,(m,mutations)
base=next(exact_result(a)["campaign"] for q,a in pairs if q["method"]=="campaign.open")
before=next(m for m in base["maps"] if m["id"]==IDS["map-b"])
q,a=next((q,a) for q,a in pairs if q["method"]=="map.update")
updated=a["result"]["map"];expected=dict(before,locationIds=before["locationIds"]+[IDS["owner"]])
assert updated==expected,(updated,expected)
assert q["params"]["expectedRevision"]==1 and q["params"]["map"]["locationIds"]==expected["locationIds"]
assert a["result"]["revision"]==2
q,a=next((q,a) for q,a in pairs if q["method"]=="map.create")
created=a["result"]["map"]
start,started=next((q,a) for q,a in pairs if q["method"]=="operation.start")
take,taken=next((q,a) for q,a in pairs if q["method"]=="operation.takeResult")
assert start["params"]==dict(kind="prepareImage",base64=base64.b64encode((OUT/"import-art.png").read_bytes()).decode())
assert started["result"]["state"]=={"status":"running"}
assert take["params"]==started["result"]["operation"]==taken["result"]["operation"]
prepared=taken["result"]["image"]
assert prepared["width"]==73 and prepared["height"]==49
assert q["params"]["image"]=={"type":"img","url":prepared["dataUrl"]}==created["image"]
assert q["params"]["locationIds"]==[IDS["owner"]] and created["locationIds"]==[IDS["owner"]]
assert not created["pins"] and created["party"] is None and created["width"]==73 and created["height"]==49 and created["name"]=="Imported fictional map"
assert q["params"]["expectedRevision"]==5 and a["result"]["revision"]==6
actions=[q["params"] for q,a in pairs if q["method"]=="workspace.apply"]
opens=[r["action"] for r in actions if r["action"]["kind"]=="open"]
def record(k,id):return dict(kind="record",recordKind=k,recordId=id)
assert [r["destination"] for r in opens]==[dict(kind="directory",directory="maps"),record("map",IDS["map-b"]),record("map",IDS["map-b"]),record("map",IDS["map-a"]),dict(kind="directory",directory="maps"),record("map",created["id"])]
assert all(r.get("paneId")==2 for r in opens[:-1])
assert [r["action"]["direction"] for r in actions if r["action"]["kind"]=="navigate"]==["back"]*4
assert [r["action"] for r in actions if r["action"]["kind"]=="focus"]==[dict(kind="focus",tabId=TABS["owner"])]
assert all(r["action"]["kind"] in ("open","focus","navigate") for r in actions)
assert [r["expectedWorkspaceRevision"] for r in actions]==list(range(actions[0]["expectedWorkspaceRevision"],actions[0]["expectedWorkspaceRevision"]+len(actions)))
for i,(q,a) in enumerate(pairs):
    if q["method"]=="workspace.apply" and q["params"]["action"]["kind"]=="open":
        if q["params"]["action"]["destination"].get("recordId")==created["id"]:continue
        target=q["params"]["action"]["destination"]
        start=i-2 if target["kind"]=="record" else i-1
        assert pairs[start][0]["method"]=="location.get" and pairs[start][0]["params"]=={"locationId":IDS["owner"]}
        assert pairs[start][1]["result"]["location"]==next(l for l in base["locations"] if l["id"]==IDS["owner"])
        if target["kind"]=="record":
            pq,pa=pairs[i-1];assert pq["method"]=="map.get" and pq["params"]=={"mapId":target["recordId"]}
            assert pa["result"]["map"]==next(m for m in base["maps"] if m["id"]==target["recordId"])
# Whole accepted campaign after each history step: exact map restoration,
# no unrelated change. Save may canonicalize newly imported managed image.
def inspect_after(method):
    i=next(i for i,(q,a) in enumerate(pairs) if q["method"]==method)
    return next(exact_result(a)["campaign"] for q,a in pairs[i+1:] if q["method"]=="campaign.inspect")
undo=inspect_after("history.undo");redo=inspect_after("history.redo")
assert next(m for m in undo["maps"] if m["id"]==IDS["map-b"])==before
assert next(m for m in redo["maps"] if m["id"]==IDS["map-b"])==updated
assert undo==dict(base,updatedAt=undo["updatedAt"])
assert redo==dict(base,updatedAt=redo["updatedAt"],maps=[updated if m["id"]==IDS["map-b"] else m for m in base["maps"]])
opened=fresh[1]["result"]["campaign"]
final=next(exact_result(a)["campaign"] for q,a in reversed(pairs) if q["method"]=="campaign.inspect")
assert opened==final
old_maps=[m for m in opened["maps"] if m["id"]!=created["id"]]
assert old_maps==[updated if m["id"]==IDS["map-b"] else m for m in base["maps"]]
assert all(opened[k]==v for k,v in base.items() if k not in ("maps","updatedAt"))
new=next(m for m in opened["maps"] if m["id"]==created["id"])
assert new["locationIds"]==[IDS["owner"]] and new["pins"]==[] and new["party"] is None
assert new==created
prepared_bytes=base64.b64decode(created["image"]["url"].split(",",1)[1])
asset_sha=hashlib.sha256(prepared_bytes).hexdigest()
assert (PACKAGE/"assets"/f"{asset_sha}.webp").read_bytes()==prepared_bytes
last=next(a["result"] for q,a in reversed(pairs) if q["method"] in ("workspace.apply","workspace.status"))
assert fresh[2]["result"]==dict(last,workspaceRevision=1)
held=dict(kind="npc",name="Held synthetic guide",description="Public held guide.",portraitUrl=None)
paused=[a["result"] for q,a in pairs if q["method"] in ("presentation.status","presentation.pause") and a["result"]["status"]=="paused"]
assert paused and all(r["live"]==held and r["next"]==held for r in paused),paused
print(("PASS retrospective exact audit of completed actual UI evidence" if AUDIT_ONLY else "PASS explicit private Location atlas import and attachment apply/undo/save, unarmed form, held privacy"),OUT)
