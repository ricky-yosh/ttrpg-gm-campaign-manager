#!/usr/bin/python3
"""Actual shared party inventory read/edit, saved projection and Undo; private synthetic X11 only."""
import hashlib, json, os, select, subprocess, sys, tempfile, time
from pathlib import Path
from compact_evidence import capture_full_readback, exact_result
if os.environ.get("CAMPAIGN_INVENTORY_PROXY"):
    with subprocess.Popen([os.environ["CAMPAIGN_REAL_HOST"],"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True) as child, open(os.environ["CAMPAIGN_INVENTORY_WIRE"],"w",buffering=1) as log:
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
OUT=Path(sys.argv[1]).resolve() if len(sys.argv)>1 else Path(tempfile.mkdtemp(prefix="native-inventory-page-"))
OUT.mkdir(parents=True,exist_ok=True)
PACKAGE=Path(tempfile.mkdtemp(prefix="synthetic-",dir=OUT))/"synthetic.campaign"
WIRE=OUT/"wire.jsonl"
HASHES={name:hashlib.file_digest(path.open("rb"),"sha256").hexdigest() for name,path in (("host",HOST),("native",NATIVE))}
ORIGINAL={"gold":7,"entries":[
    {"id":"rope-fixture","name":"Rope","kind":"item","quantity":3,"note":"Original public rope note"},
    {"id":"lamp-fixture","name":"Lamp","kind":"item","quantity":1,"note":"Public lamp note"}]}
def seed():
    with subprocess.Popen([HOST,"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True) as p:
        rev=serial=0
        def call(method,**params):
            nonlocal rev,serial
            serial+=1;p.stdin.write(json.dumps(dict(jsonrpc="2.0",id=serial,method=method,params=params))+"\n");p.stdin.flush()
            row=json.loads(p.stdout.readline());assert row["id"]==serial and "result" in row,row
            result=row["result"];rev=result.get("revision",rev) if isinstance(result,dict) else rev;return result
        def edit(method,**params):return call(method,expectedRevision=rev,**params)
        cid=edit("campaign.new",name="Synthetic shared inventory")["campaign"]["id"]
        npc=edit("npc.create",name="PRIVATE unrelated guide")["npc"]
        npc["presentation"]["gmReference"]["background"]="PRIVATE GM CONTENT"
        npc=edit("npc.update",npcId=npc["id"],presentation=npc["presentation"],
                 notes=[{"type":"p","children":[{"text":"PRIVATE NPC NOTE"}]}])["npc"]
        edit("item.create",name="PRIVATE unrelated catalog item")
        edit("inventory.update",inventory=ORIGINAL)
        edit("campaign.save",path=str(PACKAGE))
        ws=call("workspace.status")
        def action(action):
            nonlocal ws
            ws=call("workspace.apply",campaignId=cid,expectedWorkspaceRevision=ws["workspaceRevision"],action=action)
        action(dict(kind="open",destination=dict(kind="inventory")))
        tab=ws["state"]["working"]["tree"]["activeTab"]
        action(dict(kind="saveLayout"))
        baseline=call("campaign.inspect")["campaign"]
        p.stdin.close();assert p.wait(timeout=10)==0
        return cid,tab,baseline
CID,TAB,BASELINE=seed()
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
            x = launch(env, [xvfb, "-displayfd", "1", "-screen", "0", "3000x1800x24", "-nolisten", "tcp", "-ac"],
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
            env.update(CAMPAIGN_HOST=str(Path(__file__).resolve()), CAMPAIGN_REAL_HOST=str(HOST), CAMPAIGN_INVENTORY_PROXY="1", CAMPAIGN_INVENTORY_WIRE=str(WIRE))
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
            def go_top():
                xdo("mousemove","--window",gm_wid,650,700)
                xdo("click","--repeat",18,4);time.sleep(.8)
            def owner_button(key):
                go_top()
                # Wait for a successful elapsed checkpoint before a singular
                # physical action, rather than retrying an owner write.
                count=wire_count("presentation.heartbeat")
                wait(lambda:wire_count("presentation.heartbeat")>count,12)
                time.sleep(.25)
                if wire_count("presentation.play") and not wire_count("presentation.stop"):
                    hb=wire_count("presentation.heartbeat")
                    wait(lambda:wire_count("presentation.heartbeat")>hb and wire_count("presentation.heartbeat",sent=True)==wire_count("presentation.heartbeat"),15)
                wait(lambda:wire_count("recovery.autoCheckpoint",sent=True)==wire_count("recovery.autoCheckpoint"),10)
                r=wait(lambda:r if (r:=keyed(key)) and ENABLED in r["states"] else None)
                x,y,w,h=call(access,tuple(r["ref"]),COMPONENT,"GetExtents",GLib.Variant("(u)",(0,)))[0]
                assert w>0 and h>0,(key,x,y,w,h)
                xdo("mousemove",int(x+w/2),int(y+h/2));time.sleep(.1)
                assert enabled(key)
                xdo("click",1)
            def read_default():
                return enabled("inventory-edit") and not exists("inventory-gold") and exists("inventory-gold-read")
            def read_text():
                return " ".join(r.get("name","") for r in rows())
            def begin():
                owner_button("inventory-edit");wait(lambda:enabled("inventory-gold"))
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
            def no_inventory_write():
                assert wire_count("inventory.update",sent=True)==0
            def compare(a,b):
                assert subprocess.run(["compare","-metric","AE",str(OUT/(a+".png")),str(OUT/(b+".png")),"null:"],
                                      capture_output=True,text=True).returncode==0
            def new_entry():
                found=[r["id"] for r in rows() if r["id"].startswith("inventory-entry-inventory-") and r["id"].endswith("-name")]
                return found[0][len("inventory-entry-"):-len("-name")] if len(found)==1 else None
            def fill_new(name,quantity,note):
                assert not new_entry()
                n=wire_count("inventory.update",sent=True)
                # Same authority-gated local button as Apply/Cancel: go to
                # exact visible top, await acknowledged elapsed/recovery work,
                # and issue one physical click, never repeat Add.
                owner_button("inventory-add");id=wait(new_entry)
                assert wire_count("inventory.update",sent=True)==n
                key="inventory-entry-"+id
                replace(key+"-name",name)
                click(key+"-kind-material")
                replace(key+"-quantity",quantity);replace(key+"-note",note)
                return id
            wait(lambda:enabled("open-campaign"));click("open-campaign")
            wait(lambda:wire_count("campaign.open")==1 and read_default())
            capture(gm_wid,"inventory-read")
            assert not exists("inventory-add") and not exists("inventory-entry-rope-fixture-quantity")
            click("stage-inventory");wait(lambda:wire_count("presentation.stage")==1)
            click("play");wait(lambda:wire_count("presentation.play")==1)
            player_wid=wait(lambda:window("Player preview"))
            player_ref=wait(lambda:native_windows(access,app_ref).get("Player preview"))
            xdo("windowmove",player_wid,1700,30);xdo("windowactivate","--sync",gm_wid)
            return_gm_after_play(access,gm_ref)
            click("pause");wait(lambda:wire_count("presentation.pause")==1)
            wait(lambda:"Original public rope note" in player_text(player_ref))
            capture(player_wid,"held-before")
            begin()
            replace("inventory-gold","1.5")
            owner_button("inventory-apply");time.sleep(.5);no_inventory_write()
            wait(lambda:"Gold must be a whole number" in read_text())
            replace("inventory-gold","21")
            replace("inventory-entry-rope-fixture-quantity","0")
            owner_button("inventory-apply");time.sleep(.5);no_inventory_write()
            wait(lambda:"Entry quantity must be between 1" in read_text())
            replace("inventory-entry-rope-fixture-quantity","4")
            replace("inventory-entry-rope-fixture-name"," ")
            owner_button("inventory-apply");time.sleep(.5);no_inventory_write()
            wait(lambda:"Every inventory entry needs a name" in read_text())
            replace("inventory-entry-rope-fixture-name","Cancelled Rope")
            replace("inventory-entry-rope-fixture-note","Cancelled public note")
            click("inventory-entry-lamp-fixture-remove")
            canceled_id=fill_new("Cancelled wax","2","Cancelled new note")
            capture(gm_wid,"inventory-cancel-draft")
            owner_button("inventory-discard");wait(read_default);no_inventory_write()
            assert "Original public rope note" in read_text() and not exists("inventory-entry-"+canceled_id+"-name-read")
            begin()
            replace("inventory-gold","25")
            replace("inventory-entry-rope-fixture-name","Hemp cord")
            replace("inventory-entry-rope-fixture-quantity","6")
            click("inventory-entry-rope-fixture-kind-material")
            replace("inventory-entry-rope-fixture-note","Updated public cord note")
            click("inventory-entry-lamp-fixture-remove")
            new_id=fill_new("Candle wax","2","New public wax note")
            assert new_id!=canceled_id
            pending=wire_count("workspace.apply",sent=True)
            click("workspace-threads");wait(lambda:enabled("draft-nav-cancel"))
            click("draft-nav-cancel");wait(lambda:not exists("draft-nav-cancel"))
            time.sleep(.5);no_inventory_write()
            assert exists("inventory-apply") and wire_count("workspace.apply",sent=True)==pending
            capture(gm_wid,"inventory-edit")
            owner_button("inventory-apply");wait(lambda:wire_count("inventory.update")==1 and read_default())
            assert wire_count("campaign.save",sent=True)==0
            capture(player_wid,"held-after-apply");compare("held-before","held-after-apply")
            click("save-campaign");wait(lambda:wire_count("campaign.save")==1)
            capture(player_wid,"held-after-save");compare("held-before","held-after-save")
            click("resume");wait(lambda:wire_count("presentation.resume")==1)
            wait(lambda:"Updated public cord note" in player_text(player_ref) and "New public wax note" in player_text(player_ref))
            capture(player_wid,"resumed-updated")
            assert subprocess.run(["compare","-metric","AE",str(OUT/"held-before.png"),str(OUT/"resumed-updated.png"),"null:"],
                                  capture_output=True,text=True).returncode==1
            owner_button("inventory-undo");wait(lambda:wire_count("history.undo")==1 and read_default())
            assert "Updated public cord note" in player_text(player_ref)
            click("save-campaign");wait(lambda:wire_count("campaign.save")==2)
            wait(lambda:"Original public rope note" in player_text(player_ref))
            capture(player_wid,"live-restored");compare("held-before","live-restored")
            click("stop");wait(lambda:wire_count("presentation.stop")==1 and not window("Player preview"))
            capture(gm_wid,"inventory-restored")
            (OUT/"proof.json").write_text(json.dumps(dict(**HASHES,newId=new_id,canceledId=canceled_id,tab=TAB),indent=2))
        except Exception:
            # Failure evidence only; never retry an action or weaken assertions.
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
opened,whole,inventory,public,presenter,live=rpc(("campaign.open",dict(path=str(PACKAGE),expectedRevision=0)),
    ("campaign.inspect",{}),("inventory.get",{}),("presentation.inventory",{}),("presentation.status",{}),("presentation.live",{}))
from datetime import datetime
assert datetime.fromisoformat(whole["campaign"]["updatedAt"])>datetime.fromisoformat(BASELINE["updatedAt"])
assert whole["campaign"]==dict(BASELINE,updatedAt=whole["campaign"]["updatedAt"])
assert inventory["inventory"]==ORIGINAL and public==dict(kind="inventory",inventory=ORIGINAL)
assert presenter["status"]=="stopped" and live is None
wire=[json.loads(x) for x in WIRE.read_text().splitlines()]
assert all(row["ok"] for row in wire if row["phase"]=="ack")
sent=[r for r in wire if r["phase"]=="sent"]
calls=[r["method"] for r in sent]
desc,=rpc(("system.describe",{}))
allowed={"campaign.open","workspace.apply","inventory.update","campaign.save","history.undo","presentation.stage","presentation.play","presentation.pause","presentation.resume","presentation.stop","presentation.heartbeat","recovery.autoCheckpoint"}
mutations=[m for m in calls if m in desc["mutations"]]
assert set(mutations)<=allowed,mutations
for method,num in (("campaign.open",1),("inventory.update",1),("campaign.save",2),("history.undo",1),("presentation.stage",1),("presentation.play",1),("presentation.pause",1),("presentation.resume",1),("presentation.stop",1)):
    assert mutations.count(method)==num,mutations
expected={"gold":25,"entries":[{"id":"rope-fixture","name":"Hemp cord","kind":"material","quantity":6,"note":"Updated public cord note"},
    {"id":json.loads((OUT/"proof.json").read_text())["newId"],"name":"Candle wax","kind":"material","quantity":2,"note":"New public wax note"}]}
update=next(r["params"] for r in sent if r["method"]=="inventory.update")
assert update["inventory"]==expected,update
assert update["expectedRevision"]==next(r["result"]["revision"] for r in wire if r["phase"]=="ack" and r["method"]=="campaign.open")
i=calls.index("inventory.update")
assert calls[i-1]=="campaign.inspect" and calls[i+1:i+3]==["inventory.get","campaign.inspect"],calls
base=dict(kind="inventory",inventory=ORIGINAL);new=dict(kind="inventory",inventory=expected)
states=[r["result"] for r in wire if r["phase"]=="ack" and r["method"]=="presentation.status" and r["result"]["status"]=="paused"]
assert states and all(r["live"]==base and r["next"] in (base,new) for r in states) and any(r["next"]==new for r in states),states
save_rows=[exact_result(r)["campaign"] for r in wire if r["phase"]=="ack" and r["method"]=="campaign.save"]
assert [r["inventory"] for r in save_rows]==[expected,ORIGINAL]
assert all(r==dict(BASELINE,inventory=w,updatedAt=r["updatedAt"]) for r,w in zip(save_rows,(expected,ORIGINAL)))
for r in sent:
    if r["method"]!="workspace.apply":continue
    action=r["params"]["action"]
    assert action["kind"]=="setPosition" and action["tabId"]==TAB and r["params"]["campaignId"]==CID,action
    pos=action["position"]
    assert pos==dict(scrollX=0.0,scrollY=pos["scrollY"],camera=None,selectedPinId=None,selectedRecordId=None,inspector=None,catalog=None,filter=""),pos
    assert 0<=pos["scrollY"]<10_000,pos
print("PASS actual inventory read/Edit/cancel/validation, one accepted update, held Live, saved Next/Resume, Undo and fresh CLI",OUT)
