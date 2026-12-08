#!/usr/bin/python3
"""Actual private bounded Search directory paging and keyboard result navigation, private synthetic X11."""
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
        records["north"]=edit("location.create",name="Northern trail")["location"]
        records["south"]=edit("location.create",name="Southern trail")["location"]
        for i in range(215):
            r=edit("location.create",name="Twin pagination")["location"]
            if i in (200,201):
                r["parentId"]=records["north" if i==200 else "south"]["id"]
                r["gmNotes"]="PRIVATE_SEARCH_BODY_CANARY"
                r=edit("location.update",location=r)["location"]
            records[f"place-{i}"]=r
            if i>=212:edit("record.archive",target=dict(kind="location",id=r["id"]))
        edit("campaign.save",path=str(PACKAGE))
        ws=call("workspace.status")
        def act(action):
            nonlocal ws
            ws=call("workspace.apply",campaignId=cid,expectedWorkspaceRevision=ws["workspaceRevision"],action=action)
            return ws
        tabs={}
        for label,dest in (("npc",dict(kind="record",recordKind="npc",recordId=npc["id"])),("search",dict(kind="directory",directory="search"))):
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
            search_dir=dict(kind="directory",directory="search")
            navigate(f"t-tab-{TABS['search']}",search_dir)
            query="record-search-query"
            replace(query,"Twin pagination")
            local_click("record-search-kind-1",lambda:enabled("record-search-submit") and not enabled("record-search-kind-1"))
            def latest_page():
                return next((r["result"] for r in reversed(wire()) if r["phase"]=="ack" and r["method"]=="record.search" and r["ok"]),None)
            def page_click(key,offset,total):
                n=wire_count("record.search",sent=True)
                w=wire_count("workspace.apply",sent=True)
                click(key)
                def accepted():
                    p=latest_page()
                    return p if wire_count("record.search")==n+1 and p["offset"]==offset and p["total"]==total and exists("record-search-count") and not exists("record-search-loading") else None
                try:p=wait(accepted,5)
                except AssertionError:
                    assert wire_count("record.search",sent=True)==n and active()["destination"]==search_dir and enabled(key)
                    click(key);p=wait(accepted)
                assert wire_count("workspace.apply",sent=True)==w and wire_count("record.search",sent=True)==n+1
                return p
            a=page_click("record-search-submit",0,212)
            assert len(a["records"])==100 and a["nextOffset"]==100
            assert enabled("record-search-next") and enabled("record-search-next-bottom")
            screenshot("search-first")
            b=page_click("record-search-next",100,212)
            assert len(b["records"])==100 and b["nextOffset"]==200
            assert enabled("record-search-previous") and enabled("record-search-first")
            screenshot("search-middle")
            c=page_click("record-search-next-bottom",200,212)
            assert len(c["records"])==12 and c["nextOffset"] is None
            assert [(h["target"]["id"],h["name"],h["locationPath"]) for h in c["records"][:2]]==[(IDS["place-200"],"Twin pagination","Northern trail"),(IDS["place-201"],"Twin pagination","Southern trail")]
            assert not exists("record-search-next") and enabled("record-search-previous-bottom")
            assert len({(h["target"]["kind"],h["target"]["id"]) for p in (a,b,c) for h in p["records"]})==212
            screenshot("search-last")
            assert page_click("record-search-previous",100,212)==b
            assert page_click("record-search-previous-bottom",0,212)==a
            assert page_click("record-search-next-bottom",100,212)==b
            assert page_click("record-search-next",200,212)==c
            assert page_click("record-search-first",0,212)==a
            assert page_click("record-search-next",100,212)==b
            assert page_click("record-search-next",200,212)==c
            # Actual focus and keyboard action, duplicate names resolved by exact ID.
            def focus(key):
                # Results are authority-gated during elapsed work. Acquire
                # focus immediately behind a fresh successful heartbeat, and
                # verify this exact page/identity without sending any command.
                search_before=wire_count("record.search",sent=True)
                ws_before=wire_count("workspace.apply",sent=True)
                for attempt in range(2):
                    heartbeat=wire_count("presentation.heartbeat")
                    wait(lambda:wire_count("presentation.heartbeat")>heartbeat
                         and wire_count("presentation.heartbeat",sent=True)==wire_count("presentation.heartbeat"))
                    r=wait(lambda:r if (r:=keyed(key)) and ENABLED in r["states"] and FOCUSABLE in r["states"] else None)
                    assert active()["destination"]==search_dir and latest_page()==c
                    assert call(access,tuple(r["ref"]),COMPONENT,"GrabFocus")[0]
                    try:
                        wait(lambda:FOCUSED in keyed(key)["states"] and ENABLED in keyed(key)["states"],3)
                        break
                    except AssertionError:
                        screenshot("focus-not-admitted-"+str(attempt))
                        (OUT/("focus-not-admitted-"+str(attempt)+".json")).write_text(json.dumps(keyed(key),indent=2))
                        assert attempt==0 and active()["destination"]==search_dir and latest_page()==c
                        assert wire_count("record.search",sent=True)==search_before and wire_count("workspace.apply",sent=True)==ws_before
                assert wire_count("record.search",sent=True)==search_before and wire_count("workspace.apply",sent=True)==ws_before
            focus("record-search-result-0")
            xdo("key","Down")
            wait(lambda:FOCUSED in keyed("record-search-result-1")["states"])
            screenshot("search-keyboard-focused")
            expected=dict(kind="record",recordKind="location",recordId=c["records"][1]["target"]["id"])
            before=wire_count("workspace.apply",sent=True)
            xdo("key","Return")
            try:wait(lambda:active()["destination"]==expected,5)
            except AssertionError:
                assert active()["destination"]==search_dir and wire_count("workspace.apply",sent=True)==before and enabled("record-search-result-1") and FOCUSED in keyed("record-search-result-1")["states"]
                xdo("key","Return");wait(lambda:active()["destination"]==expected)
            assert wire_count("workspace.apply",sent=True)==before+1
            wait(lambda:enabled("dossier-edit"))
            local_click("dossier-edit",lambda:exists("dossier-name"))
            replace("dossier-name","UNSUBMITTED SEARCH PRIVATE DRAFT")
            assert not exists("record-search-query")
            count=wire_count("workspace.apply",sent=True);search_count=wire_count("record.search",sent=True)
            wait(lambda:enabled("workspace-search"))
            click("workspace-search");wait(lambda:enabled("draft-nav-cancel"))
            click("draft-nav-cancel");wait(lambda:not exists("draft-nav-cancel"))
            assert active()["destination"]==expected and wire_count("workspace.apply",sent=True)==count and wire_count("record.search",sent=True)==search_count
            assert keyed("dossier-name")["text"]=="UNSUBMITTED SEARCH PRIVATE DRAFT"
            screenshot("search-dirty-guard")
            local_click("dossier-discard",lambda:enabled("dossier-edit") and not exists("dossier-name"))
            navigate("workspace-back",search_dir)
            wait(lambda:enabled("record-search-previous") and not exists("record-search-next"))
            assert latest_page()==c
            assert keyed(query)["text"]=="Twin pagination"
            local_click("record-search-scope-all",lambda:enabled("record-search-submit") and not enabled("record-search-scope-all"))
            all0=page_click("record-search-submit",0,215)
            all1=page_click("record-search-next",100,215)
            all2=page_click("record-search-next",200,215)
            assert len(all2["records"])==15 and sum(h["status"]=="archived" for p in (all0,all1,all2) for h in p["records"])==3
            screenshot("search-all-final")
            local_click("record-search-scope-archived",lambda:enabled("record-search-submit") and not enabled("record-search-scope-archived"))
            archived=page_click("record-search-submit",0,3)
            assert all(h["status"]=="archived" for h in archived["records"]) and archived["nextOffset"] is None
            assert all(keyed(f"record-search-result-{i}")["name"]=="Open read-only" for i in range(3))
            screenshot("search-archived-results")
            replace(query,"PRIVATE_SEARCH_BODY_CANARY")
            local_click("record-search-scope-all",lambda:enabled("record-search-submit") and not enabled("record-search-scope-all"))
            empty=page_click("record-search-submit",0,0)
            assert not empty["records"] and not exists("record-search-result-0")
            replace(query,"Twin pagination")
            local_click("record-search-scope-archived",lambda:enabled("record-search-submit") and not enabled("record-search-scope-archived"))
            assert page_click("record-search-submit",0,3)==archived
            archived_target=dict(kind="record",recordKind="location",recordId=archived["records"][1]["target"]["id"])
            navigate("record-search-result-1",archived_target)
            wait(lambda:exists("stage-archived-disabled"))
            assert not enabled("stage-archived-disabled") and not exists("dossier-edit")
            screenshot("search-archived-open")
            capture(player,"held-after")
            assert (OUT/"held-before.png").read_bytes()==(OUT/"held-after.png").read_bytes()
            click("stop");wait(lambda:wire_count("presentation.stop")==1 and not window("Player preview"))
            (OUT/"measurements.json").write_text(json.dumps(dict(**HASHES,ids=IDS,tabs=TABS,activeTarget=expected,archivedTarget=archived_target),indent=2))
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
assert rows[1]["result"]["campaign"]==next(exact_result(r)["campaign"] for r in map(json.loads,WIRE.read_text().splitlines()) if r["phase"]=="ack" and r["method"]=="campaign.open")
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
measured=json.loads((OUT/"measurements.json").read_text())
queries=[(r["params"],a["result"]) for r,a in zip(wire[::2],wire[1::2]) if r["method"]=="record.search"]
expected_offsets=[0,100,200,100,0,100,200,0,100,200,0,100,200,0,0,0]
assert [q["offset"] for q,p in queries]==expected_offsets
assert all(q["kind"]=="location" and q["limit"]==100 for q,p in queries)
assert [q["scope"] for q,p in queries]==["active"]*10+["all"]*3+["archived","all","archived"]
assert [p["total"] for q,p in queries]==[212]*10+[215]*3+[3,0,3]
assert all("PRIVATE_SEARCH_" not in json.dumps(p) for q,p in queries)
for q,p in queries:
    assert p["revision"]==1 and p["offset"]==q["offset"] and p["limit"]==100
    assert p["nextOffset"]==(p["offset"]+len(p["records"]) if p["offset"]+len(p["records"])<p["total"] else None)
