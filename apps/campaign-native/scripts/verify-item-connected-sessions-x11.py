#!/usr/bin/python3
"""Actual private Linux X11 proof of exact private Item-side Connected sessions.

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
if os.environ.get("CAMPAIGN_ITEM_CONNECTED_PROXY"):
    host=os.environ["CAMPAIGN_REAL_HOST"]
    child=subprocess.Popen([host,"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
    try:
        with open(os.environ["CAMPAIGN_ITEM_CONNECTED_WIRE"],"w",buffering=1) as log:
            for line in sys.stdin:
                req=json.loads(line);log.write(json.dumps({"method":req["method"],"phase":"sent","params":req["params"]})+"\n")
                child.stdin.write(line);child.stdin.flush();response=child.stdout.readline()
                if not response:break
                row=json.loads(response);log.write(json.dumps({"method":req["method"],"phase":"ack","ok":"result" in row,"result":row.get("result"),"error":row.get("error")})+"\n")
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


PRIVATE=["PRIVATE_ITEM_CONNECTED_CAMPAIGN","PRIVATE_ITEM_ONE_NOTE","PRIVATE_ITEM_TWO_NOTE","PRIVATE_EXACT_ITEM_LINK","PRIVATE_HISTORICAL_ITEM_LINK","PRIVATE_UNRELATED_ITEM_LINK","PRIVATE_OTHER_KIND_LINK","PRIVATE_LOCAL_DRAFT"]
PUBLIC="Friendly guide"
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
        item=edit("item.create",name="Twin item")["item"]
        item["gmNotes"]=PRIVATE[1];item["description"]="Accepted catalog description"
        item=edit("item.update",item=item,newFields=[])["item"]
        other=edit("item.create",name="Twin item")["item"]
        other["gmNotes"]=PRIVATE[2]
        other=edit("item.update",item=other,newFields=[])["item"]
        def link(kind,record,label):return dict(kind=kind,targetId=record["id"],label=label)
        active=edit("session.create",title="Twin session",number=8,date="2026-11-12",links=[link("item",item,PRIVATE[3]),link("npc",npc,PRIVATE[6])])["session"]
        archived=edit("session.create",title="Twin session",number=9,date="2026-11-13",links=[link("item",item,PRIVATE[4])])["session"]
        edit("record.archive",target=dict(kind="session",id=archived["id"]))
        unrelated=edit("session.create",title="Twin session",number=10,date="2026-11-14",links=[link("item",other,PRIVATE[5])])["session"]
        edit("campaign.save",path=str(PACKAGE))
        ws=call("workspace.status")
        def act(action):
            nonlocal ws
            ws=call("workspace.apply",campaignId=cid,expectedWorkspaceRevision=ws["workspaceRevision"],action=action);return ws
        def open_(kind,record):
            act(dict(kind="open",destination=dict(kind="record",recordKind=kind,recordId=record["id"])))
            return ws["state"]["working"]["tree"]["activeTab"]
        nt=open_("npc",npc);it=open_("item",item);ot=open_("item",other)
        act(dict(kind="focus",tabId=nt));act(dict(kind="saveLayout"))
        baseline=call("campaign.inspect")["campaign"];history=call("history.status")["history"]
        p.stdin.close();assert p.wait(timeout=8)==0
        return cid,npc,item,other,active,archived,unrelated,baseline,history,ws,(nt,it,ot)
CID,NPC,ITEM,OTHER,ACTIVE,ARCHIVED,UNRELATED,BASELINE,HISTORY,BASELINE_WS,IDS=seed()
NT,IT,OT=IDS
# Campaign edit history is host-local; compare independent fresh-open baseline.
initial_requests=[("campaign.open",dict(path=str(PACKAGE),expectedRevision=0)),("history.status",{})]
HISTORY=json.loads(subprocess.check_output([HOST,"run"],input="".join(json.dumps(dict(method=m,params=p))+"\n" for m,p in initial_requests),text=True).splitlines()[-1])["result"]["history"]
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


def proc_identity(pid):
    proc=Path(f"/proc/{pid}")
    try:
        status=(proc/"status").read_text().splitlines()
        ppid=int(next(row.split()[1] for row in status if row.startswith("PPid:")))
        fields=(proc/"stat").read_text().rpartition(")")[2].split()
        argv=[part for part in (proc/"cmdline").read_bytes().split(b"\0") if part]
        exe=proc/"exe"
        return ppid,fields[0],fields[19],argv,exe
    except (FileNotFoundError,StopIteration,IndexError):
        return None


def exact_child(parent_pid, executable, argv, *, same_argv0=False):
    result=subprocess.run(["ps","-o","pid=","--ppid",str(parent_pid)],text=True,
                          stdout=subprocess.PIPE,stderr=subprocess.PIPE,check=True,timeout=5)
    matches=[]
    for line in result.stdout.splitlines():
        pid=int(line.strip());identity=proc_identity(pid)
        if not identity:continue
        ppid,state,start_time,actual_argv,exe=identity
        if same_argv0:
            argv_matches=(len(actual_argv)==len(argv) and actual_argv[1:]==argv[1:]
                          and os.path.samefile(os.fsdecode(actual_argv[0]),os.fsdecode(argv[0])))
        else:
            argv_matches=actual_argv==argv
        try:exe_matches=os.path.samefile(exe,executable)
        except FileNotFoundError:continue
        if ppid==parent_pid and state!="Z" and argv_matches and exe_matches:
            # Retain the real argv (including the shebang interpreter alias)
            # so later liveness checks compare this exact process identity.
            matches.append((pid,start_time,executable,actual_argv))
    assert len(matches)<=1,(parent_pid,executable,argv,matches)
    return matches[0] if matches else None


def native_host_chain(native_pid):
    # Native launches this exact Python verifier as CAMPAIGN_HOST; that relay
    # launches the real sibling HOST. Record both links while both are live.
    proxy_argv=[os.fsencode(sys.executable),os.fsencode(Path(__file__).resolve()),b"serve"]
    proxy=exact_child(native_pid,sys.executable,proxy_argv,same_argv0=True)
    if not proxy:return None
    host_argv=[os.fsencode(HOST),b"serve"]
    host=exact_child(proxy[0],HOST,host_argv)
    if not host:return None
    return (proxy,host)


def identity_running(identity):
    pid,start_time,executable,argv=identity
    current=proc_identity(pid)
    if not current:return False
    _,state,observed_start,observed_argv,exe=current
    if observed_start!=start_time or state=="Z":return False
    try:return observed_argv==argv and os.path.samefile(exe,executable)
    except FileNotFoundError:return False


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
        env = dict(os.environ, HOME=str(runtime / "home"), XDG_STATE_HOME=str(runtime / "state"), XDG_RUNTIME_DIR=str(runtime / "runtime"),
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

        owned_host_chain=[]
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
                       CAMPAIGN_ITEM_CONNECTED_PROXY="1", CAMPAIGN_ITEM_CONNECTED_WIRE=str(WIRE))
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
            def click(key):
                r=wait(lambda:r if (r:=keyed(key)) and ENABLED in r["states"] else None)
                do_click(access,r)
            def exists(key): return any(r["id"]==key for r in rows())
            def enabled(key): return exists(key) and ENABLED in keyed(key)["states"]
            def wire():return [json.loads(x) for x in WIRE.read_text().splitlines() if x.endswith("}")]
            def actions(): return [r["params"]["action"] for r in wire() if r["phase"]=="sent" and r["method"]=="workspace.apply"]
            def action_click(key,expected):
                # A heartbeat or pure-read completion may briefly disable an
                # authoritative control after the accessibility observation.
                # Repeat only a locally ignored click with zero sent requests;
                # the trace must contain exactly one successful action.
                before=len(actions())
                for _ in range(3):
                    click(key)
                    deadline=time.monotonic()+1.5
                    while len(actions())==before and time.monotonic()<deadline: time.sleep(.05)
                    if len(actions())>before:break
                wait(lambda:wire_count("workspace.apply")==before+1)
                assert actions()[before:]==[expected],(actions()[before:],expected)

            def all_text():return json.dumps(rows(),ensure_ascii=False)
            def has(canary):return canary in all_text()
            def settled(key="check-host-state"):
                wait(lambda:enabled(key) and wire_count("presentation.heartbeat",sent=True)==wire_count("presentation.heartbeat") and wire_count("recovery.autoCheckpoint",sent=True)==wire_count("recovery.autoCheckpoint"),15)
            def held_capture(name):
                xdo("windowraise",player_wid);xdo("windowactivate","--sync",player_wid);wait(lambda:pick(walk(access,player_ref),"public-name")["name"]==PUBLIC);time.sleep(.2);capture(player_wid,name);xdo("windowactivate","--sync",gm_wid)
            def workspace():
                return next(r["result"] for r in reversed(wire()) if r["phase"]=="ack" and r["method"] in ("workspace.status","workspace.apply") and r["ok"])
            def active():
                pane=workspace()["state"]["working"]["tree"]
                assert pane["kind"]=="pane"
                return next(t for t in pane["tabs"] if t["id"]==pane["activeTab"])["destination"]
            def dest(kind,record):return dict(kind="record",recordKind=kind,recordId=record["id"])
            def load(record):
                settled()
                assert active()==dest("item",record)
                count=wire_count("session.backlinks",sent=True)
                click("connected-load")
                try:wait(lambda:wire_count("session.backlinks",sent=True)==count+1,4)
                except AssertionError:
                    # A heartbeat-inert frame can ignore a local click; only
                    # repeat explicit pure read if nothing was sent.
                    assert active()==dest("item",record) and wire_count("session.backlinks",sent=True)==count
                    settled();click("connected-load")
                wait(lambda:wire_count("session.backlinks")==count+1 and enabled("connected-load"))
                req=next(r for r in reversed(wire()) if r["phase"]=="sent" and r["method"]=="session.backlinks")
                assert req["params"]==dict(kind="item",targetId=record["id"])
                assert wire_count("session.placeBacklinks",sent=True)==0
            def confirm(i,record,label,enabled_=True):
                r=keyed(f"connected-open-{i}")
                assert (ENABLED in r["states"])==enabled_
                p=keyed(f"connected-provenance-{i}")
                assert record["id"] in (p.get("text") or p["name"])
                assert has(label)
            wait(lambda:enabled("open-campaign"));click("open-campaign")
            wait(lambda:wire_count("campaign.open")==1 and enabled("stage-npc"))
            assert wire_count("session.backlinks",sent=True)==0
            click("stage-npc");wait(lambda:wire_count("presentation.stage")==1);click("play");wait(lambda:wire_count("presentation.play")==1)
            player_wid=wait(lambda:window("Player preview"));player_ref=wait(lambda:native_windows(access,app_ref).get("Player preview"))
            xdo("windowmove",player_wid,1720,30)
            xdo("windowactivate","--sync",gm_wid);return_gm_after_play(access,gm_ref);click("pause");wait(lambda:wire_count("presentation.pause")==1);held_capture("held-before")
            settled();action_click(f"t-tab-{IT}",dict(kind="focus",tabId=IT))
            wait(lambda:enabled("connected-load") and enabled("item-edit"))
            assert active()==dest("item",ITEM) and wire_count("session.backlinks",sent=True)==0
            load(ITEM)
            snapshot(access,gm_ref,"item-load-receipt");capture(gm_wid,"item-load-receipt")
            confirm(0,ACTIVE,PRIVATE[3]);confirm(1,ARCHIVED,PRIVATE[4],False)
            assert has("Archived · historical") and not exists("connected-open-2")
            assert not has(PRIVATE[5]) and not has(PRIVATE[6])
            snapshot(access,gm_ref,"item-connected");capture(gm_wid,"item-connected")
            # Enter a clean Edit first, then actual dirty local input. The
            # connected browser is absent in both states, not merely disabled.
            queries=wire_count("session.backlinks",sent=True);mutations=len(actions())
            settled();click("item-edit");wait(lambda:exists("item-description") and not exists("connected-load"))
            r=keyed("item-description");assert call(access,tuple(r["ref"]),COMPONENT,"GrabFocus")[0]
            xdo("key","End");xdo("type"," "+PRIVATE[7]);wait(lambda:PRIVATE[7] in keyed("item-description").get("text",""))
            assert not exists("connected-open-0") and not exists("connected-load")
            assert wire_count("session.backlinks",sent=True)==queries and len(actions())==mutations
            snapshot(access,gm_ref,"item-edit-guard");capture(gm_wid,"item-edit-guard")
            # Host Check is deliberately disabled while the private draft
            # is dirty; wait for the exact local Cancel control, not Check.
            settled("item-discard");click("item-discard");wait(lambda:enabled("connected-load") and not exists("item-description"))
            assert not has(PRIVATE[7]);load(ITEM)
            confirm(0,ACTIVE,PRIVATE[3]);confirm(1,ARCHIVED,PRIVATE[4],False)
            # The worker independently reads the exact accepted Session
            # before issuing one typed workspace Open. Back restores Item.
            settled();before=len(actions());click("connected-open-0")
            wait(lambda:active()==dest("session",ACTIVE))
            assert len(actions())==before+1 and actions()[-1]["kind"]=="open" and actions()[-1]["destination"]==dest("session",ACTIVE)
            wait(lambda:not exists("connected-load"))
            snapshot(access,gm_ref,"exact-session-open");capture(gm_wid,"exact-session-open")
            settled();action_click("workspace-back",dict(kind="navigate",direction="back",disposition=None))
            wait(lambda:active()==dest("item",ITEM) and enabled("connected-load"))
            assert not exists("connected-open-0")
            settled();action_click(f"t-tab-{OT}",dict(kind="focus",tabId=OT))
            wait(lambda:active()==dest("item",OTHER) and enabled("connected-load"))
            assert wire_count("session.backlinks",sent=True)==2
            load(OTHER);confirm(0,UNRELATED,PRIVATE[5])
            assert not exists("connected-open-1") and not has(PRIVATE[3]) and not has(PRIVATE[4]) and not has(PRIVATE[6])
            snapshot(access,gm_ref,"same-name-other-item");capture(gm_wid,"same-name-other-item")
            held_capture("held-after");same=subprocess.run(["compare","-metric","AE",str(OUT/"held-before.png"),str(OUT/"held-after.png"),"null:"],env=env,text=True,capture_output=True);assert same.returncode==0,(same.stdout,same.stderr)
            public=snapshot(access,player_ref,"held-player-tree");assert all(c not in json.dumps(public) for c in PRIVATE+[CID,ITEM["id"],OTHER["id"],ACTIVE["id"],ARCHIVED["id"],UNRELATED["id"],str(PACKAGE)])
            click("stop");wait(lambda:wire_count("presentation.stop")==1 and not window("Player preview"));wait(lambda:enabled("open-campaign"))
            assert all(r["ok"] for r in wire() if r["phase"]=="ack"),wire()
            # Both proxy and real host must be the exact owned descendants
            # before teardown; otherwise fail while the native window is
            # still available for diagnostics.
            owned_host_chain=wait(lambda:native_host_chain(native.pid))
        finally:
            for p in reversed(PROCESSES):
                if p.poll() is None:p.terminate()
            for p in reversed(PROCESSES):
                try:p.wait(timeout=8)
                except subprocess.TimeoutExpired:p.kill();p.wait()
            # Wait for the exact proxy and real-host process identities only;
            # never signal a PID, and never retry any UI action.
            for identity in owned_host_chain:
                wait(lambda identity=identity:not identity_running(identity))
            for f in LOGS:f.close()


proof()
requests=[("campaign.open",dict(path=str(PACKAGE),expectedRevision=0)),("workspace.status",{}),("presentation.status",{}),("presentation.live",{}),("history.status",{})]
rr=[json.loads(l)["result"] for l in subprocess.check_output([HOST,"run"],input="".join(json.dumps(dict(method=m,params=p))+"\n" for m,p in requests),text=True).splitlines()]
assert rr[0]["campaign"]==BASELINE and rr[4]["history"]==HISTORY and rr[2]["status"]=="stopped" and rr[3] is None
rows=[json.loads(x) for x in WIRE.read_text().splitlines()];sent=[r for r in rows if r["phase"]=="sent"];methods=[r["method"] for r in sent]
q=json.loads(subprocess.check_output([HOST,"run"],input=json.dumps({"method":"system.describe","params":{}})+"\n",text=True))["result"]
allowed={"campaign.open","workspace.apply","presentation.stage","presentation.play","presentation.pause","presentation.stop","presentation.heartbeat","recovery.autoCheckpoint"}
assert set(methods)<=set(q["queries"])|allowed, set(methods)-set(q["queries"])-allowed
assert all(methods.count(m)==1 for m in ["presentation.stage","presentation.play","presentation.pause","presentation.stop"])
pairs=list(zip(rows[::2],rows[1::2],strict=True))
assert all(a["phase"]=="sent" and b["phase"]=="ack" and a["method"]==b["method"] and b["ok"] for a,b in pairs)
backlinks=[(a,b) for a,b in pairs if a["method"]=="session.backlinks"]
assert [a["params"] for a,b in backlinks]==[dict(kind="item",targetId=record["id"]) for record in (ITEM,ITEM,OTHER)]
for (req,ack),records in zip(backlinks,[(ACTIVE,ARCHIVED),(ACTIVE,ARCHIVED),(UNRELATED,)],strict=True):
    target=req["params"]["targetId"]
    expected=[]
    for record in records:
        link=next(l for l in record["links"] if l["kind"]=="item" and l["targetId"]==target)
        expected.append({**{k:record[k] for k in ("id","title","number","date","previous")},"label":link["label"]})
    assert ack["result"]["kind"]=="item" and ack["result"]["targetId"]==target
    assert ack["result"]["sessions"]==expected
workspace_pairs=[(a,b) for a,b in pairs if a["method"]=="workspace.apply"]
assert len(workspace_pairs)==4
assert workspace_pairs[0][0]["params"]["action"]==dict(kind="focus",tabId=IT)
assert workspace_pairs[1][0]["params"]["action"]["destination"]==dict(kind="record",recordKind="session",recordId=ACTIVE["id"])
assert workspace_pairs[2][0]["params"]["action"]==dict(kind="navigate",direction="back",disposition=None)
assert workspace_pairs[3][0]["params"]["action"]==dict(kind="focus",tabId=OT)
i=pairs.index(workspace_pairs[1])
session_req,session_ack=pairs[i-1]
assert session_req["method"]=="session.get" and session_req["params"]==dict(sessionId=ACTIVE["id"])
assert session_ack["result"]["session"]==next(r for r in BASELINE["sessions"] if r["id"]==ACTIVE["id"])
assert session_ack["result"]["revision"]==backlinks[1][1]["result"]["revision"]
assert rr[1]["state"]==workspace_pairs[-1][1]["result"]["state"]
held=next(r["result"] for r in rows if r["phase"]=="ack" and r["method"]=="presentation.pause")
for key in ("live","next","liveSelection","nextSelection","checkpointPaused"):
    assert rr[2][key]==held[key],(key,rr[2][key],held[key])
assert HASHES=={"host":hashlib.sha256(HOST.read_bytes()).hexdigest(),"native":hashlib.sha256(NATIVE.read_bytes()).hexdigest()}
(OUT/"report.json").write_text(json.dumps({"hashes":HASHES,"heldPixelAE":0,"verifiedItemBacklinks":len(backlinks),"verifiedSessionOpen":ACTIVE["id"],"workspaceActions":[r["params"]["action"] for r in sent if r["method"]=="workspace.apply"]},indent=2))
(OUT/"readback.json").write_text(json.dumps(rr,indent=2))
print("Actual private Item-side Connected sessions and held Presenter proof PASS",OUT)
