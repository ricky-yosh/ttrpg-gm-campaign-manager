#!/usr/bin/python3
"""Actual accepted Sessions and Story Threads grouped private directory navigation, private synthetic X11."""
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
                    **capture_full_readback(child, req, row, ('campaign.open',))))+"\n")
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
        def session(label,title,number,previous=False,date=""):
            r=edit("session.create",title=title,number=number,previous=previous,date=date)["session"];records[label]=r
        session("up20","Twin session",20,False,"2026-12-20")
        session("old1","Twin session",1,True)
        session("up3","Twin session",3,False,"2026-12-03")
        session("old17","Twin session",17,True,"2026-11-17")
        session("arch-session","Twin session",3,False,"2025-01-01")
        edit("record.archive",target=dict(kind="session",id=records["arch-session"]["id"]))
        for i in range(40):session(f"filler-{i:02}",f"Preparation filler {i:02}",100+i)
        def thread(label,title,status,origin):
            r=edit("thread.create",title=title)["thread"]
            r["status"]=status;r["origin"]=origin
            records[label]=edit("thread.update",thread=r)["thread"]
        thread("idea","Twin thread","idea","Private blue clue")
        thread("active","Twin thread","active","Private green clue")
        thread("hold","Quiet preparation","onHold","Private hold")
        thread("resolved","Twin thread","resolved","Private resolved unique clue")
        thread("arch-thread","Twin thread","resolved","Private archived clue")
        edit("record.archive",target=dict(kind="thread",id=records["arch-thread"]["id"]))
        edit("campaign.save",path=str(PACKAGE))
        ws=call("workspace.status")
        def act(action):
            nonlocal ws
            ws=call("workspace.apply",campaignId=cid,expectedWorkspaceRevision=ws["workspaceRevision"],action=action)
            return ws
        tabs={}
        for label,dest in (("npc",dict(kind="record",recordKind="npc",recordId=npc["id"])),("sessions",dict(kind="directory",directory="sessions")),("threads",dict(kind="directory",directory="threads"))):
            act(dict(kind="open",destination=dest));tabs[label]=ws["state"]["working"]["tree"]["activeTab"]
        act(dict(kind="focus",tabId=tabs["npc"]));act(dict(kind="saveLayout"))
        baseline=call("campaign.inspect")["campaign"]
        p.stdin.close();assert p.wait(timeout=8)==0
        return cid,tabs,baseline,{k:r["id"] for k,r in records.items()}
if AUDIT_ONLY:
    evidence=json.loads((OUT/"measurements.json").read_text())
    assert {k:evidence[k] for k in HASHES}==HASHES
    IDS=evidence["ids"];TABS=evidence["tabs"]
    BASELINE=next(exact_result(r)["campaign"] for r in map(json.loads,WIRE.read_text().splitlines())
                  if r["phase"]=="ack" and r["method"]=="campaign.open" and r["result"]["campaign"] is not None)
    CID=BASELINE["id"]
else:
    CID,TABS,BASELINE,IDS=seed()
