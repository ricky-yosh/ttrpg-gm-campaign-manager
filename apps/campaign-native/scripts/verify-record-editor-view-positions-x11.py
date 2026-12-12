#!/usr/bin/python3
"""Actual record-editor scroll persistence on private X11; synthetic campaign only."""
import copy, hashlib, json, math, os, select, subprocess, sys, tempfile, time
from pathlib import Path
if os.environ.get("CAMPAIGN_RECORD_SCROLL_PROXY"):
    with subprocess.Popen([os.environ["CAMPAIGN_REAL_HOST"],"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True) as child, open(os.environ["CAMPAIGN_RECORD_SCROLL_WIRE"],"w",buffering=1) as log:
        try:
            for line in sys.stdin:
                req=json.loads(line)
                log.write(json.dumps(dict(method=req["method"],phase="sent",params=req["params"]))+"\n")
                child.stdin.write(line);child.stdin.flush()
                response=child.stdout.readline()
                if not response:break
                row=json.loads(response)
                log.write(json.dumps(dict(method=req["method"],phase="ack",ok="result" in row,result=row.get("result")))+"\n")
                sys.stdout.write(response);sys.stdout.flush()
        finally:
            child.stdin.close()
    sys.exit()

from gi.repository import Gio, GLib
from presenter_mode_proof import return_gm_after_play
from PIL import Image

APP = Path(__file__).resolve().parent.parent
HOST = Path(os.environ.get("CAMPAIGN_HOST", APP.parent.parent / "target/debug/campaign")).resolve()
NATIVE = Path(os.environ.get("CAMPAIGN_NATIVE_BIN", APP / "target/debug/campaign-native")).resolve()
OUT = Path(sys.argv[1]).resolve() if len(sys.argv) == 2 else Path(tempfile.mkdtemp(prefix="native-a11y-proof-"))
OUT.mkdir(parents=True, exist_ok=True)
PACKAGE = Path(tempfile.mkdtemp(prefix="synthetic-", dir=OUT)) / "synthetic.campaign"
WIRE = OUT / "wire.jsonl"
HASHES={"host":hashlib.sha256(HOST.read_bytes()).hexdigest(),"native":hashlib.sha256(NATIVE.read_bytes()).hexdigest()}
MEASUREMENTS={}


PUBLIC = "Synthetic public guide"
def seed():
    with subprocess.Popen([HOST,"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True) as p:
        rev=serial=0
        def call(method,**params):
            nonlocal rev,serial
            serial+=1;p.stdin.write(json.dumps(dict(jsonrpc="2.0",id=serial,method=method,params=params))+"\n");p.stdin.flush()
            row=json.loads(p.stdout.readline());assert row["id"]==serial and "result" in row,row
            r=row["result"];rev=r.get("revision",rev) if isinstance(r,dict) else rev;return r
        def edit(method,**params):return call(method,expectedRevision=rev,**params)
        cid=edit("campaign.new",name="PRIVATE synthetic record positions")["campaign"]["id"]
        npc=edit("npc.create",name=PUBLIC)["npc"]
        def notes(label):
            return [{"type":"p","children":[{"text":f"Synthetic private {label} paragraph {i:02d}. This text is deliberately long enough to make the ordinary editor's outer viewport independently scrollable."}]} for i in range(14)]
        edit("npc.update",npcId=npc["id"],presentation=npc["presentation"],notes=notes("guide"))
        session=edit("session.create",title="Session",date="2026-12-05",whereLeftOff=notes("session"),prep=notes("prep"),happened=notes("events"),summary=notes("summary"))["session"]
        thread=edit("thread.create",title="Thread")["thread"]
        thread["currentSituation"]=notes("thread")
        thread["gmPossibilities"]=notes("possibilities")
        edit("thread.update",thread=thread)
        edit("campaign.save",path=str(PACKAGE))
        ws=call("workspace.status")
        def act(action):
            nonlocal ws
            ws=call("workspace.apply",campaignId=cid,expectedWorkspaceRevision=ws["workspaceRevision"],action=action);return ws
        def open_(destination):
            act(dict(kind="open",destination=destination))
            return ws["state"]["working"]["tree"]["activeTab"]
        nt=open_(dict(kind="record",recordKind="npc",recordId=npc["id"]))
        ct=open_(dict(kind="record",recordKind="thread",recordId=thread["id"]))
        st=open_(dict(kind="record",recordKind="session",recordId=session["id"]))
        act(dict(kind="focus",tabId=nt));act(dict(kind="saveLayout"))
        baseline=call("campaign.inspect")["campaign"]
        p.stdin.close();assert p.wait(timeout=8)==0
        return cid,nt,ct,st,ws["state"]["working"]["focusedPane"],baseline
CID,NT,CT,ST,PANE,BASELINE=seed()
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
    with tempfile.TemporaryDirectory(prefix="campaign-a11y-") as private:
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
            env.update(CAMPAIGN_HOST=str(Path(__file__).resolve()), CAMPAIGN_REAL_HOST=str(HOST), CAMPAIGN_RECORD_SCROLL_PROXY="1", CAMPAIGN_RECORD_SCROLL_WIRE=str(WIRE))
            native = launch(env, [NATIVE, str(PACKAGE)], stdout=open_log("native.log"), stderr=subprocess.STDOUT)
            gm_wid = wait(lambda: window("Campaign Manager"))
            xdo("windowsize", gm_wid, 1450, 1150)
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
            def keyed(key):return wait(lambda:node(access,ref) if (ref:=find_ref(key)) else None)
            def click(key):
                r=wait(lambda:r if (r:=keyed(key)) and ENABLED in r["states"] else None)
                do_click(access,r)
            def exists(key): return find_ref(key) is not None
            def enabled(key): return bool((ref:=find_ref(key)) and ENABLED in state(access,ref))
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
            def offset(tab_id):return position(tab_id)["scrollY"]
            def settle_scroll(before,tab,initial,increasing,final=None):
                # A notched wheel eases across frames. The application may
                # persist more than one admitted direct/momentum checkpoint
                # if a slow native frame straddles the 220ms debounce.
                # Capture the final acknowledged value BEFORE Cancel; no
                # post-Cancel scroll mutation may be accepted as settling.
                deadline=time.monotonic()+12
                quiet_since=None
                signature=None
                while time.monotonic()<deadline:
                    delta=actions()[before:]
                    assert len(delta)<=8,delta
                    assert all(a["kind"]=="setPosition" and a["tabId"]==tab for a in delta),delta
                    points=[a["position"]["scrollY"] for a in delta]
                    assert all((b>a if increasing else b<a) for a,b in zip([initial]+points,points)),points
                    if points and wire_count("workspace.apply")==len(actions()) and offset(tab)==points[-1] and (final is None or points[-1]==final):
                        current=(len(delta),points[-1])
                        if current!=signature:
                            signature=current;quiet_since=time.monotonic()
                        elif time.monotonic()-quiet_since>=1.5:
                            return points[-1],points
                    else:
                        signature=None;quiet_since=None
                    time.sleep(.1)
                raise AssertionError("Dirty wheel did not settle to an exact bounded acknowledged offset")
            def no_workspace_change(count,tab,position,seconds=1.5):
                deadline=time.monotonic()+seconds
                while time.monotonic()<deadline:
                    assert len(actions())==wire_count("workspace.apply")==count
                    assert offset(tab)==position
                    time.sleep(.1)
            def key_tab(tab): return f"t-tab-{tab}"
            def pointer(x,y):
                xdo("mousemove","--window",gm_wid,x,y)
            def physical(x,y):
                pointer(x,y);xdo("click",1)
            def wait_action(key,kind):
                before=wire_count("workspace.apply")
                for _ in range(3):
                    physical(*key) if isinstance(key,tuple) else click(key)
                    deadline=time.monotonic()+1.5
                    while len(actions())==before and time.monotonic()<deadline:time.sleep(.05)
                    if len(actions())>before:break
                wait(lambda:wire_count("workspace.apply")==before+1)
                assert actions()[-1]["kind"]==kind,(actions()[-1],kind)
                time.sleep(.4)
            def screenshot(name):
                pointer(500,168)
                time.sleep(.3)
                capture(gm_wid,name)
            def same_content(first,second):
                # Exact pixels relative to the settled pane's top border.
                # A heartbeat can transiently remove the host-check row and
                # shift the entire viewport 36px. Wait out fractional layout
                # animation rather than tolerating a differing content crop.
                def crop(name):
                    img=Image.open(OUT/(name+".png")).convert("RGB")
                    ys=[y for y in range(330,410) if img.getpixel((284,y))==(145,169,165)]
                    if len(ys)!=1:return False
                    y=ys[0]+98
                    img.crop((290,y,1410,y+600)).save(OUT/(name+"-content.png"))
                    return True
                assert crop(first),first
                for attempt in range(9):
                    if attempt:
                        time.sleep(.65);capture(gm_wid,second)
                    if crop(second):
                        diff=subprocess.run(["compare","-metric","AE",str(OUT/(first+"-content.png")),str(OUT/(second+"-content.png")),"null:"],capture_output=True,text=True)
                        if diff.returncode==0:return
                        (OUT/(second+f"-attempt-{attempt}-content.png")).write_bytes((OUT/(second+"-content.png")).read_bytes())
                    (OUT/(second+f"-attempt-{attempt}.png")).write_bytes((OUT/(second+".png")).read_bytes())
                raise AssertionError((first,second,"no pixel-identical settled crop"))
            def scroll(tab,expected):
                # Do not depend on coalescing two physical notch events:
                # observe each intentional single-notch checkpoint exactly
                # before a distinct next gesture.
                initial=offset(tab)
                before=len(actions())
                assert expected==initial+240. and before==wire_count("workspace.apply")
                pointer(910,720)
                xdo("click",5)
                actual,points=settle_scroll(before,tab,initial,True,expected)
                assert actual==expected
                return actual,points
            wait(lambda:enabled("open-campaign"));click("open-campaign")
            wait(lambda:wire_count("campaign.open")==1);wait(lambda:enabled("stage-npc"))
            click("stage-npc");wait(lambda:wire_count("presentation.stage")==1)
            click("play");wait(lambda:wire_count("presentation.play")==1)
            player_wid=wait(lambda:window("Player preview"))
            xdo("windowmove",player_wid,1720,30)
            xdo("windowactivate","--sync",gm_wid)
            return_gm_after_play(access,gm_ref)
            click("pause");wait(lambda:wire_count("presentation.pause")==1)
            capture(player_wid,"held-before")
            # Real wheel input on the focused NPC outer viewport. A Pause
            # ACK may precede follow-up live reads and the visible remount.
            # Admit this one initial wheel gesture only after the exact
            # paused/elapsed state and current focused scroll geometry settle.
            heartbeat_before=wire_count("presentation.heartbeat")
            prior_actions=len(actions())
            assert offset(NT)==0
            def initial_wheel_ready():
                history=wire()
                if len(history)%2 or any(a["phase"]!="sent" or b["phase"]!="ack"
                                        or a["method"]!=b["method"] or not b["ok"]
                                        for a,b in zip(history[::2],history[1::2],strict=True)):
                    return None
                if wire_count("presentation.heartbeat")<=heartbeat_before or len(actions())!=prior_actions:
                    return None
                heartbeat=next(r for r in reversed(history) if r["phase"]=="ack" and r["method"]=="presentation.heartbeat")
                elapsed=heartbeat["result"]["elapsedMs"]
                expected_label=f"Checkpoint elapsed: {elapsed//1000} s"
                if (keyed("presenter-status")["name"]!="Paused • Live held"
                        or keyed("presenter-elapsed")["name"]!=expected_label
                        or not enabled("npc-edit") or offset(NT)!=0):
                    return None
                ws=last_ws()["state"]["working"]
                if ws["focusedPane"]!=PANE or ws["tree"]["kind"]!="pane" or ws["tree"]["activeTab"]!=NT:
                    return None
                candidates=[r for r in rows() if r["id"].startswith("directory-scroll-")
                            and f"-{NT}-Record {{ record_kind: Npc," in r["id"] and r["id"].endswith("-true")]
                if len(candidates)!=1:
                    return None
                viewport=candidates[0]
                bounds=call(access,tuple(viewport["ref"]),COMPONENT,"GetExtents",GLib.Variant("(u)",(1,)))[0]
                x,y,w,h=bounds
                if not (w>0 and h>0 and x<910<x+w and y<720<y+h):
                    return None
                if find_ref(viewport["id"])!=tuple(viewport["ref"]) or wire()!=history:
                    return None
                return dict(heartbeatBefore=heartbeat_before,heartbeatAfter=wire_count("presentation.heartbeat"),
                            elapsedMs=elapsed,elapsedLabel=expected_label,workspaceActionCount=prior_actions,
                            tabId=NT,viewportKey=viewport["id"],viewportRef=list(viewport["ref"]),
                            viewportBounds=bounds,pointer=[910,720],singleGesture=True)
            wheel_admission=wait(initial_wheel_ready,seconds=30)
            prior=last_ws()
            ny,npc_wheel_points=scroll(NT,240.);assert ny==240.
            (OUT/"initial-wheel-admission.json").write_text(json.dumps(wheel_admission,indent=2)+"\n")
            after=last_ws()
            assert prior["state"]["historyIndex"]==after["state"]["historyIndex"]
            assert len(prior["state"]["history"])==len(after["state"]["history"])
            assert prior["state"]["layouts"]==after["state"]["layouts"]
            assert after["layoutDirty"]
            expected=find_tab(prior,NT)[1]["position"].copy()
            expected["scrollY"]=ny
            assert position(NT)==expected
            screenshot("npc-scrolled")
            wait_action(key_tab(CT),"focus")
            cy,thread_wheel_points=scroll(CT,240.);assert cy==240.
            screenshot("thread-scrolled")
            wait_action(key_tab(ST),"focus")
            _,session_first_wheel_points=scroll(ST,240.)
            sy,session_second_wheel_points=scroll(ST,480.);assert sy==480. and sy>cy+100
            screenshot("session-scrolled")
            wait_action(key_tab(NT),"focus")
            assert offset(NT)==ny
            screenshot("npc-restored");same_content("npc-scrolled","npc-restored")
            wait_action("workspace-back","navigate")
            assert offset(ST)==sy
            screenshot("session-back");same_content("session-scrolled","session-back")
            wait_action("workspace-back","navigate")
            assert offset(CT)==cy
            screenshot("thread-back");same_content("thread-scrolled","thread-back")
            wait_action("workspace-forward","navigate")
            assert offset(ST)==sy
            screenshot("session-forward");same_content("session-scrolled","session-forward")
            wait_action("workspace-forward","navigate")
            assert offset(NT)==ny
            screenshot("npc-forward");same_content("npc-scrolled","npc-forward")
            mode_before=len(actions())
            def select_mode_once(key):
                # Synchronize the single admitted local mode gesture just
                # after an actual elapsed checkpoint, then observe selected
                # state. A fixed sleep cannot prove the mode changed.
                count=wire_count("presentation.heartbeat")
                wait(lambda:wire_count("presentation.heartbeat")>count,10)
                time.sleep(.25);wait(lambda:enabled(key))
                x,y,w,h=call(access,tuple(keyed(key)["ref"]),COMPONENT,"GetExtents",GLib.Variant("(u)",(1,)))[0]
                physical(int(x+w/2),int(y+h/2))
                wait(lambda:20 in keyed(key)["states"])
            select_mode_once("shell-mode-presenter");screenshot("presenter-mode")
            select_mode_once("shell-mode-gm");wait(lambda:enabled("npc-edit"))
            screenshot("after-mode-switch")
            assert len(actions())==mode_before
            assert offset(NT)==ny
            same_content("npc-scrolled","after-mode-switch")
            wait_action(f"close-tab-{NT}","close")
            wait_action("workspace-reopen","reopen")
            reopened=last_ws()["state"]["working"]["tree"]["activeTab"]
            assert offset(reopened)==ny
            screenshot("npc-reopened");same_content("npc-scrolled","npc-reopened")
            wait_action(f"split-right-{PANE}","split")
            assert offset(reopened)==ny
            screenshot("npc-split")
            wait_action(f"move-tab-{reopened}-to-{PANE}","move")
            assert offset(reopened)==ny
            screenshot("npc-moved");same_content("npc-scrolled","npc-moved")
            # Real dirty note input before and across a second wheel
            # checkpoint. This must preserve the draft and focus, never
            # auto-apply it, and must leave navigation/mode guarded.
            field_key="npc-notes-leaf-0-c0"
            original_y=ny
            # At the restored scrolled offset the Edit header is above the
            # clip. Explicit actual wheel up to 0, then physically click the
            # measured enabled exact header. Every extra position checkpoint
            # is independently raw-audited below, never a hidden setup write.
            owner=find_tab(last_ws(),reopened)[1]["destination"].copy()
            assert owner==dict(kind="record",recordKind="npc",recordId=BASELINE["npcs"][0]["id"])
            reveal_before=len(actions())
            pointer(1100,700);xdo("click","--repeat",2,"--delay",35,4)
            top,reveal_points=settle_scroll(reveal_before,reopened,ny,False,0.)
            assert top==0.
            screenshot("visible-edit-header")
            def fresh_elapsed_ack():
                count=wire_count("presentation.heartbeat")
                wait(lambda:wire_count("presentation.heartbeat")>count
                     and wire_count("presentation.heartbeat",sent=True)==wire_count("presentation.heartbeat"),10)
            def visible_control(key,editable=False):
                ref=find_ref(key)
                if not ref:return None
                try:
                    st=state(access,ref)
                    if ENABLED not in st or (editable and EDITABLE not in st):return None
                    x,y,w,h=call(access,ref,COMPONENT,"GetExtents",GLib.Variant("(u)",(1,)))[0]
                    if w<=0 or h<=0 or x+w/2<270 or y+h/2<475 or x+w/2>1440 or y+h/2>1102:
                        print("invisible",key,(x,y,w,h),st,flush=True)
                        return None
                    r=dict(ref=ref,states=st)
                    if editable:r["text"]=call(access,ref,TEXT,"GetText",GLib.Variant("(ii)",(0,-1)))[0]
                    return r,(int(x+w/2),int(y+h/2))
                except GLib.Error as e:
                    print("read-only accessibility retry",key,str(e),flush=True)
                    return None
            fresh_elapsed_ack()
            assert 20 in keyed("shell-mode-gm")["states"] and find_tab(last_ws(),reopened)[1]["destination"]==owner
            before_edit=copy.deepcopy(last_ws())
            _,pt=wait(lambda:visible_control("npc-edit"))
            physical(*pt) # exactly one actual visible Edit gesture
            wait(lambda:enabled("discard") and not exists("npc-edit"))
            assert last_ws()==before_edit
            # Restore real viewport offset in the clean Edit mode to expose
            # the private note leaf for real input, then exercise one genuine
            # dirty upward gesture with the same focused editable node.
            restore_before=len(actions())
            pointer(1100,700);xdo("click","--repeat",1,"--delay",35,5)
            edit_y,restore_points=settle_scroll(restore_before,reopened,0.,True,original_y)
            assert edit_y==original_y and edit_y>100
            screenshot("edit-exact-restored-offset")
            # The exact restored offset is now independently acknowledged.
            # One separate physical notch exposes the note input in Edit mode,
            # whose content has a taller scroll range than Read mode.
            expose_before=len(actions())
            pointer(1100,700);xdo("click","--repeat",1,"--delay",35,5)
            input_y,expose_input_points=settle_scroll(
                expose_before,reopened,edit_y,True,edit_y+240.)
            screenshot("visible-edit-note")
            field,pt=wait(lambda:visible_control(field_key,True))
            original=field["text"];field_ref=tuple(field["ref"])
            physical(*pt)
            wait(lambda:FOCUSED in state(access,field_ref))
            xdo("key","ctrl+End");xdo("type"," LOCAL_DRAFT")
            screenshot("typed-local-draft")
            def exact_first_input():
                text=call(access,field_ref,TEXT,"GetText",GLib.Variant("(ii)",(0,-1)))[0]
                if text!=original+" LOCAL_DRAFT":
                    print("actual input",repr(text),"expected",repr(original+" LOCAL_DRAFT"),flush=True)
                    return False
                return True
            wait(exact_first_input)
            assert 20 in keyed("shell-mode-gm")["states"]
            before_dirty=len(actions())
            before_dirty_y=input_y
            pointer(1100,700);xdo("click",4)
            xdo("type","_STILL_LOCAL")
            ny,dirty_points=settle_scroll(before_dirty,reopened,before_dirty_y,False)
            wait(lambda:call(access,field_ref,TEXT,"GetText",GLib.Variant("(ii)",(0,-1)))[0]==original+" LOCAL_DRAFT_STILL_LOCAL")
            assert FOCUSED in state(access,field_ref)
            assert 20 in keyed("shell-mode-gm")["states"]
            settled_count=before_dirty+len(dirty_points)
            screenshot("dirty-scroll")
            no_workspace_change(settled_count,reopened,ny,.3)
            assert not wire_count("npc.update",sent=True) and not wire_count("campaign.save",sent=True)
            fresh_elapsed_ack();click("discard")
            wait(lambda:keyed(field_key)["text"]==original and enabled("npc-edit") and enabled("shell-mode-presenter"))
            no_workspace_change(settled_count,reopened,ny)
            screenshot("discarded-local-draft")
            fresh_elapsed_ack();click("save-layout")
            wait(lambda:enabled("layout-confirm-confirm"))
            screenshot("save-confirmation")
            fresh_elapsed_ack()
            assert len(actions())==settled_count and offset(reopened)==ny
            expected_save=copy.deepcopy(last_ws())
            expected_save["workspaceRevision"]+=1;expected_save["layoutDirty"]=False
            saved=next(x for x in expected_save["state"]["layouts"] if x["id"]==expected_save["state"]["activeLayout"])
            saved["saved"]=copy.deepcopy(expected_save["state"]["working"])
            click("layout-confirm-confirm")
            wait(lambda:len(actions())==wire_count("workspace.apply")==settled_count+1)
            assert actions()[-1]=={"kind":"saveLayout"} and last_ws()==expected_save
            capture(player_wid,"held-after")
            pixel_diff=subprocess.run(["compare","-metric","AE",str(OUT/"held-before.png"),str(OUT/"held-after.png"),"null:"],capture_output=True,text=True)
            assert pixel_diff.returncode==0,pixel_diff.stderr
            click("stop");wait(lambda:wire_count("presentation.stop")==1 and not window("Player preview"))
            (OUT/"measurements.json").write_text(json.dumps(dict(session=sy,thread=cy,npc=ny,npc_initial_wheel_points=npc_wheel_points,
                thread_initial_wheel_points=thread_wheel_points,session_first_wheel_points=session_first_wheel_points,
                session_second_wheel_points=session_second_wheel_points,npc_clean=original_y,edit_clean=edit_y,edit_interaction=input_y,reveal_scroll_points=reveal_points,restore_scroll_points=restore_points,expose_input_points=expose_input_points,dirty_scroll_points=dirty_points,dirty_draft_retained=True,session_tab=ST,thread_tab=CT,npc_tab=reopened,native_sha256=HASHES["native"],host_sha256=HASHES["host"]),indent=2))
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
assert rr[1]["layoutDirty"] is False
def positions(tree):
    if tree["kind"]=="pane":return {t["id"]:t["position"] for t in tree["tabs"]}
    return positions(tree["first"])|positions(tree["second"])
pos=positions(rr[1]["state"]["working"]["tree"])
assert pos[m["session_tab"]]["scrollY"]==m["session"]
assert pos[m["thread_tab"]]["scrollY"]==m["thread"]
assert pos[m["npc_tab"]]["scrollY"]==m["npc"]
state=rr[1]["state"]
assert next(layout["saved"] for layout in state["layouts"] if layout["id"]==state["activeLayout"])==state["working"]
trace=[json.loads(l) for l in WIRE.read_text().splitlines()]
assert all(r["ok"] for r in trace if r["phase"]=="ack")
save_index=next(i for i,r in enumerate(trace) if r["phase"]=="sent" and r["method"]=="workspace.apply" and r["params"]["action"]=={"kind":"saveLayout"})
save_result=trace[save_index+1]["result"]
assert save_result["state"]==rr[1]["state"] and save_result["campaignId"]==rr[1]["campaignId"]
sent=[r for r in trace if r["phase"]=="sent"]
actions=[r["params"]["action"] for r in sent if r["method"]=="workspace.apply"]
reveal=m["reveal_scroll_points"];restore=m["restore_scroll_points"];expose=m["expose_input_points"];points=m["dirty_scroll_points"]
assert all(1<=len(p)<=8 for p in (reveal,restore,expose,points))
assert reveal[-1]==0 and restore[-1]==m["edit_clean"] and expose[-1]==m["edit_interaction"] and points[-1]==m["npc"]
assert all(b<a for a,b in zip([m["npc_clean"]]+reveal,reveal)),reveal
assert all(b>a for a,b in zip([0.]+restore,restore)),restore
assert all(b>a for a,b in zip([m["edit_clean"]]+expose,expose)),expose
assert all(b<a for a,b in zip([m["edit_interaction"]]+points,points)),points
extra=reveal+restore+expose+points
npc_initial=m["npc_initial_wheel_points"];thread_initial=m["thread_initial_wheel_points"]
session_first=m["session_first_wheel_points"];session_second=m["session_second_wheel_points"]
for initial,witness,final in ((0.,npc_initial,240.),(0.,thread_initial,240.),
                               (0.,session_first,240.),(240.,session_second,480.)):
    assert 1<=len(witness)<=8 and witness[-1]==final
    assert all(b>a for a,b in zip([initial]+witness,witness)),witness
assert (m["npc_clean"],m["thread"],m["session"])==(240.,240.,480.)
session_initial=session_first+session_second
initial_actions=(["setPosition"]*len(npc_initial)+["focus"]
                 +["setPosition"]*len(thread_initial)+["focus"]
                 +["setPosition"]*len(session_initial))
assert [action["kind"] for action in actions]==initial_actions+["focus","navigate","navigate","navigate","navigate","close","reopen","split","move"]+["setPosition"]*len(extra)+["saveLayout"]
assert [a["tabId"] for a in actions if a["kind"]=="setPosition"]==[NT]*len(npc_initial)+[CT]*len(thread_initial)+[ST]*len(session_initial)+[m["npc_tab"]]*len(extra)
assert [a["position"]["scrollY"] for a in actions if a["kind"]=="setPosition"]==npc_initial+thread_initial+session_initial+extra
# Every checkpoint is an exact independently read-back position-only
# mutation on the intended focused record. Reconstruct the whole raw status
# rather than allowing arbitrary workspace writes in the dirty interval.
destinations={
    NT:dict(kind="record",recordKind="npc",recordId=BASELINE["npcs"][0]["id"]),
    CT:dict(kind="record",recordKind="thread",recordId=BASELINE["threads"][0]["id"]),
    ST:dict(kind="record",recordKind="session",recordId=BASELINE["sessions"][0]["id"]),
    m["npc_tab"]:dict(kind="record",recordKind="npc",recordId=BASELINE["npcs"][0]["id"]),
}
for i,r in enumerate(trace):
    if r["phase"]!="sent" or r["method"]!="workspace.apply" or r["params"]["action"]["kind"]!="setPosition":
        continue
    assert i>=2 and i+3<len(trace)
    before_req,before_ack=trace[i-2:i]
    after_ack,read_req,read_ack=trace[i+1:i+4]
    for req,ack in ((before_req,before_ack),(read_req,read_ack)):
        assert req["phase"]=="sent" and req["method"]=="workspace.status" and req["params"]=={}
        assert ack["phase"]=="ack" and ack["method"]=="workspace.status" and ack["ok"]
    assert after_ack["phase"]=="ack" and after_ack["method"]=="workspace.apply" and after_ack["ok"]
    before=before_ack["result"];params=r["params"];action=params["action"]
    assert set(params)=={"campaignId","expectedWorkspaceRevision","action"}
    assert params["campaignId"]==before["campaignId"]==CID and params["expectedWorkspaceRevision"]==before["workspaceRevision"]
    assert before["persisted"] is True and set(action)=={"kind","tabId","position"}
    expected=copy.deepcopy(before);state=expected["state"];working=state["working"];pane=working["tree"]
    assert pane["kind"]=="pane" and pane["id"]==working["focusedPane"] and pane["activeTab"]==action["tabId"]
    match=[tab for tab in pane["tabs"] if tab["id"]==action["tabId"]]
    assert len(match)==1;tab=match[0];destination=destinations[action["tabId"]]
    assert tab["destination"]==destination
    y=action["position"]["scrollY"]
    assert type(y) in (int,float) and math.isfinite(y) and 0<=y<=1e9 and abs(y-tab["position"]["scrollY"])>=.5
    assert action["position"]==dict(tab["position"],scrollY=y)
    tab["position"]=copy.deepcopy(action["position"])
    for key in ("history","recentlyClosed"):
        for visit in state[key]:
            if visit["layoutId"]==state["activeLayout"] and visit["tab"]["destination"]==destination:
                visit["paneId"]=pane["id"];visit["tab"]=copy.deepcopy(tab)
    saved=[layout["saved"] for layout in state["layouts"] if layout["id"]==state["activeLayout"]]
    assert len(saved)==1
    expected["layoutDirty"]=working!=saved[0];expected["workspaceRevision"]+=1
    assert after_ack["result"]==expected and read_ack["result"]==expected,(after_ack["result"],expected)
description=json.loads(subprocess.check_output([HOST,"run"],input=json.dumps(dict(method="system.describe",params={}))+"\n",text=True))["result"]
mutations=[r["method"] for r in sent if r["method"] in description["mutations"]]
assert set(mutations)<={"campaign.open","workspace.apply","presentation.stage","presentation.play","presentation.pause","presentation.stop","presentation.heartbeat","recovery.autoCheckpoint"},mutations
assert all(mutations.count(m)==1 for m in ("campaign.open","presentation.stage","presentation.play","presentation.pause","presentation.stop"))
print("Actual record-editor offsets, mode/history/reopen/dock/layout restoration and unchanged player pixels verified:",OUT)
