#!/usr/bin/python3
"""Actual clipboard PNG and explicit note-image removal on private X11; synthetic campaign only."""
import base64, hashlib, io, json, os, select, signal, subprocess, sys, tempfile, time
from pathlib import Path
if os.environ.get("CAMPAIGN_NOTE_CLIPBOARD_PROXY"):
    with subprocess.Popen([os.environ["CAMPAIGN_REAL_HOST"],"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True) as child, open(os.environ["CAMPAIGN_NOTE_CLIPBOARD_WIRE"],"w",buffering=1) as log:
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

if os.environ.get("CAMPAIGN_SYNTHETIC_CLIPBOARD"):
    import gi
    gi.require_version("Gtk","3.0")
    from gi.repository import Gtk, Gdk, GdkPixbuf
    clipboard = Gtk.Clipboard.get(Gdk.SELECTION_CLIPBOARD)
    mode, value = sys.argv[1:]
    if mode == "image":
        clipboard.set_image(GdkPixbuf.Pixbuf.new_from_file(value))
    else:
        clipboard.set_text(value, -1)
    Gdk.Display.get_default().sync()
    print("ready",flush=True)
    Gtk.main()
    sys.exit()

from gi.repository import Gio, GLib
from PIL import Image

APP = Path(__file__).resolve().parent.parent
HOST = Path(os.environ.get("CAMPAIGN_HOST", APP.parent.parent / "target/debug/campaign")).resolve()
NATIVE = Path(os.environ.get("CAMPAIGN_NATIVE_BIN", APP / "target/debug/campaign-native")).resolve()
OUT = Path(sys.argv[1]).resolve() if len(sys.argv) >= 2 else Path(tempfile.mkdtemp(prefix="native-note-clipboard-"))
WITH_DOSSIER_ART = sys.argv[2:] == ["--with-dossier-art"]
assert len(sys.argv) <= 2 or WITH_DOSSIER_ART
OUT.mkdir(parents=True, exist_ok=True)
PACKAGE = Path(tempfile.mkdtemp(prefix="synthetic-", dir=OUT)) / "synthetic.campaign"
WIRE = OUT / "wire.jsonl"
HASHES={"host":hashlib.sha256(HOST.read_bytes()).hexdigest(),"native":hashlib.sha256(NATIVE.read_bytes()).hexdigest()}
MEASUREMENTS={}


OLD=(23,175,241,255)
NEW=(229,47,151,255)
OLD_PNG=OUT/"old-synthetic.png"
NEW_PNG=OUT/"clipboard-synthetic.png"
for path, color in ((OLD_PNG,OLD),(NEW_PNG,NEW)):
    Image.new("RGBA",(96,48),color).save(path)
def rpc(*requests):
    data="".join(json.dumps(dict(method=m,params=p))+"\n" for m,p in requests)
    rows=list(map(json.loads,subprocess.check_output([HOST,"run"],input=data,text=True).splitlines()))
    assert len(rows)==len(requests) and all("result" in r for r in rows),rows
    return [row["result"] for row in rows]
def prepared(path):
    p,=rpc(("asset.prepareImage",dict(base64=base64.b64encode(path.read_bytes()).decode())))
    data=base64.b64decode(p["dataUrl"].split(",",1)[1])
    name=hashlib.sha256(data).hexdigest()+".webp"
    color=Image.open(io.BytesIO(data)).convert("RGBA").getpixel((48,24))
    return p["dataUrl"],data,name,color
OLD_URL,OLD_BYTES,OLD_NAME,OLD_COLOR=prepared(OLD_PNG)
NEW_URL,NEW_BYTES,NEW_NAME,NEW_COLOR=prepared(NEW_PNG)
if WITH_DOSSIER_ART:
    ART_PNG=OUT/"synthetic-dossier-banner.png"
    Image.new("RGBA",(96,96),(171,117,33,255)).save(ART_PNG)
    ART_URL,ART_BYTES,ART_NAME,ART_COLOR=prepared(ART_PNG)
def seed():
    with subprocess.Popen([HOST,"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True) as p:
        rev=serial=0
        def call(method,**params):
            nonlocal rev,serial
            serial+=1;p.stdin.write(json.dumps(dict(jsonrpc="2.0",id=serial,method=method,params=params))+"\n");p.stdin.flush()
            row=json.loads(p.stdout.readline());assert row["id"]==serial and "result" in row,row
            r=row["result"];rev=r.get("revision",rev) if isinstance(r,dict) else rev;return r
        def edit(method,**params):return call(method,expectedRevision=rev,**params)
        cid=edit("campaign.new",name="PRIVATE synthetic clipboard")["campaign"]["id"]
        npc=edit("npc.create",name="Synthetic public guide")["npc"]
        other=edit("npc.create",name="Synthetic other owner")["npc"]
        image={"type":"img","url":OLD_URL,"caption":[{"text":"PRIVATE_OLD_CAPTION","italic":True,"future":3}],
               "children":[{"text":"","future":True}],"width":180,"alt":"PRIVATE_OLD_ALT","future":{"raw":[None,1]}}
        notes=[image,{"type":"p","children":[{"text":"PRIVATE_TEXT_KEEP","bold":True,"future":[None,2]}]},
               {"type":"futureWidget","children":[{"text":"PRIVATE_OPAQUE_KEEP"}],"metadata":{"keep":True}}]
        if WITH_DOSSIER_ART:
            npc["presentation"]["banner"]={"type":"img","url":ART_URL}
        edit("npc.update",npcId=npc["id"],presentation=npc["presentation"],notes=notes)
        edit("npc.update",npcId=other["id"],presentation=other["presentation"],notes=[image])
        edit("campaign.save",path=str(PACKAGE))
        ws=call("workspace.status")
        def act(action):
            nonlocal ws
            ws=call("workspace.apply",campaignId=cid,expectedWorkspaceRevision=ws["workspaceRevision"],action=action);return ws
        act(dict(kind="open",destination=dict(kind="record",recordKind="npc",recordId=npc["id"])))
        act(dict(kind="saveLayout"))
        baseline=call("npc.get",npcId=npc["id"])["npc"]
        other_base=call("npc.get",npcId=other["id"])["npc"]
        p.stdin.close();assert p.wait(timeout=8)==0
        return baseline,other_base
BASE,OTHER=seed()
assert (PACKAGE/"assets"/OLD_NAME).read_bytes()==OLD_BYTES
if WITH_DOSSIER_ART:assert (PACKAGE/"assets"/ART_NAME).read_bytes()==ART_BYTES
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
            x = launch(env, [xvfb, "-displayfd", "1", "-screen", "0", "2000x3000x24" if WITH_DOSSIER_ART else "2000x2450x24", "-nolisten", "tcp", "-ac"],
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
            env.update(CAMPAIGN_HOST=str(Path(__file__).resolve()), CAMPAIGN_REAL_HOST=str(HOST), CAMPAIGN_NOTE_CLIPBOARD_PROXY="1", CAMPAIGN_NOTE_CLIPBOARD_WIRE=str(WIRE))
            native = launch(env, [NATIVE, str(PACKAGE)], stdout=open_log("native.log"), stderr=subprocess.STDOUT)
            gm_wid = wait(lambda: window("Campaign Manager"))
            xdo("windowsize", gm_wid, 1800, 2750 if WITH_DOSSIER_ART else 2200)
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
            prefix="npc-notes"
            def key(suffix):return prefix+"-"+suffix
            def nclick(suffix):
                click(key(suffix));time.sleep(.25)
            def ready():
                return enabled(key("image-apply"))
            def image_count(color):
                capture(gm_wid,"sample")
                img=Image.open(OUT/"sample.png").convert("RGBA")
                return sum(pixel==color for pixel in img.getdata())
            def pixels(name, old, new):
                wait(lambda: (image_count(OLD_COLOR)>300)==old and (image_count(NEW_COLOR)>300)==new,20)
                if WITH_DOSSIER_ART:wait(lambda:image_count(ART_COLOR)>500,20)
                capture(gm_wid,name)
            def own(mode,value):
                env_clip=dict(env,CAMPAIGN_SYNTHETIC_CLIPBOARD="1")
                env_clip.pop("CAMPAIGN_NOTE_CLIPBOARD_PROXY",None)
                helper=launch(env_clip,[sys.executable,str(Path(__file__).resolve()),mode,str(value)],
                              stdout=subprocess.PIPE,stderr=open_log("clipboard-"+mode+".log"),text=True)
                assert startup_line(helper)=="ready"
                return helper
            def stop_clipboard(helper):
                helper.terminate();assert helper.wait(timeout=8) in (-15,0)
            def no_mutation():
                assert not wire_count("npc.update",sent=True)
                assert not wire_count("campaign.save",sent=True)
            wait(lambda:enabled("open-campaign"));click("open-campaign")
            wait(lambda:wire_count("campaign.open")==1 and enabled("npc-edit"))
            assert not exists(key("structure-toggle"))
            pixels("initial",True,False)
            click("npc-edit");wait(lambda:enabled(key("structure-toggle")))
            # A real image on the OS clipboard alone does nothing. Ordinary
            # text-field Ctrl+V does not consume it as a structural image.
            helper=own("image",NEW_PNG)
            field=keyed(key("leaf-1-c0"))
            original=field["text"]
            assert call(access,tuple(field["ref"]),COMPONENT,"GrabFocus")[0]
            wait(lambda:FOCUSED in keyed(key("leaf-1-c0"))["states"])
            xdo("key","ctrl+v");time.sleep(.6)
            assert keyed(key("leaf-1-c0"))["text"]==original
            pixels("ordinary-paste-unchanged",True,False)
            stop_clipboard(helper)
            # Real text-only filename is not opened, even though file exists.
            helper=own("text",NEW_PNG)
            nclick("structure-toggle");nclick("select-block-0");nclick("image-after-0")
            nclick("image-paste")
            wait(lambda:exists(key("structure-error")))
            assert not ready()
            pixels("text-file-rejected",True,False)
            nclick("image-discard");stop_clipboard(helper)
            # Real explicit PNG preparation, no change before Apply and
            # explicit discard of a prepared result without any owner write.
            helper=own("image",NEW_PNG)
            # Freeze only our synthetic selection owner to hold the real
            # X11 response, discard while pending, then release the owner.
            nclick("image-after-0")
            paste_row=keyed(key("image-paste"))
            discard_row=keyed(key("image-discard"))
            panel_ref=tuple(keyed(key("image-panel"))["ref"])
            panel_parent=tuple(properties(access,panel_ref,A)["Parent"])
            assert panel_ref in children(access,panel_parent)
            helper.send_signal(signal.SIGSTOP)
            try:
                stopped=lambda: any(line.startswith("State:") and "\tT" in line for line in Path(f"/proc/{helper.pid}/status").read_text().splitlines())
                wait(stopped,1)
                do_click(access,paste_row)
                paste_ref=tuple(paste_row["ref"])
                wait(lambda:ENABLED not in state(access,paste_ref),1.5)
                # Fresh pending control, not the pre-paste rendering.
                discard_ref=tuple(discard_row["ref"])
                fresh=node(access,discard_ref)
                assert fresh["id"]==key("image-discard") and fresh["name"] and ENABLED in fresh["states"] and "click" in fresh.get("actions",[])
                x,y,w,h=call(access,discard_ref,COMPONENT,"GetExtents",GLib.Variant("(u)",(0,)))[0]
                assert x>=0 and y>=0 and w>0 and h>0 and y+h<3000
                xdo("mousemove",x+w//2,y+h//2)
                assert stopped() and ENABLED not in state(access,paste_ref) and ENABLED in state(access,discard_ref)
                xdo("click",1)
                wait(lambda:panel_ref not in children(access,panel_parent),3)
                assert stopped()
                assert not exists(key("image-panel"))
                assert stopped()
                (OUT/"frozen-cancel-receipt.json").write_text(json.dumps(dict(pendingPasteDisabled=True,discardEnabled=True,physicalClick=[x+w//2,y+h//2],panelAbsentWhileOwnerStopped=True,ownerPid=helper.pid,host=HASHES["host"],native=HASHES["native"]))+"\n")
            finally:
                helper.send_signal(signal.SIGCONT)
            time.sleep(2.5)
            assert not exists(key("image-panel"))
            pixels("discarded-pending",True,False);no_mutation()
            nclick("image-after-0");nclick("image-paste")
            wait(ready,20);pixels("prepared",True,False);no_mutation()
            nclick("image-discard");pixels("discarded-prepared",True,False);no_mutation()
            nclick("image-after-0");nclick("image-paste");wait(ready,20)
            nclick("image-apply");pixels("inserted",True,True)
            nclick("structure-undo");pixels("insert-undo",True,False)
            nclick("structure-redo");pixels("insert-redo",True,True)
            stop_clipboard(helper)
            # Remove exact original image, cancel first, then confirm, undo,
            # redo. Other metadata and siblings survive in raw readback.
            nclick("select-block-0");nclick("arm-remove-image-0")
            wait(lambda:enabled(key("confirm-remove-image-0")))
            pixels("remove-confirmation",True,True)
            nclick("cancel-remove-image-0")
            assert not exists(key("confirm-remove-image-0"))
            pixels("remove-cancelled",True,True);no_mutation()
            nclick("arm-remove-image-0");nclick("confirm-remove-image-0")
            pixels("removed",False,True)
            nclick("structure-undo");pixels("remove-undo",True,True)
            assert keyed(key("leaf-0-p0"))["text"]=="PRIVATE_OLD_CAPTION"
            nclick("structure-redo");pixels("remove-redo",False,True)
            no_mutation()
            nclick("structure-toggle");click("save-campaign")
            wait(lambda:wire_count("npc.update")==1 and wire_count("campaign.save")==1,25)
            pixels("saved",False,True)
            # Separate process; delete source PNGs and clipboard owner first.
            native.terminate();native.wait(timeout=8)
            OLD_PNG.unlink();NEW_PNG.unlink()
            if WITH_DOSSIER_ART:ART_PNG.unlink()
            env.pop("CAMPAIGN_NOTE_CLIPBOARD_PROXY",None);env["CAMPAIGN_HOST"]=str(HOST)
            native=launch(env,[NATIVE,str(PACKAGE)],stdout=open_log("reopen.log"),stderr=subprocess.STDOUT)
            gm_wid=wait(lambda:window("Campaign Manager"))
            xdo("windowsize",gm_wid,1800,2750 if WITH_DOSSIER_ART else 2200)
            xdo("windowmove",gm_wid,10,10)
            xdo("windowactivate","--sync",gm_wid)
            app_ref=wait(registered)
            gm_ref=wait(lambda:native_windows(access,app_ref).get("Campaign Manager"))
            wait(lambda:enabled("open-campaign"));click("open-campaign")
            wait(lambda:enabled("npc-edit"))
            assert not exists(key("structure-toggle"))
            pixels("fresh-reopened",False,True)
        finally:
            for p in reversed(PROCESSES):
                if p.poll() is None:p.terminate()
            for p in reversed(PROCESSES):
                try:p.wait(timeout=8)
                except subprocess.TimeoutExpired:p.kill();p.wait()
            for f in LOGS:f.close()
proof()
expected=BASE.copy()
expected["notes"]=[{"type":"img","url":NEW_URL,"caption":[{"text":""}],"children":[{"text":""}]},*BASE["notes"][1:]]
_,actual,other,public,live=rpc(("campaign.open",dict(path=str(PACKAGE),expectedRevision=0)),
    ("npc.get",dict(npcId=BASE["id"])),("npc.get",dict(npcId=OTHER["id"])),
    ("presentation.npc",dict(npcId=BASE["id"])),("presentation.live",{}))
assert actual["npc"]==expected,(actual["npc"],expected)
assert other["npc"]==OTHER
assert "PRIVATE_" not in json.dumps(public) and NEW_NAME not in json.dumps(public) and NEW_URL not in json.dumps(public) and live is None
assert (PACKAGE/"assets"/NEW_NAME).read_bytes()==NEW_BYTES
assert (PACKAGE/"assets"/OLD_NAME).read_bytes()==OLD_BYTES
if WITH_DOSSIER_ART:assert (PACKAGE/"assets"/ART_NAME).read_bytes()==ART_BYTES
wire=[json.loads(x) for x in WIRE.read_text().splitlines()]
assert all(r["ok"] for r in wire if r["phase"]=="ack")
sent=[r["method"] for r in wire if r["phase"]=="sent"]
assert sent.count("npc.update")==1 and sent.count("campaign.save")==1
description,=rpc(("system.describe",{}))
assert set(sent)<=set(description["queries"])|{"campaign.open","npc.update","campaign.save","recovery.autoCheckpoint"},sent
assert not any(m.startswith("asset.") or m.startswith("presentation.stage") for m in sent)
(OUT/"report.json").write_text(json.dumps(dict(hashes=HASHES,wire_methods=sent,old_asset=OLD_NAME,new_asset=NEW_NAME,exact_readback=True,private_x11=True,**({"dossier_art": ART_NAME} if WITH_DOSSIER_ART else {})),indent=2))
print("PASS actual explicit PNG clipboard and confirmed local image removal",OUT)
