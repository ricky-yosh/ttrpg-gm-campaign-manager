#!/usr/bin/python3
"""Actual local-only Edit and dirty-layout prompt behind held elapsed ACK; private synthetic X11."""
import hashlib, json, os, select, subprocess, sys, tempfile, time
from pathlib import Path

def publish_token(path, token):
    # Publish complete control tokens atomically; the proxy polls existence.
    # The sibling temporary file is private to this synthetic evidence scope.
    temporary=path.with_name(f".{path.name}.{os.getpid()}.tmp")
    with temporary.open("x",encoding="utf-8") as stream:
        stream.write(token)
    os.replace(temporary,path)

if os.environ.get("CAMPAIGN_LOCAL_ELAPSED_PROXY"):
    with subprocess.Popen([os.environ["CAMPAIGN_REAL_HOST"],"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True) as child, open(os.environ["CAMPAIGN_LOCAL_ELAPSED_WIRE"],"w",buffering=1) as log:
        try:
            for line in sys.stdin:
                req=json.loads(line)
                log.write(json.dumps(dict(method=req["method"],phase="sent",params=req["params"]))+"\n")
                child.stdin.write(line);child.stdin.flush()
                response=child.stdout.readline()
                if not response:break
                row=json.loads(response)
                # Real host sees the original request once. The proxy holds only
                # the corresponding response; no forged response or request.
                if req["method"]=="presentation.heartbeat":
                    controls=Path(os.environ["CAMPAIGN_LOCAL_ELAPSED_CONTROL"])
                    arm=controls/"arm"
                    if arm.exists():
                        token=arm.read_text();arm.unlink()
                        publish_token(controls/"held",token)
                        deadline=time.monotonic()+35
                        while not (controls/"release").exists():
                            if time.monotonic()>=deadline:raise AssertionError("unreleased synthetic heartbeat")
                            time.sleep(.025)
                        assert (controls/"release").read_text()==token
                        (controls/"release").unlink();(controls/"held").unlink()
                log.write(json.dumps(dict(method=req["method"],phase="ack",ok="result" in row,result=row.get("result"),error=row.get("error")))+"\n")
                sys.stdout.write(response);sys.stdout.flush()
        finally:
            child.stdin.close()
    sys.exit()

from gi.repository import Gio, GLib
from presenter_mode_proof import return_gm_after_play

APP=Path(__file__).resolve().parent.parent
HOST=Path(os.environ.get("CAMPAIGN_HOST",APP.parent.parent/"target/debug/campaign")).resolve()
NATIVE=Path(os.environ.get("CAMPAIGN_NATIVE_BIN",APP/"target/debug/campaign-native")).resolve()
OUT=Path(sys.argv[1]).resolve() if len(sys.argv)>1 else Path(tempfile.mkdtemp(prefix="native-local-elapsed-"))
OUT.mkdir(parents=True,exist_ok=True)
PACKAGE=Path(tempfile.mkdtemp(prefix="synthetic-",dir=OUT))/"synthetic.campaign"
WIRE=OUT/"wire.jsonl"
HASHES={name:hashlib.file_digest(path.open("rb"),"sha256").hexdigest() for name,path in (("host",HOST),("native",NATIVE))}
def seed():
    with subprocess.Popen([HOST,"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True) as p:
        rev=serial=0
        def call(method,**params):
            nonlocal rev,serial
            serial+=1;p.stdin.write(json.dumps(dict(jsonrpc="2.0",id=serial,method=method,params=params))+"\n");p.stdin.flush()
            row=json.loads(p.stdout.readline());assert row["id"]==serial and "result" in row,row
            result=row["result"];rev=result.get("revision",rev) if isinstance(result,dict) else rev;return result
        def edit(method,**params):return call(method,expectedRevision=rev,**params)
        cid=edit("campaign.new",name="PRIVATE local elapsed entry fixture")["campaign"]["id"]
        npc=edit("npc.create",name="Synthetic guide")["npc"]
        npc["presentation"]["playerDescription"]="Original public greeting"
        npc=edit("npc.update",npcId=npc["id"],presentation=npc["presentation"],notes=[{"type":"p","children":[{"text":"PRIVATE accepted clue"}]}])["npc"]
        item=edit("item.create",name="Synthetic item")["item"]
        thread=edit("thread.create",title="Synthetic thread")["thread"]
        location=edit("location.create",name="Synthetic location")["location"]
        faction=edit("faction.create",name="Synthetic faction")["faction"]
        edit("campaign.save",path=str(PACKAGE))
        ws=call("workspace.status")
        def act(action):
            nonlocal ws
            ws=call("workspace.apply",campaignId=cid,expectedWorkspaceRevision=ws["workspaceRevision"],action=action)
            return ws
        default=ws["state"]["activeLayout"]
        owners={}
        dests=[("npc",npc),("item",item),("thread",thread),("location",location),("faction",faction)]
        for kind,owner in dests:
            dest=dict(kind="record",recordKind=kind,recordId=owner["id"])
            act(dict(kind="open",destination=dest,paneId=None))
            owners[kind]=(ws["state"]["working"]["tree"]["activeTab"],dest)
        dest=dict(kind="inventory")
        act(dict(kind="open",destination=dest,paneId=None))
        owners["inventory"]=(ws["state"]["working"]["tree"]["activeTab"],dest)
        act(dict(kind="focus",tabId=owners["npc"][0]))
        act(dict(kind="saveLayout"))
        alternate=act(dict(kind="createLayout",name="Alternate layout"))["state"]["activeLayout"]
        act(dict(kind="switchLayout",layoutId=default))
        assert not ws["layoutDirty"]
        baseline=call("campaign.inspect")["campaign"]
        p.stdin.close();assert p.wait(timeout=10)==0
        return cid,owners,baseline,default,alternate,ws["state"]
CID,OWNERS,BASELINE,DEFAULT,ALTERNATE,BASELINE_WORKSPACE=seed()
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
        (OUT/"state").mkdir(mode=0o700)
        env = dict(os.environ, XDG_RUNTIME_DIR=str(runtime / "runtime"),
                   XDG_CACHE_HOME=str(runtime / "cache"), XDG_CONFIG_HOME=str(runtime / "config"),
                   XDG_DATA_HOME=str(runtime / "data"), XDG_STATE_HOME=str(OUT / "state"), GSETTINGS_BACKEND="memory", NO_AT_BRIDGE="0")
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
            x = launch(env, [xvfb, "-displayfd", "1", "-screen", "0", "3200x2300x24", "-nolisten", "tcp", "-ac"],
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
            env.update(CAMPAIGN_HOST=str(Path(__file__).resolve()), CAMPAIGN_REAL_HOST=str(HOST), CAMPAIGN_LOCAL_ELAPSED_PROXY="1", CAMPAIGN_LOCAL_ELAPSED_WIRE=str(WIRE), CAMPAIGN_LOCAL_ELAPSED_CONTROL=str(OUT))
            native = launch(env, [NATIVE, str(PACKAGE)], stdout=open_log("native.log"), stderr=subprocess.STDOUT)
            gm_wid = wait(lambda: window("Campaign Manager"))
            xdo("windowsize", gm_wid, 1900, 2100)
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
            refs={}
            held_deadline=None
            def bounded(fn,seconds=15):
                return wait(fn,min(seconds,max(0,held_deadline-time.monotonic())) if held_deadline is not None else seconds)
            def light_rows():
                found=[]
                def descend(ref):
                    props=properties(access,ref,A)
                    found.append(dict(ref=ref,id=props.get("AccessibleId",""),name=props.get("Name","")))
                    for child in children(access,ref):descend(child)
                descend(gm_ref)
                refs.clear()
                for row in found:
                    if row["id"]:
                        if row["id"] in refs: continue
                        refs[row["id"]]=tuple(row["ref"])
                return found
            def rows():return bounded(light_rows)
            def keyed_once(key):
                ref=refs.get(key) if held_deadline is not None else None
                if ref:
                    try:
                        props=properties(access,ref,A)
                        assert props.get("AccessibleId")==key
                    except (GLib.Error,AssertionError):
                        ref=None
                if ref is None:
                    ref=tuple(pick(light_rows(),key)["ref"])
                    props=properties(access,ref,A)
                row=dict(ref=ref,id=key,name=props.get("Name",""),states=state(access,ref))
                if TEXT in call(access,ref,A,"GetInterfaces")[0]:
                    row["text"]=call(access,ref,TEXT,"GetText",GLib.Variant("(ii)",(0,-1)))[0]
                return row
            def keyed(key):return bounded(lambda:keyed_once(key),5)
            def click(key):
                r=wait(lambda:r if (r:=keyed(key)) and ENABLED in r["states"] else None)
                do_click(access,node(access,tuple(r["ref"])))
            def exists(key): return any(r["id"]==key for r in rows())
            def enabled(key):
                try:return ENABLED in keyed_once(key)["states"]
                except (GLib.Error,AssertionError,KeyError):return False
            def replace(key,value):
                r=keyed(key);assert EDITABLE in r["states"],r
                assert call(access,tuple(r["ref"]),COMPONENT,"GrabFocus")[0]
                bounded(lambda:FOCUSED in keyed_once(key)["states"],5)
                xdo("key","ctrl+a");time.sleep(.15)
                if value:xdo("type","--clearmodifiers",value)
                else:xdo("key","BackSpace")
                bounded(lambda:keyed_once(key).get("text")==value,5)
            def public_tree(ref):
                found=[]
                def walk(r):
                    props=properties(access,r,A)
                    info=dict(name=props.get("Name",""),id=props.get("AccessibleId",""),states=state(access,r))
                    interfaces=call(access,r,A,"GetInterfaces")[0]
                    if TEXT in interfaces:info["text"]=call(access,r,TEXT,"GetText",GLib.Variant("(ii)",(0,-1)))[0]
                    found.append(info)
                    for child in children(access,r):walk(child)
                walk(ref)
                return found
            def player_text(ref):
                tree=public_tree(ref)
                assert all(EDITABLE not in r["states"] for r in tree),tree
                content=json.dumps(tree,ensure_ascii=False)
                assert "PRIVATE" not in content,content
                return content
            def gm_text():return " ".join(r.get("name","") for r in rows())
            def wire():return [json.loads(x) for x in WIRE.read_text().splitlines() if x.endswith("}")]
            def ws_actions():return [r["params"]["action"] for r in wire() if r["phase"]=="sent" and r["method"]=="workspace.apply"]
            def latest_ws():
                return next(r["result"] for r in reversed(wire()) if r["phase"]=="ack" and r["method"] in ("workspace.status","workspace.apply") and r["ok"])
            def focused():
                ws=latest_ws();root=ws["state"]["working"]["tree"]
                assert root["kind"]=="pane"
                return next(t["destination"] for t in root["tabs"] if t["id"]==root["activeTab"])
            def hold(token):
                nonlocal held_deadline
                assert not (OUT/"arm").exists() and not (OUT/"held").exists()
                publish_token(OUT/"arm",token)
                wait(lambda:(OUT/"held").exists() and (OUT/"held").read_text()==token,15)
                assert wire()[-1]["method"]=="presentation.heartbeat" and wire()[-1]["phase"]=="sent"
                held_deadline=time.monotonic()+25-max(0,time.time()-(OUT/"held").stat().st_mtime)
                return len(wire())-1
            def release(token,at):
                nonlocal held_deadline
                assert time.monotonic()<held_deadline, ("held budget exceeded",token)
                assert (OUT/"held").read_text()==token
                publish_token(OUT/"release",token)
                held_deadline=None
                wait(lambda:len(wire())>at+1 and not (OUT/"held").exists())
                r=wire()[at+1]
                assert r["method"]=="presentation.heartbeat" and r["phase"]=="ack" and r["ok"]
            def physical(key):
                r=bounded(lambda:r if (r:=keyed_once(key)) and ENABLED in r["states"] else None,5)
                ref=tuple(r["ref"])
                x,y,w,h=call(access,ref,COMPONENT,"GetExtents",GLib.Variant("(u)",(0,)))[0]
                assert w>0 and h>0,(key,x,y,w,h)
                xdo("mousemove",int(x+w/2),int(y+h/2));assert ENABLED in state(access,ref)
                xdo("click",1)
            def compare(a,b):
                assert subprocess.run(["compare","-metric","AE",str(OUT/(a+".png")),str(OUT/(b+".png")),"null:"],capture_output=True,text=True).returncode==0
            def capture_tree(label):
                (OUT/(label+".json")).write_text(json.dumps(wait(lambda:public_tree(gm_ref),5),indent=2))
                capture(gm_wid,label)
            def capture_held(label,keys):
                assert time.monotonic()<held_deadline,(label,"budget")
                observed=[keyed(k) for k in keys]
                (OUT/(label+".json")).write_text(json.dumps(observed,indent=2))
                capture(gm_wid,label)
                assert time.monotonic()<held_deadline,(label,"budget")
            def fresh_ack():
                count=wire_count("presentation.heartbeat")
                wait(lambda:wire_count("presentation.heartbeat")>count,12)
                assert wire_count("presentation.heartbeat",sent=True)==wire_count("presentation.heartbeat")
            def synchronized():
                fresh_ack()
                wait(lambda:enabled("shell-mode-gm"),5)
            def exact_focus(kind):
                tab,destination=OWNERS[kind]
                before=len(ws_actions());prior=focused()
                synchronized()
                physical(f"t-tab-{tab}")
                try:
                    wait(lambda:len(ws_actions())==before+1,4)
                except AssertionError:
                    # Only a fresh explicit local click after proving the
                    # first gesture sent no workspace request and accepted
                    # focus stayed unchanged. Never replay a sent mutation.
                    assert len(ws_actions())==before and focused()==prior
                    synchronized()
                    assert len(ws_actions())==before and focused()==prior and enabled(f"t-tab-{tab}")
                    physical(f"t-tab-{tab}")
                wait(lambda:len(ws_actions())==before+1 and wire_count("workspace.apply")==before+1)
                assert ws_actions()[-1]==dict(kind="focus",tabId=tab)
                wait(lambda:focused()==destination)
            wait(lambda:enabled("open-campaign"));click("open-campaign")
            wait(lambda:wire_count("campaign.open")==1 and enabled("npc-edit"))
            assert focused()==OWNERS["npc"][1]
            click("stage-npc");wait(lambda:wire_count("presentation.stage")==1)
            click("play");wait(lambda:wire_count("presentation.play")==1)
            player_wid=wait(lambda:window("Player preview"))
            player_ref=wait(lambda:native_windows(access,app_ref).get("Player preview"))
            xdo("windowmove",player_wid,2000,30);xdo("windowactivate","--sync",gm_wid)
            return_gm_after_play(access,gm_ref)
            click("pause");wait(lambda:wire_count("presentation.pause")==1)
            wait(lambda:"Synthetic guide" in player_text(player_ref) and "Original public greeting" in player_text(player_ref))
            capture(player_wid,"held-before")
            specs=[
                ("npc","npc-edit","npc-identity-name","apply","discard","PRIVATE local NPC","Synthetic guide"),
                ("item","item-edit","item-name","item-apply","item-discard","PRIVATE local item","Synthetic item"),
                ("thread","thread-edit","thread-title","thread-apply","thread-discard","PRIVATE local thread","Synthetic thread"),
                ("location","dossier-edit","dossier-name","dossier-apply","dossier-discard","PRIVATE local location","Synthetic location"),
                ("faction","dossier-edit","dossier-name","dossier-apply","dossier-discard","PRIVATE local faction","Synthetic faction"),
                ("inventory","inventory-edit","inventory-gold","inventory-apply","inventory-discard","42",None),
            ]
            holds=[]
            for i,(kind,edit_key,field,apply,cancel,value,accepted) in enumerate(specs):
                if i:exact_focus(kind)
                wait(lambda:enabled(edit_key) and not exists(field))
                before=len(ws_actions())
                at=hold(kind)
                bounded(lambda:ENABLED not in keyed_once("save-campaign")["states"] and ENABLED in keyed_once("stop")["states"],5)
                history={"npc":"npc-history-undo","item":"item-undo","thread":"story-history-undo",
                         "location":"dossier-undo","faction":"dossier-undo","inventory":"inventory-undo"}[kind]
                history_row=bounded(lambda:r if ENABLED not in (r:=keyed_once(history))["states"] else None,5)
                (OUT/(kind+"-history-held.json")).write_text(json.dumps(history_row,indent=2))
                # Real physical single click while exact checkpoint is held.
                physical(edit_key)
                bounded(lambda:enabled(field),5)
                replace(field,value)
                assert (OUT/"held").read_text()==kind
                assert len(wire())==at+1 and len(ws_actions())==before
                bounded(lambda:all(ENABLED not in keyed_once(k)["states"] for k in (apply,"save-campaign")),5)
                bounded(lambda:(ENABLED in keyed_once(cancel)["states"])==(kind=="npc"),5)
                assert keyed(field)["text"]==value and FOCUSED in keyed(field)["states"]
                capture_held(kind+"-held",[field,apply,cancel,"save-campaign","stop"])
                observed={r["id"]:r for r in json.loads((OUT/(kind+"-held.json")).read_text())}
                assert observed[field]["text"]==value and FOCUSED in observed[field]["states"]
                assert all(ENABLED not in observed[k]["states"] for k in (apply,"save-campaign"))
                assert (ENABLED in observed[cancel]["states"])==(kind=="npc")
                assert ENABLED in observed["stop"]["states"]
                if kind=="npc":
                    # Exact NPC Cancel is intentionally local and admitted
                    # during an elapsed-only acknowledgement (9a72789).
                    physical(cancel)
                    bounded(lambda:not exists(field),5)
                    assert (OUT/"held").read_text()==kind
                    assert len(wire())==at+1 and len(ws_actions())==before
                    release(kind,at)
                    wait(lambda:enabled(edit_key) and not exists(field),5)
                    assert accepted in gm_text()
                    holds.append(dict(kind=kind,wireIndex=at,field=field,raw=value,cancelWhileHeld=True))
                    continue
                release(kind,at)
                wait(lambda:enabled(apply) and enabled(cancel),5)
                assert keyed(field)["text"]==value and FOCUSED in keyed(field)["states"]
                assert focused()==OWNERS[kind][1] and len(ws_actions())==before
                capture_tree(kind+"-ack")
                # Cancel intentionally remains blocked during a worker.
                # Synchronize one real gesture just after a fresh elapsed
                # ACK, because a full screenshot may take another interval.
                fresh_ack()
                assert keyed(field)["text"]==value and FOCUSED in keyed(field)["states"]
                physical(cancel)
                wait(lambda:enabled(edit_key) and not exists(field),5)
                if accepted:assert accepted in gm_text()
                else:assert "Gold: 0" in gm_text()
                assert len(ws_actions())==before
                holds.append(dict(kind=kind,wireIndex=at,field=field,raw=value))

            assert latest_ws()["layoutDirty"] and latest_ws()["state"]["activeLayout"]==DEFAULT
            before=len(ws_actions())
            at=hold("palette");palette_at=at
            physical("layout-switcher-open")
            wait(lambda:exists("palette-input"))
            replace("palette-input","Alternate layout")
            wait(lambda: any("Alternate layout" in r["name"] and r["id"].startswith("palette-result-") for r in rows()))
            xdo("key","Return")
            wait(lambda:exists("palette-confirm-save"),5)
            assert "Alternate layout" in keyed("palette-confirm-label")["name"]
            assert not enabled("palette-confirm-save") and not enabled("palette-confirm-discard")
            assert exists("palette-confirm-busy") and enabled("palette-stop")
            assert (OUT/"held").read_text()=="palette" and len(wire())==at+1
            capture_held("palette-held",["palette-confirm-label","palette-confirm-save","palette-confirm-discard","palette-confirm-busy","palette-stop"])
            release("palette",at)
            wait(lambda:enabled("palette-confirm-save"),5)
            capture_tree("palette-ack")
            physical("palette-confirm-save")
            wait(lambda:wire_count("workspace.apply")==before+1 and latest_ws()["state"]["activeLayout"]==ALTERNATE)
            assert ws_actions()[-1]==dict(kind="switchLayout",layoutId=ALTERNATE,disposition="save")
            assert not latest_ws()["layoutDirty"]
            assert wire()[at+1]["phase"]=="ack" and wire()[at+2]["phase"]=="sent" and wire()[at+2]["method"]=="workspace.apply"
            capture(player_wid,"held-after");compare("held-before","held-after")
            assert "Original public greeting" in player_text(player_ref)
            at=hold("stop")
            click("stop")
            wait(lambda:not window("Player preview"))
            assert wire_count("presentation.stop",sent=True)==0
            release("stop",at)
            wait(lambda:wire_count("presentation.stop")==1)
            assert len(ws_actions())==before+1
            (OUT/"held-actions.json").write_text(json.dumps(dict(holds=holds,paletteIndex=palette_at,stopIndex=at,workspace=latest_ws()),indent=2))
        except Exception:
            try:
                capture(gm_wid,"failed-state")
                (OUT/"failed-rows.json").write_text(json.dumps(rows(),indent=2))
            except Exception:pass
            raise
        finally:
            for p in reversed(PROCESSES):
                if p.poll() is None:p.terminate()
            for p in reversed(PROCESSES):
                try:p.wait(timeout=8)
                except subprocess.TimeoutExpired:p.kill();p.wait()
            for f in LOGS:f.close()
proof()

def rpc(*queries):
    rows=[json.loads(x) for x in subprocess.check_output([HOST,"run"],text=True,input="".join(json.dumps(dict(method=m,params=p))+"\n" for m,p in queries)).splitlines()]
    assert all("result" in row for row in rows),rows
    return [r["result"] for r in rows]
opened,whole,presenter,live,workspace=rpc(
    ("campaign.open",dict(path=str(PACKAGE),expectedRevision=0)),("campaign.inspect",{}),
    ("presentation.status",{}),("presentation.live",{}),("workspace.status",{}))
assert whole["campaign"]==BASELINE
assert presenter["status"]=="stopped" and live is None
assert workspace["state"]["activeLayout"]==ALTERNATE and not workspace["layoutDirty"]
wire=[json.loads(x) for x in WIRE.read_text().splitlines()]
assert len(wire)%2==0
for a,b in zip(wire[::2],wire[1::2]):
    assert a["phase"]=="sent" and b["phase"]=="ack" and a["method"]==b["method"] and b["ok"],(a,b)
sent=wire[::2];calls=[r["method"] for r in sent]
desc,=rpc(("system.describe",{}))
allowed={"campaign.open","workspace.apply","presentation.stage","presentation.play","presentation.pause","presentation.stop","presentation.heartbeat","recovery.autoCheckpoint"}
mutations=[m for m in calls if m in desc["mutations"]]
assert set(mutations)<=allowed,mutations
for method,num in (("campaign.open",1),("presentation.stage",1),("presentation.play",1),("presentation.pause",1),("presentation.stop",1)):
    assert mutations.count(method)==num,(method,mutations)
actions=[r["params"]["action"] for r in sent if r["method"]=="workspace.apply"]
expected=[dict(kind="focus",tabId=OWNERS[k][0]) for k in ("item","thread","location","faction","inventory")]
expected.append(dict(kind="switchLayout",layoutId=ALTERNATE,disposition="save"))
assert actions==expected,actions
last=next(r["result"] for r in reversed(wire) if r["phase"]=="ack" and r["method"]=="workspace.apply")
assert workspace==dict(last,workspaceRevision=1), (workspace,last)
assert {name:hashlib.file_digest(path.open("rb"),"sha256").hexdigest() for name,path in (("host",HOST),("native",NATIVE))}==HASHES
(OUT/"report.json").write_text(json.dumps(dict(passed=True,hashes=HASHES,script=hashlib.file_digest(Path(__file__).open("rb"),"sha256").hexdigest(),paired=len(sent),workspaceActions=actions,heldSha=hashlib.file_digest((OUT/"held-before.png").open("rb"),"sha256").hexdigest()),indent=2))
print("PASS: exact elapsed-only local Edit and dirty-layout prompt, no premature authoritative mutations")
