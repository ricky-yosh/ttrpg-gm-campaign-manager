#!/usr/bin/python3
"""Private synthetic X11 proof of workspace-action admission during Presenter heartbeat."""
import hashlib, json, os, select, subprocess, sys, tempfile, time
from pathlib import Path

# Proxy holds a genuine successful host response before exposing its ACK to Rune.
if os.environ.get("CAMPAIGN_HEARTBEAT_PROXY"):
    host=os.environ["CAMPAIGN_REAL_HOST"]
    child=subprocess.Popen([host,"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
    held=False
    try:
        with open(os.environ["CAMPAIGN_HEARTBEAT_WIRE"],"w",buffering=1) as log:
            for line in sys.stdin:
                req=json.loads(line)
                log.write(json.dumps({"id":req["id"],"method":req["method"],"phase":"sent","params":req["params"]})+"\n")
                child.stdin.write(line);child.stdin.flush();response=child.stdout.readline()
                if not response: break
                row=json.loads(response)
                if req["method"]=="presentation.heartbeat" and not held and Path(os.environ["CAMPAIGN_HEARTBEAT_ARM"]).exists():
                    assert row.get("id")==req.get("id") and "result" in row, row
                    ready=Path(os.environ["CAMPAIGN_HEARTBEAT_READY"])
                    ready.write_text(json.dumps(row,indent=2)+"\n")
                    release=Path(os.environ["CAMPAIGN_HEARTBEAT_RELEASE"])
                    deadline=time.monotonic()+45
                    while not release.exists() and time.monotonic()<deadline: time.sleep(.02)
                    assert release.exists(), "heartbeat response hold timed out"
                    held=True
                log.write(json.dumps({"id":row.get("id"),"method":req["method"],"phase":"ack","ok":"result" in row,"result":row.get("result")})+"\n")
                sys.stdout.write(response);sys.stdout.flush()
    finally:
        child.stdin.close()
        try: child.wait(timeout=8)
        except subprocess.TimeoutExpired: child.kill();child.wait()
    sys.exit()

APP=Path(os.environ.get("CAMPAIGN_NATIVE_APP",Path(__file__).resolve().parents[1])).resolve()
sys.path.insert(0,str(APP/"scripts"))
from gi.repository import Gio, GLib
from presenter_mode_proof import return_gm_after_play
HOST=Path(os.environ.get("CAMPAIGN_HOST_BIN",os.environ.get("CAMPAIGN_HOST",APP.parent.parent/"target/debug/campaign"))).resolve()
NATIVE=Path(os.environ.get("CAMPAIGN_NATIVE_BIN",APP/"target/debug/campaign-native")).resolve()
OUT=Path(sys.argv[1]).resolve() if len(sys.argv)==2 else Path(tempfile.mkdtemp(prefix="native-heartbeat-workspace-"))
OUT.mkdir(parents=True,exist_ok=True)
PACKAGE=Path(tempfile.mkdtemp(prefix="synthetic-",dir=OUT))/"synthetic.campaign"
WIRE=OUT/"wire.jsonl"
READY=PACKAGE.parent/"heartbeat-ready.json"
ARM=PACKAGE.parent/"arm-heartbeat"
RELEASE=PACKAGE.parent/"release-heartbeat-ack"
HASHES={"host":hashlib.sha256(HOST.read_bytes()).hexdigest(),"native":hashlib.sha256(NATIVE.read_bytes()).hexdigest()}

PRIVATE=["PRIVATE_COMPARISON_CAMPAIGN","PRIVATE_LOCATION_NOTE","PRIVATE_LOCATION_SECRET","PRIVATE_DUPLICATE_HIDDEN","PRIVATE_THREAD_NOTE"]
PUBLIC="Same guide"
def note(s):return [{"type":"p","children":[{"text":s,"bold":True}]}]
def seed():
    with subprocess.Popen([HOST,"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True) as p:
        rev=serial=0
        def call(method,**params):
            nonlocal rev,serial
            serial+=1;p.stdin.write(json.dumps(dict(jsonrpc="2.0",id=serial,method=method,params=params))+"\n");p.stdin.flush()
            row=json.loads(p.stdout.readline());assert row["id"]==serial and "result" in row,row
            r=row["result"];rev=r.get("revision",rev) if isinstance(r,dict) else rev;return r
        def edit(method,**params):return call(method,expectedRevision=rev,**params)
        cid=edit("campaign.new",name=PRIVATE[0])["campaign"]["id"]
        npc=edit("npc.create",name=PUBLIC)["npc"]
        location=edit("location.create",name="Same harbor")["location"]
        location["gmNotes"]=PRIVATE[1]
        location["gmReference"]["secrets"]=PRIVATE[2]
        location=edit("location.update",location=location)["location"]
        dup=edit("location.create",name="Same harbor")["location"]
        dup["gmNotes"]=PRIVATE[3]
        dup=edit("location.update",location=dup)["location"]
        thread=edit("thread.create",title="Market mystery")["thread"]
        thread["currentSituation"]=note(PRIVATE[4])
        thread=edit("thread.update",thread=thread)["thread"]
        session=edit("session.create",title="Market day",date="2026-12-05")["session"]
        edit("campaign.save",path=str(PACKAGE))
        ws=call("workspace.status")
        def act(action):
            nonlocal ws
            ws=call("workspace.apply",campaignId=cid,expectedWorkspaceRevision=ws["workspaceRevision"],action=action);return ws
        def open_(kind,id,pane=None):
            act(dict(kind="open",destination=dict(kind="record",recordKind=kind,recordId=id),paneId=pane))
            pane=ws["state"]["working"]["focusedPane"]
            def find(n):
                if n["kind"]=="pane": return n if n["id"]==pane else None
                return find(n["first"]) or find(n["second"])
            return pane,find(ws["state"]["working"]["tree"])["activeTab"]
        np,nt=open_("npc",npc["id"])
        _,st=open_("session",session["id"],np)
        act(dict(kind="split",tabId=st,targetPaneId=np,axis="horizontal",side="after"))
        sp=ws["state"]["working"]["focusedPane"]
        act(dict(kind="focus",tabId=st));act(dict(kind="saveLayout"))
        presenter=call("presentation.status")
        staged=call("presentation.stage",campaignId=cid,expectedPresentationRevision=presenter["presentationRevision"],selection=dict(kind="npc",npcId=npc["id"]))
        assert staged["status"]=="stopped" and staged["next"]["name"]==PUBLIC
        baseline=call("campaign.inspect")["campaign"];history=call("history.status")["history"]
        p.stdin.close();assert p.wait(timeout=8)==0
        return cid,npc,location,dup,thread,baseline,history,ws,(np,nt,sp,st)
CID,NPC,LOCATION,DUP,THREAD,BASELINE,HISTORY,BASELINE_WS,IDS=seed()
NP,NT,SP,ST=IDS
# Campaign edit history is host-local; compare independent fresh-open baseline.
initial_requests=[("campaign.open",dict(path=str(PACKAGE),expectedRevision=0)),("history.status",{})]
HISTORY=json.loads(subprocess.check_output([HOST,"run"],input="".join(json.dumps(dict(method=m,params=p))+"\n" for m,p in initial_requests),text=True).splitlines()[-1])["result"]["history"]
RELEASE=PACKAGE.parent/"release-heartbeat-ack"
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
    with tempfile.TemporaryDirectory(prefix="campaign-heartbeat-a11y-") as private:
        root=Path(private)
        for name in ("runtime","cache","config","data"):(root/name).mkdir(mode=0o700)
        env=dict(os.environ,XDG_RUNTIME_DIR=str(root/"runtime"),XDG_CACHE_HOME=str(root/"cache"),
                 XDG_CONFIG_HOME=str(root/"config"),XDG_DATA_HOME=str(root/"data"),GSETTINGS_BACKEND="memory",NO_AT_BRIDGE="0")
        for name in ("DISPLAY","WAYLAND_DISPLAY","WAYLAND_SOCKET","XAUTHORITY","AT_SPI_BUS_ADDRESS",
                     "DBUS_SESSION_BUS_ADDRESS","DBUS_STARTER_ADDRESS","DBUS_STARTER_BUS_ADDRESS",
                     "CAMPAIGN_DEVELOPMENT_FIXTURE_PATH"):
            env.pop(name,None)
        xvfb=os.environ.get("CAMPAIGN_XVFB","Xvfb");xdotool=os.environ.get("CAMPAIGN_XDOTOOL","xdotool")
        wm=os.environ.get("CAMPAIGN_X11_WM","xfwm4")
        def xdo(*args,required=True): return run(env,xdotool,*args,required=required)
        def window(title): return next(iter(xdo("search","--onlyvisible","--name",f"^{title}$",required=False).splitlines()),None)
        def capture(wid,name): run(env,"import","-window",wid,str(OUT/(name+".png")))
        def focused_window():
            value=xdo("getwindowfocus").strip()
            try:return int(value,0)
            except ValueError:return int(value,10)
        try:
            xv=launch(env,[xvfb,"-displayfd","1","-screen","0","2500x1640x24","-nolisten","tcp","-ac"],stdout=subprocess.PIPE,stderr=open_log("xvfb.log"),text=True)
            display=startup_line(xv);assert display.isdigit()
            env["DISPLAY"]=":"+display
            bus=launch(env,["dbus-daemon","--session","--nofork","--print-address=1"],stdout=subprocess.PIPE,stderr=open_log("dbus.log"),text=True)
            env["DBUS_SESSION_BUS_ADDRESS"]=startup_line(bus)
            session=connect(env["DBUS_SESSION_BUS_ADDRESS"]);bus_ref=("org.a11y.Bus","/org/a11y/bus")
            set_property(session,bus_ref,"org.a11y.Status","IsEnabled",GLib.Variant("b",True))
            env["AT_SPI_BUS_ADDRESS"]=call(session,bus_ref,"org.a11y.Bus","GetAddress")[0]
            access=connect(env["AT_SPI_BUS_ADDRESS"]);children(access,REGISTRY)
            launch(env,[wm,"--compositor=off","--replace"],stdout=open_log("wm.log"),stderr=subprocess.STDOUT)
            wait(lambda:"# 0x" in run(env,"xprop","-root","_NET_SUPPORTING_WM_CHECK",required=False))
            env.update(CAMPAIGN_HOST=str(Path(__file__).resolve()),CAMPAIGN_REAL_HOST=str(HOST),
                       CAMPAIGN_HEARTBEAT_PROXY="1",CAMPAIGN_HEARTBEAT_WIRE=str(WIRE),
                       CAMPAIGN_HEARTBEAT_READY=str(READY),CAMPAIGN_HEARTBEAT_RELEASE=str(RELEASE),CAMPAIGN_HEARTBEAT_ARM=str(ARM))
            native=launch(env,[NATIVE,str(PACKAGE)],stdout=open_log("native.log"),stderr=subprocess.STDOUT)
            gm_wid=wait(lambda:window("Campaign Manager"));xdo("windowsize",gm_wid,1600,1500);xdo("windowmove",gm_wid,10,10);xdo("windowactivate","--sync",gm_wid)
            def registered():
                for ref in children(access,REGISTRY):
                    pid=call(access,(DBUS_NAME,DBUS_PATH),DBUS_NAME,"GetConnectionUnixProcessID",GLib.Variant("(s)",(ref[0],)))[0]
                    if pid==native.pid:return ref
                return None
            app_ref=wait(registered);gm_ref=wait(lambda:native_windows(access,app_ref).get("Campaign Manager"))
            def rows():return wait(lambda:walk(access,gm_ref))
            def keyed(key):return pick(walk(access,gm_ref),key)
            def exists(key):return any(r["id"]==key for r in rows())
            def enabled(key):return exists(key) and ENABLED in keyed(key)["states"]
            def wire():return [json.loads(x) for x in WIRE.read_text().splitlines() if x.endswith("}")]
            def sent_rows():return [r for r in wire() if r["phase"]=="sent"]
            def sent(method):return [r for r in sent_rows() if r["method"]==method]
            def ack(method):return [r for r in wire() if r["phase"]=="ack" and r["method"]==method]
            def click(key):
                row=wait(lambda:r if (r:=keyed(key)) and ENABLED in r["states"] else None)
                do_click(access,row);return row
            def closed_pairs():
                current=wire()
                if len(current)%2:return False
                return all(a["phase"]=="sent" and b["phase"]=="ack" and a["id"]==b["id"]
                           and a["method"]==b["method"] and b["ok"] for a,b in zip(current[::2],current[1::2],strict=True))
            def optional_key(rows,key):
                found=[r for r in rows if r["id"]==key]
                assert len(found)<=1,(key,found)
                return found[0] if found else None
            def attempt_disabled(row,key):
                if row is None:return {"id":key,"attempted":False,"reason":"not exposed while blocked"}
                actions=row.get("actions",[])
                if "click" not in actions:return {"id":row["id"],"attempted":False,"reason":"no click action"}
                idx=actions.index("click")
                try:
                    result=call(access,tuple(row["ref"]),ACTION,"DoAction",GLib.Variant("(i)",(idx,)))[0]
                    return {"id":row["id"],"attempted":True,"returned":bool(result)}
                except GLib.Error as error:
                    return {"id":row["id"],"attempted":True,"returned":False,"error":str(error)}
            def held_capture(name):
                xdo("windowraise",player_wid);xdo("windowactivate","--sync",player_wid)
                wait(lambda:pick(walk(access,player_ref),"public-name")["name"]==PUBLIC)
                time.sleep(.15);capture(player_wid,name);xdo("windowactivate","--sync",gm_wid)
            # Open fresh fixture; start and pause exactly one synthetic presentation.
            wait(lambda:enabled("open-campaign"));click("open-campaign")
            wait(lambda:len(ack("campaign.open"))==1)
            wait(lambda:exists("session-capture-text") and len(ack("session.get"))>=1,seconds=15)
            assert not sent("presentation.stage"),"fixture pre-staged the public NPC before reopen"
            click("play");wait(lambda:len(ack("presentation.play"))==1)
            player_wid=wait(lambda:window("Player preview"));player_ref=wait(lambda:native_windows(access,app_ref).get("Player preview"))
            xdo("windowmove",player_wid,1720,30);xdo("windowactivate","--sync",gm_wid);return_gm_after_play(access,gm_ref)
            click("pause");wait(lambda:len(ack("presentation.pause"))==1);held_capture("held-before")
            # Focus the local Session field before waiting for the checkpoint;
            # heartbeat submission/adoption must not steal that focus.
            field_before=pick(rows(),"session-capture-text")
            assert EDITABLE in field_before["states"] and ENABLED in field_before["states"],field_before
            heartbeat_sends_before_focus=len(sent("presentation.heartbeat"))
            # The unfocused Rune input exposes its Component but no Text
            # interface. A single real screen pointer click focuses it.
            xdo("windowactivate","--sync",gm_wid)
            field_before=wait(lambda:r if (r:=keyed("session-capture-text")) and EDITABLE in r["states"] and ENABLED in r["states"] else None)
            origin=call(access,tuple(field_before["ref"]),COMPONENT,"GetExtents",GLib.Variant("(u)",(0,)))[0]
            ex,ey,ew,eh=origin
            assert ew>0 and eh>0 and 0<=ex<2500 and 0<=ey<1640 and ex+ew<=2500 and ey+eh<=1640,origin
            xdo("mousemove","--sync",ex+ew//2,ey+eh//2)
            assert tuple(keyed("session-capture-text")["ref"])==tuple(field_before["ref"])
            xdo("click","1")
            def focused_capture():
                snapshot=rows()
                row=pick(snapshot,"session-capture-text")
                if FOCUSED not in row["states"] or EDITABLE not in row["states"]: return None
                if TEXT in row["interfaces"] and row.get("text")!="": return None
                if not any(r.get("name")=="0 / 65536 UTF-8 bytes" for r in snapshot): return None
                return row
            field_before=wait(focused_capture)
            wait(closed_pairs)
            base_heartbeats=len(ack("presentation.heartbeat"))
            ARM.write_text("hold next genuine heartbeat response\n")
            # Wait until the real host has generated a valid ACK, while the proxy
            # withholds that response from the native worker.
            wait(lambda:READY.exists(),seconds=15)
            held_response=json.loads(READY.read_text());assert "result" in held_response and "error" not in held_response,held_response
            hr=held_response["result"]
            pause_result=ack("presentation.pause")[-1]["result"]
            assert hr["campaignId"]==CID and hr["presentationRevision"]==pause_result["presentationRevision"]
            assert isinstance(hr["elapsedMs"],int) and hr["elapsedMs"]>=0
            assert len(sent("presentation.heartbeat"))==base_heartbeats+1 and len(ack("presentation.heartbeat"))==base_heartbeats
            assert not sent("workspace.apply")
            held_sends=[(r["id"],r["method"],r["params"]) for r in sent_rows()]
            def assert_held_wire_unchanged():
                assert [(r["id"],r["method"],r["params"]) for r in sent_rows()]==held_sends
            assert_held_wire_unchanged()
            tree=rows();assert FOCUSED in pick(tree,"session-capture-text")["states"],"heartbeat stole local editor focus"
            (OUT/"heartbeat-held-tree.json").write_text(json.dumps(tree,indent=2,ensure_ascii=False)+"\n")
            capture(gm_wid,"heartbeat-held-gm")
            focus_id=f"focus-pane-{NP}";tab_id=f"t-tab-{NT}";close_id=f"close-tab-{NT}";source_id=f"t-tab-{ST}"
            focus=optional_key(tree,focus_id);tab=optional_key(tree,tab_id);close=optional_key(tree,close_id)
            source=optional_key(tree,source_id)
            assert source is None or FRAME in source["states"],source
            assert pick(tree,f"pane-{SP}-focus-state")["name"]=="Focused pane"
            assert tab is None or FRAME not in tab["states"],tab
            assert focus is None or (focus["role"] in (BUTTON,37,62) and ENABLED not in focus["states"]),focus
            assert tab is None or ENABLED not in tab["states"],tab
            assert close is None or ENABLED not in close["states"],close
            assert focus is not None or tab is not None, "both direct Focus affordances vanished unexpectedly"
            # Exercise the disabled AT-SPI actions once: neither may reach the
            # serialized host worker, and current selection must remain intact.
            disabled_attempts=[attempt_disabled(focus,focus_id),attempt_disabled(tab,tab_id),attempt_disabled(close,close_id)]
            def control_summary(row,key):
                return {"id":key,"exposed":row is not None,"states":row.get("states",[]) if row else [],"actions":row.get("actions",[]) if row else []}
            time.sleep(.25)
            assert_held_wire_unchanged()
            assert not sent("workspace.apply") and len(sent("presentation.pause"))==1
            after_attempts=rows();source_after=optional_key(after_attempts,source_id)
            assert source_after is None or FRAME in source_after["states"]
            assert pick(after_attempts,f"pane-{SP}-focus-state")["name"]=="Focused pane"
            assert FOCUSED in pick(after_attempts,"session-capture-text")["states"]
            # During the very same deliberately held heartbeat, prove a
            # separate ordinary workspace-local input can take exact focus
            # and accept one literal. This is local TextEdit input only: no
            # Save As button or workspace RPC is dispatched.
            layout_literal="PRIVATE_HEARTBEAT_LAYOUT_NAME_DRAFT"
            assert not sent("workspace.apply")
            xdo("windowactivate","--sync",gm_wid)
            wait(lambda:focused_window()==int(gm_wid,0),seconds=3)
            def exact_empty_layout_name():
                # Avoid nested default waits while the proxy's fixed hold
                # deadline is running; the outer wait retries only reads.
                snapshot=walk(access,gm_ref)
                row=pick(snapshot,"layout-name")
                interfaces=set(row["interfaces"])
                text_interfaces={TEXT,EDITABLE_TEXT}&interfaces
                if (row["name"]!="Layout name" or row["role"]!=TEXT_ENTRY
                        or EDITABLE not in row["states"]):
                    return None
                if text_interfaces:
                    if text_interfaces!={TEXT,EDITABLE_TEXT} or row.get("text")!="":
                        return None
                elif row.get("text") not in (None,""):
                    return None
                return row
            layout_field=wait(exact_empty_layout_name,seconds=3)
            assert COMPONENT in layout_field["interfaces"],layout_field
            layout_rect=call(access,tuple(layout_field["ref"]),COMPONENT,"GetExtents",
                             GLib.Variant("(u)",(0,)))[0]
            lx,ly,lw,lh=layout_rect
            assert lw>0 and lh>0 and 0<=lx<2500 and 0<=ly<1640 and lx+lw<=2500 and ly+lh<=1640,layout_rect
            xdo("mousemove","--sync",lx+lw//2,ly+lh//2)
            assert tuple(keyed("layout-name")["ref"])==tuple(layout_field["ref"])
            xdo("click","1")
            def focused_empty_layout_name():
                row=keyed("layout-name")
                interfaces=set(row["interfaces"])
                text_interfaces={TEXT,EDITABLE_TEXT}&interfaces
                if (row["name"]!="Layout name" or row["role"]!=TEXT_ENTRY
                        or EDITABLE not in row["states"] or FOCUSED not in row["states"]
                        or focused_window()!=int(gm_wid,0)):
                    return None
                if text_interfaces:
                    if text_interfaces!={TEXT,EDITABLE_TEXT} or row.get("text")!="":
                        return None
                elif row.get("text") not in (None,""):
                    return None
                return row
            layout_field=wait(focused_empty_layout_name,seconds=3)
            assert_held_wire_unchanged()
            xdo("type","--clearmodifiers","--delay","35",layout_literal)
            def exact_typed_layout_name():
                row=keyed("layout-name")
                return row if (row["name"]=="Layout name" and row["role"]==TEXT_ENTRY
                    and EDITABLE in row["states"] and FOCUSED in row["states"]
                    and {TEXT,EDITABLE_TEXT}.issubset(row["interfaces"])
                    and row.get("text")==layout_literal
                    and focused_window()==int(gm_wid,0)) else None
            typed_layout=wait(exact_typed_layout_name,seconds=4)
            assert_held_wire_unchanged()
            assert not sent("workspace.apply") and len(sent("presentation.heartbeat"))==base_heartbeats+1 and len(ack("presentation.heartbeat"))==base_heartbeats
            (OUT/"heartbeat-held-layout-name.json").write_text(json.dumps({
                "id":"layout-name","name":typed_layout["name"],"role":typed_layout["role"],
                "text":typed_layout["text"],"states":typed_layout["states"],
                "interfaces":typed_layout["interfaces"],"xFocusedWindow":focused_window(),
                "gmWindow":int(gm_wid,0),"heartbeatStillHeld":True,
                "workspaceApplySent":len(sent("workspace.apply"))},indent=2)+"\n")
            # Return focus to the original Session Places field before its
            # pre-existing literal-input journey continues unchanged.
            xdo("windowactivate","--sync",gm_wid)
            session_field=keyed("session-capture-text")
            session_interfaces=set(session_field["interfaces"])
            session_text_interfaces={TEXT,EDITABLE_TEXT}&session_interfaces
            assert (not session_text_interfaces and session_field.get("text") in (None,"")
                    or session_text_interfaces=={TEXT,EDITABLE_TEXT}
                    and session_field.get("text")==""),session_field
            sx,sy,sw,sh=call(access,tuple(session_field["ref"]),COMPONENT,"GetExtents",
                             GLib.Variant("(u)",(0,)))[0]
            assert sw>0 and sh>0, (sx,sy,sw,sh)
            xdo("mousemove","--sync",sx+sw//2,sy+sh//2)
            assert tuple(keyed("session-capture-text")["ref"])==tuple(session_field["ref"])
            xdo("click","1")
            wait(lambda:FOCUSED in keyed("session-capture-text")["states"]
                 and focused_window()==int(gm_wid,0),seconds=3)
            assert_held_wire_unchanged()
            # Confirm editable text remains mounted/focused and accepts actual X11 text.
            field=keyed("session-capture-text")
            assert EDITABLE in field["states"] and FOCUSED in field["states"]
            # Empty controls may expose Text only after literal input.
            xdo("type","--clearmodifiers","--delay","30","PRIVATE_HEARTBEAT_LOCAL_DRAFT")
            wait(lambda:keyed("session-capture-text").get("text")=="PRIVATE_HEARTBEAT_LOCAL_DRAFT")
            assert FOCUSED in keyed("session-capture-text")["states"]
            assert_held_wire_unchanged()
            assert not sent("workspace.apply") and len(sent("presentation.heartbeat"))==base_heartbeats+1 and len(ack("presentation.heartbeat"))==base_heartbeats
            (OUT/"heartbeat-held-admission.json").write_text(json.dumps({
                "hostGeneratedSuccessHeld":True,"heartbeatResponse":held_response,
                "focusControl":control_summary(focus,focus_id),
                "tabControl":control_summary(tab,tab_id),
                "closeControl":control_summary(close,close_id),"selectedSource":source_id,
                "disabledAttempts":disabled_attempts,"localField":{"id":"session-capture-text","text":"PRIVATE_HEARTBEAT_LOCAL_DRAFT","focused":True,
                    "heartbeatSentBeforeFocus":heartbeat_sends_before_focus},
                "workspaceApplySentWhileHeld":len(sent("workspace.apply"))},indent=2)+"\n")
            # Release the actual successful response exactly once.
            RELEASE.write_text("release genuine heartbeat ACK\n")
            wait(lambda:len(ack("presentation.heartbeat"))>=base_heartbeats+1 and closed_pairs(),seconds=15)
            elapsed=hr["elapsedMs"]
            wait(lambda:keyed("presenter-elapsed")["name"]==f"Checkpoint elapsed: {elapsed//1000} s")
            wait(lambda:enabled(focus_id),seconds=8)
            first=keyed(focus_id);time.sleep(.15);second=keyed(focus_id)
            assert first["ref"]==second["ref"] and first.get("actions")==second.get("actions")
            assert ENABLED in second["states"] and second.get("actions",[]).count("click")==1
            released_tab=optional_key(rows(),tab_id)
            assert released_tab is not None and ENABLED in released_tab["states"],released_tab
            # One target click after the ACK opens the exact dirty-draft decision.
            do_click(access,second)
            wait(lambda:all(enabled(k) for k in ("draft-nav-save","draft-nav-discard","draft-nav-cancel")),seconds=8)
            prompt=rows();prompt_ids=[pick(prompt,k) for k in ("draft-nav-save","draft-nav-discard","draft-nav-cancel")]
            assert not sent("workspace.apply"),"dirty navigation prompt must precede host mutation"
            assert keyed("session-capture-text").get("text")=="PRIVATE_HEARTBEAT_LOCAL_DRAFT"
            # Explicitly discard this local-only capture and continue once.
            # Natural elapsed heartbeats remain active during the modal.
            # A previously enabled AT-SPI row can race a later busy heartbeat;
            # a successful DoAction transport response alone does not prove
            # that its guarded semantic handler was admitted. Anchor fresh
            # exact admission to a newly observed natural successful ACK, and
            # send ONE physical pointer click on the actual Discard control.
            # Repeated checks below are read-only; never retry a semantic click.
            xdo("windowactivate","--sync",gm_wid)
            assert focused_window()==int(gm_wid,0)
            admitted=None
            observed=len(ack("presentation.heartbeat"))
            prior_nonheartbeat=[r for r in wire() if r["method"]!="presentation.heartbeat"]
            admission_deadline=time.monotonic()+25
            while admitted is None and time.monotonic()<admission_deadline:
                current_acks=ack("presentation.heartbeat")
                if len(current_acks)<=observed or not closed_pairs():
                    time.sleep(.05);continue
                observed=len(current_acks)
                anchor=current_acks[-1]
                assert anchor["ok"] and anchor["result"]["campaignId"]==CID
                assert anchor["result"]["presentationRevision"]==hr["presentationRevision"]
                assert [r for r in wire() if r["method"]!="presentation.heartbeat"]==prior_nonheartbeat
                start_admission=time.monotonic()
                # Source cadence is five seconds after native adoption. Allow
                # at most 2.5s from observing this ACK; if tree/geometry reads
                # consume that budget, wait for another natural checkpoint.
                while time.monotonic()-start_admission<2.5 and time.monotonic()<admission_deadline:
                    try:
                        current=walk(access,gm_ref)
                        controls=[pick(current,k) for k in ("draft-nav-save","draft-nav-discard","draft-nav-cancel")]
                        assert [r["name"] for r in controls]==["Save and continue","Discard and continue","Cancel"],controls
                        assert pick(current,f"pane-{SP}-focus-state")["name"]=="Focused pane"
                        assert pick(current,"session-capture-text").get("text")=="PRIVATE_HEARTBEAT_LOCAL_DRAFT"
                        assert pick(current,"layout-name").get("text")==layout_literal
                        if not all(ENABLED in r["states"] and r.get("actions",[]).count("click")==1 for r in controls):
                            time.sleep(.05);continue
                        target=controls[1];ref=tuple(target["ref"])
                        assert target["role"]==BUTTON and COMPONENT in target["interfaces"],target
                        rect=call(access,ref,COMPONENT,"GetExtents",GLib.Variant("(u)",(0,)))[0]
                        dx,dy,dw,dh=rect
                        assert dw>0 and dh>0 and 0<=dx<2500 and 0<=dy<1640 and dx+dw<=2500 and dy+dh<=1640,rect
                        centre=(dx+dw//2,dy+dh//2)
                        xdo("mousemove","--sync",*centre)
                        fresh=node(access,ref)
                        fresh_rect=call(access,ref,COMPONENT,"GetExtents",GLib.Variant("(u)",(0,)))[0]
                        if (fresh["id"]!="draft-nav-discard" or fresh["name"]!="Discard and continue"
                                or fresh["role"]!=BUTTON or ENABLED not in fresh["states"]
                                or fresh.get("actions",[]).count("click")!=1 or fresh_rect!=rect
                                or focused_window()!=int(gm_wid,0)):
                            time.sleep(.05);continue
                    except GLib.Error as error:
                        # Only transient dangling AT-SPI object reads can be
                        # retried. Semantic assertions are not swallowed.
                        if "org.freedesktop.DBus.Error.UnknownObject" not in str(error):raise
                        time.sleep(.05);continue
                    if (time.monotonic()-start_admission>=2.5 or not closed_pairs()
                            or len(sent("presentation.heartbeat"))!=observed
                            or len(ack("presentation.heartbeat"))!=observed):
                        break
                    assert [r for r in wire() if r["method"]!="presentation.heartbeat"]==prior_nonheartbeat
                    assert not sent("workspace.apply")
                    admitted=dict(heartbeatAckId=anchor["id"],heartbeatAckCount=observed,
                                  admissionSeconds=time.monotonic()-start_admission,
                                  exactControl=fresh,rect=list(rect),centre=list(centre),
                                  gmWindow=int(gm_wid,0),xFocusedWindow=focused_window(),
                                  semanticClicks=1)
                    break
            assert admitted is not None,"no bounded fresh Discard admission after natural heartbeat ACK"
            (OUT/"discard-admission.json").write_text(json.dumps(admitted,indent=2)+"\n")
            xdo("click","1")
            expected={"kind":"focus","tabId":NT}
            wait(lambda:len(sent("workspace.apply"))==1 and len(ack("workspace.apply"))==1,seconds=15)
            wait(lambda:not exists("draft-navigation-confirmation"),seconds=8)
            action_row=sent("workspace.apply")[0]
            assert action_row["params"]["action"]==expected,action_row
            assert closed_pairs()
            action_ack=ack("workspace.apply")[0]
            assert action_ack["id"]==action_row["id"] and action_ack["ok"]
            ws=action_ack["result"]
            def active_tab(workspace,pane_id):
                def find(n):
                    if n["kind"]=="pane":return n if n["id"]==pane_id else None
                    return find(n["first"]) or find(n["second"])
                return find(workspace["state"]["working"]["tree"])["activeTab"]
            assert ws["state"]["working"]["focusedPane"]==NP and active_tab(ws,NP)==NT
            held_capture("held-after")
            diff=subprocess.run(["compare","-metric","AE",str(OUT/"held-before.png"),str(OUT/"held-after.png"),"null:"],env=env,text=True,capture_output=True)
            assert diff.returncode==0,(diff.stdout,diff.stderr)
            public=snapshot(access,player_ref,"held-player-tree")
            assert all(c not in json.dumps(public) for c in [layout_literal,"PRIVATE_HEARTBEAT_LOCAL_DRAFT",CID,LOCATION["id"],DUP["id"],THREAD["id"],str(PACKAGE)])
            # No automatic click retry: after the one accepted focus intent,
            # focus is now already in NP and no second workspace.apply exists.
            assert len(sent("workspace.apply"))==1 and sent("workspace.apply")[0]["params"]["action"]==expected
            click("stop");wait(lambda:len(ack("presentation.stop"))==1 and not window("Player preview"));wait(lambda:enabled("open-campaign"))
            assert closed_pairs() and all(r["ok"] for r in ack("presentation.heartbeat")+ack("workspace.apply")+ack("presentation.stop"))
            # Preserve the live UI evidence and complete request/response wire.
            (OUT/"wire-final.json").write_text(json.dumps(wire(),indent=2,ensure_ascii=False)+"\n")
            (OUT/"report.json").write_text(json.dumps({
                "hashes":HASHES,"heldPixelAE":0,"heartbeatHeldSuccess":hr,
                "disabledActionAttempts":disabled_attempts,"workspaceActions":[r["params"]["action"] for r in sent("workspace.apply")],
                "workspaceApplyCount":len(sent("workspace.apply")),"closedWirePairs":len(wire())//2,
                "heartbeatSentCount":len(sent("presentation.heartbeat")),"heartbeatAckCount":len(ack("presentation.heartbeat"))},indent=2)+"\n")
        except BaseException as error:
            (OUT/"failure.txt").write_text(repr(error)+"\n")
            try:
                (OUT/"failure-tree.json").write_text(json.dumps(rows(),indent=2,ensure_ascii=False)+"\n")
                capture(gm_wid,"failure-gm")
            except Exception:
                pass
            raise
        finally:
            RELEASE.touch(exist_ok=True)
            for p in reversed(PROCESSES):
                if p.poll() is None:p.terminate()
            for p in reversed(PROCESSES):
                try:p.wait(timeout=8)
                except subprocess.TimeoutExpired:p.kill();p.wait()
            for f in LOGS:f.close()
    return

proof()
# Read raw accepted campaign/history from a fresh host process after the exact
# one Focus workspace mutation and explicit presentation Stop.
requests=[("campaign.open",dict(path=str(PACKAGE),expectedRevision=0)),("workspace.status",{}),("presentation.status",{}),("presentation.live",{}),("history.status",{})]
rr=[json.loads(l)["result"] for l in subprocess.check_output([HOST,"run"],input="".join(json.dumps(dict(method=m,params=p))+"\n" for m,p in requests),text=True).splitlines()]
assert rr[0]["campaign"]==BASELINE and rr[4]["history"]==HISTORY
assert rr[2]["status"]=="stopped" and rr[3] is None
rows=[json.loads(x) for x in WIRE.read_text().splitlines()]
pairs=list(zip(rows[::2],rows[1::2],strict=True))
assert all(a["phase"]=="sent" and b["phase"]=="ack" and a["id"]==b["id"] and a["method"]==b["method"] and b["ok"] for a,b in pairs)
methods=[r["method"] for r in rows if r["phase"]=="sent"]
description=json.loads(subprocess.check_output([HOST,"run"],input=json.dumps({"method":"system.describe","params":{}})+"\n",text=True)) ["result"]
allowed={"campaign.open","workspace.apply","presentation.stage","presentation.play","presentation.pause","presentation.stop","presentation.heartbeat","recovery.autoCheckpoint"}
assert set(methods)<=set(description["queries"])|allowed,set(methods)-set(description["queries"])-allowed
assert methods.count("campaign.open")==1 and methods.count("workspace.apply")==1
assert methods.count("presentation.stage")==0
assert all(methods.count(m)==1 for m in ("presentation.play","presentation.pause","presentation.stop"))
assert not any(m in methods for m in ("npc.update","session.update","location.update","thread.update","campaign.save"))
last_workspace=next(r["result"] for r in reversed(rows) if r["phase"]=="ack" and r["method"]=="workspace.apply")
assert rr[1]["state"]==last_workspace["state"]
report=json.loads((OUT/"report.json").read_text());report.update({"freshRawCampaignAndHistory":"exact","freshWorkspaceReadback":"exact"})
(OUT/"report.json").write_text(json.dumps(report,indent=2)+"\n")
print("Exact heartbeat workspace control admission PASS",OUT)
