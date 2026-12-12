#!/usr/bin/python3
"""Actual private Session related records, planned places and historical visits, private synthetic X11."""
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
                                          **({"error":row["error"]} if "error" in row else {}),
                                          **capture_full_readback(child,req,row,("campaign.open",))))+"\n")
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
    assert OUT.is_dir()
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
        npc=edit("npc.create",name="Synthetic guide")["npc"]
        npc["presentation"]["playerDescription"]="Public held guide."
        npc=edit("npc.update",npcId=npc["id"],presentation=npc["presentation"],notes=[{"type":"p","children":[{"text":"PRIVATE HELD NOTE"}]}])["npc"]
        records={"npc":npc}
        records["twin"]=edit("npc.create",name="Synthetic guide")["npc"]
        records["old"]=edit("location.create",name="Old harbor")["location"]
        records["new"]=edit("location.create",name="New harbor")["location"]
        records["arch-loc"]=edit("location.create",name="Archived harbor")["location"]
        records["faction"]=edit("faction.create",name="Synthetic guild")["faction"]
        records["thread"]=edit("thread.create",title="Synthetic thread")["thread"]
        records["item"]=edit("item.create",name="Synthetic item")["item"]
        records["missing"]=edit("item.create",name="Historical item")["item"]
        for i in range(6):records[f"extra-{i}"]=edit("item.create",name=f"Extra item {i}")["item"]
        old=records["old"]["id"];new=records["new"]["id"]
        artwork=Image.new("RGB",(400,300),"#8ab5b8")
        buf=io.BytesIO();artwork.save(buf,format="PNG")
        prepared=call("asset.prepareImage",base64=base64.b64encode(buf.getvalue()).decode())
        def map_(label,pin_id):
            # Same map and pin captions/IDs, distinct private camera anchors.
            x,y=(.72,.21) if label=="map-b" else (.3,.4)
            r=edit("map.create",name="Twin chart",kind="City",image=dict(type="img",url=prepared["dataUrl"]),width=400,height=300,
                locationIds=[],pins=[dict(id=pin_id,x=x,y=y,locationId=old,label="Twin gate",destinationMapId=None)],party=None)["map"];records[label]=r
        map_("map-a","same pin");map_("map-b","same pin");map_("map-missing","gone")
        def link(kind,label,text):return dict(kind=kind,targetId=records[label]["id"],label=text)
        links=[link("npc","twin","Exact active duplicate"),link("npc","npc","Historical duplicate"),link("item","missing","Retained missing item"),
               link("location","old","Exact old place"),link("faction","faction","Private faction"),link("thread","thread","Private thread"),link("item","item","Private item")]
        links += [link("item",f"extra-{i}",f"Extra reference {i}") for i in range(6)]
        def beat(id,title):return dict(id=id,title=title,status="planned",notes=[{"type":"p","children":[{"text":""}]}])
        session=edit("session.create",title="Synthetic related session",links=links,beats=[beat("direct","Direct plan"),beat("pin-a","Pin plan A"),beat("arch","Historical plan"),beat("gone","Missing pin plan")])["session"]
        records["session"]=session
        sid=session["id"]
        def place(map_label,pin_id):return dict(kind="pin",mapId=records[map_label]["id"],pinId=pin_id)
        edit("session.beat.setPlace",sessionId=sid,beatId="direct",place=dict(kind="location",locationId=old))
        edit("session.beat.setPlace",sessionId=sid,beatId="pin-a",place=place("map-a","same pin"))
        edit("session.beat.setPlace",sessionId=sid,beatId="arch",place=dict(kind="location",locationId=records["arch-loc"]["id"]))
        edit("session.beat.setPlace",sessionId=sid,beatId="gone",place=place("map-missing","gone"))
        edit("session.visit.record",sessionId=sid,place=place("map-a","same pin"),note="First fixed historical visit")
        edit("session.visit.record",sessionId=sid,place=place("map-a","same pin"),note="Repeated fixed historical visit")
        edit("session.visit.record",sessionId=sid,place=dict(kind="location",locationId=old),note="Direct recorded visit")
        edit("session.visit.record",sessionId=sid,place=place("map-b","same pin"),note="Different map exact same pin ID")
        edit("session.visit.record",sessionId=sid,place=place("map-missing","gone"),note="Missing original pin")
        records["map-a"]["pins"][0]["locationId"]=new;records["map-a"]=edit("map.update",map=records["map-a"])["map"]
        records["map-missing"]["pins"]=[];records["map-missing"]=edit("map.update",map=records["map-missing"])["map"]
        edit("record.archive",target=dict(kind="npc",id=npc["id"]))
        edit("record.archive",target=dict(kind="location",id=records["arch-loc"]["id"]))
        target=dict(kind="item",id=records["missing"]["id"]);call("record.deletePreview",target=target)
        edit("record.deletePermanent",target=target,confirmation=dict(target=target,confirmed=True))
        # Separate active held source; the historical NPC above stays archived.
        held=edit("npc.create",name="Held synthetic guide")["npc"];held["presentation"]["playerDescription"]="Public held guide."
        records["held"]=edit("npc.update",npcId=held["id"],presentation=held["presentation"],notes=[{"type":"p","children":[{"text":"PRIVATE HELD NOTE"}]}])["npc"]
        edit("campaign.save",path=str(PACKAGE))
        ws=call("workspace.status")
        def act(action):
            nonlocal ws
            ws=call("workspace.apply",campaignId=cid,expectedWorkspaceRevision=ws["workspaceRevision"],action=action)
            return ws
        tabs={}
        for label,dest in (("held",dict(kind="record",recordKind="npc",recordId=records["held"]["id"])),("session",dict(kind="record",recordKind="session",recordId=sid))):
            act(dict(kind="open",destination=dest));tabs[label]=ws["state"]["working"]["tree"]["activeTab"]
        act(dict(kind="focus",tabId=tabs["held"]));act(dict(kind="saveLayout"))
        baseline=call("campaign.inspect")["campaign"]
        p.stdin.close();assert p.wait(timeout=8)==0
        return cid,tabs,baseline,{k:r["id"] for k,r in records.items()}
