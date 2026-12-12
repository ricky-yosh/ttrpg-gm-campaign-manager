#!/usr/bin/python3
"""Actual private Linux X11 proof of immutable GM faction, item, scene and inventory comparisons.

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
    try:
        with open(os.environ["CAMPAIGN_COMPARISON_WIRE"],"w",buffering=1) as log:
            for line in sys.stdin:
                req=json.loads(line);log.write(json.dumps({"method":req["method"],"phase":"sent","params":req["params"]})+"\n")
                child.stdin.write(line);child.stdin.flush();response=child.stdout.readline()
                if not response:break
                row=json.loads(response);log.write(json.dumps({"method":req["method"],"phase":"ack","ok":"result" in row,"result":row.get("result")})+"\n")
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


PRIVATE=["PRIVATE_SUMMARY_CAMPAIGN","PRIVATE_ARCHIVED_FACTION","PRIVATE_FACTION_NOTES","PRIVATE_ITEM_CATALOG","PRIVATE_ITEM_NOTES","PRIVATE_SCENE_NAME","PRIVATE_FACTION_DESCRIPTION","PRIVATE_ITEM_DESCRIPTION","UNSTAGED_SCENE_TITLE","UNSTAGED_INVENTORY_ENTRY","UNSTAGED_INVENTORY_NOTE"]
PUBLIC="Friendly guide"
PNG="iVBORw0KGgoAAAANSUhEUgAAAAMAAAACCAYAAACddGYaAAAAEUlEQVR4nGP4z1D/H4YZkDkAwLMO74j5T2kAAAAASUVORK5CYII="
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
        faction=edit("faction.create",name=PRIVATE[1])["faction"]
        faction["gmNotes"]=PRIVATE[2];faction["description"]=PRIVATE[6]
        faction=edit("faction.update",faction=faction)["faction"]
        edit("record.archive",target=dict(kind="faction",id=faction["id"]))
        item=edit("item.create",name=PRIVATE[3])["item"]
        item["gmNotes"]=PRIVATE[4];item["description"]=PRIVATE[7]
        item=edit("item.update",item=item,newFields=[])["item"]
        prepared=call("asset.prepareImage",base64=PNG)
        scene=edit("scene.create",gmName=PRIVATE[5],publicTitle=PRIVATE[8],imageUrl=prepared["dataUrl"])["scene"]
        inventory=dict(gold=137,entries=[dict(id="synthetic-entry",kind="item",name=PRIVATE[9],quantity=3,note=PRIVATE[10])])
        edit("inventory.update",inventory=inventory)
        edit("campaign.save",path=str(PACKAGE))
        ws=call("workspace.status")
        def act(action):
            nonlocal ws
            ws=call("workspace.apply",campaignId=cid,expectedWorkspaceRevision=ws["workspaceRevision"],action=action);return ws
        def open_(destination,pane=None):
            act(dict(kind="open",destination=destination,paneId=pane))
            pane=ws["state"]["working"]["focusedPane"]
            def find(n):
                if n["kind"]=="pane": return n if n["id"]==pane else None
                return find(n["first"]) or find(n["second"])
            return pane,find(ws["state"]["working"]["tree"])["activeTab"]
        def record(kind,id):return dict(kind="record",recordKind=kind,recordId=id)
        def split(dest,pane,axis):
            _,tab=open_(dest,pane)
            act(dict(kind="split",tabId=tab,targetPaneId=pane,axis=axis,side="after"))
            return ws["state"]["working"]["focusedPane"],tab
        np,nt=open_(record("npc",npc["id"]))
        fp,ft=split(record("faction",faction["id"]),np,"horizontal")
        ip,it=split(record("item",item["id"]),np,"vertical")
        sp,st=split(record("scene",scene["id"]),fp,"vertical")
        vp,vt=split(dict(kind="inventory"),sp,"vertical")
        act(dict(kind="focus",tabId=nt));act(dict(kind="saveLayout"))
        baseline=call("campaign.inspect")["campaign"];history=call("history.status")["history"]
        p.stdin.close();assert p.wait(timeout=8)==0
        return cid,npc,faction,item,scene,inventory,baseline,history,ws,(np,nt,fp,ft,ip,it,sp,st,vp,vt)
CID,NPC,FACTION,ITEM,SCENE,INVENTORY,BASELINE,HISTORY,BASELINE_WS,IDS=seed()
NP,NT,FP,FT,IP,IT,SP,ST,VP,VT=IDS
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
            x = launch(env, [xvfb, "-displayfd", "1", "-screen", "0", "2500x2180x24", "-nolisten", "tcp", "-ac"],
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
                       CAMPAIGN_COMPARISON_PROXY="1", CAMPAIGN_COMPARISON_WIRE=str(WIRE))
            native = launch(env, [NATIVE, str(PACKAGE)], stdout=open_log("native.log"), stderr=subprocess.STDOUT)
            gm_wid = wait(lambda: window("Campaign Manager"))
            xdo("windowsize", gm_wid, 1600, 2050)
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
                # A heartbeat briefly disables authoritative workspace
                # actions and can unexport the AT-SPI Action interface after
                # a tree walk. Wait for a fresh *adopted* elapsed checkpoint,
                # then require the same exact owner/action and closed wire in
                # two read-only observations. Dispatch once, never replay.
                assert key in (f"focus-pane-{VP}",f"focus-pane-{NP}")
                pane,tab,label,prior=(VP,VT,"Inventory",NP) if key==f"focus-pane-{VP}" else (NP,NT,PUBLIC,VP)
                assert expected==dict(kind="focus",tabId=tab)
                before=len(actions()); initial_heartbeats=wire_count("presentation.heartbeat")
                previous=None
                def closed_wire():
                    raw=WIRE.read_text()
                    if not raw or not raw.endswith("\n"):return None
                    trace=[json.loads(line) for line in raw.splitlines()]
                    if not trace or len(trace)%2:return None
                    if not all(a["phase"]=="sent" and b["phase"]=="ack" and a["method"]==b["method"] and b["ok"]
                               for a,b in zip(trace[::2],trace[1::2])):return None
                    return trace
                def find_pane(tree):
                    if tree["kind"]=="pane":return tree if tree["id"]==pane else None
                    return find_pane(tree["first"]) or find_pane(tree["second"])
                def identity(row):
                    return (tuple(row["ref"]),row["id"],row["name"],row["role"],
                            tuple(row["states"]),tuple(row["interfaces"]),tuple(row.get("actions",[])))
                def admitted():
                    nonlocal previous
                    try:
                        trace=closed_wire()
                        if trace is None:previous=None;return None
                        current_actions=[r["params"]["action"] for r in trace if r["phase"]=="sent" and r["method"]=="workspace.apply"]
                        if len(current_actions)!=before:raise RuntimeError("Unexpected workspace request before admitted input")
                        heartbeats=[r["result"] for r in trace if r["phase"]=="ack" and r["method"]=="presentation.heartbeat"]
                        if len(heartbeats)<=initial_heartbeats:previous=None;return None
                        heartbeat=heartbeats[-1]
                        assert heartbeat["campaignId"]==CID
                        caption=f'Checkpoint elapsed: {heartbeat["elapsedMs"]//1000} s'
                        ws=next(r["result"] for r in reversed(trace) if r["phase"]=="ack" and r["method"] in ("workspace.status","workspace.apply"))
                        owner=ws["state"]["working"]
                        target=find_pane(owner["tree"])
                        if (ws["campaignId"]!=CID or owner["focusedPane"]!=prior or target is None or target["activeTab"]!=tab):previous=None;return None
                        tree=walk(access,gm_ref)
                        row=pick(tree,key); comparison=pick(tree,f"pane-{pane}-comparison-tab-{tab}")
                        if (pick(tree,"presenter-elapsed")["name"]!=caption
                            or pick(tree,"presenter-status")["name"]!="Paused • Live held"
                            or 20 not in pick(tree,"shell-mode-gm")["states"]
                            or pick(tree,f"pane-{pane}-focus-state")["name"]!="Background pane"
                            or pick(tree,f"t-tab-{tab}")["name"]!=label
                            or tuple(row["ref"]) not in children(access,tuple(comparison["ref"]))
                            or row["name"]!="Focus to edit" or row["role"]!=BUTTON
                            or not {ENABLED,SENSITIVE}.issubset(row["states"])
                            or ACTION not in row["interfaces"] or row.get("actions",[]).count("click")!=1):
                            previous=None;return None
                        # Re-query this actual Action object, not a cached row.
                        fresh=node(access,tuple(row["ref"]))
                        if identity(fresh)!=identity(row) or trace!=closed_wire():previous=None;return None
                        observation=(identity(fresh),tuple(comparison["ref"]),caption,trace)
                        if observation!=previous:previous=observation;return None
                        return fresh,trace,caption,ws["workspaceRevision"]
                    except (GLib.Error,AssertionError,KeyError,IndexError,json.JSONDecodeError):
                        previous=None;return None
                try:
                    row,trace,caption,revision=wait(admitted,seconds=30)
                except AssertionError:
                    (OUT/f"{key}-admission-failed.json").write_text(json.dumps(dict(key=key,expected=expected,dispatched=False),indent=2))
                    raise
                admitted_action=dict(key=key,expected=expected,ref=row["ref"],name=row["name"],role=row["role"],states=row["states"],actions=row["actions"],elapsedCaption=caption,wireRows=len(trace),workspaceRevision=revision,priorPane=prior,dispatchAttempted=True,dispatchAcknowledged=False)
                try:
                    # No further observations or input before this one action.
                    do_click(access,row)
                    admitted_action["dispatchAcknowledged"]=True
                finally:
                    with (OUT/"focus-action-admissions.jsonl").open("a") as log:
                        log.write(json.dumps(admitted_action)+"\n")
                wait(lambda:wire_count("workspace.apply")==before+1)
                assert actions()[before:]==[expected],(actions()[before:],expected)
                after=wire()
                assert after[:len(trace)]==trace
                sent=[r for r in after[len(trace):] if r["phase"]=="sent" and r["method"]=="workspace.apply"]
                ack=[r for r in after[len(trace):] if r["phase"]=="ack" and r["method"]=="workspace.apply"]
                assert len(sent)==len(ack)==1
                assert sent[0]["params"]==dict(campaignId=CID,expectedWorkspaceRevision=revision,action=expected)
                accepted=ack[0]["result"]
                assert ack[0]["ok"] and accepted["campaignId"]==CID and accepted["workspaceRevision"]==revision+1
                assert accepted["state"]["working"]["focusedPane"]==pane and find_pane(accepted["state"]["working"]["tree"])["activeTab"]==tab

            def all_text():return json.dumps(rows(),ensure_ascii=False)
            def has(canary):return canary in all_text()
            def all_summaries():
                content=all_text()
                return all(c in content for c in PRIVATE[1:])
            def held_capture(name):
                xdo("windowraise",player_wid);xdo("windowactivate","--sync",player_wid);wait(lambda:pick(walk(access,player_ref),"public-name")["name"]==PUBLIC);time.sleep(.2);capture(player_wid,name);xdo("windowactivate","--sync",gm_wid)
            wait(lambda:enabled("open-campaign"));click("open-campaign")
            wait(lambda:wire_count("campaign.open")==1);wait(all_summaries)
            def assert_summaries():
                content=all_text()
                assert all(c in content for c in PRIVATE[1:])
                assert "Archived · GM read-only comparison" in content
                assert keyed(f"focus-pane-{FP}")["name"]=="Focus archived record"
                assert "3 × 2" in content and "137" in content and "quantity 3" in content
                assert "Focus the scene for verified artwork preview." in content
                assert SCENE["image"]["url"] not in content
            assert_summaries()
            snapshot(access,gm_ref,"initial-comparisons");capture(gm_wid,"initial-comparisons")
            click("stage-npc");wait(lambda:wire_count("presentation.stage")==1);click("play");wait(lambda:wire_count("presentation.play")==1)
            player_wid=wait(lambda:window("Player preview"));player_ref=wait(lambda:native_windows(access,app_ref).get("Player preview"))
            xdo("windowmove",player_wid,1720,30)
            xdo("windowactivate","--sync",gm_wid);return_gm_after_play(access,gm_ref);click("pause");wait(lambda:wire_count("presentation.pause")==1);held_capture("held-before")
            action_click(f"focus-pane-{VP}",dict(kind="focus",tabId=VT))
            wait(lambda:has("Party inventory") and has(PRIVATE[2]) and has(PRIVATE[4]) and has(PRIVATE[5]))
            snapshot(access,gm_ref,"inventory-promoted");capture(gm_wid,"inventory-promoted")
            wait(lambda:enabled(f"focus-pane-{NP}"))
            action_click(f"focus-pane-{NP}",dict(kind="focus",tabId=NT));wait(all_summaries)
            assert_summaries()
            snapshot(access,gm_ref,"all-comparisons-held");capture(gm_wid,"all-comparisons-held")
            # Returning to the original active tab makes the named layout
            # clean again. No named-layout save is needed or sent.
            assert actions()==[dict(kind="focus",tabId=VT),dict(kind="focus",tabId=NT)]
            held_capture("held-after");same=subprocess.run(["compare","-metric","AE",str(OUT/"held-before.png"),str(OUT/"held-after.png"),"null:"],env=env,text=True,capture_output=True);assert same.returncode==0,(same.stdout,same.stderr)
            public=snapshot(access,player_ref,"held-player-tree");assert all(c not in json.dumps(public) for c in PRIVATE+[CID,FACTION["id"],ITEM["id"],SCENE["id"],str(PACKAGE)])
            click("stop");wait(lambda:wire_count("presentation.stop")==1 and not window("Player preview"));wait(lambda:enabled("open-campaign"))
            assert all(r["ok"] for r in wire() if r["phase"]=="ack"),wire()
        finally:
            for p in reversed(PROCESSES):
                if p.poll() is None:p.terminate()
            for p in reversed(PROCESSES):
                try:p.wait(timeout=8)
                except subprocess.TimeoutExpired:p.kill();p.wait()
            for f in LOGS:f.close()


proof()
# The accepted summaries do not mount an editable Inventory owner. Only the
# exact focused promotion does, and returning to the NPC unmounts it again.
for name in ("initial-comparisons", "inventory-promoted", "all-comparisons-held"):
    tree=json.loads((OUT/(name+".json")).read_text())
    editors=[row for row in tree if row["id"]=="inventory-editor"]
    assert bool(editors)==(name=="inventory-promoted")
    if editors:
        field=pick(tree,"inventory-gold-read")
        assert ("Gold: 137" in field.get("name","") or "Gold: 137" in field.get("text","")) and EDITABLE not in field["states"]
        assert not any(r["id"]=="inventory-gold" for r in tree) and pick(tree,"inventory-edit")
requests=[("campaign.open",dict(path=str(PACKAGE),expectedRevision=0)),("workspace.status",{}),("presentation.status",{}),("presentation.live",{}),("history.status",{})]
rr=[json.loads(l)["result"] for l in subprocess.check_output([HOST,"run"],input="".join(json.dumps(dict(method=m,params=p))+"\n" for m,p in requests),text=True).splitlines()]
assert rr[0]["campaign"]==BASELINE and rr[4]["history"]==HISTORY and rr[2]["status"]=="stopped" and rr[3] is None
rows=[json.loads(x) for x in WIRE.read_text().splitlines()];sent=[r for r in rows if r["phase"]=="sent"];methods=[r["method"] for r in sent]
q=json.loads(subprocess.check_output([HOST,"run"],input=json.dumps({"method":"system.describe","params":{}})+"\n",text=True))["result"]
allowed={"campaign.open","workspace.apply","presentation.stage","presentation.play","presentation.pause","presentation.stop","presentation.heartbeat","recovery.autoCheckpoint"}
assert set(methods)<=set(q["queries"])|allowed, set(methods)-set(q["queries"])-allowed
assert all(methods.count(m)==1 for m in ["presentation.stage","presentation.play","presentation.pause","presentation.stop"])
# Each batch must contain exactly the four current background destinations,
# including the whole raw inventory object (no synthetic record identity).
pairs=list(zip(rows[::2],rows[1::2],strict=True))
assert all(a["phase"]=="sent" and b["phase"]=="ack" and a["method"]==b["method"] and b["ok"] for a,b in pairs)
record_methods={"npc.get":("npcId","npc","npcs"),"faction.get":("factionId","faction","factions"),"item.get":("itemId","item","items"),"scene.get":("sceneId","scene","scenes"),"inventory.get":(None,"inventory","inventory")}
def identity(dest):
    return ("inventory","") if dest["kind"]=="inventory" else (dest["recordKind"],dest["recordId"])
def active_background(n,focused):
    if n["kind"]=="split":return active_background(n["first"],focused)+active_background(n["second"],focused)
    if n["id"]==focused:return []
    return [identity(t["destination"]) for t in n["tabs"] if t["id"]==n["activeTab"]]
batches=[]
for i in range(4,len(pairs)-1):
    if pairs[i][0]["method"]!="campaign.inspect" or pairs[i+1][0]["method"]!="workspace.status" or not all(pairs[j][0]["method"] in record_methods for j in range(i-4,i)):
        continue
    snap=pairs[i][1]["result"];workspace=pairs[i+1][1]["result"]["state"]["working"]
    received=[]
    for j in range(i-4,i):
        req,ack=pairs[j];param,key,registry=record_methods[req["method"]]
        assert ack["result"]["revision"]==snap["revision"]
        if param is None:
            assert req["params"]=={} and ack["result"][key]==snap["campaign"][registry]==INVENTORY
            received.append(("inventory",""))
        else:
            id_=req["params"][param];received.append((key,id_))
            assert ack["result"][key]==next(r for r in snap["campaign"][registry] if r["id"]==id_)
    assert sorted(received)==sorted(active_background(workspace["tree"],workspace["focusedPane"]))
    batches.append(received)
assert len(batches)>=3,batches
last_workspace=next(r["result"] for r in reversed(rows) if r["phase"]=="ack" and r["method"]=="workspace.apply")
assert rr[1]["state"]==last_workspace["state"] and not rr[1]["layoutDirty"]
held=next(r["result"] for r in rows if r["phase"]=="ack" and r["method"]=="presentation.pause")
for key in ("live","next","liveSelection","nextSelection","checkpointPaused"):
    assert rr[2][key]==held[key],(key,rr[2][key],held[key])
assert HASHES=={"host":hashlib.sha256(HOST.read_bytes()).hexdigest(),"native":hashlib.sha256(NATIVE.read_bytes()).hexdigest()}
(OUT/"report.json").write_text(json.dumps({"hashes":HASHES,"heldPixelAE":0,"verifiedComparisonBatches":batches,"workspaceActions":[r["params"]["action"] for r in sent if r["method"]=="workspace.apply"]},indent=2))
(OUT/"readback.json").write_text(json.dumps(rr,indent=2))
print("Actual private split-pane faction/item/scene/inventory comparison and held Presenter proof PASS",OUT)
