#!/usr/bin/python3
"""Actual private Linux X11 proof of additional immutable GM dossier and thread comparisons.

Only a fresh synthetic campaign, never the user's desktop or package.
Requires system python3 with Gio/GLib (python3-gi), Xvfb, xfwm4,
xdotool, xprop, and ImageMagick import. No screen reader is required.
"""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import select
import sys
import tempfile
import time

# Owned synthetic host relay: log exact request identities and response envelopes.
if os.environ.get("CAMPAIGN_COMPARISON_PROXY"):
    host=os.environ["CAMPAIGN_REAL_HOST"]
    child=subprocess.Popen([host,"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
    delayed=False
    focus_session=False
    seen_ids=set()
    try:
        with open(os.environ["CAMPAIGN_COMPARISON_WIRE"],"w",buffering=1) as log:
            for line in sys.stdin:
                req=json.loads(line);request_id=req.get("id")
                assert request_id is not None and request_id not in seen_ids,("duplicate or absent request ID",request_id)
                seen_ids.add(request_id)
                log.write(json.dumps({"id":request_id,"method":req["method"],"phase":"sent","params":req["params"],"monotonic":time.monotonic()})+"\n")
                if req["method"]=="workspace.apply" and req["params"]["action"]=={"kind":"focus","tabId":int(os.environ["CAMPAIGN_COMPARISON_SESSION_TAB"])}:
                    focus_session=True
                if focus_session and not delayed and req["method"]=="location.get" and req["params"]["locationId"]==os.environ["CAMPAIGN_COMPARISON_LOCATION"]:
                    delayed=True
                    release=Path(os.environ["CAMPAIGN_COMPARISON_RELEASE"])
                    deadline=time.monotonic()+20
                    while not release.exists() and time.monotonic()<deadline: time.sleep(.02)
                child.stdin.write(line);child.stdin.flush();response=child.stdout.readline()
                if not response:break
                row=json.loads(response)
                assert row.get("id")==request_id,("wire response mismatch",request_id,row.get("id"))
                log.write(json.dumps({"id":row["id"],"method":req["method"],"phase":"ack","ok":"result" in row and "error" not in row,"result":row.get("result"),"error":row.get("error"),"monotonic":time.monotonic()})+"\n")
                sys.stdout.write(response);sys.stdout.flush()
    finally:
        child.stdin.close()
        try:child.wait(timeout=8)
        except subprocess.TimeoutExpired:child.kill();child.wait()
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
        lp,dt=open_("location",dup["id"],np)
        act(dict(kind="split",tabId=dt,targetPaneId=np,axis="horizontal",side="after"));lp=ws["state"]["working"]["focusedPane"]
        _,lt=open_("location",location["id"],lp)
        _,tt=open_("thread",thread["id"],np)
        act(dict(kind="split",tabId=tt,targetPaneId=np,axis="vertical",side="after"));tp=ws["state"]["working"]["focusedPane"]
        _,st=open_("session",session["id"],np)
        act(dict(kind="split",tabId=st,targetPaneId=lp,axis="vertical",side="after"));sp=ws["state"]["working"]["focusedPane"]
        act(dict(kind="focus",tabId=nt));act(dict(kind="saveLayout"))
        baseline=call("campaign.inspect")["campaign"];history=call("history.status")["history"]
        p.stdin.close();assert p.wait(timeout=8)==0
        return cid,npc,location,dup,thread,baseline,history,ws,(np,nt,lp,lt,dt,tp,tt,sp,st)
CID,NPC,LOCATION,DUP,THREAD,BASELINE,HISTORY,BASELINE_WS,IDS=seed()
NP,NT,LP,LT,DT,TP,TT,SP,ST=IDS
# Campaign edit history is host-local; compare independent fresh-open baseline.
initial_requests=[("campaign.open",dict(path=str(PACKAGE),expectedRevision=0)),("history.status",{})]
HISTORY=json.loads(subprocess.check_output([HOST,"run"],input="".join(json.dumps(dict(method=m,params=p))+"\n" for m,p in initial_requests),text=True).splitlines()[-1])["result"]["history"]
RELEASE=PACKAGE.parent/"release-comparison-read"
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
                       CAMPAIGN_COMPARISON_PROXY="1", CAMPAIGN_COMPARISON_WIRE=str(WIRE),
                       CAMPAIGN_COMPARISON_LOCATION=LOCATION["id"],CAMPAIGN_COMPARISON_SESSION_TAB=str(ST),
                       CAMPAIGN_COMPARISON_RELEASE=str(RELEASE))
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
            def exists(key): return any(r["id"]==key for r in rows())
            def enabled(key): return exists(key) and ENABLED in keyed(key)["states"]
            def wire():return [json.loads(x) for x in WIRE.read_text().splitlines() if x.endswith("}")]
            def actions(): return [r["params"]["action"] for r in wire() if r["phase"]=="sent" and r["method"]=="workspace.apply"]

            def closed_wire():
                # Unlike the tolerant count helper, admission refuses a partial
                # final line, any outstanding RPC, ID reuse/mismatch or error.
                raw=WIRE.read_text() if WIRE.exists() else ""
                if raw and not raw.endswith("\n"): return None
                current=[json.loads(line) for line in raw.splitlines()]
                if len(current)%2: return None
                ids=set()
                for sent,ack in zip(current[::2],current[1::2],strict=True):
                    rid=sent.get("id")
                    if (sent.get("phase")!="sent" or ack.get("phase")!="ack"
                            or rid is None or rid in ids or ack.get("id")!=rid
                            or sent.get("method")!=ack.get("method") or ack.get("ok") is not True
                            or ack.get("error") is not None): return None
                    ids.add(rid)
                return current

            def compact_refs(wanted):
                # One inexpensive identity-only traversal. Do NOT fetch every
                # node's state/text/actions recursively when an elapsed tick
                # may remount an action while admission is in progress.
                found={};seen=set();pending=[(tuple(gm_ref),0)]
                while pending:
                    ref,depth=pending.pop()
                    assert ref not in seen and depth<80 and len(seen)<2500
                    seen.add(ref)
                    key=properties(access,ref,A).get("AccessibleId")
                    if key in wanted:
                        assert key not in found,("duplicate accessible ID",key)
                        found[key]=ref
                    pending.extend((c,depth+1) for c in reversed(children(access,ref)))
                return found

            def targeted(refs,key,action=False,text=False,with_state=False):
                ref=refs.get(key)
                if ref is None: return None
                props=properties(access,ref,A)
                if props.get("AccessibleId")!=key: return None
                item=dict(ref=list(ref),id=key,name=props.get("Name",""))
                if action or with_state: item["states"]=state(access,ref)
                if action or text: interfaces=call(access,ref,A,"GetInterfaces")[0]
                if action:
                    if ACTION not in interfaces:return None
                    item["role"]=call(access,ref,A,"GetRole")[0]
                    n=properties(access,ref,ACTION)["NActions"]
                    assert 0<=n<=32,n
                    item["actions"]=[call(access,ref,ACTION,"GetName",GLib.Variant("(i)",(i,)))[0] for i in range(n)]
                if text:
                    if TEXT not in interfaces:return None
                    item["text"]=call(access,ref,TEXT,"GetText",GLib.Variant("(ii)",(0,-1)))[0]
                return item

            def heartbeat(current,minimum_acks):
                # Require the actual exact checkpoint receipt, not merely a
                # visible elapsed label that could predate an in-flight tick.
                pairs=[(a,b) for a,b in zip(current[::2],current[1::2],strict=True)
                       if a["method"]=="presentation.heartbeat"]
                if len(pairs)<=minimum_acks:return None
                sent,ack=pairs[-1];result=ack.get("result") or {}
                elapsed=result.get("elapsedMs")
                if (result.get("campaignId")!=CID or sent["params"].get("campaignId")!=CID
                        or result.get("presentationRevision")!=sent["params"].get("expectedPresentationRevision")
                        or result.get("checkpointed") is not True or not isinstance(elapsed,int)
                        or not 0<=time.monotonic()-ack["monotonic"]<=3.25):return None
                return dict(id=ack["id"],elapsedMs=elapsed,rendered=f"Checkpoint elapsed: {elapsed//1000} s",
                            ackCount=len(pairs),ackMonotonic=ack["monotonic"])

            ui_dispatches=[];navigation_admission=[];last_admission={}
            def write_event(event):
                with (OUT/"ui-dispatches.jsonl").open("a") as log:
                    log.write(json.dumps(event,ensure_ascii=False)+"\n")

            def dispatch_once(key,active_status=None,gate=None,required=(),absent=()):
                """Retry observation only. A single DoAction is terminal."""
                baseline=sum(r["method"]=="presentation.heartbeat" and r["phase"]=="ack" for r in wire())
                wanted={key,*required,*absent}
                if active_status is not None:wanted.update(("presenter-status","presenter-elapsed"))
                def reject(reason):
                    last_admission.update(key=key,reason=reason,monotonic=time.monotonic(),heartbeatBaseline=baseline)
                    return None
                def observe():
                    current=closed_wire()
                    if current is None:return reject("outstanding or invalid RPC pair")
                    hb=heartbeat(current,baseline) if active_status is not None else None
                    if active_status is not None and hb is None:return reject("no fresh exact heartbeat receipt")
                    try:
                        refs=compact_refs(wanted)
                        if not {key,*required}<=refs.keys() or set(absent)&refs.keys():return reject("required/absent accessible keys not current")
                        def sample():
                            target=targeted(refs,key,action=True)
                            if (target is None or not target["name"] or target["role"] not in (BUTTON,37,62)
                                    or ENABLED not in target["states"] or target["actions"].count("click")!=1):return None
                            if active_status is not None:
                                status=targeted(refs,"presenter-status");elapsed=targeted(refs,"presenter-elapsed")
                                if not status or not elapsed or status["name"]!=active_status or elapsed["name"]!=hb["rendered"]:return None
                            witness=gate(refs,current,target) if gate else {}
                            if witness is None:return None
                            # A final direct target reread after inspecting the
                            # other nodes avoids expensive repeated tree walks.
                            latest=targeted(refs,key,action=True)
                            if latest!=target:return None
                            return target,witness
                        first=sample()
                        if first is None:return reject("exact target/state/elapsed gate not current")
                        time.sleep(.10)
                        second=sample()
                        if second!=first:return reject("target or gate changed before dispatch")
                        if closed_wire()!=current:return reject("RPC wire changed during read-only admission")
                        if hb is not None and heartbeat(current,baseline) is None:return reject("fresh heartbeat expired before dispatch")
                        return second[0],second[1],hb,current
                    except (GLib.Error,AssertionError,KeyError,IndexError,json.JSONDecodeError) as e:
                        return reject(repr(e))
                try:
                    target,witness,hb,current=wait(observe,seconds=45)
                except Exception:
                    (OUT/"admission-failure.json").write_text(json.dumps(last_admission,indent=2)+"\n")
                    raise
                # The result above is one current target, two exact targeted
                # state/action reads, a closed unchanged wire and (while live)
                # a fresh receipt matching the rendered checkpoint. Never
                # resend even if DoAction raises or no transition follows.
                index=target["actions"].index("click")
                event=dict(sequence=len(ui_dispatches)+1,key=key,ref=target["ref"],actionIndex=index,
                           actionName="click",accessibleName=target["name"],role=target["role"],
                           heartbeat=hb,gate=witness,wireRowsBefore=len(current),singleDispatch=True)
                ui_dispatches.append(event);write_event(event)
                result=call(access,tuple(target["ref"]),ACTION,"DoAction",GLib.Variant("(i)",(index,)))[0]
                event["dispatchReturned"]=result
                write_event({"dispatched":event})
                assert result,("single DoAction failed",key,event)
                return event

            def click(key,active_status=None,**kwargs):return dispatch_once(key,active_status,**kwargs)

            def workspace_scope(current):
                # Use the latest accepted authoritative workspace envelope.
                for i in range(len(current)-1,-1,-1):
                    row=current[i]
                    if row["phase"]=="ack" and row["method"] in ("workspace.status","workspace.apply"):
                        result=row["result"]
                        if result.get("campaignId")!=CID:return None
                        working=result["state"]["working"];panes={}
                        def visit(n):
                            if n["kind"]=="pane":panes[n["id"]]=n
                            else:visit(n["first"]);visit(n["second"])
                        visit(working["tree"])
                        source=panes[working["focusedPane"]]
                        return row,result,panes,source
                return None

            def action_click(key,expected):
                before=len(actions());current=wait(closed_wire)
                scope=workspace_scope(current);assert scope is not None
                initial_ack,initial_result,_,initial_source=scope
                source_key=f"t-tab-{initial_source['activeTab']}"
                wanted=tuple(dict.fromkeys((source_key,"shell-mode-gm","shell-mode-presenter")))
                def exact_workspace(refs,wire_rows,target):
                    latest=workspace_scope(wire_rows)
                    if latest is None:return None
                    row,result,panes,source=latest
                    if (result["workspaceRevision"]!=initial_result["workspaceRevision"]
                            or result["state"]["working"]!=initial_result["state"]["working"]
                            or source["id"]!=initial_source["id"] or source["activeTab"]!=initial_source["activeTab"]):return None
                    source_tab=targeted(refs,source_key,with_state=True)
                    gm=targeted(refs,"shell-mode-gm",with_state=True);presenter=targeted(refs,"shell-mode-presenter",with_state=True)
                    if not (source_tab and 23 in source_tab["states"] and gm and 20 in gm["states"]
                            and presenter and 20 not in presenter["states"]):return None
                    if expected["kind"]=="focus":
                        target_tab=expected["tabId"]
                        pane=next((p for p in panes.values() if target_tab in [t["id"] for t in p["tabs"]]),None)
                        if pane is None:return None
                        if key.startswith("focus-pane-"):
                            if pane["id"]!=int(key.rsplit("-",1)[1]) or pane["activeTab"]!=target_tab or pane["id"]==source["id"]:return None
                        elif key.startswith("t-tab-"):
                            if int(key.rsplit("-",1)[1])!=target_tab or pane["id"]!=source["id"] or pane["activeTab"]==target_tab or 23 in target["states"]:return None
                        else:return None
                    elif expected=={"kind":"saveLayout"}:
                        if not result.get("layoutDirty"):return None
                    else:return None
                    return dict(workspaceAckId=row["id"],workspaceRevision=result["workspaceRevision"],
                                focusedPane=source["id"],sourceTab=source["activeTab"],expectedAction=expected)
                event=dispatch_once(key,"Paused • Live held",gate=exact_workspace,required=wanted)
                def receipt():
                    trace=wire();new=[r for r in trace if r["phase"]=="sent" and r["method"]=="workspace.apply"][before:]
                    if not new:return None
                    assert len(new)==1 and new[0]["params"]==dict(campaignId=CID,expectedWorkspaceRevision=initial_result["workspaceRevision"],action=expected),(new,expected)
                    req=new[0];reply=next((r for r in trace if r["phase"]=="ack" and r["id"]==req["id"]),None)
                    if reply is None:return None
                    assert reply["method"]==req["method"] and reply["ok"] is True and reply.get("error") is None,(req,reply)
                    return req,reply
                req,reply=wait(receipt)
                assert reply["result"]["workspaceRevision"]==initial_result["workspaceRevision"]+1
                assert wire_count("workspace.apply")==before+1
                assert actions()[before:]==[expected],(actions()[before:],expected)
                event.update(requestId=req["id"],ackId=reply["id"],requestParams=req["params"],ackOk=reply["ok"])
                write_event({"acknowledged":event})
                # Do not wait for the whole wire to close here: the first
                # Session focus deliberately starts a withheld comparison read.

            def navigate_with_draft_prompt(key,step,before,queries,cancel=False):
                source_key=f"t-tab-{ST}";field_key="session-capture-text"
                required=(source_key,field_key,"dirty-indicator","shell-mode-gm","shell-mode-presenter")
                def exact_draft(refs,current,target):
                    source=targeted(refs,source_key,with_state=True);field=targeted(refs,field_key,text=True)
                    dirty=targeted(refs,"dirty-indicator")
                    gm=targeted(refs,"shell-mode-gm",with_state=True);presenter=targeted(refs,"shell-mode-presenter",with_state=True)
                    counts=(sum(r["phase"]=="sent" and r["method"]=="workspace.apply" for r in current),
                            sum(r["phase"]=="sent" and r["method"] in ("location.get","thread.get") for r in current))
                    if not (source and 23 in source["states"] and 23 not in target["states"] and field
                            and field["text"]=="PRIVATE_LOCAL_CAPTURE_DRAFT" and dirty and dirty["name"]=="UNSAVED CHANGES"
                            and gm and 20 in gm["states"] and presenter and 20 not in presenter["states"]
                            and counts==(before,queries)):return None
                    scope=workspace_scope(current)
                    if scope is None or scope[3]["activeTab"]!=ST or scope[3]["id"]!=SP:return None
                    return dict(step=step,selectedSource=source_key,draft=field["text"],workspaceApplyCount=counts[0],comparisonQueryCount=counts[1],cancel=cancel)
                event=dispatch_once(key,"Paused • Live held",gate=exact_draft,required=required,
                                    absent=() if cancel else ("draft-nav-cancel",))
                if not cancel:
                    entry=dict(step=step,key=key,ref=event["ref"],actionIndex=event["actionIndex"],heartbeat=event["heartbeat"],
                               selectedSource=source_key,draft="PRIVATE_LOCAL_CAPTURE_DRAFT",singleDispatch=True,outcome="awaiting exact local draft prompt")
                    navigation_admission.append(entry)
                    (OUT/"navigation-admission.json").write_text(json.dumps(navigation_admission,indent=2)+"\n")
                    wait(lambda:enabled("draft-nav-cancel"))
                    entry["outcome"]="exact enabled draft prompt observed"
                    (OUT/"navigation-admission.json").write_text(json.dumps(navigation_admission,indent=2)+"\n")

            def all_text():return json.dumps(rows(),ensure_ascii=False)
            def has(canary):return canary in all_text()
            def held_capture(name):
                xdo("windowraise",player_wid);xdo("windowactivate","--sync",player_wid);wait(lambda:pick(walk(access,player_ref),"public-name")["name"]==PUBLIC);time.sleep(.2);capture(player_wid,name);xdo("windowactivate","--sync",gm_wid)
            wait(lambda:enabled("open-campaign"));click("open-campaign")
            wait(lambda:wire_count("campaign.open")==1);wait(lambda:has(PRIVATE[1]) and has(PRIVATE[2]) and has(PRIVATE[4]))
            assert not has(PRIVATE[3])
            assert not any(r["method"]=="location.get" and r["phase"]=="sent" and r["params"]["locationId"]==DUP["id"] for r in wire())
            snapshot(access,gm_ref,"initial-comparisons");capture(gm_wid,"initial-comparisons")
            click("stage-npc");wait(lambda:wire_count("presentation.stage")==1);click("play");wait(lambda:wire_count("presentation.play")==1)
            player_wid=wait(lambda:window("Player preview"));player_ref=wait(lambda:native_windows(access,app_ref).get("Player preview"))
            xdo("windowmove",player_wid,1720,30)
            xdo("windowactivate","--sync",gm_wid)
            mode_wire=wait(closed_wire)
            mode_event=dict(sequence=len(ui_dispatches)+1,key="shell-mode-gm",singleDispatch=True,
                            helper="return_gm_after_play",wireRowsBefore=len(mode_wire))
            ui_dispatches.append(mode_event);write_event(mode_event)
            helper_result=return_gm_after_play(access,gm_ref)
            if isinstance(helper_result,dict):mode_event.update(helper_result)
            mode_event.update(gmPressed=True,presenterPressed=False,dispatchReturned=True)
            write_event({"dispatched":mode_event})
            click("pause","Live");wait(lambda:wire_count("presentation.pause")==1);held_capture("held-before")
            action_click(f"focus-pane-{SP}",dict(kind="focus",tabId=ST))
            wait(lambda:wire_count("location.get",sent=True)>wire_count("location.get"))
            field=keyed("session-capture-text");assert call(access,tuple(field["ref"]),COMPONENT,"GrabFocus")[0]
            wait(lambda:FOCUSED in keyed("session-capture-text")["states"])
            xdo("type","PRIVATE_LOCAL_CAPTURE_DRAFT")
            wait(lambda:"PRIVATE_LOCAL_CAPTURE_DRAFT" in keyed("session-capture-text").get("text",""))
            assert wire_count("location.get",sent=True)>wire_count("location.get")
            RELEASE.write_text("typed while read pending\n")
            wait(lambda:has(PRIVATE[1]) and has(PRIVATE[2]) and has(PRIVATE[4]))
            assert "PRIVATE_LOCAL_CAPTURE_DRAFT" in keyed("session-capture-text").get("text","")
            assert not has(PRIVATE[3])
            wait(lambda:enabled(f"focus-pane-{LP}") and enabled(f"focus-pane-{TP}"))
            snapshot(access,gm_ref,"dirty-session-comparison");capture(gm_wid,"dirty-session-comparison")
            before=wire_count("workspace.apply",sent=True)
            queries=wire_count("location.get",sent=True)+wire_count("thread.get",sent=True)
            for step,key in enumerate([f"t-tab-{DT}",f"focus-pane-{LP}",f"focus-pane-{TP}"],1):
                navigate_with_draft_prompt(key,step,before,queries)
                navigate_with_draft_prompt("draft-nav-cancel",step,before,queries,cancel=True)
                wait(lambda:not exists("draft-nav-cancel"))
                assert "PRIVATE_LOCAL_CAPTURE_DRAFT" in keyed("session-capture-text").get("text","")
                assert wire_count("workspace.apply",sent=True)==before
                assert wire_count("location.get",sent=True)+wire_count("thread.get",sent=True)==queries
            assert wire_count("workspace.apply",sent=True)==before
            assert wire_count("location.get",sent=True)+wire_count("thread.get",sent=True)==queries
            assert "PRIVATE_LOCAL_CAPTURE_DRAFT" in keyed("session-capture-text").get("text","")
            click("session-capture-discard","Paused • Live held");wait(lambda:enabled(f"focus-pane-{LP}"))
            action_click(f"focus-pane-{LP}",dict(kind="focus",tabId=LT));wait(lambda:has(PRIVATE[1]) and has(PRIVATE[4]))
            wait(lambda:enabled(f"t-tab-{DT}"))
            action_click(f"t-tab-{DT}",dict(kind="focus",tabId=DT));wait(lambda:has(PRIVATE[3]));assert not has(PRIVATE[1])
            wait(lambda:enabled(f"focus-pane-{SP}"))
            action_click(f"focus-pane-{SP}",dict(kind="focus",tabId=ST));wait(lambda:exists("session-capture-text") and has(PRIVATE[3]) and has(PRIVATE[4]))
            assert not has(PRIVATE[1]);snapshot(access,gm_ref,"duplicate-promoted");capture(gm_wid,"duplicate-promoted")
            before=len(actions())
            assert not exists("layout-confirm-confirm"),"unexpected layout confirmation before the one dispatch"
            click("save-layout","Paused • Live held")
            wait(lambda:enabled("layout-confirm-confirm"))
            assert len(actions())==before
            action_click("layout-confirm-confirm",dict(kind="saveLayout"))
            held_capture("held-after");same=subprocess.run(["compare","-metric","AE",str(OUT/"held-before.png"),str(OUT/"held-after.png"),"null:"],env=env,text=True,capture_output=True);assert same.returncode==0,(same.stdout,same.stderr)
            public=snapshot(access,player_ref,"held-player-tree");assert all(c not in json.dumps(public) for c in PRIVATE+[CID,LOCATION["id"],DUP["id"],THREAD["id"],str(PACKAGE)])
            click("stop","Paused • Live held");wait(lambda:wire_count("presentation.stop")==1 and not window("Player preview"));wait(lambda:enabled("open-campaign"))
            assert all(r["ok"] for r in wire() if r["phase"]=="ack"),wire()
            wait(closed_wire)
        except Exception as e:
            failure=dict(error=repr(e),lastAdmission=locals().get("last_admission"),uiDispatches=locals().get("ui_dispatches"),
                         navigationAdmission=locals().get("navigation_admission"),wireSha256=hashlib.sha256(WIRE.read_bytes()).hexdigest() if WIRE.exists() else None)
            (OUT/"run-failure.json").write_text(json.dumps(failure,indent=2,ensure_ascii=False)+"\n")
            try:
                snapshot(access,gm_ref,"failure-tree");capture(gm_wid,"failure-screen")
            except Exception:pass
            raise
        finally:
            # Unblock the owned relay even if an assertion fails during the
            # deliberately delayed read; parent pipe closure then reaps it.
            RELEASE.touch(exist_ok=True)
            for p in reversed(PROCESSES):
                if p.poll() is None:p.terminate()
            for p in reversed(PROCESSES):
                try:p.wait(timeout=8)
                except subprocess.TimeoutExpired:p.kill();p.wait()
            for f in LOGS:f.close()


proof()
requests=[("campaign.open",dict(path=str(PACKAGE),expectedRevision=0)),("workspace.status",{}),("presentation.status",{}),("presentation.live",{}),("history.status",{})]
rr=[json.loads(l)["result"] for l in subprocess.check_output([HOST,"run"],input="".join(json.dumps(dict(method=m,params=p))+"\n" for m,p in requests),text=True).splitlines()]
assert rr[0]["campaign"]==BASELINE and rr[4]["history"]==HISTORY and rr[2]["status"]=="stopped" and rr[3] is None
rows=[json.loads(x) for x in WIRE.read_text().splitlines()];sent=[r for r in rows if r["phase"]=="sent"];methods=[r["method"] for r in sent]
q=json.loads(subprocess.check_output([HOST,"run"],input=json.dumps({"method":"system.describe","params":{}})+"\n",text=True))["result"]
allowed={"campaign.open","workspace.apply","presentation.stage","presentation.play","presentation.pause","presentation.stop","presentation.heartbeat","recovery.autoCheckpoint"}
assert set(methods)<=set(q["queries"])|allowed, set(methods)-set(q["queries"])-allowed
assert all(methods.count(m)==1 for m in ["campaign.open","presentation.stage","presentation.play","presentation.pause","presentation.stop"])
assert [r["params"]["action"] for r in sent if r["method"]=="workspace.apply"]==[
    dict(kind="focus",tabId=ST),dict(kind="focus",tabId=LT),dict(kind="focus",tabId=DT),
    dict(kind="focus",tabId=ST),dict(kind="saveLayout")]
admission=json.loads((OUT/"navigation-admission.json").read_text())
assert [(r["step"],r["key"],r["outcome"]) for r in admission]==[
    (i,key,"exact enabled draft prompt observed") for i,key in enumerate([f"t-tab-{DT}",f"focus-pane-{LP}",f"focus-pane-{TP}"],1)]
# Verify actual adjacent private record replies/canonical campaign+workspace
# readback, not only absence of extra mutations. Three nonfocused visible
# active records exist in each comparison batch; the hidden tab is excluded.
pairs=list(zip(rows[::2],rows[1::2],strict=True))
assert all(a["phase"]=="sent" and b["phase"]=="ack" and a["method"]==b["method"] and b["ok"]
           and a["id"] is not None and a["id"]==b["id"] and b.get("error") is None
           and a["monotonic"]<=b["monotonic"] for a,b in pairs)
assert len({a["id"] for a,b in pairs})==len(pairs),"wire request IDs not unique"
record_methods={"npc.get":("npcId","npc","npcs"),"location.get":("locationId","location","locations"),"session.get":("sessionId","session","sessions"),"thread.get":("threadId","thread","threads")}
def active_background(n,focused):
    if n["kind"]=="split":return active_background(n["first"],focused)+active_background(n["second"],focused)
    if n["id"]==focused:return []
    return [t["destination"]["recordId"] for t in n["tabs"] if t["id"]==n["activeTab"] and t["destination"]["kind"]=="record"]
batches=[]
for i in range(3,len(pairs)-1):
    if pairs[i][0]["method"]!="campaign.inspect" or pairs[i+1][0]["method"]!="workspace.status" or not all(pairs[j][0]["method"] in record_methods for j in (i-3,i-2,i-1)):
        continue
    snap=pairs[i][1]["result"];workspace=pairs[i+1][1]["result"]["state"]["working"]
    received=[]
    for j in (i-3,i-2,i-1):
        req,ack=pairs[j];param,key,registry=record_methods[req["method"]];id_=req["params"][param];received.append(id_)
        assert ack["result"]["revision"]==snap["revision"]
        assert ack["result"][key]==next(r for r in snap["campaign"][registry] if r["id"]==id_)
    assert sorted(received)==sorted(active_background(workspace["tree"],workspace["focusedPane"]))
    batches.append(received)
assert len(batches)>=4,batches
last_workspace=next(r["result"] for r in reversed(rows) if r["phase"]=="ack" and r["method"]=="workspace.apply")
assert rr[1]["state"]==last_workspace["state"] and not rr[1]["layoutDirty"]
held=next(r["result"] for r in rows if r["phase"]=="ack" and r["method"]=="presentation.pause")
for key in ("live","next","liveSelection","nextSelection","checkpointPaused"):
    assert rr[2][key]==held[key],(key,rr[2][key],held[key])
assert HASHES=={"host":hashlib.sha256(HOST.read_bytes()).hexdigest(),"native":hashlib.sha256(NATIVE.read_bytes()).hexdigest()}
(OUT/"report.json").write_text(json.dumps({"hashes":HASHES,"heldPixelAE":0,"verifiedComparisonBatches":batches,"workspaceActions":[r["params"]["action"] for r in sent if r["method"]=="workspace.apply"]},indent=2))
(OUT/"readback.json").write_text(json.dumps(rr,indent=2))
print("Actual private split-pane location/thread comparison and held Presenter proof PASS",OUT)
