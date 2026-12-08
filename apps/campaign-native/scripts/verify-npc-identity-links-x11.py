#!/usr/bin/python3
"""Actual NPC name and accepted typed links; private synthetic X11 only."""
import hashlib, json, os, select, subprocess, sys, tempfile, time
from pathlib import Path
from compact_evidence import capture_full_readback, exact_result
if os.environ.get("CAMPAIGN_NPC_IDENTITY_PROXY"):
    with subprocess.Popen([os.environ["CAMPAIGN_REAL_HOST"],"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True) as child, open(os.environ["CAMPAIGN_NPC_IDENTITY_WIRE"],"w",buffering=1) as log:
        try:
            for line in sys.stdin:
                req=json.loads(line)
                log.write(json.dumps(dict(method=req["method"],phase="sent",params=req["params"]))+"\n")
                child.stdin.write(line);child.stdin.flush()
                response=child.stdout.readline()
                if not response:break
                row=json.loads(response)
                log.write(json.dumps(dict(method=req["method"],phase="ack",ok="result" in row,result=row.get("result"),
                    **capture_full_readback(child, req, row, ('campaign.save',))))+"\n")
                sys.stdout.write(response);sys.stdout.flush()
        finally:
            child.stdin.close()
    sys.exit()

from gi.repository import Gio, GLib
from presenter_mode_proof import return_gm_after_play

APP=Path(__file__).resolve().parent.parent
HOST=Path(os.environ.get("CAMPAIGN_HOST",APP.parent.parent/"target/debug/campaign")).resolve()
NATIVE=Path(os.environ.get("CAMPAIGN_NATIVE_BIN",APP/"target/debug/campaign-native")).resolve()
OUT=Path(sys.argv[1]).resolve() if len(sys.argv)>1 else Path(tempfile.mkdtemp(prefix="native-npc-identity-"))
OUT.mkdir(parents=True,exist_ok=True)
PACKAGE=Path(tempfile.mkdtemp(prefix="synthetic-",dir=OUT))/"synthetic.campaign"
WIRE=OUT/"wire.jsonl"
HASHES={name:hashlib.file_digest(path.open("rb"),"sha256").hexdigest() for name,path in (("host",HOST),("native",NATIVE))}
NEW_NAME="Renamed exact guide"
NEW_PUBLIC="Updated public greeting"
NEW_NOTE="PRIVATE revised clue"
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
        return cid,pane,tab,baseline,source,linked,twin,archived,loc,faction,loc_duplicate,faction_duplicate,missing
CID,PANE,TAB,BASELINE,SOURCE,LINKED,TWIN,ARCHIVED,LOCATION,FACTION,LOC_DUP,FACTION_DUP,MISSING=seed()
EXPECTED=json.loads(json.dumps(LINKED))
EXPECTED["name"]=NEW_NAME
EXPECTED["presentation"]["playerDescription"]=NEW_PUBLIC
EXPECTED["notes"][0]["children"][0]["text"]=NEW_NOTE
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
            env.update(CAMPAIGN_HOST=str(Path(__file__).resolve()), CAMPAIGN_REAL_HOST=str(HOST), CAMPAIGN_NPC_IDENTITY_PROXY="1", CAMPAIGN_NPC_IDENTITY_WIRE=str(WIRE))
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
            def fresh_authoring_click(key):
                before=wire_count("presentation.heartbeat")
                wait(lambda:wire_count("presentation.heartbeat")>before
                     and wire_count("presentation.heartbeat",sent=True)==wire_count("presentation.heartbeat")
                     and wire_count("recovery.autoCheckpoint",sent=True)==wire_count("recovery.autoCheckpoint"),15)
                r=wait(lambda:r if (r:=keyed(key)) and ENABLED in r["states"] else None,5)
                ref=tuple(r["ref"])
                x,y,w,h=call(access,ref,COMPONENT,"GetExtents",GLib.Variant("(u)",(0,)))[0]
                assert w>0 and h>0,(key,x,y,w,h)
                xdo("mousemove",int(x+w/2),int(y+h/2))
                assert ENABLED in state(access,ref)
                xdo("click",1)
            def live_nav(key,kind,id):
                # Back and Open are non-retryable navigation gestures. The
                # passive elapsed checkpoint briefly makes these controls
                # inert; wait for a fresh ACK, then make ONE physical press
                # in the newly admitted interval. Missing dispatch still fails.
                source=focused()
                before=wire_count("workspace.apply")
                assert wire_count("workspace.apply",sent=True)==before
                heartbeat=wire_count("presentation.heartbeat")
                wait(lambda:wire_count("presentation.heartbeat")>heartbeat,12)
                r=wait(lambda:r if (r:=keyed(key)) and ENABLED in r["states"] else None,5)
                assert focused()==source and wire_count("workspace.apply",sent=True)==before
                ref=tuple(r["ref"])
                x,y,w,h=call(access,ref,COMPONENT,"GetExtents",GLib.Variant("(u)",(0,)))[0]
                assert w>0 and h>0,(key,x,y,w,h)
                xdo("mousemove",int(x+w/2),int(y+h/2))
                assert ENABLED in state(access,ref)
                xdo("click",1)
                wait(lambda:wire_count("workspace.apply")>=before+1,15)
                assert wire_count("workspace.apply",sent=True)==wire_count("workspace.apply")==before+1
                expect_record(kind,id)
            def compare(a,b):
                assert subprocess.run(["compare","-metric","AE",str(OUT/(a+".png")),str(OUT/(b+".png")),"null:"],capture_output=True,text=True).returncode==0
            def begin():
                click("npc-edit");wait(lambda:enabled("npc-identity-name"))
            wait(lambda:enabled("open-campaign"));click("open-campaign")
            wait(lambda:wire_count("campaign.open")==1 and read_default() and enabled("npc-link-relationships-0"))
            expect_record("npc",SOURCE["id"])
            assert LINKED["id"] in keyed("npc-link-relationships-0")["name"] and TWIN["id"] not in keyed("npc-link-relationships-0")["name"]
            assert ARCHIVED["id"] in keyed("npc-link-relationships-1")["name"] and not enabled("npc-link-relationships-1")
            assert MISSING["id"] in keyed("npc-link-locations-1")["name"] and not enabled("npc-link-locations-1")
            assert LOCATION["id"] in keyed("npc-link-locations-0")["name"] and LOC_DUP["id"] not in keyed("npc-link-locations-0")["name"]
            assert FACTION["id"] in keyed("npc-link-factions-0")["name"] and FACTION_DUP["id"] not in keyed("npc-link-factions-0")["name"]
            capture(gm_wid,"source-links")
            click("npc-link-relationships-0");expect_record("npc",LINKED["id"])
            wait(read_default);assert "Twin guide" in gm_text()
            click("stage-npc");wait(lambda:wire_count("presentation.stage")==1)
            click("play");wait(lambda:wire_count("presentation.play")==1)
            player_wid=wait(lambda:window("Player preview"))
            player_ref=wait(lambda:native_windows(access,app_ref).get("Player preview"))
            xdo("windowmove",player_wid,2000,30);xdo("windowactivate","--sync",gm_wid)
            return_gm_after_play(access,gm_ref)
            click("pause");wait(lambda:wire_count("presentation.pause")==1)
            wait(lambda:"Twin guide" in player_text(player_ref) and "Original public greeting" in player_text(player_ref))
            capture(player_wid,"held-before")
            # One canceled mixed draft and invalid blank name: no implicit write.
            begin();replace("npc-identity-name"," ")
            fresh_authoring_click("apply");wait(lambda:"Enter a nonempty single-line NPC name" in gm_text())
            no_mutation()
            replace("npc-identity-name","Canceled guide");replace("description-field","Canceled public")
            replace("npc-notes-leaf-0-c0","PRIVATE canceled")
            assert enabled("npc-link-relationships-0") and enabled("shell-mode-presenter")
            fresh_authoring_click("npc-link-relationships-0");wait(lambda:enabled("draft-nav-cancel"))
            click("draft-nav-cancel");wait(lambda:not exists("draft-nav-cancel"))
            assert keyed("npc-identity-name")["text"]=="Canceled guide"
            fresh_authoring_click("shell-mode-presenter");wait(lambda:enabled("draft-nav-cancel"))
            click("draft-nav-cancel");wait(lambda:not exists("draft-nav-cancel"))
            assert keyed("npc-notes-leaf-0-c0")["text"]=="PRIVATE canceled"
            capture(gm_wid,"cancel-draft")
            click("discard");wait(read_default);no_mutation()
            assert "Twin guide" in gm_text() and "Original public greeting" in gm_text()
            begin();replace("npc-identity-name","  "+NEW_NAME+"  ")
            replace("description-field",NEW_PUBLIC);replace("npc-notes-leaf-0-c0",NEW_NOTE)
            assert enabled("npc-link-relationships-0")
            prior=len(ws_actions());fresh_authoring_click("workspace-threads")
            wait(lambda:enabled("draft-nav-cancel"))
            click("draft-nav-cancel");wait(lambda:not exists("draft-nav-cancel"))
            assert exists("npc-identity-name") and len(ws_actions())==prior
            no_mutation();capture(gm_wid,"mixed-draft")
            fresh_authoring_click("apply");wait(lambda:wire_count("npc.update")==1 and read_default(),25)
            assert NEW_NAME in gm_text() and wire_count("campaign.save",sent=True)==0
            capture(player_wid,"held-after-apply");compare("held-before","held-after-apply")
            click("npc-history-undo");wait(lambda:wire_count("history.undo")==1 and "Twin guide" in gm_text(),25)
            assert NEW_NAME not in gm_text()
            click("npc-history-redo");wait(lambda:wire_count("history.redo")==1 and NEW_NAME in gm_text(),25)
            capture(gm_wid,"renamed-after-redo")
            click("save-campaign");wait(lambda:wire_count("campaign.save")==1,25)
            capture(player_wid,"held-after-save");compare("held-before","held-after-save")
            click("resume");wait(lambda:wire_count("presentation.resume")==1)
            wait(lambda:NEW_NAME in player_text(player_ref) and NEW_PUBLIC in player_text(player_ref))
            capture(player_wid,"resumed-renamed")
            assert subprocess.run(["compare","-metric","AE",str(OUT/"held-before.png"),str(OUT/"resumed-renamed.png"),"null:"],capture_output=True,text=True).returncode==1
            # Read-only exact linked-row navigation from original source after rename.
            live_nav("workspace-back","npc",SOURCE["id"])
            wait(lambda:enabled("npc-link-relationships-0"))
            label=keyed("npc-link-relationships-0")["name"]
            assert NEW_NAME in label and LINKED["id"] in label and TWIN["id"] not in label,label
            assert not enabled("npc-link-relationships-1") and not enabled("npc-link-locations-1")
            capture(gm_wid,"source-renamed-link")
            live_nav("npc-link-locations-0","location",LOCATION["id"])
            wait(lambda:enabled("dossier-edit"))
            live_nav("workspace-back","npc",SOURCE["id"]);wait(lambda:enabled("npc-link-factions-0"))
            live_nav("npc-link-factions-0","faction",FACTION["id"])
            wait(lambda:enabled("dossier-edit"))
            live_nav("workspace-back","npc",SOURCE["id"]);wait(lambda:enabled("npc-link-relationships-0"))
            live_nav("npc-link-relationships-0","npc",LINKED["id"])
            wait(read_default)
            assert NEW_NAME in gm_text() and "PRIVATE revised clue" in gm_text()
            capture(gm_wid,"final-target")
            assert NEW_NAME in player_text(player_ref)
            click("stop");wait(lambda:wire_count("presentation.stop")==1 and not window("Player preview"))
            # Fresh native process opens only the persisted synthetic package.
            native.terminate();native.wait(timeout=8)
            env.pop("CAMPAIGN_NPC_IDENTITY_PROXY",None);env["CAMPAIGN_HOST"]=str(HOST)
            native=launch(env,[NATIVE,str(PACKAGE)],stdout=open_log("reopen.log"),stderr=subprocess.STDOUT)
            gm_wid=wait(lambda:window("Campaign Manager"))
            xdo("windowsize",gm_wid,1900,2100);xdo("windowmove",gm_wid,10,10)
            xdo("windowactivate","--sync",gm_wid)
            app_ref=wait(registered);gm_ref=wait(lambda:native_windows(access,app_ref).get("Campaign Manager"))
            wait(lambda:enabled("open-campaign"));click("open-campaign")
            wait(lambda:read_default() and NEW_NAME in gm_text() and NEW_NOTE in gm_text(),20)
            capture(gm_wid,"fresh-reopened")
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
opened,whole,npc,source,twin,public,presenter,live,workspace=rpc(
    ("campaign.open",dict(path=str(PACKAGE),expectedRevision=0)),("campaign.inspect",{}),
    ("npc.get",dict(npcId=LINKED["id"])),("npc.get",dict(npcId=SOURCE["id"])),("npc.get",dict(npcId=TWIN["id"])),
    ("presentation.npc",dict(npcId=LINKED["id"])),("presentation.status",{}),("presentation.live",{}),("workspace.status",{}))
expected_campaign=json.loads(json.dumps(BASELINE))
expected_campaign["npcs"]=[EXPECTED if n["id"]==LINKED["id"] else n for n in expected_campaign["npcs"]]
expected_campaign["updatedAt"]=whole["campaign"]["updatedAt"]
assert whole["campaign"]==expected_campaign,(whole["campaign"],expected_campaign)
assert npc["npc"]==EXPECTED and source["npc"]==SOURCE and twin["npc"]==TWIN
assert public==dict(kind="npc",name=NEW_NAME,description=NEW_PUBLIC,portraitUrl=None),public
assert presenter["status"]=="stopped" and live is None
root=workspace["state"]["working"]["tree"]
assert root["kind"]=="pane" and next(t["destination"] for t in root["tabs"] if t["id"]==root["activeTab"])==dict(kind="record",recordKind="npc",recordId=LINKED["id"])
wire=[json.loads(x) for x in WIRE.read_text().splitlines()]
assert all(row["ok"] for row in wire if row["phase"]=="ack")
sent=[r for r in wire if r["phase"]=="sent"];calls=[r["method"] for r in sent]
desc,=rpc(("system.describe",{}))
allowed={"campaign.open","workspace.apply","npc.update","campaign.save","history.undo","history.redo","presentation.stage","presentation.play","presentation.pause","presentation.resume","presentation.stop","presentation.heartbeat","recovery.autoCheckpoint"}
mutations=[m for m in calls if m in desc["mutations"]]
assert set(mutations)<=allowed,mutations
for method,num in (("campaign.open",1),("npc.update",1),("campaign.save",1),("history.undo",1),("history.redo",1),("presentation.stage",1),("presentation.play",1),("presentation.pause",1),("presentation.resume",1),("presentation.stop",1)):
    assert mutations.count(method)==num,(method,mutations)
update=next(r["params"] for r in sent if r["method"]=="npc.update")
assert update==dict(npcId=LINKED["id"],name=NEW_NAME,notes=EXPECTED["notes"],presentation=EXPECTED["presentation"],
    expectedRevision=next(r["result"]["revision"] for r in wire if r["phase"]=="ack" and r["method"]=="campaign.open")),update
i=calls.index("npc.update")
assert calls[i-1]=="campaign.inspect" and calls[i+1:i+3]==["npc.get","campaign.inspect"],calls
base=dict(kind="npc",name="Twin guide",description="Original public greeting",portraitUrl=None)
new=dict(kind="npc",name=NEW_NAME,description=NEW_PUBLIC,portraitUrl=None)
states=[r["result"] for r in wire if r["phase"]=="ack" and r["method"]=="presentation.status" and r["result"]["status"]=="paused"]
selection=dict(kind="npc",npcId=LINKED["id"])
assert states and all(r["live"]==base and r["next"] in (base,new) and r["liveSelection"]==selection and r["nextSelection"]==selection for r in states) and any(r["next"]==new for r in states),states
for method,expected in (("history.undo",LINKED),("history.redo",EXPECTED)):
    at=next(i for i,r in enumerate(wire) if r["phase"]=="ack" and r["method"]==method)
    checked=next(r["result"]["npc"] for r in wire[at+1:] if r["phase"]=="ack" and r["method"]=="npc.get")
    assert checked==expected,(method,checked,expected)
save=next(exact_result(r)["campaign"] for r in wire if r["phase"]=="ack" and r["method"]=="campaign.save")
assert save==dict(expected_campaign,updatedAt=save["updatedAt"])

actions=[]
for r in sent:
    if r["method"]!="workspace.apply":continue
    assert r["params"]["campaignId"]==CID
    action=r["params"]["action"]
    assert action["kind"]!="setPosition", "No direct scrolling in this proof"
    actions.append(action)
assert [a["kind"] for a in actions]==["open","navigate","open","navigate","open","navigate","open"],actions
expected=[("npc",LINKED["id"]),("location",LOCATION["id"]),("faction",FACTION["id"]),("npc",LINKED["id"])]
for a,(kind,id) in zip((a for a in actions if a["kind"]=="open"),expected):
    assert a==dict(kind="open",destination=dict(kind="record",recordKind=kind,recordId=id),paneId=PANE),a
assert all(a["direction"]=="back" for a in actions if a["kind"]=="navigate")
(OUT/"report.json").write_text(json.dumps(dict(hashes=HASHES,source=SOURCE["id"],linked=LINKED["id"],twin=TWIN["id"],location=LOCATION["id"],faction=FACTION["id"],archived=ARCHIVED["id"],missing=MISSING["id"],workspace_actions=actions,wire_methods=calls),indent=2))
print("PASS actual NPC name, exact saved links, held rename publication, whole raw readback",OUT)
