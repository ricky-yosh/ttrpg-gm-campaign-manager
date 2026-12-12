#!/usr/bin/python3
"""Actual directory scroll persistence on private X11; synthetic campaign only."""
import hashlib, json, os, select, subprocess, sys, tempfile, time
from pathlib import Path
if os.environ.get("CAMPAIGN_DIRECTORY_SCROLL_PROXY"):
    with subprocess.Popen([os.environ["CAMPAIGN_REAL_HOST"],"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True) as child, open(os.environ["CAMPAIGN_DIRECTORY_SCROLL_WIRE"],"w",buffering=1) as log:
        try:
            for line in sys.stdin:
                req=json.loads(line)
                log.write(json.dumps(dict(id=req["id"],method=req["method"],phase="sent",params=req["params"]))+"\n")
                child.stdin.write(line);child.stdin.flush()
                response=child.stdout.readline()
                if not response:break
                row=json.loads(response)
                if row.get("id") != req["id"]: raise AssertionError("host response id mismatch")
                log.write(json.dumps(dict(id=row["id"],method=req["method"],phase="ack",ok="result" in row,result=row.get("result")))+"\n")
                sys.stdout.write(response);sys.stdout.flush()
        finally:
            child.stdin.close()
    sys.exit()

from gi.repository import Gio, GLib
from presenter_mode_proof import return_gm_after_play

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
        cid=edit("campaign.new",name="PRIVATE synthetic directory positions")["campaign"]["id"]
        npc=edit("npc.create",name=PUBLIC)["npc"]
        note=[{"type":"p","children":[{"text":"Synthetic notes"}]}]
        for i in range(36):
            edit("npc.create",name=f"Private directory character {i:02d}")
            edit("session.create",title=f"Private session listing {i:02d}",date="2026-12-05",whereLeftOff=note,prep=note,happened=note,summary=note)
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
            env.update(CAMPAIGN_HOST=str(Path(__file__).resolve()), CAMPAIGN_REAL_HOST=str(HOST), CAMPAIGN_DIRECTORY_SCROLL_PROXY="1", CAMPAIGN_DIRECTORY_SCROLL_WIRE=str(WIRE))
            native = launch(env, [NATIVE, str(PACKAGE)], stdout=open_log("native.log"), stderr=subprocess.STDOUT)
            gm_wid = wait(lambda: window("Campaign Manager"))
            xdo("windowsize", gm_wid, 1450, 1150)
            xdo("windowmove", gm_wid, 10, 10)
            xdo("windowactivate", "--sync", gm_wid)

            def registered():
                # Registry children may be retired while the native window
                # remounts. Look up the current process-owned application;
                # never select a same-named WM or helper application.
                assert native.poll() is None,"exact native process exited"
                matches=[]
                for ref in children(access,REGISTRY):
                    try:
                        pid=call(access,(DBUS_NAME,DBUS_PATH),DBUS_NAME,"GetConnectionUnixProcessID",
                                 GLib.Variant("(s)",(ref[0],)))[0]
                    except GLib.Error:
                        # No current bus owner for this registry child.
                        continue
                    if pid==native.pid:matches.append(ref)
                assert len(matches)<=1,("ambiguous process-owned application",native.pid,matches)
                return matches[0] if matches else None

            def current_gm_scope():
                app=registered()
                assert app is not None,("native application not currently registered",native.pid)
                matches=[]
                for ref in children(access,app):
                    props=properties(access,ref,A)
                    if props.get("Name")=="Campaign Manager":matches.append(ref)
                assert len(matches)==1,("expected unique current native GM window",native.pid,app,matches)
                gm=matches[0]
                assert gm[0]==app[0],("GM window not under exact native application's bus owner",app,gm)
                return app,gm

            # Startup only waits for current registration/one exact window;
            # all later tree reads independently resolve this scope anew.
            wait(current_gm_scope)
            def pane_viewport_key(key):
                return key.startswith("pane-") and key.endswith("-viewport") and key[5:-9].isdigit()
            def reserved_control(key):
                return (key is not None and (key.startswith(("t-tab-","close-tab-","split-right-","move-tab-"))
                    or key in {"workspace-back","workspace-forward","workspace-reopen","save-layout","layout-confirm-confirm","shell-mode-gm","shell-mode-presenter","stop"}))
            class TreeObservationError(AssertionError):
                def __init__(self,detail):
                    super().__init__(json.dumps(detail,ensure_ascii=False))
                    self.detail=detail
            def light_rows(target_key=None):
                def collect(prune_viewports=False):
                    app,gm=current_gm_scope()
                    found=[];seen=set();omitted=[]
                    def descend(ref,ancestry):
                        if ref in seen:raise AssertionError(("duplicate/cyclic current tree reference",ref,ancestry))
                        seen.add(ref)
                        key=""
                        try:
                            props=properties(access,ref,A)
                            key=props.get("AccessibleId","")
                            found.append(dict(ref=ref,id=key,name=props.get("Name","")))
                            if prune_viewports and pane_viewport_key(key):
                                omitted.append(key);return
                            nested=children(access,ref)
                        except GLib.Error as error:
                            raise TreeObservationError(dict(error=repr(error),ref=ref,ancestorIds=ancestry,
                                accessibleId=key,nativePid=native.pid,appRef=app,gmRef=gm)) from error
                        for child in nested:descend(child,ancestry+[key])
                    descend(gm,[])
                    return found,app,gm,omitted
                try:
                    found,_,_,_=collect()
                    return found
                except TreeObservationError as error:
                    # The normal proof traverses the complete current window.
                    # If a directory's *content* exports a dangling child
                    # after a scroll/mount, that unrelated subtree must not
                    # prevent resolving an exact reserved workspace control.
                    # Only after observing that precise keyed viewport failure
                    # use a second fresh PID-bound tree, traversing all shell,
                    # toolbar, pane strips and pane controls. No arbitrary
                    # inaccessible node is silently ignored; controls are
                    # siblings of these viewports in workspace_view.rs.
                    ancestry=error.detail["ancestorIds"]+[error.detail["accessibleId"]]
                    if not reserved_control(target_key) or not any(pane_viewport_key(key) for key in ancestry):
                        raise
                    found,app,gm,omitted=collect(prune_viewports=True)
                    assert omitted,("scoped control tree did not locate actual keyed viewport",error.detail)
                    with (OUT/"control-tree-scope-observations.jsonl").open("a") as log:
                        log.write(json.dumps(dict(targetKey=target_key,fullTreeFailure=error.detail,
                            scopedNativePid=native.pid,scopedAppRef=app,scopedGmRef=gm,omittedContentViewports=omitted,
                            scopedControlTreeRows=len(found),scope="all current GM shell and workspace pane controls; no content viewport descendants"))+"\n")
                    return found
            def rows():return wait(light_rows)
            def keyed(key):return wait(lambda:node(access,tuple(pick(rows(),key)["ref"])))
            def click(key):
                r=wait(lambda:r if (r:=keyed(key)) and ENABLED in r["states"] else None)
                do_click(access,r)
            def exists(key): return any(r["id"]==key for r in rows())
            def enabled(key): return exists(key) and ENABLED in keyed(key)["states"]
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
            def key_tab(tab): return f"t-tab-{tab}"
            def pointer(x,y):
                xdo("mousemove","--window",gm_wid,x,y)
            def closed_wire():
                trace=wire()
                if not trace or len(trace)%2:return None
                ids=set()
                for sent,ack in zip(trace[::2],trace[1::2]):
                    if (sent["phase"]!="sent" or ack["phase"]!="ack" or not ack.get("ok")
                        or sent.get("id") is None or sent["id"]!=ack.get("id")
                        or sent["method"]!=ack["method"] or sent["id"] in ids):return None
                    ids.add(sent["id"])
                return trace
            def mouse_position():
                values=dict(line.split("=",1) for line in xdo("getmouselocation","--shell").splitlines())
                return int(values["X"]),int(values["Y"])
            def admitted_click(key,point=None):
                # Preserve one physical click for each original physical
                # gesture. Resolve its target by current exact accessible ID,
                # not the historic coordinate (which can land in a tab gap).
                # Observations and pointer movement may repeat; clicks may not.
                samples=[]
                def reject(reason,**detail):
                    samples.append(dict(reason=reason,monotonic=time.monotonic(),**detail))
                    return None
                def bounds_for(row):
                    return tuple(call(access,tuple(row["ref"]),COMPONENT,"GetExtents",GLib.Variant("(u)",(0,)))[0])
                def contains(bounds,xy):
                    x,y=xy
                    return bounds[2]>0 and bounds[3]>0 and bounds[0]<=x<bounds[0]+bounds[2] and bounds[1]<=y<bounds[1]+bounds[3]
                def observe():
                    try:
                        trace=closed_wire()
                        if trace is None:return reject("wire-not-closed")
                        # Avoid nested wait inside an observation; keep exact
                        # absent/ambiguous key or stale object evidence.
                        matches=[row for row in light_rows(key) if row["id"]==key]
                        if len(matches)!=1:return reject("key-not-unique",matches=matches,wireRows=len(trace))
                        r=node(access,tuple(matches[0]["ref"]))
                        # TabStrip's observed AT-SPI role is PAGE_TAB (37),
                        # independently seen in the frozen visible-summary tree;
                        # ordinary action controls retain original role set.
                        roles=(37,) if key.startswith("t-tab-") else (BUTTON,37,62)
                        if r["id"]!=key or not r["name"] or r["role"] not in roles:
                            return reject("wrong-current-target",row=r,expectedRoles=roles)
                        if ENABLED not in r["states"] or r.get("actions",[]).count("click")!=1:
                            return reject("target-disabled-or-no-single-click",row=r)
                        bounds=None
                        cursor=None
                        if point is not None:
                            bounds=bounds_for(r)
                            if bounds[2]<=0 or bounds[3]<=0:return reject("nonpositive-screen-bounds",row=r,bounds=bounds)
                            center=(bounds[0]+bounds[2]//2,bounds[1]+bounds[3]//2)
                            # Screen-space extents from this exact current object;
                            # no window-relative coordinate assumption.
                            cursor=mouse_position()
                            if cursor!=center:
                                xdo("mousemove","--sync",*center)
                                return reject("moved-pointer-to-current-center",row=r,bounds=bounds,previousCursor=cursor,targetCenter=center)
                            if not contains(bounds,cursor):return reject("cursor-outside-current-target",row=r,bounds=bounds,cursor=cursor)
                        current=node(access,tuple(r["ref"]))
                        if (current["id"]!=key or current["name"]!=r["name"] or current["role"]!=r["role"]
                            or ENABLED not in current["states"] or current.get("actions")!=r["actions"]):
                            return reject("target-remounted-or-changed",before=r,current=current)
                        if point is not None:
                            new_bounds=bounds_for(current);new_cursor=mouse_position()
                            if new_bounds!=bounds or new_cursor!=cursor or not contains(new_bounds,new_cursor):
                                return reject("target-bounds-or-cursor-changed",row=current,beforeBounds=bounds,currentBounds=new_bounds,beforeCursor=cursor,currentCursor=new_cursor)
                        if trace!=closed_wire():return reject("wire-changed-during-admission",row=current,wireRows=len(trace))
                        return trace,current,bounds,cursor
                    except (GLib.Error,AssertionError,KeyError,IndexError,json.JSONDecodeError,ValueError,subprocess.SubprocessError) as error:
                        return reject("observation-error",error=repr(error))
                try:
                    trace,current,bounds,cursor=wait(observe,seconds=30)
                except AssertionError:
                    # Retain all pre-dispatch rejections and the current UI/tree;
                    # there has been no click if admission fails.
                    (OUT/"action-admission-failed.json").write_text(json.dumps(dict(key=key,legacyPoint=point,samples=samples,dispatched=False),indent=2))
                    try:
                        (OUT/"action-admission-failed-tree.json").write_text(json.dumps(light_rows(key),indent=2))
                    except (GLib.Error,AssertionError,subprocess.SubprocessError) as error:
                        (OUT/"action-admission-failed-tree-error.txt").write_text(repr(error))
                    try:
                        capture(gm_wid,"action-admission-failed")
                    except (AssertionError,subprocess.SubprocessError) as error:
                        (OUT/"action-admission-failed-screenshot-error.txt").write_text(repr(error))
                    raise
                # No further observation or navigation action before dispatch.
                if point is not None:xdo("click",1)
                else:do_click(access,current)
                admission={"key":key,"name":current["name"],"role":current["role"],"ref":current["ref"],"actions":current["actions"],
                           "legacyPoint":point,"screenCursor":cursor,"screenBounds":bounds,"wireRows":len(trace),"lastAckId":trace[-1]["id"],
                           "rejections":samples,"singleDispatch":True}
                with (OUT/"action-admissions.jsonl").open("a") as f:f.write(json.dumps(admission)+"\n")
                return trace
            def wait_action(key,kind,point=None,expected=None):
                trace=admitted_click(key,point)
                before=sum(r["phase"]=="sent" and r["method"]=="workspace.apply" for r in trace)
                def acknowledged_once():
                    current=closed_wire()
                    if current is None:return None
                    current_actions=[row["params"]["action"] for row in current if row["phase"]=="sent" and row["method"]=="workspace.apply"]
                    if len(current_actions)>before+1:raise RuntimeError("Unexpected multiple workspace mutations after one input")
                    return (current,current_actions[-1]) if len(current_actions)==before+1 else None
                current,action=wait(acknowledged_once,seconds=20)
                assert current[:len(trace)]==trace
                assert action["kind"]==kind,(action,kind)
                if expected is not None:assert action==expected,(action,expected)
                time.sleep(.4)
            def rgb(name,region):
                return subprocess.check_output(["convert",str(OUT/(name+".png")),"-crop",region,"+repage","-depth","8","RGB:-"])
            def screenshot(name):
                if name not in ("sessions-scrolled","characters-scrolled"):
                    pointer(500,168);time.sleep(.3);capture(gm_wid,name);return
                # Leave the wheel target explicitly, then return to a neutral
                # toolbar point. Require two actual identical no-hover content
                # frames, with both margins of the prior wheel row equal to
                # the surrounding pane background, before saving the baseline.
                # Never mask pixels from the later exact comparison.
                xdo("mousemove","--sync",1620,1550)
                pointer(500,168)
                previous=None
                for attempt in range(12):
                    time.sleep(.35)
                    candidate=name+f"-baseline-attempt-{attempt}"
                    capture(gm_wid,candidate)
                    left=rgb(candidate,"1x60+300+689")
                    right=rgb(candidate,"1x60+1400+689")
                    neutral=rgb(candidate,"1x1+300+689")
                    assert len(neutral)==3
                    no_hover=(left==neutral*60 and right==neutral*60)
                    current=rgb(candidate,"1120x600+290+480")
                    if no_hover and current==previous:
                        (OUT/(name+".png")).write_bytes((OUT/(candidate+".png")).read_bytes())
                        (OUT/(name+"-baseline-admission.json")).write_text(json.dumps({"attempt":attempt,
                            "neutralRgb":list(neutral),"bothMarginsUniform":True,"contentSha256":hashlib.sha256(current).hexdigest(),
                            "consecutiveExactContent":True},indent=2))
                        return
                    previous=current if no_hover else None
                    # Additional neutral mouse movement only, never wheel or
                    # click replay. Preserve every sampled screenshot.
                    pointer(480,154);pointer(500,168)
                raise AssertionError("Could not observe a stable neutral baseline: "+name)
            def same_content(first,second):
                # Actual rendered pixels, not a host-only scroll metadata assertion.
                def crop(name):
                    subprocess.run(["convert",str(OUT/(name+".png")),"-crop","1120x600+290+480","+repage",str(OUT/(name+"-content.png"))],check=True)
                crop(first)
                for attempt in range(9):
                    if attempt:
                        time.sleep(.65);capture(gm_wid,second)
                    crop(second)
                    diff=subprocess.run(["compare","-metric","AE",str(OUT/(first+"-content.png")),str(OUT/(second+"-content.png")),"null:"],capture_output=True,text=True)
                    if diff.returncode==0:return
                    # Keep every failed candidate and crop before recapture.
                    (OUT/(second+f"-attempt-{attempt}.png")).write_bytes((OUT/(second+".png")).read_bytes())
                    (OUT/(second+f"-attempt-{attempt}-content.png")).write_bytes((OUT/(second+"-content.png")).read_bytes())
                raise AssertionError((first,second,diff.stderr))
            def scroll(tab,notches):
                pointer(910,720)
                xdo("click","--repeat",notches,"--delay",35,5)
                wait(lambda:offset(tab)>100)
                time.sleep(.7)
            wait(lambda:enabled("open-campaign"));click("open-campaign")
            wait(lambda:wire_count("campaign.open")==1);wait(lambda:enabled("stage-npc"))
            click("stage-npc");wait(lambda:wire_count("presentation.stage")==1)
            click("play");wait(lambda:wire_count("presentation.play")==1)
            player_wid=wait(lambda:window("Player preview"))
            xdo("windowmove",player_wid,1720,30)
            xdo("windowactivate","--sync",gm_wid)
            return_gm_after_play(access,wait(current_gm_scope)[1])
            click("pause");wait(lambda:wire_count("presentation.pause")==1)
            capture(player_wid,"held-before")
            wait_action(key_tab(ST),"focus",expected={"kind":"focus","tabId":ST})
            prior=last_ws()
            scroll(ST,1);sy=offset(ST);assert sy>100
            after=last_ws()
            assert prior["state"]["historyIndex"]==after["state"]["historyIndex"]
            assert len(prior["state"]["history"])==len(after["state"]["history"])
            assert prior["state"]["layouts"]==after["state"]["layouts"]
            assert after["layoutDirty"]
            expected=prior["state"]["working"]["tree"]["tabs"][-1]["position"].copy()
            expected["scrollY"]=sy
            assert position(ST)==expected
            screenshot("sessions-scrolled")
            wait_action(key_tab(CT),"focus",(539,404),{"kind":"focus","tabId":CT})
            scroll(CT,2);cy=offset(CT);assert cy>sy+100,(sy,cy)
            screenshot("characters-scrolled")
            wait_action(key_tab(ST),"focus",(664,404),{"kind":"focus","tabId":ST})
            assert offset(ST)==sy
            screenshot("sessions-restored");same_content("sessions-scrolled","sessions-restored")
            wait_action("workspace-back","navigate",(140,224),{"kind":"navigate","direction":"back","disposition":None})
            assert offset(CT)==cy
            screenshot("characters-back");same_content("characters-scrolled","characters-back")
            wait_action("workspace-forward","navigate",(205,224),{"kind":"navigate","direction":"forward","disposition":None})
            assert offset(ST)==sy
            screenshot("sessions-forward");same_content("sessions-scrolled","sessions-forward")
            mode_before=len(actions())
            admitted_click("shell-mode-presenter",(1000,211));time.sleep(.7);screenshot("presenter-mode")
            admitted_click("shell-mode-gm",(861,211));time.sleep(.7);screenshot("after-mode-switch")
            assert len(actions())==mode_before
            assert offset(ST)==sy
            same_content("sessions-scrolled","after-mode-switch")
            wait_action(f"close-tab-{ST}","close",(445,458),{"kind":"close","tabId":ST})
            wait_action("workspace-reopen","reopen",(76,278),{"kind":"reopen","disposition":None})
            reopened=last_ws()["state"]["working"]["tree"]["activeTab"]
            assert offset(reopened)==sy
            screenshot("sessions-reopened");same_content("sessions-scrolled","sessions-reopened")
            wait_action(f"split-right-{PANE}","split",(310,458),{"kind":"split","tabId":reopened,"targetPaneId":PANE,"axis":"horizontal","side":"after"})
            assert offset(reopened)==sy
            screenshot("sessions-split")
            # Physical click resolves the exact move control in current screen
            # space. The historic coordinate remains only diagnostic metadata.
            wait_action(f"move-tab-{reopened}-to-{PANE}","move",(970,458),{"kind":"move","tabId":reopened,"paneId":PANE,"index":0})
            assert offset(reopened)==sy
            screenshot("sessions-moved");same_content("sessions-scrolled","sessions-moved")
            admitted_click("save-layout",(1116,312));time.sleep(.45)
            screenshot("save-confirmation")
            wait_action("layout-confirm-confirm","saveLayout",(1300,350),{"kind":"saveLayout"})
            capture(player_wid,"held-after")
            pixel_diff=subprocess.run(["compare","-metric","AE",str(OUT/"held-before.png"),str(OUT/"held-after.png"),"null:"],capture_output=True,text=True)
            assert pixel_diff.returncode==0,pixel_diff.stderr
            admitted_click("stop",(1306,210));wait(lambda:wire_count("presentation.stop")==1 and not window("Player preview"))
            (OUT/"measurements.json").write_text(json.dumps(dict(session=sy,characters=cy,session_tab=reopened,character_tab=CT,native_sha256=HASHES["native"],host_sha256=HASHES["host"]),indent=2))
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
assert pos[m["character_tab"]]["scrollY"]==m["characters"]
state=rr[1]["state"]
assert next(layout["saved"] for layout in state["layouts"] if layout["id"]==state["activeLayout"])==state["working"]
trace=[json.loads(l) for l in WIRE.read_text().splitlines()]
assert all(r["ok"] for r in trace if r["phase"]=="ack")
sent=[r for r in trace if r["phase"]=="sent"]
actions=[r["params"]["action"] for r in sent if r["method"]=="workspace.apply"]
assert [action["kind"] for action in actions]==["focus","setPosition","focus","setPosition","focus","navigate","navigate","close","reopen","split","move","saveLayout"]
assert [a["tabId"] for a in actions if a["kind"]=="setPosition"]==[ST,CT]
for i,r in enumerate(trace):
    if r["phase"]=="sent" and r["method"]=="workspace.apply" and r["params"]["action"]["kind"]=="setPosition":
        assert trace[i-2]["method"]==trace[i-1]["method"]==trace[i+2]["method"]==trace[i+3]["method"]=="workspace.status"
        assert trace[i+1]["result"]==trace[i+3]["result"]
description=json.loads(subprocess.check_output([HOST,"run"],input=json.dumps(dict(method="system.describe",params={}))+"\n",text=True))["result"]
mutations=[r["method"] for r in sent if r["method"] in description["mutations"]]
assert set(mutations)<={"campaign.open","workspace.apply","presentation.stage","presentation.play","presentation.pause","presentation.stop","presentation.heartbeat","recovery.autoCheckpoint"},mutations
assert all(mutations.count(m)==1 for m in ("campaign.open","presentation.stage","presentation.play","presentation.pause","presentation.stop"))
print("Actual directory offsets, mode/history/reopen/dock/layout restoration and unchanged player pixels verified:",OUT)
