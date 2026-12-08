#!/usr/bin/python3
"""Actual private nonfocused comparison record scroll on private X11; synthetic campaign only."""
import copy, hashlib, json, os, select, subprocess, sys, tempfile, time
from pathlib import Path
if os.environ.get("CAMPAIGN_COMPARISON_SCROLL_PROXY"):
    with subprocess.Popen([os.environ["CAMPAIGN_REAL_HOST"],"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True) as child, open(os.environ["CAMPAIGN_COMPARISON_SCROLL_WIRE"],"w",buffering=1) as log:
        delayed=False
        try:
            for line in sys.stdin:
                req=json.loads(line)
                log.write(json.dumps(dict(method=req["method"],phase="sent",params=req["params"]))+"\n")
                child.stdin.write(line);child.stdin.flush()
                response=child.stdout.readline()
                if not response:break
                row=json.loads(response)
                if not delayed and req["method"]=="workspace.apply" and req["params"]["action"]["kind"]=="setPosition":
                    delayed=True
                    release=Path(os.environ["CAMPAIGN_COMPARISON_SCROLL_WIRE"]).parent/"release-position"
                    deadline=time.monotonic()+15
                    while not release.exists():
                        assert time.monotonic()<deadline,"position release timed out"
                        time.sleep(.025)
                log.write(json.dumps(dict(method=req["method"],phase="ack",ok="result" in row,result=row.get("result")))+"\n")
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
OUT = Path(sys.argv[1]).resolve() if len(sys.argv) == 2 else Path(tempfile.mkdtemp(prefix="native-a11y-proof-"))
OUT.mkdir(parents=True, exist_ok=True)
PACKAGE = Path(tempfile.mkdtemp(prefix="synthetic-", dir=OUT)) / "synthetic.campaign"
WIRE = OUT / "wire.jsonl"
HASHES={"host":hashlib.sha256(HOST.read_bytes()).hexdigest(),"native":hashlib.sha256(NATIVE.read_bytes()).hexdigest()}
MEASUREMENTS={}


PUBLIC="Synthetic public guide"
HIGH=10000.0
def seed():
    with subprocess.Popen([HOST,"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True) as p:
        rev=serial=0
        def call(method,**params):
            nonlocal rev,serial
            serial+=1;p.stdin.write(json.dumps(dict(jsonrpc="2.0",id=serial,method=method,params=params))+"\n");p.stdin.flush()
            row=json.loads(p.stdout.readline());assert row["id"]==serial and "result" in row,row
            r=row["result"];rev=r.get("revision",rev) if isinstance(r,dict) else rev;return r
        def edit(method,**params):return call(method,expectedRevision=rev,**params)
        cid=edit("campaign.new",name="PRIVATE synthetic comparison scroll")["campaign"]["id"]
        npc=edit("npc.create",name=PUBLIC)["npc"]
        edit("npc.update",npcId=npc["id"],presentation=npc["presentation"],notes=[{"type":"p","children":[{"text":"Synthetic private owner note"}]}])
        short=edit("npc.create",name="Short comparison")["npc"]
        short=edit("npc.update",npcId=short["id"],presentation=short["presentation"],notes=[{"type":"p","children":[{"text":"Short immutable private note"}]}])["npc"]
        def notes(label):
            return [{"type":"p","children":[{"text":f"{label} PRIVATE PARAGRAPH {i:02d} — "+("Synthetic distinct narrative notes for the exact accepted record. "*4)+f" END {i:02d}"}]} for i in range(18)]
        session=edit("session.create",title="Synthetic session comparison",date="2026-12-05",whereLeftOff=notes("SESSION START"),prep=notes("SESSION PREP"),happened=notes("SESSION EVENTS"),summary=notes("SESSION SUMMARY"))["session"]
        thread=edit("thread.create",title="Synthetic thread comparison")["thread"]
        thread["currentSituation"]=notes("THREAD CURRENT");thread["gmPossibilities"]=notes("THREAD POSSIBILITIES")
        thread=edit("thread.update",thread=thread)["thread"]
        edit("campaign.save",path=str(PACKAGE))
        ws=call("workspace.status")
        def act(action):
            nonlocal ws
            ws=call("workspace.apply",campaignId=cid,expectedWorkspaceRevision=ws["workspaceRevision"],action=action);return ws
        def open_(destination):
            act(dict(kind="open",destination=destination))
            return ws["state"]["working"]["tree"]["activeTab"]
        nt=open_(dict(kind="record",recordKind="npc",recordId=npc["id"]))
        qt=open_(dict(kind="record",recordKind="npc",recordId=short["id"]))
        tt=open_(dict(kind="record",recordKind="thread",recordId=thread["id"]))
        st=open_(dict(kind="record",recordKind="session",recordId=session["id"]))
        np=ws["state"]["working"]["focusedPane"]
        for tab,x,y in ((st,17.0,0.0),(tt,23.0,0.0),(qt,31.0,HIGH)):
            pos=next(t["position"] for t in ws["state"]["working"]["tree"]["tabs"] if t["id"]==tab).copy()
            pos.update(scrollX=x,scrollY=y,filter="retained exact synthetic preference")
            act(dict(kind="setPosition",tabId=tab,position=pos))
        act(dict(kind="split",tabId=st,targetPaneId=np,axis="horizontal",side="after"));sp=ws["state"]["working"]["focusedPane"]
        act(dict(kind="split",tabId=tt,targetPaneId=sp,axis="vertical",side="after"));tp=ws["state"]["working"]["focusedPane"]
        act(dict(kind="split",tabId=qt,targetPaneId=tp,axis="horizontal",side="after"));qp=ws["state"]["working"]["focusedPane"]
        act(dict(kind="focus",tabId=nt));act(dict(kind="saveLayout"))
        baseline=call("campaign.inspect")["campaign"]
        p.stdin.close();assert p.wait(timeout=8)==0
        return cid,nt,tt,st,qt,np,tp,sp,qp,baseline
CID,NT,TT,ST,QT,NP,TP,SP,QP,BASELINE=seed()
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
        for name in ("runtime", "cache", "config", "data", "state", "home"):
            (runtime / name).mkdir(mode=0o700)
        env = dict(os.environ, XDG_RUNTIME_DIR=str(runtime / "runtime"),
                   XDG_CACHE_HOME=str(runtime / "cache"), XDG_CONFIG_HOME=str(runtime / "config"),
                   XDG_DATA_HOME=str(runtime / "data"), XDG_STATE_HOME=str(runtime / "state"), HOME=str(runtime / "home"), GSETTINGS_BACKEND="memory", NO_AT_BRIDGE="0")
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
            x = launch(env, [xvfb, "-displayfd", "1", "-screen", "0", "3100x2000x24", "-nolisten", "tcp", "-ac"],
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
            env.update(CAMPAIGN_HOST=str(Path(__file__).resolve()), CAMPAIGN_REAL_HOST=str(HOST), CAMPAIGN_COMPARISON_SCROLL_PROXY="1", CAMPAIGN_COMPARISON_SCROLL_WIRE=str(WIRE))
            native = launch(env, [NATIVE, str(PACKAGE)], stdout=open_log("native.log"), stderr=subprocess.STDOUT)
            gm_wid = wait(lambda: window("Campaign Manager"))
            xdo("windowsize", gm_wid, 1900, 1700)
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
            def find_ref(key):
                def descend(ref):
                    try:
                        if properties(access,ref,A).get("AccessibleId","")==key:return ref
                        kids=children(access,ref)
                    except GLib.Error:return None
                    for child in kids:
                        if result:=descend(child):return result
                    return None
                return descend(gm_ref)
            def keyed(key):
                return wait(lambda:node(access,ref) if (ref:=find_ref(key)) else None)
            def click(key):
                r=wait(lambda:r if (r:=keyed(key)) and ENABLED in r["states"] else None)
                do_click(access,r)
            def exists(key):return find_ref(key) is not None
            def enabled(key):return bool((ref:=find_ref(key)) and ENABLED in state(access,ref))
            def wire():return [json.loads(x) for x in WIRE.read_text().splitlines() if x.endswith("}")]
            def actions(): return [r["params"]["action"] for r in wire() if r["phase"]=="sent" and r["method"]=="workspace.apply"]
            def last_ws():
                values=[r["result"] for r in wire() if r["phase"]=="ack" and r["method"] in ("workspace.apply","workspace.status") and r["ok"]]
                return values[-1] if values else None
            def find_tab(ws,tab_id):
                def descend(tree):
                    if tree["kind"]=="pane":
                        return next(((tree["id"],t) for t in tree["tabs"] if t["id"]==tab_id),None)
                    return descend(tree["first"]) or descend(tree["second"])
                return descend(ws["state"]["working"]["tree"])
            def position(tab_id):
                return find_tab(last_ws(),tab_id)[1]["position"]
            def extents(key):
                r=keyed(key);return call(access,tuple(r["ref"]),COMPONENT,"GetExtents",GLib.Variant("(u)",(1,)))[0]
            points={}
            def wheel(pane,notches,up=False):
                x,y,w,h=points[pane]
                xdo("mousemove","--window",gm_wid,int(x+100),int(y+180))
                xdo("click","--repeat",notches,"--delay",45,4 if up else 5)
            def screenshot(name):
                xdo("mousemove","--window",gm_wid,850,168);time.sleep(.4);capture(gm_wid,name)
            def pane_crop(name,pane):
                x,y,w,h=points[pane]
                with Image.open(OUT/(name+".png")) as im:
                    return im.convert("RGB").crop((int(x)+20,int(y)+150,int(points[QP][0])-10 if pane==TP else 1880,int(y)+370))
            def same(a,b,pane):
                assert ImageChops.difference(pane_crop(a,pane),pane_crop(b,pane)).getbbox() is None,(a,b,pane)
            def rpc_click(key,method):
                before=wire_count(method)
                for _ in range(3):
                    click(key)
                    deadline=time.monotonic()+1.5
                    while wire_count(method,sent=True)==before and time.monotonic()<deadline:time.sleep(.05)
                    if wire_count(method,sent=True)>before:break
                wait(lambda:wire_count(method)==before+1)
                time.sleep(.5)
            def focus_is(pane):return last_ws()["state"]["working"]["focusedPane"]==pane
            def scroll_actions():return [a for a in actions() if a["kind"]=="setPosition"]
            def select_mode(key):
                for _ in range(4):
                    if 20 in keyed(key)["states"]:break
                    click(key);time.sleep(.6)
                wait(lambda:20 in keyed(key)["states"])
            def wait_comparisons():
                wait(lambda:wire_count("session.get")>=1 and wire_count("thread.get")>=1)
                time.sleep(1.)
            def promote_and_return(target,pane,x):
                rpc_click(f"t-tab-{target}","workspace.apply")
                wait(lambda:focus_is(pane));time.sleep(.7)
                assert position(target)["scrollX"]==x
                rpc_click(f"t-tab-{NT}","workspace.apply")
                wait(lambda:focus_is(NP) and enabled("npc-edit"));time.sleep(1.)
                wait_comparisons()
            wait(lambda:enabled("open-campaign"));click("open-campaign")
            wait(lambda:wire_count("campaign.open")==1);wait(lambda:enabled("stage-npc"))
            wait_comparisons()
            assert focus_is(NP)
            rpc_click("stage-npc","presentation.stage");rpc_click("play","presentation.play")
            player_wid=wait(lambda:window("Player preview"))
            xdo("windowmove",player_wid,2000,30);xdo("windowactivate","--sync",gm_wid)
            return_gm_after_play(access,gm_ref)
            rpc_click("pause","presentation.pause")
            capture(player_wid,"held-before")
            points.update({SP:extents(f"t-tab-{ST}"),TP:extents(f"t-tab-{TT}"),QP:extents(f"t-tab-{QT}")})
            screenshot("high-clamped")
            assert position(QT)["scrollY"]==HIGH
            # At the actual clamped bottom, downward wheel cannot move. No
            # preference write may replace the larger shared remembered y.
            wheel(QP,2);time.sleep(.9)
            screenshot("high-no-motion")
            assert not scroll_actions() and position(QT)["scrollY"]==HIGH
            same("high-clamped","high-no-motion",QP)
            # Explicit role transition and back remount the two geometries.
            # Merely clamping during restoration is still not a user write.
            promote_and_return(QT,QP,31.)
            assert not scroll_actions() and position(QT)["scrollY"]==HIGH
            screenshot("high-remounted");same("high-clamped","high-remounted",QP)
            # Keep actual private focused input while both background records
            # receive effective motion and a delayed exact checkpoint.
            click("npc-edit")
            field_key="npc-notes-leaf-0-c0";field=keyed(field_key)
            initial_text=field["text"];field_ref=tuple(field["ref"])
            assert call(access,field_ref,COMPONENT,"GrabFocus")[0]
            wait(lambda:FOCUSED in state(access,field_ref))
            xdo("key","End");xdo("type"," LOCAL_DRAFT")
            wait(lambda:call(access,field_ref,TEXT,"GetText",GLib.Variant("(ii)",(0,-1)))[0]==initial_text+" LOCAL_DRAFT")
            screenshot("before-effective-scroll")
            before_acks=wire_count("workspace.apply")
            wait(lambda:enabled("check-host-state"))
            host_check=keyed("check-host-state")
            host_check_rect=extents("check-host-state")
            host_check_subscriptions=wire_count("state.subscribe",sent=True)
            def stable_position_geometry():
                assert extents("check-host-state")==host_check_rect
                for pane,tab in ((SP,ST),(TP,TT),(QP,QT)):
                    assert extents(f"t-tab-{tab}")[1]==points[pane][1]
            stable_position_geometry()
            wheel(SP,1)
            wait(lambda:len(scroll_actions())==1)
            assert wire_count("workspace.apply")==before_acks
            wait(lambda:not enabled("check-host-state"))
            assert wire_count("workspace.apply")==before_acks
            stable_position_geometry()
            capture(gm_wid,"position-held-host-check")
            assert wire_count("state.subscribe",sent=True)==host_check_subscriptions
            wheel(TP,2)
            assert wire_count("workspace.apply")==before_acks,"Second record gesture must arrive while first ACK held"
            (OUT/"release-position").touch()
            wait(lambda:wire_count("workspace.apply")==before_acks+2,20)
            wait(lambda:enabled("check-host-state"))
            stable_position_geometry()
            capture(gm_wid,"position-restored-host-check")
            assert wire_count("state.subscribe",sent=True)==host_check_subscriptions
            wait(lambda:FOCUSED in state(access,field_ref))
            assert focus_is(NP)
            xdo("type","_STILL_LOCAL")
            wait(lambda:call(access,field_ref,TEXT,"GetText",GLib.Variant("(ii)",(0,-1)))[0]==initial_text+" LOCAL_DRAFT_STILL_LOCAL")
            sy,ty=position(ST)["scrollY"],position(TT)["scrollY"]
            assert sy>100 and ty>100 and position(ST)["scrollX"]==17 and position(TT)["scrollX"]==23 and position(QT)["scrollY"]==HIGH,(sy,ty)
            screenshot("both-scrolled-dirty")
            for pane in (SP,TP):
                assert ImageChops.difference(pane_crop("before-effective-scroll",pane),pane_crop("both-scrolled-dirty",pane)).getbbox() is not None,pane
            # Focus reveal has moved the private NPC editor locally to
            # its note, while its accepted position remains zero. Reveal
            # the clipped Edit header with actual wheel input rather than
            # an AT-SPI action targeting a nonvisible Discard button.
            clean_scope=copy.deepcopy(last_ws());clean_count=len(actions())
            assert position(NT)["scrollY"]==0
            xdo("mousemove","--window",gm_wid,650,800,"click","--repeat",8,"--delay",35,4)
            screenshot("visible-discard-header")
            before_heartbeat=wire_count("presentation.heartbeat")
            wait(lambda:wire_count("presentation.heartbeat")>before_heartbeat
                 and wire_count("presentation.heartbeat",sent=True)==wire_count("presentation.heartbeat"),10)
            wait(lambda:enabled("discard") and wire_count("workspace.apply")==len(actions())
                 and position(NT)["scrollY"]==0)
            x,y,w,h=extents("discard")
            assert w>0 and h>0 and 268<=x+w/2<=1080 and 475<=y+h/2<=1650,(x,y,w,h)
            # Only the explicit focused-wheel reveal may add these writes.
            # It must finish at original accepted zero, with exact complete
            # scope unchanged after normalizing only revision increments.
            reveals=actions()[clean_count:]
            assert len(reveals)<=8
            assert all(a["kind"]=="setPosition" and a["tabId"]==NT and a["position"]["scrollX"]==0 for a in reveals)
            assert position(NT)["scrollY"]==0
            revealed=copy.deepcopy(last_ws())
            assert revealed["workspaceRevision"]==clean_scope["workspaceRevision"]+len(reveals)
            revealed["workspaceRevision"]=clean_scope["workspaceRevision"]
            assert revealed==clean_scope
            revealed_scope=copy.deepcopy(last_ws());revealed_count=len(actions())
            xdo("mousemove","--window",gm_wid,int(x+w/2),int(y+h/2),"click","1")
            wait(lambda:enabled("npc-edit"))
            assert last_ws()==revealed_scope and len(actions())==revealed_count
            promote_and_return(ST,SP,17.)
            assert len(scroll_actions())==2+len(reveals) and position(ST)["scrollY"]==sy and position(TT)["scrollY"]==ty
            screenshot("comparison-role-restored")
            for pane in (SP,TP,QP):same("both-scrolled-dirty","comparison-role-restored",pane)
            select_mode("shell-mode-presenter");select_mode("shell-mode-gm")
            wait(lambda:enabled("npc-edit"));wait_comparisons()
            screenshot("mode-restored")
            for pane in (SP,TP,QP):same("comparison-role-restored","mode-restored",pane)
            click("save-layout");wait(lambda:enabled("layout-confirm-confirm"));click("layout-confirm-confirm")
            wait(lambda:actions()[-1]["kind"]=="saveLayout" and not last_ws()["layoutDirty"])
            capture(player_wid,"held-after")
            assert subprocess.run(["compare","-metric","AE",str(OUT/"held-before.png"),str(OUT/"held-after.png"),"null:"],capture_output=True,text=True).returncode==0
            click("stop");wait(lambda:wire_count("presentation.stop")==1 and not window("Player preview"))
            # Separate ordinary native launch with no proxy.
            native.terminate();native.wait(timeout=8)
            env.pop("CAMPAIGN_COMPARISON_SCROLL_PROXY",None);env["CAMPAIGN_HOST"]=str(HOST)
            native=launch(env,[NATIVE,str(PACKAGE)],stdout=open_log("reopen.log"),stderr=subprocess.STDOUT)
            gm_wid=wait(lambda:window("Campaign Manager"));xdo("windowsize",gm_wid,1900,1700);xdo("windowmove",gm_wid,10,10);xdo("windowactivate","--sync",gm_wid)
            app_ref=wait(registered);gm_ref=wait(lambda:native_windows(access,app_ref).get("Campaign Manager"))
            wait(lambda:enabled("open-campaign"));click("open-campaign")
            wait(lambda:enabled("npc-edit"));time.sleep(1.4)
            screenshot("fresh-reopened")
            for pane in (SP,TP,QP):same("mode-restored","fresh-reopened",pane)
            (OUT/"measurements.json").write_text(json.dumps(dict(session=dict(tab=ST,x=17,y=sy),thread=dict(tab=TT,x=23,y=ty),short=dict(tab=QT,x=31,y=HIGH),focused=NT,focusedPane=NP,high_accepted_y=HIGH,focusedRevealWrites=len(reveals),no_motion_preserved=True,continued_focused_input=True,held_player_AE=0,role_mode_and_fresh_reopen_crop_AE=0,delayed_first_ack_release="explicit bounded 15s",host_check_rect=host_check_rect,pane_tab_ys={str(pane):points[pane][1] for pane in (SP,TP,QP)},**HASHES),indent=2))
        finally:
            for p in reversed(PROCESSES):
                if p.poll() is None:p.terminate()
            for p in reversed(PROCESSES):
                try:p.wait(timeout=8)
                except subprocess.TimeoutExpired:p.kill();p.wait()
            for f in LOGS:f.close()
proof()
requests=[("campaign.open",dict(path=str(PACKAGE),expectedRevision=0)),("workspace.status",{}),("presentation.status",{}),("presentation.live",{})]
rr=[json.loads(l)["result"] for l in subprocess.check_output([HOST,"run"],input="".join(json.dumps(dict(method=m,params=p))+"\n" for m,p in requests),text=True).splitlines()]
assert rr[0]["campaign"]==BASELINE and rr[2]["status"]=="stopped" and rr[3] is None
m=json.loads((OUT/"measurements.json").read_text())
assert not rr[1]["layoutDirty"]
def positions(tree):
    if tree["kind"]=="pane":return {t["id"]:t["position"] for t in tree["tabs"]}
    return positions(tree["first"])|positions(tree["second"])
pos=positions(rr[1]["state"]["working"]["tree"])
for k in ("session","thread","short"):
    assert pos[m[k]["tab"]]["scrollX"]==m[k]["x"] and pos[m[k]["tab"]]["scrollY"]==m[k]["y"]
state=rr[1]["state"]
assert state["working"]["focusedPane"]==NP
assert next(layout["saved"] for layout in state["layouts"] if layout["id"]==state["activeLayout"])==state["working"]
trace=[json.loads(l) for l in WIRE.read_text().splitlines()]
assert all(r["ok"] for r in trace if r["phase"]=="ack")
sent=[r for r in trace if r["phase"]=="sent"]
actions=[r["params"]["action"] for r in sent if r["method"]=="workspace.apply"]
reveals=m["focusedRevealWrites"];assert 0<=reveals<=8
assert [a["kind"] for a in actions]==["focus","focus","setPosition","setPosition"]+["setPosition"]*reveals+["focus","focus","saveLayout"],actions
assert [a["tabId"] for a in actions if a["kind"]=="focus"]==[QT,NT,ST,NT]
assert [a["tabId"] for a in actions if a["kind"]=="setPosition"]==[ST,TT]+[NT]*reveals
if reveals:
    assert actions[3+reveals]["position"]["scrollY"]==0
    assert all(a["position"]["scrollX"]==0 for a in actions[4:4+reveals])
for i,row in enumerate(trace):
    if row["phase"]=="sent" and row["method"]=="workspace.apply" and row["params"]["action"]["kind"]=="setPosition":
        assert trace[i-2]["method"]==trace[i-1]["method"]==trace[i+2]["method"]==trace[i+3]["method"]=="workspace.status"
        assert trace[i+1]["result"]==trace[i+3]["result"]
        before=trace[i-1]["result"];after=trace[i+1]["result"]
        assert before["state"]["working"]["focusedPane"]==after["state"]["working"]["focusedPane"]==NP
        a=row["params"]["action"];target=a["tabId"]
        expected=copy.deepcopy(before);expected["workspaceRevision"]+=1;expected["persisted"]=True
        def tab_in_tree(node):
            if node["kind"]=="pane":return next(((node["id"],tab) for tab in node["tabs"] if tab["id"]==target),None)
            return tab_in_tree(node["first"]) or tab_in_tree(node["second"])
        pane,tab=tab_in_tree(expected["state"]["working"]["tree"])
        assert pane in (SP,TP,NP) and (pane!=NP or target==NT) and tab["position"]==dict(a["position"],scrollY=tab["position"]["scrollY"])
        tab["position"]=copy.deepcopy(a["position"])
        for key in ("history","recentlyClosed"):
            for visit in expected["state"][key]:
                if visit["layoutId"]==expected["state"]["activeLayout"] and visit["tab"]["destination"]==tab["destination"]:
                    visit["paneId"]=pane;visit["tab"]=copy.deepcopy(tab)
        saved=next(layout["saved"] for layout in expected["state"]["layouts"] if layout["id"]==expected["state"]["activeLayout"])
        expected["layoutDirty"]=expected["state"]["working"]!=saved
        assert expected==after
description=json.loads(subprocess.check_output([HOST,"run"],input=json.dumps(dict(method="system.describe",params={}))+"\n",text=True))["result"]
mutations=[r["method"] for r in sent if r["method"] in description["mutations"]]
assert set(mutations)<={"campaign.open","workspace.apply","presentation.stage","presentation.play","presentation.pause","presentation.stop","presentation.heartbeat","recovery.autoCheckpoint"},mutations
print("PASS exact nonfocused comparison vertical positions, clamp/no-op, role restoration and held player",OUT)