ARCHIVED={(r["kind"],r["id"]) for r in BASELINE["recordLifecycle"]["archived"]}
INDEX={kind:{r["id"]:i for i,r in enumerate(r for r in BASELINE[kind+"s"] if (kind,r["id"]) not in ARCHIVED)} for kind in ("session","thread")}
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
            x = launch(env, [xvfb, "-displayfd", "1", "-screen", "0", "3000x1800x24", "-nolisten", "tcp", "-ac"],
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
            def dkey(kind,label):return f"directory-2-story-{INDEX[kind][IDS[label]]}"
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
            sessions_dir=dict(kind="directory",directory="sessions")
            threads_dir=dict(kind="directory",directory="threads")
            query="directory-2-story-search"
            def row_order(labels,kind):
                keys=[dkey(kind,label) for label in labels]
                observed=[r["id"] for r in rows() if r["id"] in keys]
                assert observed==keys,(observed,keys)
            def record_rows():
                return [r for r in rows() if r["id"].startswith("directory-2-story-") and r["id"].split("-")[-1].isdigit()]
            def keyboard_open(key,expected):
                heartbeat=wire_count("presentation.heartbeat")
                wait(lambda:wire_count("presentation.heartbeat")>heartbeat and wire_count("presentation.heartbeat",sent=True)==wire_count("presentation.heartbeat"),12)
                r=wait(lambda:r if (r:=keyed(key)) and ENABLED in r["states"] and FOCUSABLE in r["states"] else None)
                assert call(access,tuple(r["ref"]),COMPONENT,"GrabFocus")[0]
                wait(lambda:FOCUSED in keyed(key)["states"])
                before=wire_count("workspace.apply",sent=True);original=active()["destination"]
                xdo("key","Return")
                wait(lambda:active()["destination"]==expected,15)
                assert wire_count("workspace.apply",sent=True)==before+1
            navigate(f"t-tab-{TABS['sessions']}",sessions_dir)
            wait(lambda:enabled(dkey("session","up3")))
            assert all(exists(f"directory-2-story-group-{g}") for g in ("upcoming","previous"))
            row_order(["up3","up20","old17","old1"],"session")
            assert "2026-12-03" in keyed(dkey("session","up3"))["name"]
            assert "No date set" in keyed(dkey("session","old1"))["name"]
            assert all(IDS["arch-session"] not in r["name"] for r in rows())
            screenshot("story-sessions-grouped")
            replace(query,"3 Twin session")
            wait(lambda:len(record_rows())==1)
            assert IDS["up3"] in keyed(dkey("session","up3"))["name"]
            screenshot("story-session-number-search")
            keyboard_open(dkey("session","up3"),destination("session","up3"))
            wait(lambda:enabled("session-edit"))
            local_click("session-edit",lambda:exists("session-title"))
            replace("session-title","UNSUBMITTED PRIVATE SESSION DRAFT")
            before=wire_count("workspace.apply",sent=True)
            assert not exists(query)
            wait(lambda:enabled(f"t-tab-{TABS['sessions']}"))
            click(f"t-tab-{TABS['sessions']}");wait(lambda:enabled("draft-nav-cancel"))
            click("draft-nav-cancel");wait(lambda:not exists("draft-nav-cancel"))
            assert active()["destination"]==destination("session","up3") and wire_count("workspace.apply",sent=True)==before
            assert keyed("session-title")["text"]=="UNSUBMITTED PRIVATE SESSION DRAFT"
            screenshot("story-session-dirty")
            local_click("session-discard",lambda:enabled("session-edit") and not exists("session-title"))
            navigate("workspace-back",sessions_dir)
            wait(lambda:keyed(query).get("text","")=="3 Twin session" and len(record_rows())==1)
            replace(query,"Twin session")
            wait(lambda:len(record_rows())==4)
            row_order(["up3","up20","old17","old1"],"session")
            replace(query,"")
            wait(lambda:len(record_rows())==44)
            # Real directory scroll, then exact physical row focus/open and return.
            xdo("mousemove","--window",gm_wid,850,1000);xdo("click","--repeat",30,5)
            wait(lambda:active()["position"]["scrollY"]>200)
            time.sleep(.8)
            bottom=active()["position"]["scrollY"];assert bottom>200
            screenshot("story-sessions-scrolled")
            def extents(key):
                r=keyed(key)
                return call(access,tuple(r["ref"]),COMPONENT,"GetExtents",GLib.Variant("(u)",(0,)))[0]
            lower=None
            for i in range(30,40):
                candidate=dkey("session",f"filler-{i:02}")
                try:
                    x,y,w,h=extents(candidate)
                    if 480<y and y+h<1450:lower=(candidate,i,(x,y,w,h));break
                except GLib.Error:pass
            assert lower is not None, "No visible lower row"
            key,i,old_extent=lower
            keyboard_open(key,destination("session",f"filler-{i:02}"))
            navigate("workspace-back",sessions_dir)
            wait(lambda:active()["position"]["scrollY"]==bottom)
            wait(lambda:abs(extents(key)[1]-old_extent[1])<=2)
            screenshot("story-sessions-restored")
            navigate(f"t-tab-{TABS['threads']}",threads_dir)
            wait(lambda:enabled("directory-2-story-resolved-toggle"))
            assert all(exists(f"directory-2-story-group-{g}") for g in ("active","idea","on-hold","resolved"))
            row_order(["active","idea","hold"],"thread")
            assert not exists(dkey("thread","resolved"))
            screenshot("story-thread-groups")
            local_click("directory-2-story-resolved-toggle",lambda:enabled(dkey("thread","resolved")))
            screenshot("story-thread-expanded")
            local_click("directory-2-story-resolved-toggle",lambda:not exists(dkey("thread","resolved")))
            replace(query,"blue clue")
            wait(lambda:len(record_rows())==1 and exists(dkey("thread","idea")))
            assert IDS["idea"] in keyed(dkey("thread","idea"))["name"]
            screenshot("story-thread-origin-search")
            replace(query,"resolved unique clue")
            wait(lambda:len(record_rows())==1 and enabled(dkey("thread","resolved")))
            assert not enabled("directory-2-story-resolved-toggle")
            screenshot("story-thread-resolved-search")
            keyboard_open(dkey("thread","resolved"),destination("thread","resolved"))
            navigate("workspace-back",threads_dir)
            wait(lambda:keyed(query).get("text","")=="resolved unique clue" and enabled(dkey("thread","resolved")))
            replace(query,"Twin thread")
            wait(lambda:len(record_rows())==3)
            assert all(IDS["arch-thread"] not in r["name"] for r in rows())
            row_order(["active","idea","resolved"],"thread")
            replace(query,"")
            wait(lambda:not exists(dkey("thread","resolved")))
            navigate(f"t-tab-{TABS['sessions']}",sessions_dir)
            wait(lambda:active()["position"]["scrollY"]==bottom)
            wait(lambda:abs(extents(key)[1]-old_extent[1])<=2)
            screenshot("story-sessions-after-thread")
            capture(player,"held-after")
            assert (OUT/"held-before.png").read_bytes()==(OUT/"held-after.png").read_bytes()
            click("stop");wait(lambda:wire_count("presentation.stop")==1 and not window("Player preview"))
            (OUT/"measurements.json").write_text(json.dumps(dict(**HASHES,scrollY=bottom,lower=i,extent=old_extent,ids=IDS,tabs=TABS),indent=2))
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
assert rows[1]["result"]["campaign"]==BASELINE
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
m=json.loads((OUT/"measurements.json").read_text())
expected_opens=[("session","up3"),("session",f"filler-{m['lower']:02}"),("thread","resolved")]
assert [r["action"] for r in actions if r["action"]["kind"]=="open"]==[dict(kind="open",paneId=2,destination=dict(kind="record",recordKind=k,recordId=IDS[n])) for k,n in expected_opens]
assert [r["action"]["direction"] for r in actions if r["action"]["kind"]=="navigate"]==["back","back","back"]
assert [r["action"] for r in actions if r["action"]["kind"]=="focus"]==[dict(kind="focus",tabId=TABS[n]) for n in ("sessions","threads","sessions")]
assert all(r["action"]["kind"] in ("open","focus","navigate","setPosition") for r in actions)
positions=[r["action"] for r in actions if r["action"]["kind"]=="setPosition"]
assert positions and all(a["tabId"]==TABS["sessions"] for a in positions)
assert positions[-1]["position"]["scrollY"]==m["scrollY"]
for a in positions:
    pos=a["position"];assert pos==dict(scrollX=0.0,scrollY=pos["scrollY"],camera=None,selectedPinId=None,selectedRecordId=None,inspector=None,catalog=None,filter="")
# Independently reconstruct each exact raw position-only transition from
# the actual paired workspace baseline and readback.
for i,(req,ack) in enumerate(zip(wire[::2],wire[1::2])):
    if req["method"]!="workspace.apply" or req["params"]["action"]["kind"]!="setPosition":continue
    a=req["params"]["action"]
    baseline=wire[(i-1)*2+1];readback=wire[(i+1)*2+1]
    assert baseline["method"]==readback["method"]=="workspace.status"
    expected=json.loads(json.dumps(baseline["result"]));expected["workspaceRevision"]+=1
    tree=expected["state"]["working"]["tree"];pane=tree["id"]
    target=next(t for t in tree["tabs"] if t["id"]==a["tabId"])
    target["position"]=a["position"]
    for key in ("history","recentlyClosed"):
        for visit in expected["state"][key]:
            if visit["layoutId"]==expected["state"]["activeLayout"] and visit["tab"]["destination"]==target["destination"]:
                visit["paneId"]=pane;visit["tab"]=target
    saved=next(l["saved"] for l in expected["state"]["layouts"] if l["id"]==expected["state"]["activeLayout"])
    expected["layoutDirty"]=saved!=expected["state"]["working"];expected["persisted"]=True
    assert ack["result"]==readback["result"]==expected
last=next(r["result"] for r in reversed(wire) if r["phase"]=="ack" and r["method"] in ("workspace.apply","workspace.status"))
# Reopening creates a fresh workspace revision stream at 1. Every
# persisted workspace field (focus, tab/history, position, layout) must match.
assert rows[2]["result"]["workspaceRevision"]==1
assert last["workspaceRevision"]==actions[-1]["expectedWorkspaceRevision"]+1
assert rows[2]["result"]==dict(last,workspaceRevision=1)
held=dict(kind="npc",name="Synthetic guide",description="Public held guide.",portraitUrl=None)
paused=[r["result"] for r in wire if r["phase"]=="ack" and r["method"] in ("presentation.status","presentation.pause") and r["result"]["status"]=="paused"]
assert paused and all(r["live"]==held and r["next"]==held for r in paused),paused
print(("PASS retrospective exact audit of completed actual UI evidence" if AUDIT_ONLY else "PASS exact grouped session/thread browsing, title/number/origin filters, keyboard navigation, retained scroll/history, held privacy"),OUT)