if AUDIT_ONLY:
    evidence=json.loads((OUT/"measurements.json").read_text())
    assert {k:evidence[k] for k in HASHES}==HASHES
    IDS=evidence["ids"];TABS=evidence["tabs"]
    LOCATE_QUALIFIED=evidence.get("locateQualification")==1
    if LOCATE_QUALIFIED:
        baseline_bytes=(OUT/"fixture-baseline.json").read_bytes()
        assert hashlib.sha256(baseline_bytes).hexdigest()==evidence["baselineSha256"]
        BASELINE=json.loads(baseline_bytes)
    else:
        BASELINE=next(r["result"]["campaign"] for r in map(json.loads,WIRE.read_text().splitlines())
                      if r["phase"]=="ack" and r["method"]=="campaign.open" and r["result"]["campaign"] is not None)
    CID=BASELINE["id"]
else:
    CID,TABS,BASELINE,IDS=seed()
    LOCATE_QUALIFIED=True
    (OUT/"fixture-baseline.json").write_text(json.dumps(BASELINE,indent=2))
ARCHIVED={(r["kind"],r["id"]) for r in BASELINE["recordLifecycle"]["archived"]}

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
        for name in ("runtime", "cache", "config", "data", "home"):
            (runtime / name).mkdir(mode=0o700)
        # The dirty Quick Capture journey can invoke automatic recovery.
        # Keep its synthetic receipt in the isolated evidence profile;
        # never fall back to HOME or inherit another run's recovery store.
        state_dir=OUT/"private-state"
        state_dir.mkdir(mode=0o700)
        env = dict(os.environ, HOME=str(runtime / "home"),
                   XDG_RUNTIME_DIR=str(runtime / "runtime"),
                   XDG_CACHE_HOME=str(runtime / "cache"), XDG_CONFIG_HOME=str(runtime / "config"),
                   XDG_DATA_HOME=str(runtime / "data"), XDG_STATE_HOME=str(state_dir),
                   GSETTINGS_BACKEND="memory", NO_AT_BRIDGE="0")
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
            def dkey(kind,label):return f"directory-2-dossier-{INDEX[kind][IDS[label]]}"
            def toggle(kind,label):return f"directory-2-hierarchy-toggle-{INDEX[kind][IDS[label]]}"
            def replace(key,value):
                r=keyed(key);assert EDITABLE in r["states"],r
                assert call(access,tuple(r["ref"]),COMPONENT,"GrabFocus")[0]
                wait(lambda:FOCUSED in keyed(key)["states"])
                xdo("key","ctrl+a");time.sleep(.15)
                if value:xdo("type","--clearmodifiers",value)
                else:xdo("key","BackSpace")
                try:wait(lambda:keyed(key).get("text","")==value,4)
                except AssertionError:
                    screenshot("failed-input-"+key)
                    (OUT/("failed-input-"+key+".json")).write_text(json.dumps(keyed(key),indent=2))
                    # A consumed inert input frame makes no host change.
                    r=keyed(key);assert EDITABLE in r["states"] and FOCUSED in r["states"],r
                    xdo("key","ctrl+a");time.sleep(.15)
                    if value:xdo("type","--clearmodifiers",value)
                    else:xdo("key","Delete")
                    wait(lambda:keyed(key).get("text","")==value)
            def local_click(key,transition):
                before=wire_count("workspace.apply",sent=True)
                click(key)
                try:wait(transition,3)
                except AssertionError:
                    assert enabled(key) and wire_count("workspace.apply",sent=True)==before
                    click(key);wait(transition)
                assert wire_count("workspace.apply",sent=True)==before
            def screenshot(name):capture(gm_wid,name)
            def pointer(key):
                r=keyed(key);assert ENABLED in r["states"]
                x,y,w,h=call(access,tuple(r["ref"]),COMPONENT,"GetExtents",GLib.Variant("(u)",(0,)))[0]
                assert w>0 and h>0 and 0<x<1600 and 400<y<1500,(key,x,y,w,h)
                xdo("mousemove",int(x+w/2),int(y+h/2));xdo("click",1)
            wait(lambda:enabled("open-campaign"));click("open-campaign")
            wait(lambda:wire_count("campaign.open")==1 and enabled("stage-npc"))
            click("stage-npc");wait(lambda:wire_count("presentation.stage")==1)
            click("play");wait(lambda:wire_count("presentation.play")==1)
            player=wait(lambda:window("Player preview"));xdo("windowmove",player,1700,30)
            xdo("windowactivate","--sync",gm_wid);return_gm_after_play(access,gm_ref);click("pause");wait(lambda:wire_count("presentation.pause")==1)
            capture(player,"held-before")
            session_dest=destination("session","session")
            navigate(f"t-tab-{TABS['session']}",session_dest)
            def load():
                wait(lambda:enabled("session-nav-load"))
                n=wire_count("session.references",sent=True)
                local_click("session-nav-load",lambda:wire_count("session.references")==n+1 and exists("session-nav-related-0-0"))
                assert wire_count("session.references",sent=True)==n+1
            def back():
                navigate("workspace-back",session_dest)
                load()
            load()
            assert IDS["twin"] in keyed("session-nav-related-0-0")["name"]
            assert IDS["npc"] in keyed("session-nav-related-1-0")["name"] and not enabled("session-nav-related-1-0")
            assert IDS["missing"] in keyed("session-nav-related-2-0")["name"] and not enabled("session-nav-related-2-0")
            assert IDS["old"] in keyed("session-nav-related-3-0")["name"]
            screenshot("session-nav-related")
            # Explicit local page reveals final reference without another query.
            count=wire_count("session.references",sent=True)
            local_click("session-nav-related-next",lambda:exists("session-nav-related-12-0"))
            assert IDS["extra-5"] in keyed("session-nav-related-12-0")["name"] and wire_count("session.references",sent=True)==count
            local_click("session-nav-related-prev",lambda:exists("session-nav-related-0-0"))
            assert wire_count("session.references",sent=True)==count
            navigate("session-nav-related-0-0",destination("npc","twin"))
            back()
            # Use the exact planned direct location and map A, never same-name map B.
            assert IDS["old"] in keyed("session-nav-planned-0-0")["name"]
            assert IDS["map-a"] in keyed("session-nav-planned-1-0")["name"] and "same pin" in keyed("session-nav-planned-1-0")["name"]
            assert IDS["arch-loc"] in keyed("session-nav-planned-2-0")["name"] and not enabled("session-nav-planned-2-0")
            assert IDS["map-missing"] in keyed("session-nav-planned-3-0")["name"] and not enabled("session-nav-planned-3-0")
            assert not exists("session-nav-planned-0-1") and not exists("session-nav-planned-2-1")
            assert IDS["map-a"] in keyed("session-nav-planned-1-1")["name"] and enabled("session-nav-planned-1-1")
            assert IDS["map-missing"] in keyed("session-nav-planned-3-1")["name"] and not enabled("session-nav-planned-3-1")
            screenshot("session-nav-plans")
            navigate("session-nav-planned-0-0",destination("location","old"))
            back()
            navigate("session-nav-planned-1-0",destination("map","map-a"))
            assert active()["position"]["camera"] is None and active()["position"]["selectedPinId"] is None
            screenshot("session-nav-open-map")
            back()
            # Historical visit retains old location despite relink of original pin.
            assert IDS["old"] in keyed("session-nav-visits-0-0")["name"] and IDS["map-a"] in keyed("session-nav-visits-0-1")["name"]
            assert IDS["old"] in keyed("session-nav-visits-1-0")["name"] and IDS["map-a"] in keyed("session-nav-visits-1-1")["name"]
            assert not exists("session-nav-visits-2-1") and not exists("session-nav-visits-2-2")
            assert IDS["map-b"] in keyed("session-nav-visits-3-1")["name"]
            assert IDS["map-missing"] in keyed("session-nav-visits-4-1")["name"] and not enabled("session-nav-visits-4-1")
            assert IDS["map-missing"] in keyed("session-nav-visits-4-2")["name"] and not enabled("session-nav-visits-4-2")
            assert any("fixed recorded location retained" in r["name"] and IDS["new"] in r["name"] for r in rows())
            screenshot("session-nav-visits")
            navigate("session-nav-visits-0-0",destination("location","old"))
            back()
            navigate("session-nav-visits-1-1",destination("map","map-a"))
            assert active()["position"]["camera"] is None and active()["position"]["selectedPinId"] is None
            back()
            navigate("session-nav-visits-3-1",destination("map","map-b"))
            assert active()["position"]["camera"] is None and active()["position"]["selectedPinId"] is None
            back()
            # Locate is distinct from Open: it checkpoints the exact current
            # provenance pin and preserves the existing GM zoom. Same-name
            # maps and same pin IDs have distinguishable accepted anchors.
            def locate(key,map_label,x,y,expected_operations):
                assert IDS[map_label] in keyed(key)["name"] and "Locate current pin" in keyed(key)["name"]
                before=wire_count("workspace.apply",sent=True)
                navigate(key,destination("map",map_label))
                wait(lambda:active()["position"]["camera"]==dict(x=x,y=y,zoom=1.0)
                     and active()["position"]["selectedPinId"]=="same pin")
                wait(lambda:enabled("map-open-pin-location"))
                assert wire_count("workspace.apply",sent=True)==before+expected_operations
                assert any("Selected: Twin gate" in r["name"] for r in rows())
            locate("session-nav-planned-1-1","map-a",.3,.4,2)
            screenshot("session-nav-locate-planned")
            back()
            locate("session-nav-visits-3-2","map-b",.72,.21,2)
            screenshot("session-nav-locate-visit-distinct-map")
            back()
            # Historical visit remains the old location despite relink.
            # Locating that original (now relinked) pin opens its current GM
            # view without a redundant position mutation.
            assert any("fixed recorded location retained" in r["name"] and IDS["new"] in r["name"] for r in rows())
            locate("session-nav-visits-1-2","map-a",.3,.4,1)
            screenshot("session-nav-locate-relinked")
            back()
            before=wire_count("workspace.apply",sent=True)
            navigate("session-nav-visits-1-1",destination("map","map-a"))
            wait(lambda:enabled("map-open-pin-location"))
            assert active()["position"]["camera"]==dict(x=.3,y=.4,zoom=1.0)
            assert active()["position"]["selectedPinId"]=="same pin" and wire_count("workspace.apply",sent=True)==before+1
            screenshot("session-nav-open-preserves-located")
            back()
            # Quick Capture is local and refuses private navigation while dirty.
            replace("session-capture-text","UNSUBMITTED PRIVATE CAPTURE")
            count=wire_count("workspace.apply",sent=True);queries=wire_count("session.references",sent=True)
            assert not enabled("session-nav-load")
            assert not exists("session-nav-related-0-0") or not enabled("session-nav-related-0-0")
            assert active()["destination"]==session_dest and keyed("session-capture-text")["text"]=="UNSUBMITTED PRIVATE CAPTURE"
            assert wire_count("workspace.apply",sent=True)==count and wire_count("session.references",sent=True)==queries
            screenshot("session-nav-dirty")
            local_click("session-capture-discard",lambda:keyed("session-capture-text").get("text","")=="" and enabled("session-nav-load"))
            load()
            capture(player,"held-after")
            assert (OUT/"held-before.png").read_bytes()==(OUT/"held-after.png").read_bytes()
            click("stop");wait(lambda:wire_count("presentation.stop")==1 and not window("Player preview"))
            (OUT/"measurements.json").write_text(json.dumps(dict(
                **HASHES,ids=IDS,tabs=TABS,locateQualification=1,
                baselineSha256=hashlib.sha256((OUT/"fixture-baseline.json").read_bytes()).hexdigest()
            ),indent=2))
        finally:
            for p in reversed(PROCESSES):
                if p.poll() is None:p.terminate()
            for p in reversed(PROCESSES):
                try:p.wait(timeout=8)
                except subprocess.TimeoutExpired:p.kill();p.wait()
            for f in LOGS:f.close()

