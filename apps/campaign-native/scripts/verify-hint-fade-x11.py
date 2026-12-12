#!/usr/bin/python3
"""Private native X11 proof of actual player available-views fade pixels."""
import ctypes, hashlib, json, os, re, select, subprocess, sys, tempfile, time
from pathlib import Path

if os.environ.get("CAMPAIGN_HINT_FADE_PROXY"):
    child=subprocess.Popen([os.environ["CAMPAIGN_REAL_HOST"],"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
    try:
        with open(os.environ["CAMPAIGN_HINT_FADE_WIRE"],"w",buffering=1) as log:
            for line in sys.stdin:
                req=json.loads(line)
                log.write(json.dumps(dict(phase="sent",method=req["method"],params=req["params"],mono=time.monotonic()))+"\n")
                child.stdin.write(line);child.stdin.flush()
                response=child.stdout.readline()
                if not response:break
                row=json.loads(response)
                log.write(json.dumps(dict(phase="ack",method=req["method"],ok="result" in row,result=row.get("result"),mono=time.monotonic()))+"\n")
                sys.stdout.write(response);sys.stdout.flush()
    finally:
        child.stdin.close();child.wait(timeout=8)
    sys.exit()

from gi.repository import Gio, GLib
from presenter_mode_proof import wait_mode
from PIL import Image, ImageGrab, ImageChops, ImageStat
APP=Path(__file__).resolve().parent.parent
HOST=Path(os.environ.get("CAMPAIGN_HOST", APP.parent.parent/"target/debug/campaign")).resolve()
NATIVE=Path(os.environ.get("CAMPAIGN_NATIVE_BIN", APP/"target/debug/campaign-native")).resolve()
OUT=Path(sys.argv[1]).resolve()
OUT.mkdir(parents=True,exist_ok=True)
PACKAGE=Path(tempfile.mkdtemp(prefix="synthetic-",dir=OUT))/"synthetic.campaign"
WIRE=OUT/"wire.jsonl"
HASHES={"host":hashlib.sha256(HOST.read_bytes()).hexdigest(),"native":hashlib.sha256(NATIVE.read_bytes()).hexdigest()}
PRIVATE=["PRIVATE_HINT_CAMPAIGN","PRIVATE_HINT_NOTE","PRIVATE_HINT_UNKNOWN","PRIVATE_HINT_UNKNOWN_DESC"]
PNG="data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAQAAAAECAYAAACp8Z5+AAAAFklEQVR4nGOQS9nyH4T/MzCAMQPpAgBxxCGZy1uojAAAAABJRU5ErkJggg=="
class XImageHeader(ctypes.Structure):
    # The public Xlib XImage fields up to the color masks.
    _fields_=[("width",ctypes.c_int),("height",ctypes.c_int),
              ("xoffset",ctypes.c_int),("format",ctypes.c_int),
              ("data",ctypes.c_void_p),("byte_order",ctypes.c_int),
              ("bitmap_unit",ctypes.c_int),("bitmap_bit_order",ctypes.c_int),
              ("bitmap_pad",ctypes.c_int),("depth",ctypes.c_int),
              ("bytes_per_line",ctypes.c_int),("bits_per_pixel",ctypes.c_int),
              ("red_mask",ctypes.c_ulong),("green_mask",ctypes.c_ulong),
              ("blue_mask",ctypes.c_ulong)]


class PrivateX11Capture:
    """One connection to the verifier-owned display, exact visible player bounds.

    Pillow's X11 bbox implementation reads the entire root frame and then crops.
    Directly acquire the same rectangle at higher measured cadence; validate
    byte equality with Pillow on the stable absent frame before sampling.
    """
    def __init__(self, display, bbox):
        self.lib=ctypes.CDLL("libX11.so.6")
        self.lib.XOpenDisplay.argtypes=[ctypes.c_char_p]
        self.lib.XOpenDisplay.restype=ctypes.c_void_p
        self.lib.XDefaultRootWindow.argtypes=[ctypes.c_void_p]
        self.lib.XDefaultRootWindow.restype=ctypes.c_ulong
        self.lib.XGetImage.argtypes=[ctypes.c_void_p,ctypes.c_ulong,ctypes.c_int,ctypes.c_int,
                                    ctypes.c_uint,ctypes.c_uint,ctypes.c_ulong,ctypes.c_int]
        self.lib.XGetImage.restype=ctypes.POINTER(XImageHeader)
        self.lib.XDestroyImage.argtypes=[ctypes.POINTER(XImageHeader)]
        self.lib.XDestroyImage.restype=ctypes.c_int
        self.lib.XCloseDisplay.argtypes=[ctypes.c_void_p]
        self.lib.XCloseDisplay.restype=ctypes.c_int
        self.display=self.lib.XOpenDisplay(display.encode("ascii"))
        assert self.display,"Could not connect to exact private X11 display"
        self.root=self.lib.XDefaultRootWindow(self.display)
        self.bbox=bbox

    def grab(self):
        x0,y0,x1,y1=self.bbox
        w,h=x1-x0,y1-y0
        pointer=self.lib.XGetImage(self.display,self.root,x0,y0,w,h,
                                   ctypes.c_ulong(-1).value,2) # AllPlanes, ZPixmap
        assert pointer,"Could not acquire private player rectangle"
        try:
            image=pointer.contents
            assert (image.width,image.height,image.depth,image.bits_per_pixel,image.byte_order,image.xoffset)==(w,h,24,32,0,0)
            assert (image.red_mask,image.green_mask,image.blue_mask)==(0xff0000,0x00ff00,0x0000ff)
            assert image.data and w*4<=image.bytes_per_line<=w*4+16
            raw=ctypes.string_at(image.data,image.bytes_per_line*h)
            return Image.frombytes("RGB",(w,h),raw,"raw","BGRX",image.bytes_per_line,1)
        finally:
            self.lib.XDestroyImage(pointer)

    def close(self):
        if self.display:
            self.lib.XCloseDisplay(self.display)
            self.display=None


def seed():
    with subprocess.Popen([HOST,"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True) as p:
        rev=serial=0
        def call(method,**params):
            nonlocal rev,serial
            serial+=1
            p.stdin.write(json.dumps(dict(jsonrpc="2.0",id=serial,method=method,params=params))+"\n");p.stdin.flush()
            row=json.loads(p.stdout.readline());assert row["id"]==serial and "result" in row,row
            r=row["result"]
            if isinstance(r,dict):rev=r.get("revision",rev)
            return r
        def edit(method,**params):return call(method,expectedRevision=rev,**params)
        cid=edit("campaign.new",name=PRIVATE[0])["campaign"]["id"]
        guide=edit("npc.create",name="Public Guide")["npc"]
        unknown=edit("npc.create",name=PRIVATE[2])["npc"]
        guide["presentation"]["playerDescription"]="A familiar guide."
        guide["presentation"]["portrait"]={"type":"img","url":PNG}
        edit("npc.update",npcId=guide["id"],presentation=guide["presentation"],notes=[{"type":"p","children":[{"text":PRIVATE[1]}]}])
        unknown["presentation"]["playerDescription"]=PRIVATE[3]
        edit("npc.update",npcId=unknown["id"],presentation=unknown["presentation"])
        edit("knowledge.set",target={"kind":"npc","id":guide["id"]},state="known")
        edit("campaign.save",path=str(PACKAGE))
        status=call("presentation.status")
        def presentation(method,**params):
            nonlocal status
            status=call(method,campaignId=cid,expectedPresentationRevision=status["presentationRevision"],**params)
            return status
        presentation("presentation.stage",selection={"kind":"directory","directoryKind":"characters"})
        presentation("presentation.layers.apply",action={"kind":"setPresence","settings":{"visible":True,"placement":"bottom","entries":[{"npcId":unknown["id"],"speaking":True},{"npcId":guide["id"],"identity":"public","speaking":False}]}})
        status=presentation("presentation.layers.apply",action={"kind":"configureHint","enabledViews":["inventory","characters","maps"]})
        assert status["status"]=="stopped" and status["live"]["hint"] is None,status
        baseline=call("campaign.inspect")["campaign"]
        p.stdin.close();assert p.wait(timeout=8)==0
        return cid,guide["id"],unknown["id"],baseline,status["live"]
CID,GUIDE,UNKNOWN,BASELINE,BASE_FRAME=seed()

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
    assert row["role"] in (BUTTON,62) and ENABLED in row["states"] and "click" in row.get("actions", []), row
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



def read_wire():
    if not WIRE.exists():return []
    return [json.loads(x) for x in WIRE.read_text().splitlines() if x.endswith("}")]

def action_rows(kind):
    rows=read_wire()
    return [(a,b) for a,b in zip(rows[::2],rows[1::2])
            if a["method"]=="presentation.layers.apply" and a["params"]["action"]["kind"]==kind]

def score(image, absent):
    return sum(ImageStat.Stat(ImageChops.difference(image,absent)).sum)

def proof():
    with tempfile.TemporaryDirectory(prefix="hint-fade-x11-") as private:
        runtime=Path(private)
        for name in ("runtime","cache","config","data"):
            (runtime/name).mkdir(mode=0o700)
        env=dict(os.environ,XDG_RUNTIME_DIR=str(runtime/"runtime"),XDG_CACHE_HOME=str(runtime/"cache"),
                 XDG_CONFIG_HOME=str(runtime/"config"),XDG_DATA_HOME=str(runtime/"data"),
                 GSETTINGS_BACKEND="memory",NO_AT_BRIDGE="0")
        for name in ("DISPLAY","WAYLAND_DISPLAY","WAYLAND_SOCKET","XAUTHORITY","AT_SPI_BUS_ADDRESS",
                     "DBUS_SESSION_BUS_ADDRESS","DBUS_STARTER_ADDRESS","DBUS_STARTER_BUS_TYPE","CAMPAIGN_DEVELOPMENT_FIXTURE_PATH"):
            env.pop(name,None)
        xvfb=os.environ.get("CAMPAIGN_XVFB","Xvfb");xdotool=os.environ.get("CAMPAIGN_XDOTOOL","xdotool")
        wm=os.environ.get("CAMPAIGN_X11_WM","xfwm4")
        def xdo(*args,required=True):return run(env,xdotool,*args,required=required)
        def window(title):return next(iter(xdo("search","--onlyvisible","--name",f"^{title}$",required=False).splitlines()),None)
        try:
            x=launch(env,[xvfb,"-displayfd","1","-screen","0","2800x1600x24","-nolisten","tcp","-ac"],
                     stdout=subprocess.PIPE,stderr=open_log("xvfb.log"),text=True)
            display=startup_line(x);assert display.isdigit();env["DISPLAY"]=":"+display
            b=launch(env,["dbus-daemon","--session","--nofork","--print-address=1"],stdout=subprocess.PIPE,stderr=open_log("dbus.log"),text=True)
            env["DBUS_SESSION_BUS_ADDRESS"]=startup_line(b)
            session=connect(env["DBUS_SESSION_BUS_ADDRESS"]);bus_ref=("org.a11y.Bus","/org/a11y/bus")
            set_property(session,bus_ref,"org.a11y.Status","IsEnabled",GLib.Variant("b",True))
            env["AT_SPI_BUS_ADDRESS"]=call(session,bus_ref,"org.a11y.Bus","GetAddress")[0]
            access=connect(env["AT_SPI_BUS_ADDRESS"]);children(access,REGISTRY)
            launch(env,[wm,"--compositor=off","--replace"],stdout=open_log("wm.log"),stderr=subprocess.STDOUT)
            wait(lambda:"# 0x" in run(env,"xprop","-root","_NET_SUPPORTING_WM_CHECK",required=False))
            env.update(CAMPAIGN_HOST=str(Path(__file__).resolve()),CAMPAIGN_REAL_HOST=str(HOST),
                       CAMPAIGN_HINT_FADE_PROXY="1",CAMPAIGN_HINT_FADE_WIRE=str(WIRE))
            native=launch(env,[NATIVE,str(PACKAGE)],stdout=open_log("native.log"),stderr=subprocess.STDOUT)
            gm_wid=wait(lambda:window("Campaign Manager"))
            xdo("windowsize",gm_wid,1500,1450);xdo("windowmove",gm_wid,5,5);xdo("windowactivate","--sync",gm_wid)
            def registered():
                for ref in children(access,REGISTRY):
                    pid=call(access,(DBUS_NAME,DBUS_PATH),DBUS_NAME,"GetConnectionUnixProcessID",GLib.Variant("(s)",(ref[0],)))[0]
                    if pid==native.pid:return ref
            app_ref=wait(registered)
            gm_ref=wait(lambda:native_windows(access,app_ref).get("Campaign Manager"))
            def light_rows(ref):
                rows=[]
                def descend(r):
                    p=properties(access,r,A);rows.append(dict(ref=r,id=p.get("AccessibleId",""),name=p.get("Name","")))
                    for c in children(access,r):descend(c)
                descend(ref);return rows
            def keyed(key):
                return node(access,tuple(pick(light_rows(gm_ref),key)["ref"]))
            def exists(key):return any(r["id"]==key for r in light_rows(gm_ref))
            def enabled(key):return exists(key) and ENABLED in keyed(key)["states"]
            def click(key):
                row=wait(lambda:r if (r:=keyed(key)) and ENABLED in r["states"] else None)
                do_click(access,row)
            def heartbeat_ready():
                count=wire_count("presentation.heartbeat")
                wait(lambda:wire_count("presentation.heartbeat")>count,10)
                time.sleep(.2)
            wait(lambda:enabled("open-campaign"));click("open-campaign")
            wait(lambda:wire_count("campaign.open")==1 and enabled("play"))
            click("play");wait(lambda:wire_count("presentation.play")==1)
            player_wid=wait(lambda:window("Player preview"))
            xdo("windowsize",player_wid,1000,850);xdo("windowmove",player_wid,1600,30)
            xdo("windowactivate","--sync",gm_wid)
            player_ref=wait(lambda:native_windows(access,app_ref).get("Player preview"))
            def player_rows():return light_rows(player_ref)
            def player_exists(key):return any(r["id"]==key for r in player_rows())
            def private_tree(name):
                rows=snapshot(access,player_ref,name)
                packed=json.dumps(rows)
                for canary in PRIVATE+[GUIDE,UNKNOWN,CID,"data:image"]:
                    assert canary not in packed,canary
                assert all(EDITABLE not in row["states"] and FOCUSABLE not in row["states"] and not row.get("actions") for row in rows if row["id"].startswith("public-hint")),rows
            wait(lambda:any(row["name"]=="Public Guide" for row in player_rows())
                 and any(row["name"]=="Unknown" for row in player_rows()))
            wait_mode(access,gm_ref,"presenter");wait(lambda:enabled("presenter-compose-mode"))
            click("presenter-compose-mode");wait(lambda:enabled("presenter-layer-show-hint"))
            info=run(env,"xwininfo","-id",player_wid)
            def field(name):return int(re.search(name+r":\s+(-?\d+)",info).group(1))
            x0,y0=field("Absolute upper-left X"),field("Absolute upper-left Y")
            w,h=field("Width"),field("Height")
            assert (w,h)==(1000,850),(x0,y0,w,h)
            bbox=(x0,y0,x0+w,y0+h)
            capture=PrivateX11Capture(env["DISPLAY"],bbox)
            def grab():return capture.grab()
            time.sleep(.35)
            absent=grab()
            reference=ImageGrab.grab(xdisplay=env["DISPLAY"],bbox=bbox).convert("RGB")
            assert ImageChops.difference(absent,reference).getbbox() is None,"Direct capture differs from reference player pixels"
            absent.save(OUT/"absent.png")
            assert not player_exists("public-hint-Characters")
            private_tree("absent-player")
            def show(expected):
                heartbeat_ready()
                click("presenter-layer-show-hint")
                pair=wait(lambda:action_rows("showHint")[expected-1] if len(action_rows("showHint"))==expected else None)
                assert pair[1]["ok"] and pair[1]["result"]["live"]["hint"] is not None
                return pair[1]["mono"]
            shown=show(1)
            # Sample actual pixels at ~25 Hz across the authoritative four
            # seconds. The measured monotonic timestamps, not loop count,
            # define acceptable intermediate and terminal samples.
            samples=[];full=None;roi=None;normal=0.;mid=[]
            while time.monotonic()<shown+4.6:
                t=time.monotonic()-shown;img=grab();difference=ImageChops.difference(img,absent)
                distance=sum(ImageStat.Stat(difference).sum);bounds=difference.getbbox()
                if full is None and .15<t<2.5 and distance>0:
                    full=img;normal=distance;roi=bounds
                    full.save(OUT/"full.png")
                samples.append((t,distance,bounds))
                if normal and .06<distance/normal<.94:mid.append((t,img,distance/normal))
                time.sleep(.005)
            assert full is not None and normal>50000 and roi is not None and len(samples)>=20
            ratios=[(round(t,3),distance/normal) for t,distance,_ in samples]
            solid=[r for t,r in ratios if .5<t<3.2]
            assert len(solid)>=5 and all(abs(r-1)<.01 for r in solid),ratios
            assert len(mid)>=3 and all(3.2<t<4.35 for t,_,_ in mid),ratios
            assert len(set(round(r,2) for _,_,r in mid))>=3,ratios
            assert all(a[2]+.025>=b[2] for a,b in zip(mid,mid[1:])),[(t,r) for t,_,r in mid]
            assert all(bounds is None or
                       all(a>=b for a,b in zip(bounds[:2],roi[:2])) and
                       all(a<=b for a,b in zip(bounds[2:],roi[2:]))
                       for _,_,bounds in samples)
            assert any(t>4.05 and r==0 for t,r in ratios) and ratios[-1][1]==0,ratios
            mid[0][1].save(OUT/"fade-early.png");mid[len(mid)//2][1].save(OUT/"fade-mid.png");mid[-1][1].save(OUT/"fade-late.png")
            img.save(OUT/"expired.png")
            wait(lambda:len(action_rows("tickHint"))==1 and not player_exists("public-hint-Characters"))
            assert action_rows("tickHint")[0][1]["result"]["live"]["hint"] is None
            # Re-arm the same public payload explicitly; pause during its
            # actual fade, preserving its last rendered pixel opacity.
            shown2=show(2)
            pause_row=wait(lambda:r if (r:=keyed("pause")) and ENABLED in r["states"] else None)
            px,py,pw,ph=call(access,tuple(pause_row["ref"]),COMPONENT,"GetExtents",GLib.Variant("(u)",(0,)))[0]
            xdo("mousemove",int(px+pw/2),int(py+ph/2))
            before_pause=None
            while time.monotonic()<shown2+3.94:
                image=grab();ratio=score(image,absent)/normal
                if .35<ratio<.85:
                    before_pause=image
                    xdo("click",1)
                    break
                time.sleep(.016)
            assert before_pause is not None,"No intermediate pixel value before pause"
            wait(lambda:wire_count("presentation.pause")==1)
            time.sleep(.25)
            held=grab();held_ratio=score(held,absent)/normal
            assert .04<held_ratio<.98,held_ratio
            held.save(OUT/"held.png")
            private_tree("held-player")
            assert player_exists("public-hint-Characters")
            # Change staged Next only. The old player pixels are immutable.
            click("presenter-preview-mode");wait(lambda:enabled("stage-saved-inventory"))
            click("stage-saved-inventory");wait(lambda:wire_count("presentation.stage")==1)
            time.sleep(.35)
            assert ImageChops.difference(held,grab()).getbbox() is None
            time.sleep(4.3)
            held_after=grab();held_after.save(OUT/"held-after-next.png")
            assert ImageChops.difference(held,held_after).getbbox() is None
            assert len(action_rows("tickHint"))==1
            heartbeat_ready()
            click("resume");wait(lambda:wire_count("presentation.resume")==1)
            wait(lambda:player_exists("public-hint-Inventory"))
            time.sleep(.3);resumed=grab();resumed.save(OUT/"resumed.png")
            private_tree("resumed-player")
            wait(lambda:len(action_rows("tickHint"))==2,8)
            wait(lambda:not player_exists("public-hint-Inventory"));time.sleep(.2)
            inventory_absent=grab();inventory_absent.save(OUT/"inventory-expired.png")
            assert score(resumed,inventory_absent)>50000
            # Dismiss: do not let a visual exit transition ghost a cue
            # after authoritative dismissal. Stop must close output.
            click("presenter-compose-mode");wait(lambda:enabled("presenter-layer-show-hint"))
            show(3);wait(lambda:player_exists("public-hint-Inventory"))
            click("presenter-layer-dismiss-hint");wait(lambda:len(action_rows("dismissHint"))==1)
            wait(lambda:not player_exists("public-hint-Inventory"));time.sleep(.08)
            assert ImageChops.difference(inventory_absent,grab()).getbbox() is None
            show(4);wait(lambda:player_exists("public-hint-Inventory"))
            click("stop");wait(lambda:wire_count("presentation.stop")==1 and not window("Player preview"))
            (OUT/"measurements.json").write_text(json.dumps(dict(**HASHES,roi=roi,fullScore=normal,ratios=ratios,heldRatio=held_ratio),indent=2))
        except Exception:
            try:
                if 'gm_wid' in locals():run(env,"import","-window",gm_wid,str(OUT/"failure-gm.png"))
                if 'player_wid' in locals():run(env,"import","-window",player_wid,str(OUT/"failure-player.png"))
            except Exception:pass
            raise
        finally:
            if "capture" in locals():capture.close()
            for p in reversed(PROCESSES):
                if p.poll() is None:p.terminate()
            for p in reversed(PROCESSES):
                try:p.wait(timeout=8)
                except subprocess.TimeoutExpired:p.kill();p.wait()
            for f in LOGS:f.close()

proof()
wire=read_wire()
assert len(wire)%2==0 and all(a["phase"]=="sent" and b["phase"]=="ack" and a["method"]==b["method"] and b["ok"] for a,b in zip(wire[::2],wire[1::2]))
actions=[a["params"]["action"]["kind"] for a in wire if a["phase"]=="sent" and a["method"]=="presentation.layers.apply"]
assert actions==["showHint","tickHint","showHint","tickHint","showHint","dismissHint","showHint"],actions
for method in ("campaign.open","presentation.play","presentation.pause","presentation.stage","presentation.resume","presentation.stop"):
    assert wire_count(method)==1,method
states=[b["result"] for a,b in zip(wire[::2],wire[1::2]) if a["method"] in ("presentation.status","presentation.pause","presentation.stage","presentation.resume","presentation.layers.apply") and b["result"]["status"]=="paused"]
assert states and all(s["live"]==states[0]["live"] for s in states)
assert states[0]["live"]["hint"] is not None and any(s["next"]["base"]["kind"]=="inventory" for s in states)
for row in wire:
    if row["phase"]=="ack" and row["method"]=="presentation.live":
        serialized=json.dumps(row["result"])
        for canary in PRIVATE+[GUIDE,UNKNOWN,CID]:assert canary not in serialized,canary
methods=[("campaign.open",dict(path=str(PACKAGE),expectedRevision=0)),("campaign.inspect",{}),("presentation.status",{}),("presentation.live",{})]
rows=[json.loads(x) for x in subprocess.check_output([HOST,"run"],input="".join(json.dumps(dict(method=m,params=p))+"\n" for m,p in methods),text=True).splitlines()]
assert all("result" in row for row in rows)
assert rows[1]["result"]["campaign"]==BASELINE and rows[2]["result"]["status"]=="stopped" and rows[3]["result"] is None
describe=json.loads(subprocess.check_output([HOST,"run"],input=json.dumps(dict(method="system.describe",params={}))+"\n",text=True))["result"]
mutations=[r["method"] for r in wire if r["phase"]=="sent" and r["method"] in describe["mutations"]]
assert set(mutations)<={"campaign.open","presentation.play","presentation.pause","presentation.stage","presentation.resume","presentation.stop","presentation.layers.apply","presentation.heartbeat","recovery.autoCheckpoint"},mutations
print("PASS actual available-views opacity fade, paused mid-fade exact held pixels, Resume/Dismiss/Stop",OUT)
