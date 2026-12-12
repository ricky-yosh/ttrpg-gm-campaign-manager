#!/usr/bin/python3
"""Actual private connected-session browsing, synthetic X11 only."""
import hashlib, json, os, select, subprocess, sys, tempfile, time
from pathlib import Path
from compact_evidence import capture_full_readback, exact_result
if os.environ.get("CAMPAIGN_CONNECTED_PROXY"):
    with subprocess.Popen([os.environ["CAMPAIGN_REAL_HOST"],"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True) as child, open(os.environ["CAMPAIGN_CONNECTED_WIRE"],"w",buffering=1) as log:
        try:
            for line in sys.stdin:
                req=json.loads(line)
                log.write(json.dumps(dict(method=req["method"],phase="sent",params=req["params"]))+"\n")
                child.stdin.write(line);child.stdin.flush()
                response=child.stdout.readline()
                if not response:break
                row=json.loads(response)
                arm=Path(os.environ["CAMPAIGN_CONNECTED_WIRE"]).parent/"hold-heartbeat"
                release=arm.with_name("release-heartbeat")
                if req["method"]=="presentation.heartbeat" and arm.exists():
                    deadline=time.monotonic()+20
                    while not release.exists():
                        assert time.monotonic()<deadline,"heartbeat release timed out"
                        time.sleep(.025)
                    arm.unlink()
                log.write(json.dumps(dict(method=req["method"],phase="ack",ok="result" in row,result=row.get("result"),
                    **capture_full_readback(child, req, row, ('campaign.open',))))+"\n")
                sys.stdout.write(response);sys.stdout.flush()
        finally:
            child.stdin.close()
    sys.exit()

from gi.repository import Gio, GLib
from presenter_mode_proof import return_gm_after_play

APP = Path(__file__).resolve().parent.parent
HOST = Path(os.environ.get("CAMPAIGN_HOST", APP.parent.parent / "target/debug/campaign")).resolve()
NATIVE = Path(os.environ.get("CAMPAIGN_NATIVE_BIN", APP / "target/debug/campaign-native")).resolve()
OUT = Path(sys.argv[1]).resolve() if len(sys.argv) >= 2 else Path(tempfile.mkdtemp(prefix="native-a11y-proof-"))
AUDIT_ONLY=sys.argv[2:]==["--audit-existing"]
assert len(sys.argv)<=2 or AUDIT_ONLY
if AUDIT_ONLY:
    assert OUT.is_dir()
    packages=list(OUT.glob("synthetic-*/synthetic.campaign"))
    assert len(packages)==1 and packages[0].resolve().is_relative_to(OUT)
    PACKAGE=packages[0]
else:
    OUT.mkdir(parents=True,exist_ok=True)
    PACKAGE=Path(tempfile.mkdtemp(prefix="synthetic-",dir=OUT))/"synthetic.campaign"
WIRE=OUT/"wire.jsonl"
HASHES={"host":hashlib.sha256(HOST.read_bytes()).hexdigest(),"native":hashlib.sha256(NATIVE.read_bytes()).hexdigest()}
def seed():
    with subprocess.Popen([HOST,"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True) as p:
        rev=serial=0
        def call(method,**params):
            nonlocal rev,serial
            serial+=1;p.stdin.write(json.dumps(dict(jsonrpc="2.0",id=serial,method=method,params=params))+"\n");p.stdin.flush()
            r=json.loads(p.stdout.readline());assert r["id"]==serial and "result" in r,r
            value=r["result"];rev=value.get("revision",rev) if isinstance(value,dict) else rev;return value
        def edit(method,**params):return call(method,expectedRevision=rev,**params)
        cid=edit("campaign.new",name="PRIVATE connected campaign")["campaign"]["id"]
        npc=edit("npc.create",name="Public guide")["npc"];npc["presentation"]["playerDescription"]="Public guide"
        npc=edit("npc.update",npcId=npc["id"],presentation=npc["presentation"],notes=[{"type":"p","children":[{"text":"PRIVATE connected note"}]}])["npc"]
        old=edit("location.create",name="Old quay")["location"];now=edit("location.create",name="New quay")["location"]
        faction=edit("faction.create",name="Private association")["faction"]
        thread=edit("thread.create",title="Private story")["thread"]
        def location(id):return {"kind":"location","locationId":id}
        def pin(id):return {"kind":"pin","mapId":id,"pinId":"same pin"}
        def map_(name,at):
            return edit("map.create",name=name,kind="City",image={"type":"img","url":"data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAQAAAAECAYAAACp8Z5+AAAAFklEQVR4nGOQS9nyH4T/MzCAMQPpAgBxxCGZy1uojAAAAABJRU5ErkJggg=="},width=4,height=4,
                pins=[{"id":"same pin","label":"Same pin","locationId":at["id"],"x":.5,"y":.5,"destinationMapId":None}])["map"]
        chart=map_("Moved chart",old);other_chart=map_("Other chart",old)
        owners={"npc":npc,"location":old,"faction":faction,"thread":thread}
        def link(kind,record,label):return {"kind":kind,"targetId":record["id"],"label":label}
        a=edit("session.create",title="Twin session",number=8,date="2026-11-12",previous=True,links=[link(k,v,"PRIVATE link "+k) for k,v in owners.items()],
            beats=[{"id":"same beat","title":"Moved plan","status":"planned","notes":[{"type":"p","children":[{"text":"Private beat note"}]}]},{"id":"direct","title":"Direct plan","status":"planned","notes":[{"type":"p","children":[{"text":"Private beat note"}]}]}])["session"]
        b=edit("session.create",title="Twin session",number=9,date="2026-11-13",links=[link("npc",npc,"PRIVATE twin")],
            beats=[{"id":"same beat","title":"Other exact plan","status":"planned","notes":[{"type":"p","children":[{"text":"Private beat note"}]}]}])["session"]
        archived=edit("session.create",title="Historical session",number=10,links=[link("npc",npc,"PRIVATE archive"),link("location",old,"PRIVATE archived place")])["session"]
        edit("record.archive",target={"kind":"session","id":archived["id"]})
        edit("session.beat.setPlace",sessionId=a["id"],beatId="same beat",place=pin(chart["id"]))
        edit("session.beat.setPlace",sessionId=a["id"],beatId="direct",place=location(old["id"]))
        edit("session.beat.setPlace",sessionId=b["id"],beatId="same beat",place=pin(other_chart["id"]))
        visits=edit("session.visit.record",sessionId=a["id"],place=pin(chart["id"]),note="PRIVATE first visit")["session"]["visits"]
        visits=edit("session.visit.record",sessionId=a["id"],place=pin(chart["id"]),note="PRIVATE second visit")["session"]["visits"]
        chart["pins"][0]["locationId"]=now["id"];chart=edit("map.update",map=chart)["map"]
        thread["originRef"]={"kind":"beat","sessionId":b["id"],"beatId":"same beat"};thread=edit("thread.update",thread=thread)["thread"]
        edit("campaign.save",path=str(PACKAGE))
        ws=call("workspace.status")
        def act(action):
            nonlocal ws
            ws=call("workspace.apply",campaignId=cid,expectedWorkspaceRevision=ws["workspaceRevision"],action=action);return ws
        tabs={}
        for key,owner in [("npc",npc),("old",old),("now",now),("faction",faction),("thread",thread)]:
            kind="location" if key in ("old","now") else key
            act(dict(kind="open",destination=dict(kind="record",recordKind=kind,recordId=owner["id"])))
            tabs[key]=ws["state"]["working"]["tree"]["activeTab"]
        act(dict(kind="focus",tabId=tabs["npc"]));act(dict(kind="saveLayout"))
        baseline=call("campaign.inspect")["campaign"]
        ids={k:v["id"] for k,v in {"npc":npc,"old":old,"now":now,"faction":faction,"thread":thread,"a":a,"b":b,"archived":archived,"chart":chart,"other_chart":other_chart}.items()}
        p.stdin.close();assert p.wait(timeout=8)==0
        return cid,tabs,baseline,ids,[v["id"] for v in visits]
if AUDIT_ONLY:
    measurements=json.loads((OUT/"measurements.json").read_text())
    assert {k:measurements[k] for k in HASHES}==HASHES
    IDS,TABS,VISITS=[measurements[k] for k in ("ids","tabs","visits")]
    BASELINE=next(exact_result(r)["campaign"] for r in map(json.loads,WIRE.read_text().splitlines()) if r["phase"]=="ack" and r["method"]=="campaign.open")
    CID=BASELINE["id"]
else:
    CID,TABS,BASELINE,IDS,VISITS=seed()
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
            env.update(CAMPAIGN_HOST=str(Path(__file__).resolve()), CAMPAIGN_REAL_HOST=str(HOST), CAMPAIGN_CONNECTED_PROXY="1", CAMPAIGN_CONNECTED_WIRE=str(WIRE))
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
            def find_ref(key):
                def descend(ref):
                    if properties(access,ref,A).get("AccessibleId","")==key:return ref
                    for child in children(access,ref):
                        if found:=descend(child):return found
                    return None
                return descend(gm_ref)
            def keyed(key):return wait(lambda:node(access,ref) if (ref:=find_ref(key)) else None)
            def click(key):
                def actionable():
                    ref=find_ref(key)
                    if ref is None:return None
                    r=node(access,ref)
                    return r if ENABLED in r["states"] and ACTION in r["interfaces"] and "click" in r.get("actions",[]) else None
                # A remounted enabled node can briefly lack Action. Only
                # read-only observation may retry; dispatch exactly once.
                do_click(access,wait(actionable))
            def exists(key): return any(r["id"]==key for r in rows())
            def enabled(key): return exists(key) and ENABLED in keyed(key)["states"]
            def wire():
                return [json.loads(l) for l in WIRE.read_text().splitlines() if l.endswith("}")]
            def workspace():
                for r in reversed(wire()):
                    if r["phase"]=="ack" and r["method"] in ("workspace.status","workspace.apply") and r["ok"]:return r["result"]
            def active():
                w=workspace();tree=w["state"]["working"]["tree"]
                assert tree["kind"]=="pane",tree
                return next(t for t in tree["tabs"] if t["id"]==tree["activeTab"])
            def destination(kind,label):return dict(kind="record",recordKind=kind,recordId=IDS[label])
            def navigate(key,expected):
                before=active()["destination"];count=wire_count("workspace.apply",sent=True)
                click(key)
                try:wait(lambda:active()["destination"]==expected,4)
                except AssertionError:
                    # A local action may race a heartbeat inert frame. Only a
                    # fresh explicit click after proving no request was sent,
                    # same accepted destination and current enabled row.
                    assert active()["destination"]==before and wire_count("workspace.apply",sent=True)==count and enabled(key)
                    click(key);wait(lambda:active()["destination"]==expected)
            def settled():return wait(lambda:enabled("check-host-state"))
            def owner(key):
                kind="location" if key in ("old","now") else key
                settled();navigate(f"t-tab-{TABS[key]}",destination(kind,key));settled()
                wait(lambda:enabled("connected-load"))
            def load(kind):
                settled();before=wire_count("session.backlinks");places=wire_count("session.placeBacklinks")
                dest=active()["destination"]
                click("connected-load")
                try:wait(lambda:wire_count("session.backlinks",sent=True)==before+1,4)
                except AssertionError:
                    # One fresh explicit read-only click only after proving
                    # a heartbeat-inert frame sent nothing and owner unchanged.
                    assert active()["destination"]==dest and wire_count("session.backlinks",sent=True)==before
                    settled();click("connected-load")
                wait(lambda:wire_count("session.backlinks")==before+1 and enabled("connected-load"))
                assert wire_count("session.placeBacklinks")==places+(kind=="location")
            def provenance(i):return keyed(f"connected-provenance-{i}").get("text") or keyed(f"connected-provenance-{i}")["name"]
            def confirm(i,label,enabled_=True):
                r=keyed(f"connected-open-{i}");assert (ENABLED in r["states"])==enabled_,r
                assert IDS[label] in provenance(i),(i,label,provenance(i))
            def open_(i,label):
                before=wire_count("workspace.apply",sent=True)
                settled();click(f"connected-open-{i}")
                wait(lambda:active()["destination"]==destination("session",label))
                assert wire_count("workspace.apply",sent=True)==before+1
                wait(lambda:not exists("connected-load"))
            wait(lambda:enabled("open-campaign"));click("open-campaign")
            wait(lambda:wire_count("campaign.open")==1 and enabled("stage-npc"))
            assert wire_count("session.backlinks",sent=True)==0
            click("stage-npc");wait(lambda:wire_count("presentation.stage")==1)
            click("play");wait(lambda:wire_count("presentation.play")==1)
            player=wait(lambda:window("Player preview"));xdo("windowmove",player,1700,30)
            xdo("windowactivate","--sync",gm_wid);return_gm_after_play(access,gm_ref);click("pause");wait(lambda:wire_count("presentation.pause")==1)
            capture(player,"held-before")
            load("npc")
            confirm(0,"a");confirm(1,"b");confirm(2,"archived",False)
            capture(gm_wid,"npc-connected")
            # Dirty page edit cannot open a stale rendered row. Cancel then
            # re-enter explicit browser; no write occurs.
            before=wire_count("workspace.apply",sent=True);settled();click("npc-edit");wait(lambda:exists("description-field"))
            assert not exists("connected-load")
            # Edit may remount its field while a passive heartbeat settles.
            # Observe the exact live editable reference and committed focus
            # before the one physical key sequence; do not replay any input.
            settled()
            def field_ready(focused=False):
                ref=find_ref("description-field")
                if ref is None:return None
                r=node(access,ref)
                return r if ({EDITABLE,ENABLED,FOCUSED} if focused else {EDITABLE,ENABLED}) <= set(r["states"]) and r.get("text")=="Public guide" else None
            r=wait(field_ready)
            assert call(access,tuple(r["ref"]),COMPONENT,"GrabFocus")[0]
            focused=wait(lambda:field_ready(True))
            assert focused["ref"]==r["ref"]
            xdo("key","--clearmodifiers","End")
            xdo("type","--clearmodifiers","--delay",40," PRIVATE DIRTY")
            wait(lambda:keyed("description-field").get("text")=="Public guide PRIVATE DIRTY")
            assert not exists("connected-open-0") and wire_count("workspace.apply",sent=True)==before
            settled();click("discard");wait(lambda:enabled("connected-load"))
            load("npc")
            # Deliberate real elapsed-only pending work; one exact deferred
            # session row opens only after the held acknowledgement.
            (OUT/"hold-heartbeat").touch()
            wait(lambda:wire_count("presentation.heartbeat",sent=True)>wire_count("presentation.heartbeat") and enabled("connected-open-1") and not enabled("connected-load"),15)
            before=wire_count("workspace.apply",sent=True)
            click("connected-open-1");time.sleep(.3)
            assert wire_count("workspace.apply",sent=True)==before
            assert wire_count("presentation.heartbeat",sent=True)>wire_count("presentation.heartbeat")
            capture(gm_wid,"deferred-connected")
            (OUT/"release-heartbeat").touch();wait(lambda:active()["destination"]==destination("session","b"))
            assert wire_count("workspace.apply",sent=True)==before+1
            settled();navigate("workspace-back",destination("npc","npc"));wait(lambda:enabled("connected-load"))
            assert not exists("connected-open-0")
            owner("old");load("location")
            # Generic a, archived; old location direct plan and two fixed
            # visits through moved pin, plus other exact map's current plan.
            confirm(0,"a");confirm(1,"archived",False);confirm(2,"a");confirm(3,"a");confirm(4,"a");confirm(5,"b")
            assert "Beat ID: direct" in provenance(2)
            assert VISITS[0] in provenance(3) and VISITS[1] in provenance(4)
            assert IDS["chart"] in provenance(3) and IDS["chart"] in provenance(4)
            assert IDS["other_chart"] in provenance(5) and "Beat ID: same beat" in provenance(5)
            assert not exists("connected-open-6")
            capture(gm_wid,"old-location-history")
            open_(4,"a")
            owner("now");load("location");confirm(0,"a")
            assert IDS["chart"] in provenance(0) and "Beat ID: same beat" in provenance(0) and not exists("connected-open-1")
            capture(gm_wid,"new-location-plan")
            open_(0,"a")
            owner("faction");load("faction");confirm(0,"a");assert not exists("connected-open-1")
            capture(gm_wid,"faction-connected");open_(0,"a")
            owner("thread");load("thread");confirm(0,"a");confirm(1,"b");assert "Beat ID: same beat" in provenance(1)
            capture(gm_wid,"thread-origin");open_(1,"b")
            capture(player,"held-after");assert (OUT/"held-before.png").read_bytes()==(OUT/"held-after.png").read_bytes()
            settled();click("stop");wait(lambda:wire_count("presentation.stop")==1 and not window("Player preview"))
            (OUT/"measurements.json").write_text(json.dumps(dict(**HASHES,ids=IDS,tabs=TABS,visits=VISITS),indent=2))
        finally:
            for p in reversed(PROCESSES):
                if p.poll() is None:p.terminate()
            for p in reversed(PROCESSES):
                try:p.wait(timeout=8)
                except subprocess.TimeoutExpired:p.kill();p.wait()
            for f in LOGS:f.close()
if not AUDIT_ONLY:proof()
requests=[("campaign.open",dict(path=str(PACKAGE),expectedRevision=0)),("campaign.inspect",{}),("workspace.status",{}),("presentation.status",{}),("presentation.live",{})]
rows=[json.loads(x) for x in subprocess.check_output([HOST,"run"],text=True,input="".join(json.dumps(dict(method=m,params=p))+"\n" for m,p in requests)).splitlines()]
assert all("result" in r for r in rows)
assert rows[1]["result"]["campaign"]==BASELINE and rows[3]["result"]["status"]=="stopped" and rows[4]["result"] is None
wire=[json.loads(l) for l in WIRE.read_text().splitlines()]
assert len(wire)%2==0 and all(a["phase"]=="sent" and b["phase"]=="ack" and a["method"]==b["method"] and b["ok"] for a,b in zip(wire[::2],wire[1::2]))
description=json.loads(subprocess.check_output([HOST,"run"],input=json.dumps(dict(method="system.describe",params={}))+ "\n",text=True))["result"]
mutations=[r["method"] for r in wire if r["phase"]=="sent" and r["method"] in description["mutations"]]
assert set(mutations)<={"campaign.open","workspace.apply","presentation.stage","presentation.play","presentation.pause","presentation.stop","presentation.heartbeat","recovery.autoCheckpoint"},mutations
actions=[r["params"]["action"] for r in wire if r["phase"]=="sent" and r["method"]=="workspace.apply"]
assert [a["destination"]["recordId"] for a in actions if a["kind"]=="open"]==[IDS[x] for x in ("b","a","a","a","b")],actions
assert [a["kind"] for a in actions]==["open","navigate","focus","open","focus","open","focus","open","focus","open"],actions
# Exact worker readback before every connected Open, independent whole raw
# session from the original synthetic baseline. Navigation is not authoring.
original_sessions={s["id"]:s for s in BASELINE["sessions"]}
for i,r in enumerate(wire):
    if r["phase"]=="sent" and r["method"]=="workspace.apply" and r["params"]["action"]["kind"]=="open":
        target=r["params"]["action"]["destination"]["recordId"]
        assert wire[i-2]["method"]==wire[i-1]["method"]=="session.get"
        assert wire[i-2]["params"]=={"sessionId":target}
        assert wire[i-1]["result"]["session"]==original_sessions[target]
last_ws=next(r["result"] for r in reversed(wire) if r["phase"]=="ack" and r["method"] in ("workspace.status","workspace.apply"))
assert rows[2]["result"]==dict(last_ws,workspaceRevision=1)
assert rows[2]["result"]["state"]["working"]["tree"]["activeTab"]==last_ws["state"]["working"]["tree"]["activeTab"]
for method in ("campaign.open","presentation.stage","presentation.play","presentation.pause","presentation.stop"):
    assert mutations.count(method)==1
held=next(r["result"] for r in wire if r["phase"]=="ack" and r["method"]=="presentation.pause")
assert held["status"]=="paused"
expected_public={"kind":"npc","name":"Public guide","description":"Public guide","portraitUrl":None}
assert held["live"]==held["next"]==expected_public
for r in wire:
    if r["phase"]=="ack" and r["method"]=="presentation.status" and r["result"]["status"]=="paused":
        assert r["result"]["live"]==held["live"] and r["result"]["next"]==held["next"] and r["result"]["presentationRevision"]==held["presentationRevision"]
assert all(r["result"] in (None,expected_public) for r in wire if r["phase"]=="ack" and r["method"]=="presentation.live")
assert (OUT/"held-before.png").read_bytes()==(OUT/"held-after.png").read_bytes()


queries=[r["params"] for r in wire if r["phase"]=="sent" and r["method"]=="session.backlinks"]
assert queries==[{"kind":kind,"targetId":IDS[key]} for kind,key in (("npc","npc"),("npc","npc"),("location","old"),("location","now"),("faction","faction"),("thread","thread"))],queries
assert [r["params"]["place"] for r in wire if r["phase"]=="sent" and r["method"]=="session.placeBacklinks"]==[{"kind":"location","locationId":IDS[k]} for k in ("old","now")]
print("PASS exact private connected sessions, fixed historical visits, typed navigation and held player",OUT)