if not AUDIT_ONLY:proof()
requests=[("campaign.open",dict(path=str(PACKAGE),expectedRevision=0)),("campaign.inspect",{}),("workspace.status",{}),("presentation.status",{}),("presentation.live",{})]
rows=[json.loads(x) for x in subprocess.check_output([HOST,"run"],text=True,input="".join(json.dumps(dict(method=m,params=p))+"\n" for m,p in requests)).splitlines()]
assert all("result" in row for row in rows),rows
# Exact fresh full package content is compared with the independently seeded
# full baseline. The optional native overview wire is a different contract.
assert rows[1]["result"]["campaign"]==BASELINE
opened=next(r for r in map(json.loads,WIRE.read_text().splitlines()) if r["phase"]=="ack" and r["method"]=="campaign.open")
assert exact_result(opened)["campaign"]==BASELINE
assert rows[3]["result"]["status"]=="stopped" and rows[4]["result"] is None
wire=[json.loads(l) for l in WIRE.read_text().splitlines()]
assert len(wire)%2==0
assert all(a["phase"]=="sent" and b["phase"]=="ack" and a["method"]==b["method"] and b["ok"] for a,b in zip(wire[::2],wire[1::2]))
assert (OUT/"held-before.png").read_bytes()==(OUT/"held-after.png").read_bytes()
description=json.loads(subprocess.check_output([HOST,"run"],input=json.dumps(dict(method="system.describe",params={}))+ "\n",text=True))["result"]
mutations=[r["method"] for r in wire if r["phase"]=="sent" and r["method"] in description["mutations"]]
assert set(mutations)<={"campaign.open","workspace.apply","presentation.stage","presentation.play","presentation.pause","presentation.stop","presentation.heartbeat","recovery.autoCheckpoint"},mutations
for m in ("campaign.open","presentation.stage","presentation.play","presentation.pause","presentation.stop"):assert mutations.count(m)==1
actions=[r["params"] for r in wire if r["phase"]=="sent" and r["method"]=="workspace.apply"]
assert [r["expectedWorkspaceRevision"] for r in actions]==list(range(actions[0]["expectedWorkspaceRevision"],actions[0]["expectedWorkspaceRevision"]+len(actions)))
assert all(r["campaignId"]==CID for r in actions)
expected_opens=[("npc","twin"),("location","old"),("map","map-a"),("location","old"),("map","map-a"),("map","map-b")]
if LOCATE_QUALIFIED:
    expected_opens += [("map","map-a"),("map","map-b"),("map","map-a"),("map","map-a")]
    positions=[r["action"] for r in actions if r["action"]["kind"]=="setPosition"]
    assert len(positions)==2,positions
    assert [p["position"]["camera"] for p in positions]==[dict(x=.3,y=.4,zoom=1.0),dict(x=.72,y=.21,zoom=1.0)]
    assert all(p["position"]["selectedPinId"]=="same pin" for p in positions)
    for q,a in zip(wire[::2],wire[1::2]):
        if q["method"]!="workspace.apply" or q["params"]["action"]["kind"]!="setPosition":continue
        tree=a["result"]["state"]["working"]["tree"]
        tab=next(t for t in tree["tabs"] if t["id"]==tree["activeTab"])
        assert tab["id"]==q["params"]["action"]["tabId"]
        expected_map="map-a" if tab["position"]["camera"]["x"]==.3 else "map-b"
        assert tab["destination"]==dict(kind="record",recordKind="map",recordId=IDS[expected_map])
        assert tab["position"]==q["params"]["action"]["position"]
    assert all(r["action"]["kind"] in ("open","focus","navigate","setPosition") for r in actions)
