#!/usr/bin/python3
"""Actual exact private dossier artwork on private X11; synthetic campaign only."""
import base64, hashlib, io, json, os, select, shutil, subprocess, sys, tempfile, time
from pathlib import Path
if os.environ.get("CAMPAIGN_DOSSIER_ART_PROXY"):
    with subprocess.Popen([os.environ["CAMPAIGN_REAL_HOST"],"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True) as child, open(os.environ["CAMPAIGN_DOSSIER_ART_WIRE"],"w",buffering=1) as log:
        try:
            for line in sys.stdin:
                req=json.loads(line)
                log.write(json.dumps(dict(method=req["method"],phase="sent",params=req["params"]))+"\n")
                child.stdin.write(line);child.stdin.flush()
                response=child.stdout.readline()
                if not response:break
                row=json.loads(response)
                evidence=dict(method=req["method"],phase="ack",ok="result" in row,result=row.get("result"))
                if "error" in row:
                    evidence["error"]=row["error"]
                log.write(json.dumps(evidence)+"\n")
                sys.stdout.write(response);sys.stdout.flush()
        finally:
            child.stdin.close()
    sys.exit()

from gi.repository import Gio, GLib
from presenter_mode_proof import return_gm_after_play
from PIL import Image, ImageChops

APP = Path(__file__).resolve().parent.parent
HOST = Path(os.environ.get("CAMPAIGN_HOST", APP.parent.parent / "target/debug/campaign")).resolve()
NATIVE = Path(os.environ.get("CAMPAIGN_NATIVE_BIN", APP / "target/debug/campaign-native")).resolve()
OUT = Path(sys.argv[1]).resolve() if len(sys.argv) >= 2 else Path(tempfile.mkdtemp(prefix="native-a11y-proof-"))
ART_PAGE = "--npc-art-page" in sys.argv[2:]
METADATA = "--npc-metadata" in sys.argv[2:]
PAGE = "--npc-page" in sys.argv[2:] or ART_PAGE
assert len(sys.argv) <= 2 or sys.argv[2:] in (["--npc-page"], ["--npc-art-page"], ["--npc-metadata"])
OUT.mkdir(parents=True, exist_ok=True)
PACKAGE = Path(tempfile.mkdtemp(prefix="synthetic-", dir=OUT)) / "synthetic.campaign"
WIRE = OUT / "wire.jsonl"
HASHES={"host":hashlib.sha256(HOST.read_bytes()).hexdigest(),"native":hashlib.sha256(NATIVE.read_bytes()).hexdigest()}
MEASUREMENTS={}


# Distinct, high-contrast synthetic raster fixtures; no user artwork.
COLORS=dict(banner=(205,27,183),portrait=(31,181,237),token=(232,111,39),
            other=(123,223,39),location_banner=(19,214,142),location_image=(92,42,239),
            faction=(236,91,123),item=(71,162,34),border=(233,211,19))
DECODED={}
ASSETS={}
def seed():
    with subprocess.Popen([HOST,"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True) as p:
        rev=serial=0
        def call(method,**params):
            nonlocal rev,serial
            serial+=1;p.stdin.write(json.dumps(dict(jsonrpc="2.0",id=serial,method=method,params=params))+"\n");p.stdin.flush()
            row=json.loads(p.stdout.readline());assert row["id"]==serial and "result" in row,row
            r=row["result"];rev=r.get("revision",rev) if isinstance(r,dict) else rev;return r
        def edit(method,**params):return call(method,expectedRevision=rev,**params)
        def art(name,shape=(120,120),banner=False):
            raster=Image.new("RGB",shape,COLORS[name])
            if banner:
                raster.paste(COLORS["border"],(0,0,shape[0],shape[1]*3//8))
                raster.paste(COLORS["border"],(0,shape[1]*5//8,shape[0],shape[1]))
            b=io.BytesIO();raster.save(b,format="PNG")
            url=call("asset.prepareImage",base64=base64.b64encode(b.getvalue()).decode())["dataUrl"]
            raw=base64.b64decode(url.split(",",1)[1])
            decoded=Image.open(io.BytesIO(raw)).convert("RGB")
            DECODED[name]=decoded.getpixel((shape[0]//2,shape[1]//2))
            if banner:DECODED["border"]=decoded.getpixel((shape[0]//2,0))
            ASSETS[hashlib.sha256(raw).hexdigest()+".webp"]=raw
            return dict(type="img",url=url)
        cid=edit("campaign.new",name="PRIVATE synthetic dossier artwork")["campaign"]["id"]
        npc=edit("npc.create",name="Synthetic public guide")["npc"]
        npc["presentation"].update(banner=art("banner",banner=True),portrait=art("portrait",(70,100)))
        npc["presentation"]["statblock"]["tokenImage"]=art("token")
        npc["presentation"]["playerDescription"]="An ordinary guide."
        if PAGE:npc["presentation"]["gmReference"]["background"]="PRIVATE ORIGINAL REFERENCE"
        if METADATA:
            npc["presentation"]["statblock"]["data"] = {
                "name":"Private fictional reference", "armorClass":10,
                "abilityScores":{"intelligence":12,"strength":"PRIVATE_ORIGINAL_TEXT","futureAbility":[None,False,1]},
                "damageImmunities":["PRIVATE_OPAQUE_GROUP"], "features":{"future":[{"description":"PRIVATE_RETAINED_FEATURE"}]},
                "future":{"keep":[False,0,None]}}
        npc=edit("npc.update",npcId=npc["id"],presentation=npc["presentation"],notes=[{"type":"p","children":[{"text":"PRIVATE_DOSSIER_ART"}]}])["npc"]
        other=edit("npc.create",name="Synthetic other guide")["npc"]
        other["presentation"]["banner"]=art("other",banner=True)
        other=edit("npc.update",npcId=other["id"],presentation=other["presentation"])["npc"]
        loc=edit("location.create",name="Synthetic location")["location"]
        loc.update(banner=art("location_banner",banner=True),image=art("location_image",(150,60)))
        loc=edit("location.update",location=loc)["location"]
        fac=edit("faction.create",name="Synthetic faction")["faction"]
        fac["image"]=art("faction");fac=edit("faction.update",faction=fac)["faction"]
        item=edit("item.create",name="Synthetic item")["item"]
        item["image"]=art("item",(150,70));item=edit("item.update",item=item)["item"]
        edit("campaign.save",path=str(PACKAGE))
        ws=call("workspace.status")
        def act(action):
            nonlocal ws
            ws=call("workspace.apply",campaignId=cid,expectedWorkspaceRevision=ws["workspaceRevision"],action=action);return ws
        tabs={}
        for label,kind,record in (("npc","npc",npc),("other","npc",other),("location","location",loc),("faction","faction",fac),("item","item",item)):
            act(dict(kind="open",destination=dict(kind="record",recordKind=kind,recordId=record["id"])))
            tabs[label]=ws["state"]["working"]["tree"]["activeTab"]
        act(dict(kind="focus",tabId=tabs["npc"]));act(dict(kind="saveLayout"))
        baseline=call("campaign.inspect")["campaign"]
        p.stdin.close();assert p.wait(timeout=8)==0
        return cid,tabs,baseline
CID,TABS,BASELINE=seed()
REPLACEMENTS={}
if ART_PAGE:
    for slot, color, size in (("NpcBanner",(44,73,190),(120,120)), ("NpcPortrait",(19,180,86),(75,100))):
        source=PACKAGE.parent/(slot+".png")
        Image.new("RGB",size,color).save(source)
        prepared=json.loads(subprocess.check_output([HOST,"run"],text=True,input=json.dumps(dict(method="asset.prepareImage",params=dict(base64=base64.b64encode(source.read_bytes()).decode())))+"\n"))["result"]["dataUrl"]
        raw=base64.b64decode(prepared.split(",",1)[1])
        DECODED[slot]=Image.open(io.BytesIO(raw)).convert("RGB").getpixel((size[0]//2,size[1]//2))
        REPLACEMENTS[slot]=(source, dict(type="img",url=prepared),raw)

for file,raw in ASSETS.items():assert (PACKAGE/"assets"/file).read_bytes()==raw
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
        for name in ("runtime", "cache", "config", "data", "state", "home"):
            (runtime / name).mkdir(mode=0o700)
        env = dict(os.environ, XDG_RUNTIME_DIR=str(runtime / "runtime"),
                   XDG_CACHE_HOME=str(runtime / "cache"), XDG_CONFIG_HOME=str(runtime / "config"),
                   XDG_DATA_HOME=str(runtime / "data"), XDG_STATE_HOME=str(runtime / "state"),
                   HOME=str(runtime / "home"), GSETTINGS_BACKEND="memory", NO_AT_BRIDGE="0")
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
            env.update(CAMPAIGN_HOST=str(Path(__file__).resolve()), CAMPAIGN_REAL_HOST=str(HOST), CAMPAIGN_DOSSIER_ART_PROXY="1", CAMPAIGN_DOSSIER_ART_WIRE=str(WIRE))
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
            def color_box(im,name):
                color=DECODED[name]
                channels=im.convert("RGB").split()
                parts=[band.point([255 if abs(v-target)<=6 else 0 for v in range(256)]) for band,target in zip(channels,color)]
                mask=ImageChops.multiply(ImageChops.multiply(parts[0],parts[1]),parts[2])
                return mask.histogram()[255],mask.getbbox()
            def measure(wid,name,wanted,absent):
                def ready():
                    capture(wid,"sample")
                    with Image.open(OUT/"sample.png") as image:
                        boxes={n:color_box(image,n) for n in DECODED}
                    return boxes if all(boxes[n][0]>500 for n in wanted) and all(boxes[n][0]<30 for n in absent) else None
                boxes=wait(ready,30)
                capture(wid,name)
                MEASUREMENTS[name]=boxes
                return boxes
            def assert_banner(name,box):
                slot="LocationBanner" if name=="location_banner" else "NpcBanner"
                raster=keyed(f"private-art-raster-{slot}")
                assert raster["name"] and COMPONENT in raster["interfaces"],raster
                extents=call(access,tuple(raster["ref"]),COMPONENT,"GetExtents",GLib.Variant("(u)",(1,)))[0]
                x,y,w,h=extents
                if name=="location_banner":assert 3.98 < w/h < 4.02,extents
                else:assert w/h>=3.98 and h<=181,extents
                x0,y0,x1,y1=box
                # The actual center stripe excludes the WebP transition at its edges.
                assert x1-x0>=w*.95 and y1-y0>=h*.75,(box,extents)
            def owner(name,wanted):
                absent=set(DECODED)-set(wanted)
                boxes=measure(gm_wid,name,wanted,absent)
                for banner in ("banner","other","location_banner"):
                    if banner in wanted:assert_banner(banner,boxes[banner][1])
                return boxes
            wait(lambda:enabled("open-campaign"));click("open-campaign")
            wait(lambda:wire_count("campaign.open")==1 and enabled("stage-npc"))
            owner("npc-initial",["banner","portrait","token"])
            click("stage-npc");wait(lambda:wire_count("presentation.stage")==1)
            click("play");wait(lambda:wire_count("presentation.play")==1)
            player_wid=wait(lambda:window("Player preview"))
            xdo("windowmove",player_wid,1700,30)
            xdo("windowactivate","--sync",gm_wid)
            return_gm_after_play(access,gm_ref)
            click("pause");wait(lambda:wire_count("presentation.pause")==1)
            measure(player_wid,"held-before",["portrait"],set(DECODED)-{"portrait"})
            if METADATA:
                assert enabled("npc-edit") and not exists("npc-reference-stat-armorClass")
                def replace(key,value):
                    row=keyed(key);assert EDITABLE in row["states"],row
                    assert call(access,tuple(row["ref"]),COMPONENT,"GrabFocus")[0]
                    wait(lambda:FOCUSED in keyed(key)["states"])
                    xdo("key","ctrl+a");xdo("type","--clearmodifiers",value)
                    wait(lambda:keyed(key).get("text")==value)
                def go_top():
                    xdo("mousemove","--window",gm_wid,600,700)
                    xdo("click","--repeat",18,4)
                    time.sleep(.8)
                def owner_button(key):
                    # Let the actual viewport settle before a single action.
                    # Elapsed presenter checkpoint frames can temporarily
                    # disable controls: never retry an admitted owner write.
                    go_top()
                    r=wait(lambda:r if (r:=keyed(key)) and ENABLED in r["states"] else None)
                    x,y,w,h=call(access,tuple(r["ref"]),COMPONENT,"GetExtents",GLib.Variant("(u)",(0,)))[0]
                    assert w>0 and h>0
                    xdo("mousemove",int(x+w/2),int(y+h/2))
                    # Synchronize after one observed elapsed checkpoint, not
                    # a host mutation or retry; the next worker heartbeat
                    # cannot race the same frame. The real pointer action
                    # remains singular.
                    counter=wire_count("presentation.heartbeat")
                    wait(lambda:wire_count("presentation.heartbeat")>counter,10)
                    time.sleep(.3)
                    r=wait(lambda:r if (r:=keyed(key)) and ENABLED in r["states"] else None)
                    x,y,w,h=call(access,tuple(r["ref"]),COMPONENT,"GetExtents",GLib.Variant("(u)",(0,)))[0]
                    assert w>0 and h>0
                    xdo("mousemove",int(x+w/2),int(y+h/2))
                    time.sleep(.1)
                    assert enabled(key)
                    xdo("click",1)
                def begin():
                    go_top()
                    click("npc-edit");wait(lambda:enabled("npc-reference-stat-armorClass"))
                prefix="npc-reference-stat-"
                begin()
                replace(prefix+"armorClass","99")
                replace(prefix+"abilityScores-strength","PRIVATE_CANCELLED")
                capture(gm_wid,"metadata-cancel")
                assert wire_count("npc.update",sent=True)==0
                owner_button("discard");wait(lambda:enabled("npc-edit") and not exists(prefix+"armorClass"))
                begin()
                assert keyed(prefix+"armorClass")["text"]=="10"
                assert keyed(prefix+"abilityScores-strength")["text"]=="PRIVATE_ORIGINAL_TEXT"
                assert not exists(prefix+"challenge")
                click("npc-reference-statistics-optional")
                wait(lambda:enabled(prefix+"challenge"))
                replace(prefix+"armorClass","11")
                replace(prefix+"abilityScores-intelligence","13.5")
                replace(prefix+"abilityScores-strength","PRIVATE_LITERAL_STRING")
                replace(prefix+"challenge","PRIVATE_FICTIONAL_DESCRIPTION")
                assert not exists(prefix+"damageImmunities") and not exists(prefix+"features")
                assert wire_count("npc.update",sent=True)==0 and wire_count("campaign.save",sent=True)==0
                capture(gm_wid,"metadata-edit")
                owner_button("apply");wait(lambda:wire_count("npc.update")==1 and enabled("npc-edit"))
                assert wire_count("campaign.save",sent=True)==0
                owner_button("npc-history-undo");wait(lambda:wire_count("history.undo")==1 and enabled("npc-edit"))
                begin()
                assert keyed(prefix+"armorClass")["text"]=="10"
                assert keyed(prefix+"abilityScores-intelligence")["text"]=="12"
                assert keyed(prefix+"abilityScores-strength")["text"]=="PRIVATE_ORIGINAL_TEXT"
                assert not exists(prefix+"challenge")
                owner_button("discard");wait(lambda:enabled("npc-edit"))
                owner_button("npc-history-redo");wait(lambda:wire_count("history.redo")==1 and enabled("npc-edit"))
                assert wire_count("campaign.save",sent=True)==0
                click("save-campaign");wait(lambda:wire_count("campaign.save")==1)
                wait(lambda:enabled("npc-edit"))
                measure(player_wid,"held-after-save",["portrait"],set(DECODED)-{"portrait"})
                assert ImageChops.difference(Image.open(OUT/"held-before.png").convert("RGB"),Image.open(OUT/"held-after-save.png").convert("RGB")).getbbox() is None
                begin()
                assert keyed(prefix+"armorClass")["text"]=="11"
                assert keyed(prefix+"abilityScores-intelligence")["text"]=="13.5"
                assert keyed(prefix+"abilityScores-strength")["text"]=="PRIVATE_LITERAL_STRING"
                assert keyed(prefix+"challenge")["text"]=="PRIVATE_FICTIONAL_DESCRIPTION"
                owner_button("discard");wait(lambda:enabled("npc-edit"))
                click("stop");wait(lambda:wire_count("presentation.stop")==1 and not window("Player preview"))
                (OUT/"measurements.json").write_text(json.dumps(dict(measurements=MEASUREMENTS,**HASHES),indent=2))
                return
            if PAGE:
                assert not exists("description-field") and enabled("npc-edit")
                assert not exists("npc-notes-structure-toggle") and not exists("npc-reference-gm-background")
                wide=owner("npc-page-wide-read",["banner","portrait","token"])
                assert wide["portrait"][1][0] + 200 < wide["token"][1][0],wide
                assert wide["banner"][1][0] < wide["token"][1][0] < wide["banner"][1][2]-200
                def replace(key,value):
                    row=keyed(key);assert EDITABLE in row["states"],row
                    assert call(access,tuple(row["ref"]),COMPONENT,"GrabFocus")[0]
                    wait(lambda:FOCUSED in keyed(key)["states"])
                    xdo("key","ctrl+a");xdo("type","--clearmodifiers",value)
                    wait(lambda:keyed(key).get("text")==value)
                def page_top():
                    xdo("mousemove","--window",gm_wid,600,700)
                    xdo("click","--repeat",10,4)
                    time.sleep(1.0)
                def passive_ready():
                    if wire_count("presentation.play") and not wire_count("presentation.stop"):
                        hb=wire_count("presentation.heartbeat")
                        wait(lambda:wire_count("presentation.heartbeat")>hb and wire_count("presentation.heartbeat",sent=True)==wire_count("presentation.heartbeat"),15)
                    wait(lambda:wire_count("recovery.autoCheckpoint",sent=True)==wire_count("recovery.autoCheckpoint"),10)
                def page_button(key):
                    # Real pointer click in the actual presented viewport.
                    page_top()
                    passive_ready()
                    row=wait(lambda:row if (row:=keyed(key)) and ENABLED in row["states"] else None)
                    x,y,w,h=call(access,tuple(row["ref"]),COMPONENT,"GetExtents",GLib.Variant("(u)",(0,)))[0]
                    assert w>0 and h>0,(key,x,y,w,h)
                    xdo("mousemove",int(x+w/2),int(y+h/2));xdo("click",1)
                if ART_PAGE:
                    assert not enabled("artwork-slot-NpcBanner")
                def stage_slot(slot, *, cancel=False):
                    click("artwork-slot-"+slot)
                    try:wait(lambda:exists("record-artwork-path"),3)
                    except AssertionError:
                        assert exists("description-field") and enabled("artwork-slot-"+slot) and wire_count("npc.update",sent=True)==0
                        click("artwork-slot-"+slot)
                        wait(lambda:exists("record-artwork-path"))
                    if slot=="NpcToken":
                        # Local, idempotent removal staging can race the elapsed
                        # checkpoint's inert frame. No retry of a host mutation.
                        click("record-artwork-remove")
                        try:wait(lambda:enabled("record-artwork-apply"),3)
                        except AssertionError:
                            assert enabled("record-artwork-remove") and wire_count("npc.update",sent=True)==0
                            click("record-artwork-remove")
                    else:
                        replace("record-artwork-path",str(REPLACEMENTS[slot][0]))
                        passive_ready()
                        click("record-artwork-prepare")
                    try:wait(lambda:enabled("record-artwork-apply"))
                    except AssertionError:
                        capture(gm_wid,"failed-prepare-"+slot)
                        (OUT/("failed-prepare-"+slot+".json")).write_text(json.dumps(rows(),indent=2))
                        raise
                    capture(gm_wid,"prepared-"+slot+("-cancel" if cancel else ""))
                    assert wire_count("npc.update",sent=True)==0
                    assert wire_count("campaign.save",sent=True)==0
                    passive_ready()
                    click("record-artwork-discard" if cancel else "record-artwork-apply")
                    wait(lambda:enabled("description-field"))
                    assert wire_count("npc.update",sent=True)==0
                click("npc-edit");wait(lambda:enabled("description-field"))
                replace("description-field","Never committed")
                replace("npc-reference-gm-background","PRIVATE CANCELLED")
                replace("npc-notes-leaf-0-c0","PRIVATE CANCELLED NOTE")
                if ART_PAGE:
                    stage_slot("NpcBanner")
                    stage_slot("NpcPortrait",cancel=True)
                    stage_slot("NpcToken")
                capture(gm_wid,"npc-page-dirty-cancel")
                assert wire_count("npc.update",sent=True)==0
                page_button("discard");wait(lambda:enabled("npc-edit") and not exists("description-field"))
                assert wire_count("npc.update",sent=True)==0
                click("npc-edit");wait(lambda:enabled("description-field"))
                replace("description-field","An updated public guide.")
                replace("npc-reference-gm-background","PRIVATE EDITED REFERENCE")
                replace("npc-notes-leaf-0-c0","PRIVATE EDITED NOTE")
                if ART_PAGE:
                    stage_slot("NpcBanner")
                    stage_slot("NpcPortrait")
                    stage_slot("NpcToken")
                    click("save-campaign")
                    time.sleep(.5)
                    assert wire_count("npc.update",sent=True)==0 and wire_count("campaign.save",sent=True)==0
                assert wire_count("npc.update",sent=True)==0
                capture(gm_wid,"npc-page-wide-edit")
                page_button("apply");wait(lambda:wire_count("npc.update")==1 and enabled("npc-edit"))
                def next_view(name, color, description):
                    click("shell-mode-presenter")
                    wait(lambda:enabled("preview-next"))
                    click("preview-next")
                    wait(lambda:any(row["name"]==description for row in rows()))
                    measure(gm_wid,name,[color],set(DECODED)-{color})
                    click("shell-mode-gm")
                    wait(lambda:enabled("npc-edit"))
                def art_page_save_once(before):
                    # Actual Save after accepted owner work (not the
                    # deliberately blocked Save while local artwork is staged).
                    # Observe exact settled heartbeat, current GM/read scope,
                    # dirty state and one stable enabled Action before dispatch.
                    heartbeat_before=wire_count("presentation.heartbeat")
                    previous=None
                    def admitted():
                        nonlocal previous
                        last=previous
                        previous=None
                        rows_wire=[json.loads(x) for x in WIRE.read_text().splitlines() if x.endswith("}")]
                        if len(rows_wire)%2 or any(a["phase"]!="sent" or b["phase"]!="ack"
                                or a["method"]!=b["method"] or not b["ok"]
                                for a,b in zip(rows_wire[::2],rows_wire[1::2],strict=True)):
                            return None
                        if wire_count("presentation.heartbeat")<=heartbeat_before:
                            return None
                        if wire_count("campaign.save",sent=True)!=before or wire_count("campaign.save")!=before:
                            return None
                        heartbeat=next(r for r in reversed(rows_wire) if r["phase"]=="ack" and r["method"]=="presentation.heartbeat")
                        elapsed=heartbeat["result"]["elapsedMs"]
                        label=f"Checkpoint elapsed: {elapsed//1000} s"
                        if (keyed("presenter-elapsed")["name"]!=label
                                or keyed("presenter-status")["name"]!="Paused • Live held"
                                or 20 not in keyed("shell-mode-gm")["states"]
                                or keyed("dirty-indicator")["name"]!="UNSAVED CHANGES"
                                or not enabled("npc-edit") or exists("description-field")):
                            return None
                        save=keyed("save-campaign")
                        ref=tuple(save["ref"])
                        current=node(access,ref)
                        if (current["id"]!="save-campaign" or current["ref"]!=save["ref"]
                                or ENABLED not in current["states"] or current.get("actions",[]).count("click")!=1
                                or keyed("save-campaign")["ref"]!=save["ref"]
                                or [json.loads(x) for x in WIRE.read_text().splitlines() if x.endswith("}")]!=rows_wire):
                            return None
                        previous=(ref,label,elapsed,len(rows_wire))
                        if previous!=last:
                            return None
                        return current,dict(beforeSave=before,heartbeatBefore=heartbeat_before,
                            heartbeatAfter=wire_count("presentation.heartbeat"),elapsedMs=elapsed,elapsedLabel=label,
                            ref=list(ref),wireRows=len(rows_wire),singleDispatch=True)
                    save,admission=wait(admitted,seconds=30)
                    do_click(access,save)
                    (OUT/f"art-page-save-{before+1}-admission.json").write_text(json.dumps(admission,indent=2)+"\n")
                    wait(lambda:wire_count("campaign.save",sent=True)==before+1 and wire_count("campaign.save")==before+1)
                if ART_PAGE:
                    owner("npc-page-working-art",["NpcBanner","NpcPortrait"])
                    assert wire_count("campaign.save",sent=True)==0
                    next_view("next-before-save","portrait","An ordinary guide.")
                if ART_PAGE:
                    art_page_save_once(0)
                else:
                    click("save-campaign");wait(lambda:wire_count("campaign.save")==1)
                if ART_PAGE:
                    next_view("next-after-save","NpcPortrait","An updated public guide.")
                measure(player_wid,"held-after-save",["portrait"],set(DECODED)-{"portrait"})
                assert subprocess.run(["compare","-metric","AE",str(OUT/"held-before.png"),str(OUT/"held-after-save.png"),"null:"],capture_output=True,text=True).returncode==0
                page_button("npc-history-undo");wait(lambda:wire_count("history.undo")==1 and enabled("npc-edit"))
                if ART_PAGE:
                    owner("npc-page-undo-art",["banner","portrait","token"])
                    page_button("npc-history-redo");wait(lambda:wire_count("history.redo")==1 and enabled("npc-edit"))
                    owner("npc-page-redo-art",["NpcBanner","NpcPortrait"])
                    art_page_save_once(1)
                    measure(player_wid,"held-after-redo-save",["portrait"],set(DECODED)-{"portrait"})
                    shutil.copytree(PACKAGE, PACKAGE.parent/"saved-edited-copy.campaign")
                    page_button("npc-history-undo");wait(lambda:wire_count("history.undo")==2 and enabled("npc-edit"))
                if ART_PAGE:
                    art_page_save_once(2)
                else:
                    click("save-campaign");wait(lambda:wire_count("campaign.save")==2)
                wait(lambda:enabled("npc-edit"))
                assert not exists("description-field")
                # Actual native window resize and reflow; use pane width, not whole window.
                xdo("windowsize",gm_wid,1050,1500)
                def narrow_ready(name):
                    boxes=owner(name,["banner","portrait","token"])
                    return boxes if abs(boxes["portrait"][1][0]-boxes["token"][1][0])<40 else None
                narrow=wait(lambda:narrow_ready("npc-page-narrow-read"),30)
                assert abs(narrow["portrait"][1][0]-narrow["token"][1][0])<40,narrow
                assert narrow["portrait"][1][1]<narrow["token"][1][1],narrow
                xdo("windowsize",gm_wid,1600,1500)
                wait(lambda:owner("npc-page-restored-wide",["banner","portrait","token"])["token"][1][0] > wide["portrait"][1][0]+200)
                # Splitting a wide native window creates a narrow active pane.
                click("split-right-2");wait(lambda:wire_count("workspace.apply")>=1)
                split=wait(lambda:narrow_ready("npc-page-split-narrow"),30)
                assert abs(split["portrait"][1][0]-split["token"][1][0])<40,split
                assert split["portrait"][1][1]<split["token"][1][1],split
                measure(player_wid,"held-after",["portrait"],set(DECODED)-{"portrait"})
                assert subprocess.run(["compare","-metric","AE",str(OUT/"held-before.png"),str(OUT/"held-after.png"),"null:"],capture_output=True,text=True).returncode==0
                click("stop");wait(lambda:wire_count("presentation.stop")==1 and not window("Player preview"))
                (OUT/"measurements.json").write_text(json.dumps(dict(measurements=MEASUREMENTS,**HASHES),indent=2))
                return
            click(f"t-tab-{TABS['other']}");owner("other-npc",["other"])
            click(f"t-tab-{TABS['location']}");owner("location",["location_banner","location_image"])
            click(f"t-tab-{TABS['faction']}");owner("faction",["faction"])
            click(f"t-tab-{TABS['item']}");owner("item",["item"])
            click(f"t-tab-{TABS['npc']}");owner("npc-return",["banner","portrait","token"])
            click(f"close-tab-{TABS['npc']}")
            wait(lambda:not exists(f"t-tab-{TABS['npc']}"))
            measure(gm_wid,"npc-closed",[],["banner","portrait","token","border"])
            click("workspace-reopen");owner("npc-reopened",["banner","portrait","token"])
            click("shell-mode-presenter")
            time.sleep(.8)
            click("shell-mode-gm");owner("npc-mode-restored",["banner","portrait","token"])
            measure(player_wid,"held-after",["portrait"],set(DECODED)-{"portrait"})
            assert subprocess.run(["compare","-metric","AE",str(OUT/"held-before.png"),str(OUT/"held-after.png"),"null:"],capture_output=True,text=True).returncode==0
            click("stop");wait(lambda:wire_count("presentation.stop")==1 and not window("Player preview"))
            (OUT/"measurements.json").write_text(json.dumps(dict(measurements=MEASUREMENTS,**HASHES),indent=2))
        except Exception:
            if METADATA and 'gm_wid' in locals():
                try:
                    capture(gm_wid,"metadata-failed")
                    (OUT/"metadata-failed-tree.json").write_text(json.dumps(rows(),indent=2))
                except Exception:
                    pass
            raise
        finally:
            for p in reversed(PROCESSES):
                if p.poll() is None:p.terminate()
            for p in reversed(PROCESSES):
                try:p.wait(timeout=8)
                except subprocess.TimeoutExpired:p.kill();p.wait()
            for f in LOGS:f.close()

proof()
requests=[("campaign.open",dict(path=str(PACKAGE),expectedRevision=0)),("campaign.inspect",{}),("presentation.status",{}),("presentation.live",{})]
rows=[json.loads(x) for x in subprocess.check_output([HOST,"run"],text=True,input="".join(json.dumps(dict(method=m,params=p))+"\n" for m,p in requests)).splitlines()]
assert all("result" in row for row in rows),rows
actual=rows[1]["result"]["campaign"]
if PAGE:
    # Two explicit saves necessarily advance package updatedAt. Every other
    # campaign value, including all exact raw owner records, must match.
    from datetime import datetime
    assert datetime.fromisoformat(actual["updatedAt"])>datetime.fromisoformat(BASELINE["updatedAt"])
    assert actual==dict(BASELINE,updatedAt=actual["updatedAt"])
elif METADATA:
    from datetime import datetime
    assert datetime.fromisoformat(actual["updatedAt"])>datetime.fromisoformat(BASELINE["updatedAt"])
    expected=json.loads(json.dumps(BASELINE))
    data=expected["npcs"][0]["presentation"]["statblock"]["data"]
    data["armorClass"]=11
    data["abilityScores"]["intelligence"]=13.5
    data["abilityScores"]["strength"]="PRIVATE_LITERAL_STRING"
    data["challenge"]="PRIVATE_FICTIONAL_DESCRIPTION"
    assert actual==dict(expected,updatedAt=actual["updatedAt"])
    assert type(actual["npcs"][0]["presentation"]["statblock"]["data"]["armorClass"]) is int
    assert type(actual["npcs"][0]["presentation"]["statblock"]["data"]["abilityScores"]["intelligence"]) is float
else:assert actual==BASELINE
assert rows[2]["result"]["status"]=="stopped" and rows[3]["result"] is None
for file,raw in ASSETS.items():assert (PACKAGE/"assets"/file).read_bytes()==raw
wire=[json.loads(x) for x in WIRE.read_text().splitlines()]
assert all(row["ok"] for row in wire if row["phase"]=="ack")
description=json.loads(subprocess.check_output([HOST,"run"],input=json.dumps(dict(method="system.describe",params={}))+"\n",text=True))["result"]
mutations=[row["method"] for row in wire if row["phase"]=="sent" and row["method"] in description["mutations"]]
allowed={"campaign.open","workspace.apply","presentation.stage","presentation.play","presentation.pause","presentation.stop","presentation.heartbeat","recovery.autoCheckpoint"}
if PAGE:
    allowed|={"npc.update","campaign.save","history.undo"}
    if ART_PAGE:
        allowed.add("history.redo")
        assert mutations.count("npc.update")==1 and mutations.count("history.undo")==2 and mutations.count("history.redo")==1 and mutations.count("campaign.save")==3,mutations
    else:
        assert mutations.count("npc.update")==1 and mutations.count("history.undo")==1 and mutations.count("campaign.save")==2,mutations
    update=next(row["params"] for row in wire if row["phase"]=="sent" and row["method"]=="npc.update")
    original=BASELINE["npcs"][0]
    expected=json.loads(json.dumps(original))
    expected["presentation"]["playerDescription"]="An updated public guide."
    expected["presentation"]["gmReference"]["background"]="PRIVATE EDITED REFERENCE"
    expected["notes"][0]["children"][0]["text"]="PRIVATE EDITED NOTE"
    if ART_PAGE:
        expected["presentation"]["banner"]=REPLACEMENTS["NpcBanner"][1]
        expected["presentation"]["portrait"]=REPLACEMENTS["NpcPortrait"][1]
        expected["presentation"]["statblock"]["tokenImage"]=None
        for _,(_,_,raw) in REPLACEMENTS.items():
            assert (PACKAGE/"assets"/(hashlib.sha256(raw).hexdigest()+".webp")).read_bytes()==raw
    assert update["npcId"]==original["id"] and update["presentation"]==expected["presentation"] and update["notes"]==expected["notes"],update
    saved=[r["result"]["campaign"] for r in wire if r["phase"]=="ack" and r["method"]=="campaign.save"]
    assert len(saved)==(3 if ART_PAGE else 2) and saved[0]["npcs"]==[expected,*BASELINE["npcs"][1:]]
    if ART_PAGE:
        assert saved[1]["npcs"]==saved[0]["npcs"]
        reopened_rows=[json.loads(x) for x in subprocess.check_output([HOST,"run"],text=True,input="".join(json.dumps(dict(method=m,params=p))+"\n" for m,p in [("campaign.open",dict(path=str(PACKAGE.parent/"saved-edited-copy.campaign"),expectedRevision=0)),("campaign.inspect",{})])).splitlines()]
        assert all("result" in row for row in reopened_rows),reopened_rows
        assert reopened_rows[1]["result"]["campaign"]["npcs"]==saved[1]["npcs"]
        for _,(_,_,raw) in REPLACEMENTS.items():
            assert (PACKAGE.parent/"saved-edited-copy.campaign"/"assets"/(hashlib.sha256(raw).hexdigest()+".webp")).read_bytes()==raw
    assert saved[-1]["npcs"]==BASELINE["npcs"]
    held={"kind":"npc","name":original["name"],"description":original["presentation"]["playerDescription"],
          "portraitUrl":original["presentation"]["portrait"]["url"]}
    updated=dict(held,description="An updated public guide.")
    if ART_PAGE:updated["portraitUrl"]=REPLACEMENTS["NpcPortrait"][1]["url"]
    states=[r["result"] for r in wire if r["phase"]=="ack" and r["method"]=="presentation.status" and r["result"]["status"]=="paused"]
    assert states and all(r["live"]==held and r["next"] in (held,updated) for r in states),states
    assert any(r["next"]==updated for r in states) and states[-1]["next"]==held,states
    if ART_PAGE:
        first_save=next(i for i,r in enumerate(wire) if r["phase"]=="ack" and r["method"]=="campaign.save")
        before_save=[r["result"] for r in wire[:first_save] if r["phase"]=="ack" and r["method"] in ("presentation.status","presentation.pause") and r["result"]["status"]=="paused"]
        assert before_save and all(r["next"]==held for r in before_save),before_save
    workspace=[r["params"] for r in wire if r["phase"]=="sent" and r["method"]=="workspace.apply"]
    assert workspace and all(r["campaignId"]==CID for r in workspace),workspace
    assert workspace[-1]["action"]==dict(kind="split",tabId=TABS["npc"],targetPaneId=2,axis="horizontal",side="after"),workspace
    assert [r["expectedWorkspaceRevision"] for r in workspace]==list(range(workspace[0]["expectedWorkspaceRevision"],workspace[0]["expectedWorkspaceRevision"]+len(workspace))),workspace
    for row in workspace[:-1]:
        action=row["action"]
        assert action["kind"]=="setPosition" and action["tabId"]==TABS["npc"],action
        position=action["position"]
        assert position==dict(scrollX=0.0,scrollY=position["scrollY"],camera=None,selectedPinId=None,selectedRecordId=None,inspector=None,catalog=None,filter=""),position
        assert 0<=position["scrollY"]<10_000,position
if METADATA:
    allowed|={"npc.update","campaign.save","history.undo","history.redo"}
    assert all(mutations.count(m)==1 for m in ("npc.update","campaign.save","history.undo","history.redo")),mutations
    assert [m for m in mutations if m in {"npc.update","campaign.save","history.undo","history.redo"}]==["npc.update","history.undo","history.redo","campaign.save"],mutations
    original=BASELINE["npcs"][0]
    edited=expected["npcs"][0]
    update=next(r["params"] for r in wire if r["phase"]=="sent" and r["method"]=="npc.update")
    assert update["npcId"]==original["id"] and update["presentation"]==edited["presentation"] and update["notes"]==edited["notes"]
    for method, target in (("history.undo",original),("history.redo",edited)):
        i=next(i for i,r in enumerate(wire) if r["phase"]=="ack" and r["method"]==method)
        observed=next(r["result"]["npc"] for r in wire[i+1:] if r["phase"]=="ack" and r["method"]=="npc.get")
        assert observed==target,(method,observed,target)
    saved=next(r["result"]["campaign"] for r in wire if r["phase"]=="ack" and r["method"]=="campaign.save")
    assert saved["npcs"]==expected["npcs"]
    held={"kind":"npc","name":original["name"],"description":original["presentation"]["playerDescription"],"portraitUrl":original["presentation"]["portrait"]["url"]}
    states=[r["result"] for r in wire if r["phase"]=="ack" and r["method"]=="presentation.status" and r["result"]["status"]=="paused"]
    assert states and all(r["live"]==held and r["next"]==held for r in states),states
    public=json.loads(subprocess.check_output([HOST,"run"],text=True,input="".join(json.dumps(dict(method=m,params=p))+"\n" for m,p in [("campaign.open",dict(path=str(PACKAGE),expectedRevision=0)),("presentation.npc",dict(npcId=original["id"]))])).splitlines()[-1])["result"]
    assert public==held,public
    workspace=[(i,r["params"]) for i,r in enumerate(wire) if r["phase"]=="sent" and r["method"]=="workspace.apply"]
    statuses=[r["result"] for r in wire if r["phase"]=="ack" and r["method"]=="workspace.status"]
    assert statuses
    # Focus-induced viewport scroll can be coalesced back to zero before
    # the persistence debounce; if no writes occur, require unchanged
    # independent statuses. Otherwise audit every emitted exact position.
    previous_revision=statuses[0]["workspaceRevision"]
    positions=[]
    for i,params in workspace:
        action=params["action"]
        assert params==dict(campaignId=CID,expectedWorkspaceRevision=previous_revision,
                            action=dict(kind="setPosition",tabId=TABS["npc"],position=action["position"])),params
        position=action["position"]
        assert position==dict(scrollX=0.0,scrollY=position["scrollY"],camera=None,selectedPinId=None,selectedRecordId=None,inspector=None,catalog=None,filter=""),position
        assert 0<=position["scrollY"]<10_000,position
        positions.append(position["scrollY"])
        assert [(r["phase"],r["method"]) for r in wire[i-2:i+4]]==[
            ("sent","workspace.status"),("ack","workspace.status"),("sent","workspace.apply"),
            ("ack","workspace.apply"),("sent","workspace.status"),("ack","workspace.status")]
        before=wire[i-1]["result"];after=wire[i+1]["result"];observed=wire[i+3]["result"]
        assert after==observed and before["workspaceRevision"]==previous_revision
        assert after["workspaceRevision"]==previous_revision+1
        expected_working=json.loads(json.dumps(before["state"]["working"]))
        tree=expected_working["tree"]
        assert tree["kind"]=="pane" and tree["activeTab"]==TABS["npc"]
        assert expected_working["focusedPane"]==tree["id"]
        tab=next(t for t in tree["tabs"] if t["id"]==TABS["npc"])
        assert tab["destination"]==dict(kind="record",recordKind="npc",recordId=original["id"])
        tab["position"]=position
        assert after["state"]["working"]==expected_working
        previous_revision+=1
    if positions:assert max(positions)>0 and positions[-1]==0,positions
    else:assert all(status==statuses[0] for status in statuses)
assert set(mutations)<=allowed,mutations
assert all(mutations.count(m)==1 for m in ("campaign.open","presentation.stage","presentation.play","presentation.pause","presentation.stop")),mutations
print("PASS private literal metadata draft/save/reopen and held player isolation" if METADATA else "PASS explicit NPC page edit/cancel/apply/Undo, actual pane reflow and held player isolation" if PAGE else "PASS exact private seven-slot dossier rasters and held player pixel isolation; fresh campaign and assets unchanged",OUT)
