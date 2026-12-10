#!/usr/bin/python3
"""Actual explicit location/faction whole-dossier drafts, synthetic private X11."""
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
                log.write(json.dumps(dict(method=req["method"],phase="ack",ok="result" in row,result=row.get("result")))+"\n")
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
OUT.mkdir(parents=True, exist_ok=True)
PACKAGE = Path(tempfile.mkdtemp(prefix="synthetic-", dir=OUT)) / "synthetic.campaign"
WIRE = OUT / "wire.jsonl"
HASHES={"host":hashlib.sha256(HOST.read_bytes()).hexdigest(),"native":hashlib.sha256(NATIVE.read_bytes()).hexdigest()}
MEASUREMENTS={}


# Distinct, high-contrast synthetic raster fixtures; no user artwork.
COLORS=dict(location_banner=(19,214,142),location_image=(92,42,239),faction=(236,91,123),border=(233,211,19))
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
        npc=edit("npc.create",name="Synthetic linked person")["npc"]
        loc=edit("location.create",name="Synthetic location")["location"]
        fac=edit("faction.create",name="Synthetic faction")["faction"]
        parent=edit("location.create",name="Synthetic parent")["location"]
        loc.update(banner=art("location_banner",banner=True),image=art("location_image",(150,60)),
                   parentId=parent["id"],publicDescription="Old public place.",gmNotes="PRIVATE OLD PLACE",
                   locationType="Village",tags=["historical","label"],partyKnowledge="unknown")
        loc["gmReference"]["background"]="PRIVATE ORIGINAL HISTORY"
        loc["associatedNpcs"]=[dict(targetId=npc["id"],label="Exact historical label")]
        loc["associatedFactions"]=[dict(targetId=fac["id"],label="Exact association")]
        loc=edit("location.update",location=loc)["location"]
        fac.update(image=art("faction"),description="Old public faction.",gmNotes="PRIVATE OLD FACTION")
        fac=edit("faction.update",faction=fac)["faction"]
        edit("campaign.save",path=str(PACKAGE))
        ws=call("workspace.status")
        def act(action):
            nonlocal ws
            ws=call("workspace.apply",campaignId=cid,expectedWorkspaceRevision=ws["workspaceRevision"],action=action);return ws
        tabs={}
        for label,kind,record in (("location","location",loc),("faction","faction",fac)):
            act(dict(kind="open",destination=dict(kind="record",recordKind=kind,recordId=record["id"])))
            tabs[label]=ws["state"]["working"]["tree"]["activeTab"]
        act(dict(kind="focus",tabId=tabs["location"]));act(dict(kind="saveLayout"))
        baseline=call("campaign.inspect")["campaign"]
        p.stdin.close();assert p.wait(timeout=8)==0
        return cid,tabs,baseline
