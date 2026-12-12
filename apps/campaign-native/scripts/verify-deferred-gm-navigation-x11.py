#!/usr/bin/python3
"""Actual one-slot deferred GM navigation behind delayed elapsed ACK; private synthetic X11."""
import hashlib, json, os, select, subprocess, sys, tempfile, time
from pathlib import Path

def publish_token(path, token):
    # Publish complete control tokens atomically; the proxy polls existence.
    # The sibling temporary file is private to this synthetic evidence scope.
    temporary=path.with_name(f".{path.name}.{os.getpid()}.tmp")
    with temporary.open("x",encoding="utf-8") as stream:
        stream.write(token)
    os.replace(temporary,path)

if os.environ.get("CAMPAIGN_DEFERRED_GM_NAV_PROXY"):
    with subprocess.Popen([os.environ["CAMPAIGN_REAL_HOST"],"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True) as child, open(os.environ["CAMPAIGN_DEFERRED_GM_NAV_WIRE"],"w",buffering=1) as log:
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
                    controls=Path(os.environ["CAMPAIGN_DEFERRED_GM_NAV_CONTROL"])
                    arm=controls/"arm"
                    if arm.exists():
                        token=arm.read_text();arm.unlink()
                        publish_token(controls/"held",token)
                        deadline=time.monotonic()+20
                        while not (controls/"release").exists():
                            if time.monotonic()>=deadline:raise AssertionError("unreleased synthetic heartbeat")
                            time.sleep(.025)
                        assert (controls/"release").read_text()==token
                        (controls/"release").unlink();(controls/"held").unlink()
                log.write(json.dumps(dict(method=req["method"],phase="ack",ok="result" in row,result=row.get("result")))+"\n")
                sys.stdout.write(response);sys.stdout.flush()
        finally:
            child.stdin.close()
    sys.exit()

from gi.repository import Gio, GLib
from presenter_mode_proof import return_gm_after_play

APP=Path(__file__).resolve().parent.parent
HOST=Path(os.environ.get("CAMPAIGN_HOST",APP.parent.parent/"target/debug/campaign")).resolve()
NATIVE=Path(os.environ.get("CAMPAIGN_NATIVE_BIN",APP/"target/debug/campaign-native")).resolve()
OUT=Path(sys.argv[1]).resolve() if len(sys.argv)>1 else Path(tempfile.mkdtemp(prefix="native-deferred-gm-nav-"))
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
        cid=edit("campaign.new",name="Synthetic NPC identity and links")["campaign"]["id"]
        source=edit("npc.create",name="Source record")["npc"]
        twin=edit("npc.create",name="Twin guide")["npc"]
        linked=edit("npc.create",name="Twin guide")["npc"]
        archived=edit("npc.create",name="Archived historical guide")["npc"]
        loc_duplicate=edit("location.create",name="Twin place")["location"]
        loc=edit("location.create",name="Twin place")["location"]
        child=edit("location.create",name="Exact child location")["location"]
        child["parentId"]=loc["id"]
        child=edit("location.update",location=child)["location"]
        missing=edit("location.create",name="Former linked place")["location"]
        faction_duplicate=edit("faction.create",name="Twin faction")["faction"]
        faction=edit("faction.create",name="Twin faction")["faction"]
        source["presentation"]["relationships"]=[
            {"targetId":linked["id"],"label":"PRIVATE exact linked guide"},
            {"targetId":archived["id"],"label":"PRIVATE retained archived"}]
        source["presentation"]["locations"]=[
            {"targetId":loc["id"],"label":"PRIVATE exact linked place"},
            {"targetId":missing["id"],"label":"PRIVATE retained missing"}]
        source["presentation"]["factions"]=[{"targetId":faction["id"],"label":"Friendly"}]
        source=edit("npc.update",npcId=source["id"],presentation=source["presentation"])["npc"]
        linked["presentation"]["playerDescription"]="Original public greeting"
        linked["presentation"]["gmReference"]["secrets"]="PRIVATE secret"
        linked["presentation"]["relationships"]=[{"targetId":source["id"],"label":"PRIVATE one directed link"}]
        notes=[{"type":"p","children":[{"text":"PRIVATE original clue","bold":True,"futureMark":{"keep":[None,1]}}]},
               {"type":"futureWidget","children":[{"text":"PRIVATE opaque keep"}],"metadata":{"keep":True}}]
        linked=edit("npc.update",npcId=linked["id"],presentation=linked["presentation"],notes=notes)["npc"]
        edit("record.archive",target=dict(kind="npc",id=archived["id"]))
        missing_target=dict(kind="location",id=missing["id"])
        call("record.deletePreview",target=missing_target)
        edit("record.deletePermanent",target=missing_target,confirmation=dict(target=missing_target,confirmed=True))
        edit("campaign.save",path=str(PACKAGE))
        ws=call("workspace.status")
        def action(action):
            nonlocal ws
            ws=call("workspace.apply",campaignId=cid,expectedWorkspaceRevision=ws["workspaceRevision"],action=action)
        action(dict(kind="open",destination=dict(kind="record",recordKind="npc",recordId=source["id"])))
        tab=ws["state"]["working"]["tree"]["activeTab"]
        pane=ws["state"]["working"]["focusedPane"]
        action(dict(kind="saveLayout"))
        baseline=call("campaign.inspect")["campaign"]
        source=call("npc.get",npcId=source["id"])["npc"]
        linked=call("npc.get",npcId=linked["id"])["npc"]
        assert source["presentation"]["locations"][1]["targetId"]==missing["id"]
        p.stdin.close();assert p.wait(timeout=10)==0
        return cid,pane,tab,baseline,source,linked,twin,archived,loc,faction,loc_duplicate,faction_duplicate,missing,child
CID,PANE,TAB,BASELINE,SOURCE,LINKED,TWIN,ARCHIVED,LOCATION,FACTION,LOC_DUP,FACTION_DUP,MISSING,CHILD=seed()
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
            env.update(CAMPAIGN_HOST=str(Path(__file__).resolve()), CAMPAIGN_REAL_HOST=str(HOST), CAMPAIGN_DEFERRED_GM_NAV_PROXY="1", CAMPAIGN_DEFERRED_GM_NAV_WIRE=str(WIRE), CAMPAIGN_DEFERRED_GM_NAV_CONTROL=str(OUT))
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
            def replace(key,value):
                r=keyed(key);assert EDITABLE in r["states"],r
                assert call(access,tuple(r["ref"]),COMPONENT,"GrabFocus")[0]
                wait(lambda:FOCUSED in keyed(key)["states"])
                xdo("key","ctrl+a");time.sleep(.15)
                if value:xdo("type","--clearmodifiers",value)
                else:xdo("key","BackSpace")
                wait(lambda:keyed(key).get("text")==value)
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
            def read_default():return exists("npc-edit") and not exists("npc-identity-name")
            def gm_text():return " ".join(r.get("name","") for r in rows())
            def no_mutation():
                assert wire_count("npc.update",sent=True)==0 and wire_count("campaign.save",sent=True)==0
            def wire():return [json.loads(x) for x in WIRE.read_text().splitlines() if x.endswith("}")]
            def ws_actions():return [r["params"]["action"] for r in wire() if r["phase"]=="sent" and r["method"]=="workspace.apply"]
            def latest_ws():
                return next(r["result"] for r in reversed(wire()) if r["phase"]=="ack" and r["method"] in ("workspace.status","workspace.apply") and r["ok"])
            def focused():
                ws=latest_ws();root=ws["state"]["working"]["tree"]
                assert root["kind"]=="pane"
                return next(t["destination"] for t in root["tabs"] if t["id"]==root["activeTab"])
            def expect_record(kind,id):
                wait(lambda:focused()==dict(kind="record",recordKind=kind,recordId=id),20)
            def hold(token):
                assert not (OUT/"arm").exists() and not (OUT/"held").exists()
                publish_token(OUT/"arm",token)
                wait(lambda:(OUT/"held").exists() and (OUT/"held").read_text()==token,15)
                assert wire()[-1]["method"]=="presentation.heartbeat" and wire()[-1]["phase"]=="sent"
                return len(wire())-1
            def release(token):
                assert (OUT/"held").read_text()==token
                publish_token(OUT/"release",token)
                wait(lambda:not (OUT/"held").exists())
            def physical(key):
                r=wait(lambda:r if (r:=keyed(key)) and ENABLED in r["states"] else None,5)
                ref=tuple(r["ref"])
                x,y,w,h=call(access,ref,COMPONENT,"GetExtents",GLib.Variant("(u)",(0,)))[0]
                assert w>0 and h>0,(key,x,y,w,h)
                xdo("mousemove",int(x+w/2),int(y+h/2));assert ENABLED in state(access,ref)
                xdo("click",1)
            def pending_started(key,token):
                before=wire_count("workspace.apply",sent=True)
                at=hold(token)
                physical(key)
                wait(lambda:exists("gm-navigation-pending"),4)
                assert (OUT/"held").exists() and wire_count("workspace.apply",sent=True)==before and not enabled("workspace-back") and not enabled("workspace-forward")
                return before,at
            def deferred(key,token,kind,id):
                before,at=pending_started(key,token)
                capture(gm_wid, token+"-pending")
                source=focused()
                release(token)
                wait(lambda:wire_count("workspace.apply")==before+1,20)
                expect_record(kind,id)
                wait(lambda:not exists("gm-navigation-pending"))
                records=wire()
                assert records[at+1]["method"]=="presentation.heartbeat" and records[at+1]["phase"]=="ack"
                # No operation is admitted ahead of this exact ACK.
                assert records[at+2]["method"]=="workspace.apply" and records[at+2]["phase"]=="sent",records[at:at+5]
                assert wire_count("workspace.apply",sent=True)==before+1 and focused()!=source
            def compare(a,b):
                assert subprocess.run(["compare","-metric","AE",str(OUT/(a+".png")),str(OUT/(b+".png")),"null:"],capture_output=True,text=True).returncode==0
            wait(lambda:enabled("open-campaign"));click("open-campaign")
            wait(lambda:wire_count("campaign.open")==1 and read_default() and enabled("npc-link-relationships-0"))
            expect_record("npc",SOURCE["id"])
            click("npc-link-relationships-0");expect_record("npc",LINKED["id"])
            wait(read_default)
            click("stage-npc");wait(lambda:wire_count("presentation.stage")==1)
            click("play");wait(lambda:wire_count("presentation.play")==1)
            player_wid=wait(lambda:window("Player preview"))
            player_ref=wait(lambda:native_windows(access,app_ref).get("Player preview"))
            xdo("windowmove",player_wid,2000,30);xdo("windowactivate","--sync",gm_wid)
            return_gm_after_play(access,gm_ref)
            click("pause");wait(lambda:wire_count("presentation.pause")==1)
            wait(lambda:"Twin guide" in player_text(player_ref) and "Original public greeting" in player_text(player_ref))
            capture(player_wid,"held-before")
            deferred("workspace-back","back","npc",SOURCE["id"])
            deferred("workspace-forward","forward","npc",LINKED["id"])
            deferred("npc-link-relationships-0","npc-link","npc",SOURCE["id"])
            wait(lambda:enabled("npc-link-locations-0"))
            assert LOCATION["id"] in keyed("npc-link-locations-0")["name"] and LOC_DUP["id"] not in keyed("npc-link-locations-0")["name"]
            deferred("npc-link-locations-0","npc-location","location",LOCATION["id"])
            wait(lambda:enabled("location-link-children-0"))
            assert CHILD["id"] in keyed("location-link-children-0")["name"]
            deferred("location-link-children-0","location-child","location",CHILD["id"])
            deferred("workspace-back","return-location","location",LOCATION["id"])
            deferred("workspace-back","return-source","npc",SOURCE["id"])
            wait(read_default);click("npc-edit");wait(lambda:enabled("npc-identity-name"))
            before,at=pending_started("workspace-forward","dirty")
            replace("npc-identity-name","PRIVATE local dirty input")
            wait(lambda:not exists("gm-navigation-pending"))
            assert "Pending navigation canceled" in gm_text()
            capture(gm_wid,"dirty-canceled")
            release("dirty");wait(lambda:len(wire())>at+1)
            time.sleep(.5)
            assert wire_count("workspace.apply",sent=True)==before
            assert keyed("npc-identity-name")["text"]=="PRIVATE local dirty input"
            click("discard");wait(read_default)
            before,at=pending_started("workspace-forward","stale")
            click("command-search-open");wait(lambda:exists("palette-input"))
            capture(gm_wid,"stale-modal")
            # Close while the same real ACK is still held. A modal's
            # accessibility tree can hide (not cancel) the underlying shell.
            xdo("key","Escape");wait(lambda:not exists("palette-input"))
            wait(lambda:not exists("gm-navigation-pending") and "Pending navigation canceled" in gm_text())
            assert (OUT/"held").read_text()=="stale"
            assert wire_count("workspace.apply",sent=True)==before
            capture(gm_wid,"stale-canceled")
            release("stale");wait(lambda:len(wire())>at+1)
            time.sleep(.5)
            assert wire_count("workspace.apply",sent=True)==before
            capture(player_wid,"held-after");compare("held-before","held-after")
            assert "Twin guide" in player_text(player_ref)
            before,at=pending_started("workspace-forward","stop")
            click("stop")
            wait(lambda:not window("Player preview"))
            assert wire_count("presentation.stop",sent=True)==0 and wire_count("workspace.apply",sent=True)==before
            assert not exists("gm-navigation-pending")
            capture(gm_wid,"stopped-before-ack")
            release("stop")
            wait(lambda:wire_count("presentation.stop")==1)
            assert wire_count("workspace.apply",sent=True)==before
            assert wire()[at+1]["method"]=="presentation.heartbeat" and wire()[at+1]["phase"]=="ack"
            assert [(r["method"],r["phase"]) for r in wire()[at+2:at+8]]==[
                ("presentation.status","sent"),("presentation.status","ack"),
                ("presentation.status","sent"),("presentation.status","ack"),
                ("presentation.stop","sent"),("presentation.stop","ack")]
            expect_record("npc",SOURCE["id"])
            no_mutation()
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
root=workspace["state"]["working"]["tree"]
assert root["kind"]=="pane" and next(t["destination"] for t in root["tabs"] if t["id"]==root["activeTab"])==dict(kind="record",recordKind="npc",recordId=SOURCE["id"])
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
def op(kind,id):return dict(kind="open",destination=dict(kind="record",recordKind=kind,recordId=id),paneId=PANE)
def nav(direction):return dict(kind="navigate",direction=direction,disposition=None)
actions=[r["params"]["action"] for r in sent if r["method"]=="workspace.apply"]
expected=[op("npc",LINKED["id"]),nav("back"),nav("forward"),op("npc",SOURCE["id"]),op("location",LOCATION["id"]),op("location",CHILD["id"]),nav("back"),nav("back")]
assert actions==expected,actions
prior=next(r["result"] for r in wire if r["phase"]=="ack" and r["method"]=="workspace.status")
for a,b in zip(wire[::2],wire[1::2]):
    if a["method"]!="workspace.apply":continue
    assert a["params"]["campaignId"]==CID and a["params"]["expectedWorkspaceRevision"]==prior["workspaceRevision"]
    assert b["result"]["workspaceRevision"]==prior["workspaceRevision"]+1
    prior=b["result"]
assert workspace==dict(prior,workspaceRevision=1),(workspace,prior)
(OUT/"report.json").write_text(json.dumps(dict(hashes=HASHES,source=SOURCE["id"],linked=LINKED["id"],location=LOCATION["id"],child=CHILD["id"],workspace_actions=actions,wire_methods=calls),indent=2))
print("PASS actual deferred GM navigation, exact one ACK/dispatch, dirty and Stop cancellation, private held output",OUT)