opens=[r["action"] for r in actions if r["action"]["kind"]=="open"]
assert opens==[dict(kind="open",destination=measured["activeTarget"],paneId=2),dict(kind="open",destination=measured["archivedTarget"],paneId=2)]
assert [r["action"]["kind"] for r in actions]==["focus","open","navigate","open"]
last=next(r["result"] for r in reversed(wire) if r["phase"]=="ack" and r["method"] in ("workspace.apply","workspace.status"))
# Reopening creates a fresh workspace revision stream at 1. Every
# persisted workspace field (focus, tab/history, position, layout) must match.
assert rows[2]["result"]["workspaceRevision"]==1
assert last["workspaceRevision"]==actions[-1]["expectedWorkspaceRevision"]+1
assert rows[2]["result"]==dict(last,workspaceRevision=1)
held=dict(kind="npc",name="Synthetic guide",description="Public held guide.",portraitUrl=None)
paused=[r["result"] for r in wire if r["phase"]=="ack" and r["method"] in ("presentation.status","presentation.pause") and r["result"]["status"]=="paused"]
assert paused and all(r["live"]==held and r["next"]==held for r in paused),paused
print(("PASS retrospective exact audit of completed actual UI evidence" if AUDIT_ONLY else "PASS exact bounded Search paging, previous fingerprints, keyboard result, archived readonly, held privacy"),OUT)