CID,TABS,BASELINE=seed()
REPLACEMENTS={}
for slot, color, size in (("LocationBanner",(44,73,190),(120,120)), ("LocationImage",(19,180,86),(150,60)), ("FactionImage",(56,201,220),(100,100))):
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
            def click_action_once(key,expected_name):
                # Wait only on read-only AT-SPI observations until the exact
                # current element exposes one enabled click action. Reacquire
                # and compare it immediately before the single DoAction.
                def actionable():
                    r=keyed(key)
                    if (r["id"]!=key or r["name"]!=expected_name or r["role"] not in (BUTTON,37,62) or ENABLED not in r["states"]
                            or ACTION not in r["interfaces"] or r.get("actions",[]).count("click")!=1):
                        return None
                    return r
                def stable():
                    first=actionable()
                    if first is None:return None
                    second=actionable()
                    identity=lambda r:(tuple(r["ref"]),r["id"],r["name"],r["role"],tuple(r["actions"]))
                    if second is None or identity(first)!=identity(second):return None
                    return second
                admitted=wait(stable)
                current=actionable()
                identity=lambda r:(tuple(r["ref"]),r["id"],r["name"],r["role"],tuple(r["actions"]))
                assert current is not None and identity(current)==identity(admitted), (key,admitted,current)
                do_click(access,current)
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
            def replace(key,value):
                row=keyed(key);assert EDITABLE in row["states"],row
                assert call(access,tuple(row["ref"]),COMPONENT,"GrabFocus")[0]
                wait(lambda:FOCUSED in keyed(key)["states"])
                xdo("key","ctrl+a");xdo("type","--clearmodifiers",value)
                wait(lambda:keyed(key).get("text")==value)
            def local_click(key, transition, unchanged):
                click(key)
                try:wait(transition,3)
                except AssertionError:
                    assert unchanged() and enabled(key),key
                    click(key);wait(transition)
            def stage_slot(slot, kind, expected_count, remove=False, cancel=False):
                method=kind+".update"
                key="artwork-slot-"+slot
                assert wire_count(method,sent=True)==expected_count
                click_action_once(key,{"LocationBanner":"Location banner (GM)","LocationImage":"Location image (player-card eligible)","FactionImage":"Faction image (player-card eligible)"}[slot])
                wait(lambda:exists("record-artwork-path"))
                if remove:
                    local_click("record-artwork-remove",lambda:enabled("record-artwork-apply"),lambda:wire_count(method,sent=True)==expected_count)
                else:
                    replace("record-artwork-path",str(REPLACEMENTS[slot][0]))
                    click("record-artwork-prepare")
                    wait(lambda:enabled("record-artwork-apply"))
                capture(gm_wid,"slot-"+slot+("-cancel" if cancel else ""))
                assert wire_count(method,sent=True)==expected_count
                local_click("record-artwork-discard" if cancel else "record-artwork-apply",lambda:exists("dossier-public-description"),lambda:wire_count(method,sent=True)==expected_count)
            def read_page():
                return enabled("dossier-edit") and not exists("dossier-public-description")
            def next_view(name,color,description):
                click("shell-mode-presenter");wait(lambda:enabled("preview-next"))
                click("preview-next");wait(lambda:any(r["name"]==description for r in rows()))
                measure(gm_wid,name,[color],set(DECODED)-{color})
                click("shell-mode-gm");wait(read_page)
            def page_button(key):
                xdo("mousemove","--window",gm_wid,550,650);xdo("click","--repeat",10,4);time.sleep(.8)
                heartbeat=wire_count("presentation.heartbeat")
                wait(lambda:wire_count("presentation.heartbeat")>heartbeat and wire_count("presentation.heartbeat",sent=True)==wire_count("presentation.heartbeat") and wire_count("recovery.autoCheckpoint",sent=True)==wire_count("recovery.autoCheckpoint"),15)
                r=wait(lambda:r if (r:=keyed(key)) and ENABLED in r["states"] else None)
                x,y,w,h=call(access,tuple(r["ref"]),COMPONENT,"GetExtents",GLib.Variant("(u)",(0,)))[0]
                assert w>0 and h>0
                xdo("mousemove",int(x+w/2),int(y+h/2));assert ENABLED in state(access,tuple(r["ref"]));xdo("click",1)
            wait(lambda:enabled("open-campaign"));click("open-campaign")
            wait(lambda:wire_count("campaign.open")==1 and read_page())
            for i,(kind,slots,old,new,old_text,new_text) in enumerate((
                ("location",["LocationBanner","LocationImage"],["location_banner","location_image"],["LocationImage"],"Old public place.","New public place."),
                ("faction",["FactionImage"],["faction"],["FactionImage"],"Old public faction.","New public faction."))):
                method=kind+".update"
                if i:
                    click(f"t-tab-{TABS[kind]}");wait(read_page)
                measure(gm_wid,kind+"-read",old,set(DECODED)-set(old)-({"border"} if kind=="location" else set()))
                assert exists("dossier-public-description-read") and not exists("dossier-name")
                assert all(not enabled("artwork-slot-"+slot) for slot in slots)
                click("stage-"+kind);wait(lambda:wire_count("presentation.stage")==i+1)
                click("play");wait(lambda:wire_count("presentation.play")==i+1)
                player_wid=wait(lambda:window("Player preview"));xdo("windowmove",player_wid,1700,30)
                xdo("windowactivate","--sync",gm_wid)
                return_gm_after_play(access,gm_ref)
                # Stop retains a paused checkpoint. The second Play intentionally
                # restores it; Resume publishes the separately staged faction.
                if i:
                    click("resume");wait(lambda:wire_count("presentation.resume")==1)
                click("pause");wait(lambda:wire_count("presentation.pause")==i+1)
                old_public=old[-1]
                measure(player_wid,kind+"-held-before",[old_public],set(DECODED)-{old_public})
                local_click("dossier-edit",lambda:exists("dossier-public-description"),read_page)
                assert not enabled("relationship-open") and not enabled("knowledge-refresh")
                replace("dossier-public-description","Never saved")
                replace("dossier-gm-notes","PRIVATE CANCELLED")
                stage_slot(slots[-1],kind,0,cancel=True)
                if kind=="location":stage_slot(slots[0],kind,0,remove=True)
                capture(gm_wid,kind+"-cancel-draft")
                page_button("dossier-discard");wait(read_page)
                assert wire_count(method,sent=True)==0 and wire_count("campaign.save",sent=True)==i
                local_click("dossier-edit",lambda:exists("dossier-public-description"),read_page)
                replace("dossier-public-description",new_text)
                replace("dossier-gm-notes","PRIVATE EDITED "+kind.upper())
                if kind=="location":
                    replace("dossier-background","PRIVATE UPDATED HISTORY")
                    stage_slot("LocationBanner",kind,0,remove=True)
                stage_slot(slots[-1],kind,0)
                click("save-campaign");time.sleep(.4)
                assert wire_count(method,sent=True)==0 and wire_count("campaign.save",sent=True)==i
                capture(gm_wid,kind+"-whole-draft")
                page_button("dossier-apply");wait(lambda:wire_count(method)==1 and read_page())
                measure(gm_wid,kind+"-working",new,set(DECODED)-set(new))
                page_button("dossier-undo");wait(lambda:wire_count("history.undo")==i+1 and read_page())
                measure(gm_wid,kind+"-undo",old,set(DECODED)-set(old)-({"border"} if kind=="location" else set()))
                page_button("dossier-redo");wait(lambda:wire_count("history.redo")==i+1 and read_page())
                measure(gm_wid,kind+"-redo",new,set(DECODED)-set(new))
                next_view(kind+"-next-before-save",old_public,old_text)
                click("save-campaign");wait(lambda:wire_count("campaign.save")==i+1)
                next_view(kind+"-next-after-save",new[-1],new_text)
                measure(player_wid,kind+"-held-after",[old_public],set(DECODED)-{old_public})
                assert subprocess.run(["compare","-metric","AE",str(OUT/(kind+"-held-before.png")),str(OUT/(kind+"-held-after.png")),"null:"],capture_output=True,text=True).returncode==0
                xdo("windowsize",gm_wid,1050,1500);wait(lambda:exists("dossier-stacked"))
                capture(gm_wid,kind+"-narrow");xdo("windowsize",gm_wid,1600,1500);wait(lambda:exists("dossier-wide"))
                click("stop");wait(lambda:wire_count("presentation.stop")==i+1 and not window("Player preview"))
            # A wide window split into two panes must use the measured pane width.
            click("split-right-2");wait(lambda:exists("dossier-stacked"))
            capture(gm_wid,"faction-split-narrow")
            (OUT/"measurements.json").write_text(json.dumps(dict(measurements=MEASUREMENTS,**HASHES),indent=2))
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
expected=json.loads(json.dumps(BASELINE))
for kind,records,field,slot,text in (("location","locations","publicDescription","LocationImage","New public place."),("faction","factions","description","FactionImage","New public faction.")):
    owner=next(r for r in expected[records] if r["name"]=="Synthetic "+kind)
    owner[field]=text;owner["gmNotes"]="PRIVATE EDITED "+kind.upper();owner["image"]=REPLACEMENTS[slot][1]
    if kind=="location":owner["banner"]=None;owner["gmReference"]["background"]="PRIVATE UPDATED HISTORY"
    wire=[json.loads(x) for x in WIRE.read_text().splitlines()]
    edits=[r["params"] for r in wire if r["phase"]=="sent" and r["method"]==kind+".update"]
    assert len(edits)==1 and edits[0][kind]==owner,edits
    original=next(r for r in BASELINE[records] if r["id"]==owner["id"])
    old_frame=dict(kind=kind,name=original["name"],description=original[field],imageUrl=original["image"]["url"])
    new_frame=dict(kind=kind,name=owner["name"],description=owner[field],imageUrl=owner["image"]["url"])
    pause_index=next(i for i,r in enumerate(wire) if r["phase"]=="ack" and r["method"]=="presentation.pause" and r["result"]["live"]==old_frame)
    save_index=next(i for i,r in enumerate(wire[pause_index:],pause_index) if r["phase"]=="ack" and r["method"]=="campaign.save")
    stop_index=next(i for i,r in enumerate(wire[pause_index:],pause_index) if r["phase"]=="ack" and r["method"]=="presentation.stop")
    before=[r["result"] for r in wire[pause_index:save_index] if r["phase"]=="ack" and r["method"] in ("presentation.pause","presentation.status") and r["result"]["status"]=="paused"]
    after=[r["result"] for r in wire[save_index:stop_index] if r["phase"]=="ack" and r["method"]=="presentation.status" and r["result"]["status"]=="paused"]
    assert before and all(r["live"]==old_frame and r["next"]==old_frame for r in before),before
    assert after and all(r["live"]==old_frame and r["next"]==new_frame for r in after),after