else:
    # Retrospective audit preserves the pre-Locate proof's original assertions.
    assert all(r["action"]["kind"] in ("open","focus","navigate") for r in actions)
assert [r["action"] for r in actions if r["action"]["kind"]=="open"]==[dict(kind="open",paneId=2,destination=dict(kind="record",recordKind=k,recordId=IDS[n])) for k,n in expected_opens]
assert [r["action"]["direction"] for r in actions if r["action"]["kind"]=="navigate"]==["back"]*len(expected_opens)
assert [r["action"] for r in actions if r["action"]["kind"]=="focus"]==[dict(kind="focus",tabId=TABS["session"])]
refs=[(q,a) for q,a in zip(wire[::2],wire[1::2]) if q["method"]=="session.references"]
assert len(refs)==2*len(expected_opens)+2 # explicit loads, exact opens
assert all(q["params"]=={"sessionId":IDS["session"]} and a["result"]["revision"]==1 for q,a in refs)
assert all(a["result"]==refs[0][1]["result"] for q,a in refs)
last=next(r["result"] for r in reversed(wire) if r["phase"]=="ack" and r["method"] in ("workspace.apply","workspace.status"))
# Reopening creates a fresh workspace revision stream at 1. Every
# persisted workspace field (focus, tab/history, position, layout) must match.
assert rows[2]["result"]["workspaceRevision"]==1
assert last["workspaceRevision"]==actions[-1]["expectedWorkspaceRevision"]+1
assert rows[2]["result"]==dict(last,workspaceRevision=1)
held=dict(kind="npc",name="Held synthetic guide",description="Public held guide.",portraitUrl=None)
paused=[r["result"] for r in wire if r["phase"]=="ack" and r["method"] in ("presentation.status","presentation.pause") and r["result"]["status"]=="paused"]
assert paused and all(r["live"]==held and r["next"]==held for r in paused),paused
print(("PASS retrospective exact audit of completed actual UI evidence" if AUDIT_ONLY else "PASS exact Session related records, plans, fixed visits and composite pin Open/Locate, held privacy"),OUT)
