#!/usr/bin/python3
"""Actual private nonfocused decorative comparison artwork on private X11; synthetic campaign only."""
import base64, io, copy, hashlib, json, os, select, subprocess, sys, tempfile, time
from pathlib import Path
if os.environ.get("CAMPAIGN_COMPARISON_IMAGE_PROXY"):
    with subprocess.Popen([os.environ["CAMPAIGN_REAL_HOST"],"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True) as child, open(os.environ["CAMPAIGN_COMPARISON_IMAGE_WIRE"],"w",buffering=1) as log:
        delayed=False
        try:
            for line in sys.stdin:
                req=json.loads(line)
                log.write(json.dumps(dict(method=req["method"],phase="sent",params=req["params"]))+"\n")
                child.stdin.write(line);child.stdin.flush()
                response=child.stdout.readline()
                if not response:break
                row=json.loads(response)
                if not delayed and req["method"]=="workspace.apply" and req["params"]["action"]["kind"]=="setPosition":
                    delayed=True
                    release=Path(os.environ["CAMPAIGN_COMPARISON_IMAGE_WIRE"]).parent/"release-position"
                    deadline=time.monotonic()+15
                    while not release.exists():
                        assert time.monotonic()<deadline,"position release timed out"
                        time.sleep(.025)
                log.write(json.dumps(dict(method=req["method"],phase="ack",ok="result" in row,result=row.get("result"),error=row.get("error")))+"\n")
                sys.stdout.write(response);sys.stdout.flush()
        finally:
            child.stdin.close()
    sys.exit()

from gi.repository import Gio, GLib
from presenter_mode_proof import return_gm_after_play, wait_mode
from PIL import Image, ImageChops, ImageDraw

APP=Path(__file__).resolve().parent.parent
HOST=Path(os.environ.get("CAMPAIGN_HOST", APP.parent.parent/"target/debug/campaign")).resolve()
NATIVE=Path(os.environ.get("CAMPAIGN_NATIVE_BIN", APP/"target/debug/campaign-native")).resolve()
OUT=Path(sys.argv[1]).resolve()
OUT.mkdir(parents=True,exist_ok=True)
PACKAGE=Path(tempfile.mkdtemp(prefix="synthetic-",dir=OUT))/"synthetic.campaign"
WIRE=OUT/"wire.jsonl"
HASHES={"host":hashlib.sha256(HOST.read_bytes()).hexdigest(),"native":hashlib.sha256(NATIVE.read_bytes()).hexdigest()}
PUBLIC="Synthetic public guide"
PRIVATE_TITLE="PRIVATE decorative comparison artwork"
PRIMARY_COLORS=[(220,25,130),(20,170,210),(240,180,36),(30,190,100)]
OTHER_COLORS=[(181,70,220),(229,75,27),(80,190,45),(24,70,180)]

def seed():
    with subprocess.Popen([HOST,"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True) as p:
        rev=serial=0
        def call(method,**params):
            nonlocal rev,serial
            serial+=1;p.stdin.write(json.dumps(dict(jsonrpc="2.0",id=serial,method=method,params=params))+"\n");p.stdin.flush()
            row=json.loads(p.stdout.readline());assert row["id"]==serial and "result" in row,row
            r=row["result"]
            if isinstance(r,dict):rev=r.get("revision",rev)
            return r
        def edit(method,**params):return call(method,expectedRevision=rev,**params)
        cid=edit("campaign.new",name="PRIVATE synthetic image comparison")["campaign"]["id"]
        npc=edit("npc.create",name=PUBLIC)["npc"]
        npc["presentation"]["playerDescription"]="A familiar guide."
        npc=edit("npc.update",npcId=npc["id"],presentation=npc["presentation"],notes=[{"type":"p","children":[{"text":"PRIVATE focused note"}]}])["npc"]
        def artwork(colors):
            image=Image.new("RGB",(800,500));draw=ImageDraw.Draw(image)
            # Abstract colorful rectangles only; no terrain, labels, actors or overlay.
            for y in range(0,500,100):
                for x in range(0,800,100):
                    draw.rectangle((x,y,x+99,y+99),fill=colors[(x//100+2*(y//100))%4])
            b=io.BytesIO();image.save(b,format="PNG")
            prepared=call("asset.prepareImage",base64=base64.b64encode(b.getvalue()).decode())
            raw=base64.b64decode(prepared["dataUrl"].split(",",1)[1])
            decoded=Image.open(io.BytesIO(raw)).convert("RGB")
            expected_colors=[decoded.getpixel((i*100+50,50)) for i in range(4)]
            record=edit("map.create",name=PRIVATE_TITLE,kind="City",image=dict(type="img",url=prepared["dataUrl"]),width=800,height=500,locationIds=[],pins=[],party=None)["map"]
            return record,expected_colors,hashlib.sha256(raw).hexdigest()+".webp",raw
        target,primary,asset,raw=artwork(PRIMARY_COLORS)
        hidden,other,hidden_asset,hidden_raw=artwork(OTHER_COLORS)
        for i in range(42):
            edit("session.create",title=f"Synthetic directory row {i:02d}",date="2026-12-05")
        edit("campaign.save",path=str(PACKAGE))
        assert (PACKAGE/"assets"/asset).read_bytes()==raw and (PACKAGE/"assets"/hidden_asset).read_bytes()==hidden_raw
        ws=call("workspace.status")
        def act(action):
            nonlocal ws
            ws=call("workspace.apply",campaignId=cid,expectedWorkspaceRevision=ws["workspaceRevision"],action=action);return ws
        def open_(destination):
            act(dict(kind="open",destination=destination));return ws["state"]["working"]["tree"]["activeTab"]
        nt=open_(dict(kind="record",recordKind="npc",recordId=npc["id"]))
        ht=open_(dict(kind="record",recordKind="map",recordId=hidden["id"]))
        mt=open_(dict(kind="record",recordKind="map",recordId=target["id"]))
        dt=open_(dict(kind="directory",directory="sessions"))
        np=ws["state"]["working"]["focusedPane"]
        pos=next(t["position"] for t in ws["state"]["working"]["tree"]["tabs"] if t["id"]==mt).copy()
        pos.update(scrollX=17.,scrollY=39.,filter="PRIVATE retained camera preference")
        act(dict(kind="setPosition",tabId=mt,position=pos))
        act(dict(kind="split",tabId=mt,targetPaneId=np,axis="horizontal",side="after"));mp=ws["state"]["working"]["focusedPane"]
        act(dict(kind="split",tabId=dt,targetPaneId=mp,axis="vertical",side="after"));dp=ws["state"]["working"]["focusedPane"]
        act(dict(kind="focus",tabId=nt));act(dict(kind="saveLayout"))
        baseline=call("campaign.inspect")["campaign"]
        p.stdin.close();assert p.wait(timeout=8)==0
        return cid,npc["id"],target["id"],hidden["id"],nt,mt,ht,dt,np,mp,dp,baseline,ws,primary,other
CID,NPC,TARGET,HIDDEN,NT,MT,HT,DT,NP,MP,DP,BASELINE,BASE_WS,PRIMARY,OTHER=seed()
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


def find_tab(tree, tab_id):
    if tree["kind"]=="pane":
        return next(((tree["id"],t) for t in tree["tabs"] if t["id"]==tab_id),None)
    return find_tab(tree["first"],tab_id) or find_tab(tree["second"],tab_id)

def proof():
    with tempfile.TemporaryDirectory(prefix="comparison-image-x11-",ignore_cleanup_errors=True) as private:
        runtime=Path(private)
        for name in ("runtime","cache","config","data","state","home"):
            (runtime/name).mkdir(mode=0o700)
        env=dict(os.environ,XDG_RUNTIME_DIR=str(runtime/"runtime"),XDG_CACHE_HOME=str(runtime/"cache"),
                 XDG_CONFIG_HOME=str(runtime/"config"),XDG_DATA_HOME=str(runtime/"data"),
                 XDG_STATE_HOME=str(runtime/"state"),HOME=str(runtime/"home"),GSETTINGS_BACKEND="memory",NO_AT_BRIDGE="0")
        for name in ("DISPLAY","WAYLAND_DISPLAY","WAYLAND_SOCKET","XAUTHORITY","AT_SPI_BUS_ADDRESS",
                     "DBUS_SESSION_BUS_ADDRESS","DBUS_STARTER_ADDRESS","DBUS_STARTER_BUS_TYPE","CAMPAIGN_DEVELOPMENT_FIXTURE_PATH"):
            env.pop(name,None)
        xvfb=os.environ.get("CAMPAIGN_XVFB","Xvfb");xdotool=os.environ.get("CAMPAIGN_XDOTOOL","xdotool")
        wm=os.environ.get("CAMPAIGN_X11_WM","xfwm4")
        def xdo(*args,required=True):return run(env,xdotool,*args,required=required)
        def window(title):return next(iter(xdo("search","--onlyvisible","--name",f"^{title}$",required=False).splitlines()),None)
        def capture(wid,name):run(env,"import","-window",wid,str(OUT/(name+".png")))
        try:
            x=launch(env,[xvfb,"-displayfd","1","-screen","0","3100x2000x24","-nolisten","tcp","-ac"],stdout=subprocess.PIPE,stderr=open_log("xvfb.log"),text=True)
            display=startup_line(x);assert display.isdigit();env["DISPLAY"]=":"+display
            b=launch(env,["dbus-daemon","--session","--nofork","--print-address=1"],stdout=subprocess.PIPE,stderr=open_log("dbus.log"),text=True)
            env["DBUS_SESSION_BUS_ADDRESS"]=startup_line(b)
            session=connect(env["DBUS_SESSION_BUS_ADDRESS"]);bus_ref=("org.a11y.Bus","/org/a11y/bus")
            set_property(session,bus_ref,"org.a11y.Status","IsEnabled",GLib.Variant("b",True))
            env["AT_SPI_BUS_ADDRESS"]=call(session,bus_ref,"org.a11y.Bus","GetAddress")[0]
            access=connect(env["AT_SPI_BUS_ADDRESS"]);children(access,REGISTRY)
            launch(env,[wm,"--compositor=off","--replace"],stdout=open_log("wm.log"),stderr=subprocess.STDOUT)
            wait(lambda:"# 0x" in run(env,"xprop","-root","_NET_SUPPORTING_WM_CHECK",required=False))
            env.update(CAMPAIGN_HOST=str(Path(__file__).resolve()),CAMPAIGN_REAL_HOST=str(HOST),CAMPAIGN_COMPARISON_IMAGE_PROXY="1",CAMPAIGN_COMPARISON_IMAGE_WIRE=str(WIRE))
            native=launch(env,[NATIVE,str(PACKAGE)],stdout=open_log("native.log"),stderr=subprocess.STDOUT)
            gm_wid=wait(lambda:window("Campaign Manager"))
            xdo("windowsize",gm_wid,1900,1700);xdo("windowmove",gm_wid,10,10);xdo("windowactivate","--sync",gm_wid)
            def registered():
                for ref in children(access,REGISTRY):
                    pid=call(access,(DBUS_NAME,DBUS_PATH),DBUS_NAME,"GetConnectionUnixProcessID",GLib.Variant("(s)",(ref[0],)))[0]
                    if pid==native.pid:return ref
            app_ref=wait(registered);gm_ref=wait(lambda:native_windows(access,app_ref).get("Campaign Manager"))
            def light_rows(ref):
                rows=[]
                def descend(r):
                    props=properties(access,r,A);rows.append(dict(ref=r,id=props.get("AccessibleId",""),name=props.get("Name","")))
                    for c in children(access,r):descend(c)
                descend(ref);return rows
            # Short-circuit exact live key/label lookups; do not traverse
            # every directory row merely to test the stable host control.
            def find_ref(predicate):
                def descend(ref):
                    try:
                        p=properties(access,ref,A)
                        if predicate(p):return ref
                        kids=children(access,ref)
                    except GLib.Error:return None
                    for child in kids:
                        if result:=descend(child):return result
                    return None
                return descend(gm_ref)
            def ref_for(key):return find_ref(lambda p:p.get("AccessibleId","")==key)
            def keyed(key):return wait(lambda:node(access,ref) if (ref:=ref_for(key)) else None)
            def exists(key):return ref_for(key) is not None
            def enabled(key):return bool((ref:=ref_for(key)) and ENABLED in state(access,ref))
            def click(key):
                r=wait(lambda:r if (r:=keyed(key)) and ENABLED in r["states"] else None)
                do_click(access,r)
            def wire():return [json.loads(x) for x in WIRE.read_text().splitlines() if x.endswith("}")]
            def actions():return [r["params"]["action"] for r in wire() if r["phase"]=="sent" and r["method"]=="workspace.apply"]
            def positions():return [a for a in actions() if a["kind"]=="setPosition"]
            def last_ws():
                return next(r["result"] for r in reversed(wire()) if r["phase"]=="ack" and r["method"] in ("workspace.apply","workspace.status") and r["ok"])
            def position(tab):return find_tab(last_ws()["state"]["working"]["tree"],tab)[1]["position"]
            def extent(ref):return call(access,tuple(ref),COMPONENT,"GetExtents",GLib.Variant("(u)",(1,)))[0]
            def artwork():
                return find_ref(lambda p:p.get("Name","")=="Private comparison artwork"
                    and p.get("AccessibleId","").startswith("comparison-image-"))
            def art_rect():return extent(wait(artwork))
            def directory_rect():
                x,y,w,h=extent(wait(lambda:ref_for(f"t-tab-{DT}")))
                return (x+40,y+130,240,240)
            def screenshot(name,rect=None):
                xdo("mousemove","--window",gm_wid,840,170);time.sleep(.15);capture(gm_wid,name)
                if rect is None:rect=art_rect()
                x,y,w,h=map(int,rect)
                assert w>300 and h>180,rect
                with Image.open(OUT/(name+".png")) as im:
                    im.convert("RGB").crop((x+3,y+3,x+w-3,y+h-3)).save(OUT/(name+"-art.png"))
                return rect
            def crop(name):return Image.open(OUT/(name+"-art.png")).convert("RGB")
            def equals(a,b):
                assert crop(a).size==crop(b).size,(a,b,crop(a).size,crop(b).size)
                assert ImageChops.difference(crop(a),crop(b)).getbbox() is None,(a,b)
            def settled_equals(a,b):
                # Remount can briefly repaint the immutable raster through a
                # different presentation phase. Require an exact RGB crop,
                # never a channel tolerance, and retain each failed capture.
                for attempt in range(6):
                    name=b if attempt==0 else f"{b}-retry-{attempt}"
                    if attempt:screenshot(name)
                    left,right=crop(a),crop(name)
                    if left.size==right.size and ImageChops.difference(left,right).getbbox() is None:
                        if attempt:
                            for suffix in (".png","-art.png"):
                                (OUT/(b+suffix)).write_bytes((OUT/(name+suffix)).read_bytes())
                        return
                    time.sleep(.45)
                raise AssertionError((a,b,"no exact settled artwork crop"))
            def changed(a,b):
                assert crop(a).size==crop(b).size
                assert ImageChops.difference(crop(a),crop(b)).getbbox() is not None,(a,b)
            def color_count(im,color):
                channels=im.split()
                mask=ImageChops.multiply(ImageChops.multiply(*[band.point([255 if abs(v-c)<=6 else 0 for v in range(256)]) for band,c in zip(channels[:2],color[:2])]),channels[2].point([255 if abs(v-color[2])<=6 else 0 for v in range(256)]))
                return mask.histogram()[255]
            def settled_initial_raster():
                # Returning from Presenter can briefly leave a blended/stale
                # GM frame. Admit the baseline only after the exact GM window
                # is focused, the intended saved map remains in its tab, all
                # primary/negative palette thresholds pass, and two
                # consecutive full RGB crops are byte-for-byte identical.
                wait_mode(access,gm_ref,"gm")
                tab=find_tab(last_ws()["state"]["working"]["tree"],MT)
                assert tab and tab[1]["destination"]=={"kind":"record","recordKind":"map","recordId":TARGET},tab
                prior=None;prior_rect=None;attempt=0;deadline=time.monotonic()+20
                while time.monotonic()<deadline:
                    focused=xdo("getwindowfocus").strip().lower()==str(gm_wid).lower()
                    if not focused:
                        prior=None;prior_rect=None;attempt+=1;time.sleep(.12);continue
                    name=f"initial-settle-{attempt:02d}"
                    rect=screenshot(name);current=crop(name)
                    primary=all(color_count(current,c)>1000 for c in PRIMARY)
                    negative=all(color_count(current,c)<50 for c in OTHER)
                    same=(prior is not None and rect==prior_rect and current.size==prior.size
                          and ImageChops.difference(prior,current).getbbox() is None)
                    if primary and negative and same:
                        (OUT/"initial.png").write_bytes((OUT/(name+".png")).read_bytes())
                        (OUT/"initial-art.png").write_bytes((OUT/(name+"-art.png")).read_bytes())
                        return rect
                    prior=current.copy() if primary and negative else None
                    prior_rect=rect if prior is not None else None
                    attempt+=1;time.sleep(.12)
                raise AssertionError("Initial artwork never produced consecutive focused exact-primary RGB captures")
            def pointer_art(xf=.5,yf=.5,rect=None):
                x,y,w,h=rect if rect is not None else art_rect()
                return int(x+w*xf),int(y+h*yf)
            def wheel_art(rect):
                # One X11 Button4 click is one positive wheel-notch action.
                # Keep it separate from the later pan under the held ACK.
                x,y=pointer_art(.55,.45,rect);xdo("mousemove","--window",gm_wid,x,y);xdo("click",4)
            def pan_art(dx,dy,*,cancel=False,rect=None):
                x,y=pointer_art(rect=rect);xdo("mousemove","--window",gm_wid,x,y);xdo("mousedown",2)
                if dx or dy:
                    xdo("mousemove","--window",gm_wid,x+dx//2,y+dy//2);time.sleep(.08)
                    xdo("mousemove","--window",gm_wid,x+dx,y+dy);time.sleep(.12)
                if cancel:xdo("key","Escape")
                xdo("mouseup",2)
            def heartbeat_ready():
                count=wire_count("presentation.heartbeat")
                wait(lambda:wire_count("presentation.heartbeat")>count,10);time.sleep(.25)
            wait(lambda:enabled("open-campaign"));click("open-campaign")
            wait(lambda:wire_count("campaign.open")==1 and enabled("stage-npc"));wait(artwork)
            assert last_ws()["state"]["working"]["focusedPane"]==NP
            rows=light_rows(gm_ref)
            assert not any(r["name"]=="GM map canvas" or r["id"] in {"gm-map-canvas","map-tools","map-authoring"} for r in rows)
            def ready_transport_after(method,status_label,key):
                # The model's current status is published after the exact
                # authoritative acknowledgement and follow-up Live read. Do
                # not click a stale enabled AT node from the preceding frame.
                def ready():
                    rows=wire()
                    return (wire_count(method)==1 and
                            len(rows)%2==0 and rows[-1]["phase"]=="ack" and
                            any(r["method"]=="presentation.live" and r["phase"]=="ack" and r["ok"]
                                for r in rows[next(i for i,r in enumerate(rows) if r["method"]==method and r["phase"]=="sent")+1:]) and
                            keyed("status")["name"]==status_label and enabled(key))
                wait(ready,20)
            def physical_transport(key):
                x,y,w,h=extent(wait(lambda:ref_for(key)))
                assert w>0 and h>0 and 0<=x<1900 and 0<=y<1700
                assert enabled(key)
                xdo("mousemove","--window",gm_wid,int(x+w/2),int(y+h/2),"click","1")
            click("stage-npc");wait(lambda:wire_count("presentation.stage")==1)
            ready_transport_after("presentation.stage","Staged saved content. Paused presentations only update Next.","play")
            physical_transport("play");wait(lambda:wire_count("presentation.play")==1)
            player_wid=wait(lambda:window("Player preview"));xdo("windowmove",player_wid,2000,30);xdo("windowactivate","--sync",gm_wid)
            ready_transport_after("presentation.play","Player window showing the restored Live frame.","pause")
            wait_mode(access,gm_ref,"presenter")
            physical_transport("pause");wait(lambda:wire_count("presentation.pause")==1)
            return_gm_after_play(access,gm_ref)
            capture(player_wid,"held-before")
            settled_initial_raster()
            assert all(color_count(crop("initial"),c)>1000 for c in PRIMARY)
            assert all(color_count(crop("initial"),c)<50 for c in OTHER)
            assert len(positions())==0 and position(MT)["camera"] is None
            # No gesture movement and cancellation never checkpoint a fit/clamp.
            pan_art(0,0);time.sleep(.5);screenshot("no-motion");equals("initial","no-motion");assert not positions()
            pan_art(70,40,cancel=True);time.sleep(.5);screenshot("cancelled");equals("initial","cancelled");assert not positions()
            heartbeat_ready();click("npc-edit");wait(lambda:exists("npc-notes-leaf-0-c0"))
            field=keyed("npc-notes-leaf-0-c0");field_ref=tuple(field["ref"]);original=field["text"]
            assert call(access,field_ref,COMPONENT,"GrabFocus")[0]
            wait(lambda:FOCUSED in state(access,field_ref))
            xdo("key","End");xdo("type"," LOCAL")
            wait(lambda:call(access,field_ref,TEXT,"GetText",GLib.Variant("(ii)",(0,-1)))[0]==original+" LOCAL")
            art_bounds=screenshot("dirty-before")
            directory_bounds=directory_rect()
            before_acks=wire_count("workspace.apply")
            wheel_art(art_bounds);wait(lambda:len(positions())==1)
            assert wire_count("workspace.apply")==before_acks
            assert positions()[0]["tabId"]==MT and positions()[0]["position"]["camera"]["zoom"]!=1
            # The pinned X11 adapter reports this one Button4 action as one
            # or two wheel ticks across runs. Admit only those two discrete
            # exact factors; never infer or retry a second physical action.
            wheel_zoom=positions()[0]["position"]["camera"]["zoom"]
            assert wheel_zoom in (1.2,1.44),wheel_zoom
            screenshot("wheel-inflight",art_bounds);changed("dirty-before","wheel-inflight")
            # Use the independently measured actual stable pane bounds; no
            # expensive accessibility scans inside the held host deadline.
            # Both the scroll and completed pan arrive before any first ACK.
            x,y,w,h=directory_bounds;xdo("mousemove","--window",gm_wid,int(x+100),int(y+100));xdo("click","--repeat",2,"--delay",45,5)
            # Observe the directory's single physical scroll reaching a
            # changed, stable actual raster before the one subsequent pan.
            # The host ACK stays held throughout; no second scroll or
            # mutation is sent. This preserves the exact intended queue
            # order MT wheel -> DT scroll -> MT pan even if wheel events
            # paint/settle slowly under concurrent software-GPU load.
            def directory_crop(name):
                dx,dy,dw,dh=map(int,directory_bounds)
                with Image.open(OUT/(name+".png")) as im:
                    assert 0<=dx<dx+dw<=im.width and 0<=dy<dy+dh<=im.height
                    return im.convert("RGB").crop((dx,dy,dx+dw,dy+dh))
            directory_before=directory_crop("wheel-inflight")
            prior=None;stable=None
            for attempt in range(6):
                assert wire_count("workspace.apply")==before_acks and len(positions())==1
                name=f"directory-inflight-observation-{attempt}"
                screenshot(name,art_bounds)
                assert wire_count("workspace.apply")==before_acks and len(positions())==1
                current=directory_crop(name)
                assert current.size==directory_before.size
                if ImageChops.difference(directory_before,current).getbbox() is not None:
                    if prior is not None and ImageChops.difference(prior,current).getbbox() is None:
                        stable=name;break
                    prior=current
                else:prior=None
                # Native position queue debounce is 220ms. Observe a
                # later actual frame after that interval before pan.
                time.sleep(.35)
            assert stable is not None,"no exact changed stable directory raster during held ACK"
            assert wire_count("workspace.apply")==before_acks and len(positions())==1
            pan_art(65,35,rect=art_bounds)
            # A physical gesture is sent exactly once. Its X11 input emits
            # an intermediate (+32,+17) motion then the final (+65,+35)
            # motion. Under software-GPU load an arbitrary changed frame
            # can be that midpoint, not the final gesture. Admit only the
            # exact translated RGB overlap while the ACK is still held;
            # the full artwork crop must also equal the later accepted frame.
            def final_pan_observed(name):
                before,after=crop("wheel-inflight"),crop(name)
                if before.size!=after.size:return False
                w,h=before.size;dx,dy=65,35;margin=4
                assert w>dx+2*margin and h>dy+2*margin
                a=before.crop((margin,margin,w-dx-margin,h-dy-margin))
                b=after.crop((dx+margin,dy+margin,w-margin,h-margin))
                return ImageChops.difference(a,b).getbbox() is None
            screenshot("pan-and-scroll-inflight",art_bounds)
            observed="pan-and-scroll-inflight"
            for attempt in range(7):
                assert wire_count("workspace.apply")==before_acks and len(positions())==1
                if final_pan_observed(observed):
                    break
                assert attempt<6,("wheel-inflight",observed,"no exact completed pan inflight crop")
                observed=f"pan-and-scroll-inflight-observation-{attempt+1}"
                screenshot(observed,art_bounds)
            assert wire_count("workspace.apply")==before_acks and len(positions())==1
            if observed!="pan-and-scroll-inflight":
                for suffix in (".png","-art.png"):
                    (OUT/("pan-and-scroll-inflight-first-frame"+suffix)).write_bytes((OUT/("pan-and-scroll-inflight"+suffix)).read_bytes())
                    (OUT/("pan-and-scroll-inflight"+suffix)).write_bytes((OUT/(observed+suffix)).read_bytes())
            changed("wheel-inflight","pan-and-scroll-inflight")
            assert wire_count("workspace.apply")==before_acks and len(positions())==1
            (OUT/"release-position").touch()
            wait(lambda:wire_count("workspace.apply")==before_acks+3,20)
            wait(lambda:enabled("check-host-state"));time.sleep(.4)
            assert [p["tabId"] for p in positions()]==[MT,DT,MT],positions()
            first=positions()[0]["position"]["camera"];last=position(MT)["camera"]
            assert first["zoom"]==last["zoom"] and (first["x"],first["y"])!=(last["x"],last["y"])
            assert position(DT)["scrollY"]>0
            assert FOCUSED in state(access,field_ref) and last_ws()["state"]["working"]["focusedPane"]==NP
            xdo("type","_STILL_LOCAL")
            wait(lambda:call(access,field_ref,TEXT,"GetText",GLib.Variant("(ii)",(0,-1)))[0]==original+" LOCAL_STILL_LOCAL")
            assert art_rect()==art_bounds and directory_rect()==directory_bounds
            screenshot("accepted-dirty");equals("pan-and-scroll-inflight","accepted-dirty")
            heartbeat_ready();click("discard");wait(lambda:enabled("npc-edit"))
            screenshot("accepted-read");equals("accepted-dirty","accepted-read")
            click("shell-mode-presenter");wait(lambda:20 in keyed("shell-mode-presenter")["states"])
            click("shell-mode-gm");wait(lambda:20 in keyed("shell-mode-gm")["states"]);wait(artwork);time.sleep(.4)
            screenshot("mode-restored");settled_equals("accepted-read","mode-restored")
            assert len(positions())==3
            heartbeat_ready();click("save-layout");wait(lambda:enabled("layout-confirm-confirm"));click("layout-confirm-confirm")
            wait(lambda:actions()[-1]["kind"]=="saveLayout" and not last_ws()["layoutDirty"])
            capture(player_wid,"held-after")
            assert ImageChops.difference(Image.open(OUT/"held-before.png").convert("RGB"),Image.open(OUT/"held-after.png").convert("RGB")).getbbox() is None
            player_ref=wait(lambda:native_windows(access,app_ref).get("Player preview"))
            packed=json.dumps(light_rows(player_ref))
            for s in ("PRIVATE",TARGET,HIDDEN,NPC):assert s not in packed,s
            click("stop");wait(lambda:wire_count("presentation.stop")==1 and not window("Player preview"))
            native.terminate();native.wait(timeout=8)
            env.pop("CAMPAIGN_COMPARISON_IMAGE_PROXY",None);env["CAMPAIGN_HOST"]=str(HOST)
            native=launch(env,[NATIVE,str(PACKAGE)],stdout=open_log("reopen.log"),stderr=subprocess.STDOUT)
            gm_wid=wait(lambda:window("Campaign Manager"));xdo("windowsize",gm_wid,1900,1700);xdo("windowmove",gm_wid,10,10);xdo("windowactivate","--sync",gm_wid)
            app_ref=wait(registered);gm_ref=wait(lambda:native_windows(access,app_ref).get("Campaign Manager"))
            wait(lambda:enabled("open-campaign"));click("open-campaign");wait(lambda:enabled("npc-edit"));wait(artwork);time.sleep(.7)
            screenshot("fresh-reopened");settled_equals("mode-restored","fresh-reopened")
            (OUT/"measurements.json").write_text(json.dumps(dict(**HASHES,camera=last,scroll=position(DT),initial=BASE_WS["state"]["working"]["focusedPane"],focused=NP,heldAE=0,restoredAE=0,delayedMixed=True),indent=2))
        except Exception:
            try:
                if 'gm_wid' in locals():capture(gm_wid,"failure-gm")
                if 'gm_ref' in locals():(OUT/"failure-tree.json").write_text(json.dumps(light_rows(gm_ref),indent=2))
            except Exception:pass
            raise
        finally:
            # Release only the owned synthetic relay on failure too; this
            # prevents a secondary timeout obscuring the initial assertion.
            (OUT/"release-position").touch(exist_ok=True)
            for p in reversed(PROCESSES):
                if p.poll() is None:p.terminate()
            for p in reversed(PROCESSES):
                try:p.wait(timeout=8)
                except subprocess.TimeoutExpired:p.kill();p.wait()
            for f in LOGS:f.close()

proof()
requests=[("campaign.open",dict(path=str(PACKAGE),expectedRevision=0)),("workspace.status",{}),("presentation.status",{}),("presentation.live",{})]
rr=[json.loads(l)["result"] for l in subprocess.check_output([HOST,"run"],input="".join(json.dumps(dict(method=m,params=p))+"\n" for m,p in requests),text=True).splitlines()]
assert rr[0]["campaign"]==BASELINE and rr[2]["status"]=="stopped" and rr[3] is None
assert not rr[1]["layoutDirty"] and rr[1]["state"]["working"]["focusedPane"]==NP
assert next(l["saved"] for l in rr[1]["state"]["layouts"] if l["id"]==rr[1]["state"]["activeLayout"])==rr[1]["state"]["working"]
trace=[json.loads(l) for l in WIRE.read_text().splitlines()]
assert len(trace)%2==0 and all(a["phase"]=="sent" and b["phase"]=="ack" and a["method"]==b["method"] and b["ok"] for a,b in zip(trace[::2],trace[1::2]))
sent=trace[::2]
actions=[r["params"]["action"] for r in sent if r["method"]=="workspace.apply"]
assert [a["kind"] for a in actions]==["setPosition","setPosition","setPosition","saveLayout"],actions
assert [a["tabId"] for a in actions[:3]]==[MT,DT,MT]
for i,row in enumerate(trace):
    if row["phase"]=="sent" and row["method"]=="workspace.apply" and row["params"]["action"]["kind"]=="setPosition":
        assert trace[i-2]["method"]==trace[i-1]["method"]==trace[i+2]["method"]==trace[i+3]["method"]=="workspace.status"
        assert trace[i+1]["result"]==trace[i+3]["result"]
        before=trace[i-1]["result"];after=trace[i+1]["result"]
        assert before["state"]["working"]["focusedPane"]==after["state"]["working"]["focusedPane"]==NP
        a=row["params"]["action"];target=a["tabId"]
        expected=copy.deepcopy(before);expected["workspaceRevision"]+=1;expected["persisted"]=True
        pane,tab=find_tab(expected["state"]["working"]["tree"],target)
        if target==MT:
            assert pane==MP and tab["position"]==dict(a["position"],camera=tab["position"]["camera"])
        else:
            assert pane==DP and tab["position"]==dict(a["position"],scrollX=tab["position"]["scrollX"],scrollY=tab["position"]["scrollY"])
        tab["position"]=copy.deepcopy(a["position"])
        for key in ("history","recentlyClosed"):
            for visit in expected["state"][key]:
                if visit["layoutId"]==expected["state"]["activeLayout"] and visit["tab"]["destination"]==tab["destination"]:
                    visit["paneId"]=pane;visit["tab"]=copy.deepcopy(tab)
        saved=next(l["saved"] for l in expected["state"]["layouts"] if l["id"]==expected["state"]["activeLayout"])
        expected["layoutDirty"]=expected["state"]["working"]!=saved
        assert expected==after
tree=rr[1]["state"]["working"]["tree"]
assert find_tab(tree,MT)[1]["position"]==actions[2]["position"]
assert find_tab(tree,DT)[1]["position"]==actions[1]["position"]
assert find_tab(tree,HT)[1]["position"]==find_tab(BASE_WS["state"]["working"]["tree"],HT)[1]["position"]
assert any(r["method"]=="map.get" for r in sent)
assert all(r["params"]["mapId"]==TARGET for r in sent if r["method"]=="map.get")
assert not any(r["method"].startswith(("token.","grid.","fog.","creature.")) for r in sent)
description=json.loads(subprocess.check_output([HOST,"run"],input=json.dumps(dict(method="system.describe",params={}))+"\n",text=True))["result"]
mutations=[r["method"] for r in sent if r["method"] in description["mutations"]]
assert set(mutations)<={"campaign.open","workspace.apply","presentation.stage","presentation.play","presentation.pause","presentation.stop","presentation.heartbeat","recovery.autoCheckpoint"},mutations
print("PASS exact decorative comparison artwork camera, mixed position ACK, retained focus/held and fresh reopen",OUT)
