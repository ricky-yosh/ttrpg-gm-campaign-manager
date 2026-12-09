#!/usr/bin/python3
"""Actual independent nonfocused directory view positions on private X11; synthetic campaign only."""
import copy, hashlib, json, os, select, subprocess, sys, tempfile, time
from pathlib import Path
if os.environ.get("CAMPAIGN_NONFOCUS_DIRECTORY_PROXY"):
    with subprocess.Popen([os.environ["CAMPAIGN_REAL_HOST"],"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True) as child, open(os.environ["CAMPAIGN_NONFOCUS_DIRECTORY_WIRE"],"w",buffering=1) as log:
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
                    delayed=True;time.sleep(2.0)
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
        cid=edit("campaign.new",name="PRIVATE synthetic independent directory positions")["campaign"]["id"]
        npc=edit("npc.create",name=PUBLIC)["npc"]
        notes=[{"type":"p","children":[{"text":"Synthetic private owner note"}]}]
        edit("npc.update",npcId=npc["id"],presentation=npc["presentation"],notes=notes)
        for i in range(36):
            # Real long record labels, not an artificial oversized viewport.
            name=f"Character {i:02d} START — "+" WIDE LABEL"*20+f" — END {i:02d}"
            title=f"Session {i:02d} START — "+" LONG TITLE"*20+f" — END {i:02d}"
            edit("npc.create",name=name)
            edit("session.create",title=title,date="2026-12-05",whereLeftOff=notes,prep=notes,happened=notes,summary=notes)
        edit("campaign.save",path=str(PACKAGE))
        ws=call("workspace.status")
        def act(action):
            nonlocal ws
            ws=call("workspace.apply",campaignId=cid,expectedWorkspaceRevision=ws["workspaceRevision"],action=action);return ws
        def open_(destination):
            act(dict(kind="open",destination=destination))
            return ws["state"]["working"]["tree"]["activeTab"]
        nt=open_(dict(kind="record",recordKind="npc",recordId=npc["id"]))
        ct=open_(dict(kind="directory",directory="characters"))
        st=open_(dict(kind="directory",directory="sessions"))
        np=ws["state"]["working"]["focusedPane"]
        act(dict(kind="split",tabId=st,targetPaneId=np,axis="horizontal",side="after"));sp=ws["state"]["working"]["focusedPane"]
        act(dict(kind="split",tabId=ct,targetPaneId=sp,axis="vertical",side="after"));cp=ws["state"]["working"]["focusedPane"]
        act(dict(kind="focus",tabId=nt));act(dict(kind="saveLayout"))
        baseline=call("campaign.inspect")["campaign"]
        p.stdin.close();assert p.wait(timeout=8)==0
        return cid,nt,ct,st,np,cp,sp,baseline
CID,NT,CT,ST,NP,CP,SP,BASELINE=seed()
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
            env.update(CAMPAIGN_HOST=str(Path(__file__).resolve()), CAMPAIGN_REAL_HOST=str(HOST), CAMPAIGN_NONFOCUS_DIRECTORY_PROXY="1", CAMPAIGN_NONFOCUS_DIRECTORY_WIRE=str(WIRE))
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
            def click_current(key,expected_name):
                # Resolve the exact currently mounted accessible immediately
                # before one Action/click. Never retry after dispatch.
                ref=find_ref(key)
                assert ref,(key,"missing current accessible")
                r=node(access,ref)
                assert r["name"]==expected_name and ENABLED in r["states"],r
                assert r["role"] in (BUTTON,37,62) and "click" in r.get("actions",[]),r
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
                r=keyed(key)
                return call(access,tuple(r["ref"]),COMPONENT,"GetExtents",GLib.Variant("(u)",(1,)))[0]
            def scroller(pane):
                prefix="directory-scroll-"
                # Actual visible row geometry independently locates the named pane.
                key=f"directory-{pane}-story-0" if pane==SP else f"directory-{pane}-npc-1"
                x,y,w,h=extents(key)
                return (x,y,w,h)
            points={}
            def wheel(pane,notches,horizontal=False):
                x,y,w,h=points[pane]
                # Right-hand panes remain nonfocused. Pointer only, no click on row.
                pointer_x=max(10,min(1850,x+min(w/2,100)))
                pointer_y=max(10,min(1650,y+min(h/2,10)+80))
                xdo("mousemove","--window",gm_wid,int(pointer_x),int(pointer_y))
                if horizontal:xdo("keydown","Shift_L")
                try:xdo("click","--repeat",notches,"--delay",45,5)
                finally:
                    if horizontal:xdo("keyup","Shift_L")
            def screenshot(name):
                xdo("mousemove","--window",gm_wid,850,168);time.sleep(.8);capture(gm_wid,name)
            def settled_position(tab, predicate, seconds=15):
                # Direct wheel and its final momentum release can legitimately
                # produce more than one serialized exact position checkpoint.
                # Wait for a complete independent final status and quiet
                # interval, not merely the first positive acknowledged X.
                deadline=time.monotonic()+seconds;last=None;quiet_at=None
                while time.monotonic()<deadline:
                    rows=wire()
                    writes=[i for i,r in enumerate(rows) if r["phase"]=="sent" and r["method"]=="workspace.apply"]
                    completed=bool(writes) and wire_count("workspace.apply")==len(writes)
                    if completed:
                        i=writes[-1]
                        complete= i+3<len(rows) and rows[i+1]["phase"]=="ack" and rows[i+1].get("ok") and rows[i+2]["method"]==rows[i+3]["method"]=="workspace.status" and rows[i+3].get("ok") and rows[i+1]["result"]==rows[i+3]["result"]
                        value=position(tab)
                        if complete and predicate(value):
                            signature=(len(writes),last_ws()["workspaceRevision"],value["scrollX"],value["scrollY"])
                            if last!=signature:last=signature;quiet_at=time.monotonic()
                            elif quiet_at is not None and time.monotonic()-quiet_at>=.85:return value
                        else:last=quiet_at=None
                    else:last=quiet_at=None
                    time.sleep(.05)
                raise AssertionError("Timed out waiting for exact quiescent workspace position")
            def pane_crop(name,pane):
                x,y,w,h=points[pane]
                # Interior long-label rows, excluding pane borders and headers.
                bounds=(max(0,int(x)+20),int(y)+120,1880,int(y)+320)
                with Image.open(OUT/(name+".png")) as im:
                    return im.convert("RGB").crop(bounds)
            def rpc_click(key,method):
                before=wire_count(method)
                for _ in range(3):
                    click(key)
                    deadline=time.monotonic()+1.5
                    while wire_count(method,sent=True)==before and time.monotonic()<deadline:time.sleep(.05)
                    if wire_count(method,sent=True)>before:break
                wait(lambda:wire_count(method)==before+1)
                time.sleep(.4)
            def focus_is_npc():
                w=last_ws()
                return w["state"]["working"]["focusedPane"]==NP and find_tab(w,NT)[1]["destination"]["recordKind"]=="npc"
            def scroll_actions():return [a for a in actions() if a["kind"]=="setPosition"]
            wait(lambda:enabled("open-campaign"));click("open-campaign")
            wait(lambda:wire_count("campaign.open")==1);wait(lambda:enabled("stage-npc"))
            assert focus_is_npc()
            rpc_click("stage-npc","presentation.stage")
            rpc_click("play","presentation.play")
            player_wid=wait(lambda:window("Player preview"))
            xdo("windowmove",player_wid,2000,30);xdo("windowactivate","--sync",gm_wid)
            return_gm_after_play(access,gm_ref)
            rpc_click("pause","presentation.pause")
            capture(player_wid,"held-before")
            screenshot("initial")
            points.update({p:scroller(p) for p in (SP,CP)})
            # Retain a real focused note draft; background wheel must never promote.
            click("npc-edit")
            field_key="npc-notes-leaf-0-c0"
            field=keyed(field_key)
            initial_text=field["text"]
            field_ref=tuple(field["ref"])
            assert call(access,tuple(field["ref"]),COMPONENT,"GrabFocus")[0]
            wait(lambda:FOCUSED in keyed(field_key)["states"])
            xdo("key","End");xdo("type"," LOCAL_DRAFT")
            wait(lambda:"LOCAL_DRAFT" in keyed(field_key)["text"])
            assert 20 in keyed("shell-mode-gm")["states"]
            capture(gm_wid,"draft-before-scroll")
            # First pane's real vertical wheel enters the delayed serial checkpoint.
            wheel(SP,1)
            wait(lambda:len(scroll_actions())==1)
            assert wire_count("workspace.apply")==0
            wheel(CP,2)
            # Actual Shift+wheel horizontal movement on long labels while first ack is held.
            wheel(CP,2,True)
            assert wire_count("workspace.apply")==0,"Both character gestures must arrive while the session ACK is held"
            wait(lambda:wire_count("workspace.apply")>=2,15)
            settled_position(CT,lambda p:p["scrollX"]>100 and p["scrollY"]>100)
            initial_scrolls=scroll_actions()
            first_character=next(i for i,a in enumerate(initial_scrolls) if a["tabId"]==CT)
            assert 1<=first_character<=4 and all(a["tabId"]==ST for a in initial_scrolls[:first_character])
            assert all(a["tabId"]==CT for a in initial_scrolls[first_character:])
            assert all(0<a["position"]["scrollY"]<b["position"]["scrollY"] for a,b in zip(initial_scrolls[:first_character],initial_scrolls[1:first_character]))
            capture(gm_wid,"after-acks")
            assert focus_is_npc()
            wait(lambda:FOCUSED in state(access,field_ref))
            assert call(access,field_ref,TEXT,"GetText",GLib.Variant("(ii)",(0,-1)))[0]==initial_text+" LOCAL_DRAFT"
            xdo("type","_STILL_LOCAL")
            wait(lambda:call(access,field_ref,TEXT,"GetText",GLib.Variant("(ii)",(0,-1)))[0]==initial_text+" LOCAL_DRAFT_STILL_LOCAL")
            sx,sy=position(ST)["scrollX"],position(ST)["scrollY"]
            cx,cy=position(CT)["scrollX"],position(CT)["scrollY"]
            assert sy>100 and cy>sy and cx>100 and sx==0,(sx,sy,cx,cy)
            # The new direct-link buttons have enabled and disabled paint
            # during passive checkpoints. Capture several actual frames at
            # this *same* accepted position and exact local draft; compare
            # an exact matched paint phase across the gesture, never mask or
            # tolerate pixel differences.
            before_names=[]
            for index in range(6):
                name=f"dirty-before-phase-{index}"
                screenshot(name)
                assert position(ST)["scrollX"]==0 and position(ST)["scrollY"]==sy
                assert position(CT)["scrollX"]==cx and position(CT)["scrollY"]==cy
                assert focus_is_npc() and call(access,field_ref,TEXT,"GetText",GLib.Variant("(ii)",(0,-1)))[0]==initial_text+" LOCAL_DRAFT_STILL_LOCAL"
                before_names.append(name)
            # Move again horizontally independently on session pane; preserve character position.
            wheel(SP,1,True)
            settled=settled_position(ST,lambda p:p["scrollX"]>100 and p["scrollY"]==sy)
            sx=settled["scrollX"]
            assert position(CT)["scrollX"]==cx and position(CT)["scrollY"]==cy
            assert focus_is_npc() and call(access,field_ref,TEXT,"GetText",GLib.Variant("(ii)",(0,-1)))[0]==initial_text+" LOCAL_DRAFT_STILL_LOCAL"
            shift=round(sx)
            match=None
            for attempt in range(8):
                name=f"dirty-after-phase-{attempt}"
                screenshot(name)
                assert position(ST)==settled and wire_count("workspace.apply")==len(actions())
                after=pane_crop(name,SP)
                for before_name in before_names:
                    before=pane_crop(before_name,SP)
                    assert 100<shift<before.width-100
                    assert ImageChops.difference(before,after).getbbox() is not None
                    left=before.crop((shift,0,before.width,before.height))
                    right=after.crop((0,0,after.width-shift,after.height))
                    delta=ImageChops.difference(left,right)
                    cp=ImageChops.difference(pane_crop(before_name,CP),pane_crop(name,CP))
                    if delta.getbbox() is None and cp.getbbox() is None:
                        match=(before_name,name);break
                if match:break
            assert match is not None,(sx,delta.getbbox(),cp.getbbox())
            (OUT/"both-scrolled-dirty.png").write_bytes((OUT/(match[0]+".png")).read_bytes())
            (OUT/"horizontal-both.png").write_bytes((OUT/(match[1]+".png")).read_bytes())
            # Dirty direct record rows now remain enabled to offer the
            # explicit Save/Discard/Cancel gate. Preserve dirty-motion proof;
            # compare restoration using the identical clean visual state.
            clean_scope=copy.deepcopy(last_ws());clean_count=len(actions())
            wait(lambda:enabled(f"directory-{SP}-story-0"))
            def fresh_elapsed_ack():
                before=wire_count("presentation.heartbeat")
                def settled_receipt():
                    rows=wire()
                    sent=[r for r in rows if r["method"]=="presentation.heartbeat" and r["phase"]=="sent"]
                    acks=[r for r in rows if r["method"]=="presentation.heartbeat" and r["phase"]=="ack" and r.get("ok")]
                    if len(acks)<=before or len(sent)!=len(acks) or not sent or not acks:
                        return False
                    request=sent[-1].get("params",{})
                    receipt=acks[-1].get("result",{})
                    elapsed=receipt.get("elapsedMs")
                    if (receipt.get("campaignId")!=request.get("campaignId")
                            or receipt.get("presentationRevision")!=request.get("expectedPresentationRevision")
                            or receipt.get("checkpointed") is not True or type(elapsed) is not int or elapsed < 0):
                        return False
                    # The proxy logs ACK before forwarding response bytes to
                    # the native worker. Wait until Rune's own rendered
                    # checkpoint label reflects this exact receipt, then
                    # require stable, fully paired counts across another poll.
                    expected=f"Checkpoint elapsed: {elapsed//1000} s"
                    try:
                        label=keyed("presenter-elapsed")
                    except AssertionError:
                        return False
                    if label["name"]!=expected:
                        return False
                    counts=(len(sent),len(acks),elapsed)
                    time.sleep(.1)
                    current=[r for r in wire() if r["method"]=="presentation.heartbeat"]
                    now_sent=sum(r["phase"]=="sent" for r in current)
                    now_acks=[r for r in current if r["phase"]=="ack" and r.get("ok")]
                    if (now_sent, len(now_acks), now_acks[-1].get("result",{}).get("elapsedMs"))!=counts:
                        return False
                    try:
                        return keyed("presenter-elapsed")["name"]==expected
                    except AssertionError:
                        return False
                wait(settled_receipt,20)
            # Focus reveal during note input moved the local NPC viewport
            # but did not change its accepted scroll position (zero).
            # Bring the off-clip Cancel header into view using actual wheel.
            assert position(NT)["scrollY"]==0
            xdo("mousemove","--window",gm_wid,650,800,"click","--repeat",8,"--delay",35,4)
            time.sleep(1)
            screenshot("visible-cancel-header")
            fresh_elapsed_ack();wait(lambda:enabled("discard"))
            x,y,w,h=extents("discard")
            assert 268<=x+w/2<=1080 and 475<=y+h/2<=1650,(x,y,w,h)
            # Actual explicit wheel reveal may persist only the focused
            # NPC's local viewport; require exact final zero and identical
            # complete scope apart from the correlated revision increments.
            reveals=actions()[clean_count:]
            assert len(reveals)<=8
            assert all(a["kind"]=="setPosition" and a["tabId"]==NT
                       and a["position"]["scrollX"]==0 for a in reveals)
            assert position(NT)["scrollY"]==0
            revealed_scope=copy.deepcopy(last_ws())
            assert revealed_scope["workspaceRevision"]==clean_scope["workspaceRevision"]+len(reveals)
            revealed_scope["workspaceRevision"]=clean_scope["workspaceRevision"]
            assert revealed_scope==clean_scope
            clean_scope=copy.deepcopy(last_ws()); clean_count=len(actions())

            assert w>0 and h>0
            xdo("mousemove","--window",gm_wid,int(x+w/2),int(y+h/2),"click","1")
            wait(lambda:enabled("npc-edit") and enabled("shell-mode-presenter"))
            def unchanged_scope():
                assert last_ws()==clean_scope and len(actions())==wire_count("workspace.apply")==clean_count
                assert focus_is_npc()
            def clean_ready():
                return enabled("npc-edit") and 20 in keyed("shell-mode-gm")["states"] and enabled(f"directory-{SP}-story-0")
            def clean_capture(name,reference=None,sync_elapsed=False):
                # The synthetic Session interior has actual Ghost-button
                # foreground RGB(239,240,242) when enabled versus
                # RGB(133,139,143) in the disabled phase. Waiting for an
                # ACK/AT-SPI Enabled is insufficient to know that its
                # raster has painted. Use the positive exact enabled
                # foreground as a phase witness only; compare every RGB
                # pixel of the same full pane crop without any mask below.
                sample=0
                for attempt in range(8):
                    wait(clean_ready)
                    if sync_elapsed:
                        fresh_elapsed_ack()
                    heartbeat_count=wire_count("presentation.heartbeat",sent=True)
                    if sync_elapsed and heartbeat_count!=wire_count("presentation.heartbeat"):continue
                    # Allow later paints in this *same* acknowledged phase.
                    # No repeated clicks, wheel, mode or host write.
                    for _ in range(3 if sync_elapsed else 1):
                        if sync_elapsed and (heartbeat_count!=wire_count("presentation.heartbeat",sent=True)
                                             or heartbeat_count!=wire_count("presentation.heartbeat")):break
                        candidate=name if sample==0 else f"{name}-retry-{sample}"
                        sample+=1
                        screenshot(candidate)
                        if sync_elapsed and (heartbeat_count!=wire_count("presentation.heartbeat",sent=True)
                                             or heartbeat_count!=wire_count("presentation.heartbeat")):break
                        if not clean_ready():continue
                        if sync_elapsed:
                            art=pane_crop(candidate,SP)
                            colors=art.getcolors(art.width*art.height)
                            assert colors is not None
                            if next((n for n,rgb in colors if rgb==(239,240,242)),0)<1000:
                                continue
                        if reference is not None and any(
                            ImageChops.difference(pane_crop(reference,pane),pane_crop(candidate,pane)).getbbox() is not None for pane in (SP,CP)):
                            continue
                        if candidate!=name:
                            (OUT/(name+"-attempt-0.png")).write_bytes((OUT/(name+".png")).read_bytes())
                            (OUT/(name+".png")).write_bytes((OUT/(candidate+".png")).read_bytes())
                        return
                raise AssertionError((name,"no exact clean viewport capture"))
            unchanged_scope();clean_capture("clean-before-mode",sync_elapsed=True);unchanged_scope()
            def select_mode(key):
                assert 20 not in keyed(key)["states"]
                fresh_elapsed_ack()
                x,y,w,h=extents(key)
                xdo("mousemove","--window",gm_wid,int(x+w/2),int(y+h/2),"click","1")
                wait(lambda:20 in keyed(key)["states"])
            select_mode("shell-mode-presenter")
            select_mode("shell-mode-gm")
            wait(clean_ready)
            unchanged_scope()
            assert position(ST)["scrollX"]==sx and position(ST)["scrollY"]==sy
            assert position(CT)["scrollX"]==cx and position(CT)["scrollY"]==cy
            clean_capture("mode-restored","clean-before-mode",sync_elapsed=True);unchanged_scope()
            fresh_elapsed_ack();click_current("save-layout","Save layout");wait(lambda:enabled("layout-confirm-confirm"))
            fresh_elapsed_ack();unchanged_scope()
            wait(lambda:20 in keyed("shell-mode-gm")["states"] and enabled("layout-confirm-confirm"))
            x,y,w,h=extents("layout-confirm-confirm")
            assert w>0 and h>0
            xdo("mousemove","--window",gm_wid,int(x+w/2),int(y+h/2),"click","1")
            wait(lambda:len(actions())==clean_count+1 and actions()[-1]["kind"]=="saveLayout" and not last_ws()["layoutDirty"])
            assert actions()[-1]=={"kind":"saveLayout"}
            expected_save=copy.deepcopy(clean_scope)
            expected_save["workspaceRevision"]+=1;expected_save["layoutDirty"]=False
            saved=next(x for x in expected_save["state"]["layouts"] if x["id"]==expected_save["state"]["activeLayout"])
            saved["saved"]=copy.deepcopy(expected_save["state"]["working"])
            assert last_ws()==expected_save
            capture(player_wid,"held-after")
            assert subprocess.run(["compare","-metric","AE",str(OUT/"held-before.png"),str(OUT/"held-after.png"),"null:"],capture_output=True,text=True).returncode==0
            click("stop");wait(lambda:wire_count("presentation.stop")==1 and not window("Player preview"))
            # Stop removes elapsed paint changes; prove it matches the same
            # accepted mode-restored pane crops before a new process.
            wait(lambda:wire_count("presentation.status",sent=True)==wire_count("presentation.status"))
            assert last_ws()==expected_save and len(actions())==clean_count+1
            clean_capture("stopped-reference","mode-restored")
            assert last_ws()==expected_save and len(actions())==clean_count+1
            # Separate ordinary native launch with no proxy, no unsaved data.
            native.terminate();native.wait(timeout=8)
            env.pop("CAMPAIGN_NONFOCUS_DIRECTORY_PROXY",None);env["CAMPAIGN_HOST"]=str(HOST)
            native=launch(env,[NATIVE,str(PACKAGE)],stdout=open_log("reopen.log"),stderr=subprocess.STDOUT)
            gm_wid=wait(lambda:window("Campaign Manager"))
            xdo("windowsize",gm_wid,1900,1700);xdo("windowmove",gm_wid,10,10);xdo("windowactivate","--sync",gm_wid)
            app_ref=wait(registered)
            gm_ref=wait(lambda:native_windows(access,app_ref).get("Campaign Manager"))
            wait(lambda:enabled("open-campaign"));click("open-campaign")
            wait(lambda:enabled("npc-edit"))
            clean_capture("fresh-reopened","mode-restored")
            (OUT/"measurements.json").write_text(json.dumps(dict(session=dict(tab=ST,x=sx,y=sy),characters=dict(tab=CT,x=cx,y=cy),focused=NT,focusedPane=NP,continued_focused_input=True,held_player_AE=0,translated_session_crop_AE=0,unaffected_character_crop_AE=0,mode_and_fresh_reopen_crop_AE=0,delayed_first_ack_seconds=2.0,**HASHES),indent=2))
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
for k in ("session","characters"):
    assert pos[m[k]["tab"]]["scrollX"]==m[k]["x"] and pos[m[k]["tab"]]["scrollY"]==m[k]["y"]
state=rr[1]["state"]
assert state["working"]["focusedPane"]==NP
assert next(layout["saved"] for layout in state["layouts"] if layout["id"]==state["activeLayout"])==state["working"]
trace=[json.loads(l) for l in WIRE.read_text().splitlines()]
assert all(r["ok"] for r in trace if r["phase"]=="ack")
save_index=next(i for i,r in enumerate(trace) if r["phase"]=="sent" and r["method"]=="workspace.apply" and r["params"]["action"]=={"kind":"saveLayout"})
save_result=trace[save_index+1]["result"]
assert save_result["state"]==rr[1]["state"] and save_result["campaignId"]==rr[1]["campaignId"]
sent=[r for r in trace if r["phase"]=="sent"]
actions=[r["params"]["action"] for r in sent if r["method"]=="workspace.apply"]
assert 4<=len(actions)<=23 and [a["kind"] for a in actions]==["setPosition"]*(len(actions)-1)+["saveLayout"],actions
first_character=next(i for i,a in enumerate(actions) if a.get("tabId")==CT)
first_horizontal=next(i for i,a in enumerate(actions[: -1]) if a.get("tabId")==ST and a["position"]["scrollX"]>0)
assert 1<=first_character<=4 and first_character<first_horizontal<len(actions)-1
assert [a["tabId"] for a in actions[:first_character]]==[ST]*first_character
assert [a["tabId"] for a in actions[first_character:first_horizontal]]==[CT]*(first_horizontal-first_character)
first_reveal=next((i for i,a in enumerate(actions[first_horizontal:-1],first_horizontal) if a.get("tabId")==NT),len(actions)-1)
assert [a["tabId"] for a in actions[first_horizontal:first_reveal]]==[ST]*(first_reveal-first_horizontal)
reveals=actions[first_reveal:-1]
assert len(reveals)<=8 and all(a["tabId"]==NT and a["position"]["scrollX"]==0 for a in reveals)
assert not reveals or reveals[-1]["position"]["scrollY"]==0
vertical=[a["position"] for a in actions[:first_character]]
assert all(p["scrollX"]==0 for p in vertical) and vertical[-1]["scrollY"]==m["session"]["y"]
assert all(0<a["scrollY"]<b["scrollY"] for a,b in zip(vertical,vertical[1:]))
character=[a["position"] for a in actions[first_character:first_horizontal]]
assert character[-1]["scrollX"]==m["characters"]["x"] and character[-1]["scrollY"]==m["characters"]["y"]
assert all(a["scrollX"]<=b["scrollX"] and a["scrollY"]<=b["scrollY"] and a!=b for a,b in zip(character,character[1:]))
# Momentum may settle through bounded monotonic intermediate values;
# each exact complete checkpoint remains independently raw-audited.
horizontal=[a["position"] for a in actions[first_horizontal:first_reveal]]
assert horizontal and all(p["scrollY"]==m["session"]["y"] for p in horizontal)
assert all(0<a["scrollX"]<b["scrollX"] for a,b in zip(horizontal,horizontal[1:]))
assert horizontal[0]["scrollX"]>0 and horizontal[-1]["scrollX"]==m["session"]["x"]
for i,row in enumerate(trace):
    if row["phase"]=="sent" and row["method"]=="workspace.apply" and row["params"]["action"]["kind"]=="setPosition":
        assert trace[i-2]["method"]==trace[i-1]["method"]==trace[i+2]["method"]==trace[i+3]["method"]=="workspace.status"
        assert trace[i+1]["result"]==trace[i+3]["result"]
        before=trace[i-1]["result"];after=trace[i+1]["result"]
        assert before["state"]["working"]["focusedPane"]==after["state"]["working"]["focusedPane"]==NP
        assert before["state"]["historyIndex"]==after["state"]["historyIndex"]
        assert before["state"]["layouts"]==after["state"]["layouts"]
        assert after["workspaceRevision"]==before["workspaceRevision"]+1
        a=row["params"]["action"];target=a["tabId"]
        expected=copy.deepcopy(before);expected["workspaceRevision"]+=1
        expected["persisted"]=True
        def tab_in_tree(node):
            if node["kind"]=="pane":
                return next(((node["id"],tab) for tab in node["tabs"] if tab["id"]==target),None)
            return tab_in_tree(node["first"]) or tab_in_tree(node["second"])
        pane,tab=tab_in_tree(expected["state"]["working"]["tree"])
        assert pane in (CP,SP,NP) and (pane!=NP or target==NT) and tab["position"]==dict(a["position"],scrollX=tab["position"]["scrollX"],scrollY=tab["position"]["scrollY"])
        tab["position"]=copy.deepcopy(a["position"])
        for key in ("history","recentlyClosed"):
            for visit in expected["state"][key]:
                if visit["layoutId"]==expected["state"]["activeLayout"] and visit["tab"]["destination"]==tab["destination"]:
                    visit["paneId"]=pane;visit["tab"]=copy.deepcopy(tab)
        saved=next(layout["saved"] for layout in expected["state"]["layouts"] if layout["id"]==expected["state"]["activeLayout"])
        expected["layoutDirty"]=expected["state"]["working"]!=saved
        assert expected==after,(target,"Complete workspace transition differs")
description=json.loads(subprocess.check_output([HOST,"run"],input=json.dumps(dict(method="system.describe",params={}))+"\n",text=True))["result"]
mutations=[r["method"] for r in sent if r["method"] in description["mutations"]]
assert set(mutations)<={"campaign.open","workspace.apply","presentation.stage","presentation.play","presentation.pause","presentation.stop","presentation.heartbeat","recovery.autoCheckpoint"},mutations
print("PASS nonfocused independent vertical/horizontal directory checkpoints, retained draft and held player",OUT)