expected["updatedAt"]=actual["updatedAt"]
assert actual==expected
assert rows[2]["result"]["status"]=="stopped" and rows[3]["result"] is None
for file,raw in ASSETS.items():assert (PACKAGE/"assets"/file).read_bytes()==raw
for slot in ("LocationImage","FactionImage"):
    raw=REPLACEMENTS[slot][2];assert (PACKAGE/"assets"/(hashlib.sha256(raw).hexdigest()+".webp")).read_bytes()==raw
assert all(r["ok"] for r in wire if r["phase"]=="ack")
description=json.loads(subprocess.check_output([HOST,"run"],input=json.dumps(dict(method="system.describe",params={}))+ "\n",text=True))["result"]
mutations=[r["method"] for r in wire if r["phase"]=="sent" and r["method"] in description["mutations"]]
for method,count in (("location.update",1),("faction.update",1),("history.undo",2),("history.redo",2),("campaign.save",2),("presentation.stage",2),("presentation.play",2),("presentation.pause",2),("presentation.resume",1),("presentation.stop",2)):
    assert mutations.count(method)==count,(method,mutations)
assert set(mutations)<={"campaign.open","workspace.apply","presentation.stage","presentation.play","presentation.pause","presentation.resume","presentation.stop","presentation.heartbeat","location.update","faction.update","history.undo","history.redo","campaign.save","recovery.autoCheckpoint"},mutations
workspace=[r["params"] for r in wire if r["phase"]=="sent" and r["method"]=="workspace.apply"]
assert all(r["campaignId"]==CID for r in workspace)
assert [r["expectedWorkspaceRevision"] for r in workspace]==list(range(workspace[0]["expectedWorkspaceRevision"],workspace[0]["expectedWorkspaceRevision"]+len(workspace)))
assert [r["action"] for r in workspace if r["action"]["kind"]!="setPosition"]==[
    dict(kind="focus",tabId=TABS["faction"]),
    dict(kind="split",tabId=TABS["faction"],targetPaneId=2,axis="horizontal",side="after")]
for r in workspace:
    a=r["action"]
    if a["kind"]=="setPosition":
        assert a["tabId"] in TABS.values()
        pos=a["position"];assert pos==dict(scrollX=0.0,scrollY=pos["scrollY"],camera=None,selectedPinId=None,selectedRecordId=None,inspector=None,catalog=None,filter="")
        assert 0<=pos["scrollY"]<10000
print("PASS location/faction explicit whole-dossier artwork and narrative; exact saved reopen and held/Next privacy",OUT)
