#!/usr/bin/python3
"""Actual private X11 decorative artwork outline workflow, synthetic art only."""
import base64
from collections import Counter
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
from PIL import Image

app=Path(__file__).resolve().parent.parent
host=Path(os.environ.get("CAMPAIGN_DECORATION_REAL_HOST",os.environ.get("CAMPAIGN_HOST",app.parent.parent/"target/debug/campaign"))).resolve()
binary=Path(os.environ.get("CAMPAIGN_NATIVE_BIN",app/"target/debug/campaign-native")).resolve()

def proxy():
    mode=os.environ["CAMPAIGN_DECORATION_PROXY"]
    p=subprocess.Popen([host,"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
    try:
        with open(os.environ["CAMPAIGN_DECORATION_WIRE"],"w",buffering=1) as log:
            for line in sys.stdin:
                req=json.loads(line);m=req["method"]
                log.write(json.dumps(dict(method=m,phase="sent",params=req["params"]))+"\n")
                p.stdin.write(line);p.stdin.flush();response=p.stdout.readline()
                if not response:break
                row=json.loads(response);ok="result" in row
                # Retain the genuine successful result as independent evidence;
                # send one malformed envelope only to the native adapter.
                log.write(json.dumps(dict(method=m,phase="ack",ok=ok,result=row.get("result")))+"\n")
                if ok and m=="template.create" and mode=="bad-ack":
                    row["result"]={"syntheticUnsupported":True};response=json.dumps(row)+"\n"
                sys.stdout.write(response);sys.stdout.flush()
    except BrokenPipeError:pass
    finally:
        p.stdin.close()
        try:p.wait(timeout=4)
        except subprocess.TimeoutExpired:p.kill();p.wait()

if os.environ.get("CAMPAIGN_DECORATION_PROXY"):
    proxy();sys.exit()

out=Path(sys.argv[1]).resolve()
out.mkdir(parents=True,exist_ok=True)

def seed(name):
    work=Path(tempfile.mkdtemp(prefix=name+"-",dir=out));package=work/"synthetic.campaign"
    art=work/"art.png";Image.new("RGB",(400,300),"#58736a").save(art)
    p=subprocess.Popen([host,"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
    serial=rev=0
    def call(method,**params):
        nonlocal serial,rev
        serial+=1;p.stdin.write(json.dumps(dict(jsonrpc="2.0",id=serial,method=method,params=params))+"\n");p.stdin.flush()
        row=json.loads(p.stdout.readline());assert row["id"]==serial and "result" in row,row
        r=row["result"];rev=r.get("revision",rev) if isinstance(r,dict) else rev;return r
    def edit(method,**params):return call(method,expectedRevision=rev,**params)
    edit("campaign.new",name="Synthetic decorative artwork")
    prepared=call("asset.prepareImage",base64=base64.b64encode(art.read_bytes()).decode())
    m=edit("map.create",name="Private illustration",kind="City",image={"type":"img","url":prepared["dataUrl"]},width=400,height=300,locationIds=[],pins=[],party=None)["map"]
    mid=m["id"]
    edit("map.visibility.setTitle",mapId=mid,publicTitle="Paper illustration")
    edit("map.fog.paint",mapId=mid,mode="reveal",rects=[{"min":{"x":0,"y":0},"max":{"x":1,"y":1}}])
    # Oversized historical artwork decoration: outside the native editor's
    # ordinary local decorative size limit, must remain opaque/unchanged.
    legacy=edit("template.create",mapId=mid,origin={"kind":"point","point":{"x":.2,"y":.3},"snap":False},shape={"kind":"circle","radius":510,"units":"imagePixels"})["template"]
    edit("campaign.save",path=str(package))
    baseline=call("campaign.inspect")["campaign"]
    w=call("workspace.status")
    call("workspace.apply",campaignId=w["campaignId"],expectedWorkspaceRevision=w["workspaceRevision"],action={"kind":"open","destination":{"kind":"record","recordKind":"map","recordId":mid}})
    p.stdin.close();assert p.wait(timeout=10)==0
    return package,mid,legacy,baseline

def readback(package):
    requests=[("campaign.open",dict(path=str(package),expectedRevision=0)),("campaign.inspect",{}),("presentation.status",{}),("presentation.live",{})]
    raw="".join(json.dumps(dict(method=m,params=p))+"\n" for m,p in requests)
    rows=[json.loads(l) for l in subprocess.check_output([host,"run"],input=raw,text=True).splitlines()]
    assert all("result" in r for r in rows),rows
    return [r["result"] for r in rows]

import select
import time
from gi.repository import Gio,GLib
A="org.a11y.atspi.Accessible";ACTION="org.a11y.atspi.Action";PROPS="org.freedesktop.DBus.Properties";COMPONENT="org.a11y.atspi.Component"
REGISTRY=("org.a11y.atspi.Registry","/org/a11y/atspi/accessible/root")
DBUS=("org.freedesktop.DBus","/org/freedesktop/DBus")
def connect(address):
    return Gio.DBusConnection.new_for_address_sync(address,Gio.DBusConnectionFlags.AUTHENTICATION_CLIENT|Gio.DBusConnectionFlags.MESSAGE_BUS_CONNECTION,None,None)
def call(c,ref,iface,method,args=None):
    return c.call_sync(*ref,iface,method,args,None,Gio.DBusCallFlags.NONE,3000,None).unpack()
def props(c,ref,iface=A):return call(c,ref,PROPS,"GetAll",GLib.Variant("(s)",(iface,)))[0]
def children(c,ref):return [tuple(x)for x in call(c,ref,A,"GetChildren")[0]]
def state(c,ref):
    return [32*w+i for w,v in enumerate(call(c,ref,A,"GetState")[0])for i in range(32)if v&(1<<i)]
def wait(fn,seconds=15):
    end=time.monotonic()+seconds
    while time.monotonic()<end:
        try:
            if answer:=fn():return answer
        except GLib.Error:pass # live accessibility tree can remount
        time.sleep(.08)
    raise AssertionError("Timed out waiting for actual native action")
def walk(c,ref,full=False):
    result=[];seen=set()
    def descend(ref,depth):
        assert depth<80 and len(seen)<2500 and ref not in seen
        seen.add(ref);p=props(c,ref);r=dict(ref=ref,id=p.get("AccessibleId",""),name=p.get("Name",""),description=p.get("Description",""),depth=depth)
        if full:
            r.update(states=state(c,ref),interfaces=call(c,ref,A,"GetInterfaces")[0],attributes=call(c,ref,A,"GetAttributes")[0])
            if "org.a11y.atspi.Text" in r["interfaces"]:
                r["text"]=call(c,ref,"org.a11y.atspi.Text","GetText",GLib.Variant("(ii)",(0,-1)))[0]
        result.append(r)
        for child in children(c,ref):descend(child,depth+1)
    descend(ref,0);return result
def node(c,root,key):
    # Exact accessible key, not text inference or screen coordinates.
    matches=[r for r in walk(c,root)if r["id"]==key]
    return matches[0]if len(matches)==1 else None
def rows(wire):
    return [json.loads(line)for line in wire.read_text().splitlines()if line.endswith("}")]if wire.exists() else []
def sent(w,m):return [x for x in w if x["phase"]=="sent"and x["method"]==m]
def ack(w,m):return [x for x in w if x["phase"]=="ack"and x["method"]==m]
def live_frames(w):return [x["result"]for x in ack(w,"presentation.live")if x["ok"]and x["result"]is not None]

class Desktop:
    def __init__(self,private):
        self.procs=[];self.logs=[]
        for name in ("runtime","cache","config","data","state","home"):(private/name).mkdir(mode=0o700)
        self.env=dict(os.environ,XDG_RUNTIME_DIR=str(private/"runtime"),XDG_CACHE_HOME=str(private/"cache"),XDG_CONFIG_HOME=str(private/"config"),XDG_DATA_HOME=str(private/"data"),XDG_STATE_HOME=str(private/"state"),HOME=str(private/"home"),
                      GSETTINGS_BACKEND="memory",NO_AT_BRIDGE="0")
        for k in ("DISPLAY","WAYLAND_DISPLAY","WAYLAND_SOCKET","XAUTHORITY","AT_SPI_BUS_ADDRESS","DBUS_SESSION_BUS_ADDRESS","DBUS_STARTER_ADDRESS","DBUS_STARTER_BUS_TYPE","CAMPAIGN_DEVELOPMENT_FIXTURE_PATH"):
            self.env.pop(k,None)
        self.xdotool=os.environ.get("CAMPAIGN_XDOTOOL","xdotool")
    def log(self,name):
        f=(out/name).open("w");self.logs.append(f);return f
    def launch(self,cmd,**kw):
        p=subprocess.Popen(cmd,env=self.env,**kw);self.procs.append(p);return p
    def startup_line(self,p):
        assert select.select([p.stdout],[],[],10)[0],p.args
        line=p.stdout.readline().strip();assert line,p.args;return line
    def run(self,*args,required=True):
        return subprocess.run([str(x)for x in args],env=self.env,text=True,stdout=subprocess.PIPE,stderr=subprocess.DEVNULL,timeout=15,check=required).stdout.strip()
    def xdo(self,*args,required=True):return self.run(self.xdotool,*args,required=required)
    def start(self):
        x=self.launch([os.environ.get("CAMPAIGN_XVFB","Xvfb"),"-displayfd","1","-screen","0","1800x1840x24","-nolisten","tcp","-ac"],stdout=subprocess.PIPE,stderr=self.log("xvfb.log"),text=True)
        d=self.startup_line(x);assert d.isdigit();self.env["DISPLAY"]=":"+d
        b=self.launch(["dbus-daemon","--session","--nofork","--print-address=1"],stdout=subprocess.PIPE,stderr=self.log("dbus.log"),text=True)
        self.env["DBUS_SESSION_BUS_ADDRESS"]=self.startup_line(b);session=connect(self.env["DBUS_SESSION_BUS_ADDRESS"])
        bus=("org.a11y.Bus","/org/a11y/bus")
        call(session,bus,PROPS,"Set",GLib.Variant("(ssv)",("org.a11y.Status","IsEnabled",GLib.Variant("b",True))))
        self.env["AT_SPI_BUS_ADDRESS"]=call(session,bus,"org.a11y.Bus","GetAddress")[0]
        self.c=connect(self.env["AT_SPI_BUS_ADDRESS"]);children(self.c,REGISTRY)
        self.launch([os.environ.get("CAMPAIGN_X11_WM","xfwm4"),"--compositor=off","--replace"],stdout=self.log("wm.log"),stderr=subprocess.STDOUT)
        wait(lambda:"# 0x"in self.run("xprop","-root","_NET_SUPPORTING_WM_CHECK",required=False))
    def window(self,title):
        return next(iter(self.xdo("search","--onlyvisible","--name",f"^{title}$",required=False).splitlines()),None)
    def root(self,title):
        for ref in children(self.c,self.app_ref):
            if props(self.c,ref)["Name"]==title:return ref
        return None
    def open(self,name,pkg,mode="normal"):
        self.wire=out/(name+"-wire.jsonl")
        env=dict(self.env,CAMPAIGN_HOST=str(Path(__file__).resolve()),CAMPAIGN_DECORATION_REAL_HOST=str(host),CAMPAIGN_DECORATION_PROXY=mode,CAMPAIGN_DECORATION_WIRE=str(self.wire))
        self.native=subprocess.Popen([binary],env=env,stdout=self.log(name+".log"),stderr=subprocess.STDOUT)
        self.procs.append(self.native);self.gm=wait(lambda:self.window("Campaign Manager"))
        self.xdo("windowsize",self.gm,1600,1700);self.xdo("windowmove",self.gm,10,10);self.xdo("windowactivate","--sync",self.gm)
        def registered():
            for ref in children(self.c,REGISTRY):
                pid=call(self.c,DBUS,"org.freedesktop.DBus","GetConnectionUnixProcessID",GLib.Variant("(s)",(ref[0],)))[0]
                if pid==self.native.pid:return ref
            return None
        self.app_ref=wait(registered);self.gm_ref=wait(lambda:self.root("Campaign Manager"))
        path=wait(lambda:node(self.c,self.gm_ref,"open-path"))
        assert call(self.c,path["ref"],COMPONENT,"GrabFocus")[0];wait(lambda:12 in state(self.c,path["ref"]))
        self.xdo("type","--delay",3,pkg)
        self.action("open-campaign","Open","campaign.open")
    def action(self,key,label,method=None):
        self.xdo("windowactivate","--sync",self.gm)
        before=len(sent(rows(self.wire),method)) if method else 0
        trace=rows(self.wire)
        active=len(ack(trace,"presentation.play"))>len(ack(trace,"presentation.stop"))
        # Each acknowledged elapsed tick can briefly disable the guarded
        # decorative controls. Synchronize to a *fresh* complete tick while
        # active before the one physical action. Read-only observation can
        # wait; never retry any local or host action.
        if active:
            count_=len(ack(trace,"presentation.heartbeat"))
            wait(lambda:len(ack(rows(self.wire),"presentation.heartbeat"))>count_
                 and len(sent(rows(self.wire),"presentation.heartbeat"))==len(ack(rows(self.wire),"presentation.heartbeat")),12)
        def ready():
            trace=rows(self.wire)
            if len(trace)%2 or (trace and trace[-1]["phase"]!="ack"):return None
            r=node(self.c,self.gm_ref,key)
            if not r or (label is not None and r["name"]!=label) or 8 not in state(self.c,r["ref"]):return None
            if ACTION not in call(self.c,r["ref"],A,"GetInterfaces")[0]:return None
            count=props(self.c,r["ref"],ACTION)["NActions"]
            if not any(call(self.c,r["ref"],ACTION,"GetName",GLib.Variant("(i)",(i,)))[0]=="click" for i in range(count)):return None
            x,y,w,h=call(self.c,r["ref"],COMPONENT,"GetExtents",GLib.Variant("(u)",(0,)))[0]
            if w<=0 or h<=0 or not (0<=x+w/2<1800 and 0<=y+h/2<1840):return None
            # Validate the same exact enabled control after geometry read
            # and no new unacknowledged host work, not another click.
            late=rows(self.wire)
            if len(late)%2 or (late and late[-1]["phase"]!="ack") or 8 not in state(self.c,r["ref"]):return None
            return (int(x+w/2),int(y+h/2))
        x,y=wait(ready,20)
        self.xdo("mousemove",x,y,"click","1")
        if method:
            wait(lambda:len(ack(rows(self.wire),method))>before or any(x["phase"]=="dropped"and x["method"]==method for x in rows(self.wire)),20)
            assert len(sent(rows(self.wire),method))==before+1
        time.sleep(.45)
    def preview_once(self,map_id,revision,shape,origin,*,new_point=False):
        # Artwork points remain independently accepted actual physical
        # gestures. A moving raster button can misroute a physical Preview
        # click after layout changes; use its exact current Action once.
        key,label,method="artwork-outline-preview","Preview decorative outline","template.preview"
        self.xdo("windowactivate","--sync",self.gm)
        trace=rows(self.wire)
        before=len(sent(trace,method))
        active=len(ack(trace,"presentation.play"))>len(ack(trace,"presentation.stop"))
        heartbeat_before=len(ack(trace,"presentation.heartbeat"))
        previous=None
        def read_field(key):
            field=node(self.c,self.gm_ref,key)
            if not field:return None
            return call(self.c,field["ref"],"org.a11y.atspi.Text","GetText",GLib.Variant("(ii)",(0,-1)))[0]
        def admitted():
            nonlocal previous
            last=previous
            previous=None
            trace=rows(self.wire)
            if len(trace)%2 or any(a["phase"]!="sent" or b["phase"]!="ack"
                    or a["method"]!=b["method"] or not b["ok"]
                    for a,b in zip(trace[::2],trace[1::2],strict=True)):
                return None
            if len(sent(trace,method))!=before:
                return None
            if active:
                heartbeat=ack(trace,"presentation.heartbeat")
                if len(heartbeat)<=heartbeat_before:return None
                label_=node(self.c,self.gm_ref,"presenter-elapsed")
                if not label_ or label_["name"]!=f"Checkpoint elapsed: {heartbeat[-1]['result']['elapsedMs']//1000} s":
                    return None
            if new_point and not named_once(self,"Point selected on artwork."):
                return None
            size=shape.get("radius",shape.get("range"))
            if read_field("artwork-outline-size")!=str(int(size)):
                return None
            if shape["kind"]=="cone" and (read_field("artwork-outline-rotation")!=str(int(shape["directionDegrees"]))
                    or read_field("artwork-outline-opening")!=str(int(shape["apertureDegrees"]))):
                return None
            current=node(self.c,self.gm_ref,key)
            if not current or current["name"]!=label or 8 not in state(self.c,current["ref"]):
                return None
            ref=current["ref"]
            if ACTION not in call(self.c,ref,A,"GetInterfaces")[0]:
                return None
            actions=[call(self.c,ref,ACTION,"GetName",GLib.Variant("(i)",(i,)))[0]
                     for i in range(props(self.c,ref,ACTION)["NActions"])]
            if actions.count("click")!=1:
                return None
            bounds=tuple(call(self.c,ref,COMPONENT,"GetExtents",GLib.Variant("(u)",(0,)))[0])
            x,y,w,h=bounds
            if w<=0 or h<=0 or not (0<=x+w/2<1800 and 0<=y+h/2<1840):
                return None
            late=node(self.c,self.gm_ref,key)
            if (not late or late["ref"]!=ref or late["name"]!=label or 8 not in state(self.c,ref)
                    or tuple(call(self.c,ref,COMPONENT,"GetExtents",GLib.Variant("(u)",(0,)))[0])!=bounds
                    or rows(self.wire)!=trace):
                return None
            previous=(ref,actions.index("click"),bounds,len(trace))
            return previous if previous==last else None
        ref,index,bounds,wire_rows=wait(admitted,30)
        assert call(self.c,ref,ACTION,"DoAction",GLib.Variant("(i)",(index,)))[0]
        (out/f"{self.wire.stem}-preview-{before+1}-admission.json").write_text(json.dumps(dict(
            key=key,ref=list(ref),actionIndex=index,bounds=bounds,wireRows=wire_rows,
            shape=shape,newPoint=new_point,singleDispatch=True),indent=2)+"\n")
        wait(lambda:len(ack(rows(self.wire),method))==before+1,20)
        requests=sent(rows(self.wire),method); replies=ack(rows(self.wire),method)
        assert len(requests)==before+1 and replies[-1]["ok"]
        request=requests[-1]["params"]; result=replies[-1]["result"]
        point=request["origin"]["point"]
        assert request==dict(mapId=map_id,origin=dict(kind="point",point=point,snap=False),shape=shape)
        if new_point:
            assert abs(point["x"]-origin["x"])<.01 and abs(point["y"]-origin["y"])<.01
        else:
            assert point==origin
        assert result["mapId"]==map_id and result["revision"]==revision
        assert result["origin"]==dict(requested=point,effective=point,snapped=False)
        assert result["geometry"]["originNormalized"]==point and result["geometry"]["outline"]["kind"]==shape["kind"]
        assert result["geometry"]["radialImagePixels"]==shape.get("radius",shape.get("range"))
        time.sleep(.45)
        return point
    def disabled(self,key,label):
        r=wait(lambda:node(self.c,self.gm_ref,key))
        assert r["name"]==label and 8 not in state(self.c,r["ref"]) and ACTION not in call(self.c,r["ref"],A,"GetInterfaces")[0],r
    def snapshot(self,title,name,predicate=lambda tree:True,settled_player=False):
        wid=wait(lambda:self.window(title));self.xdo("windowactivate","--sync",wid)
        def ready():
            ref=self.root(title)
            if not ref:return None
            tree=walk(self.c,ref,True)
            if not predicate(tree):return None
            if settled_player:
                ids={row["id"]:row for row in tree if row["id"]}
                if not all(key in ids for key in ("public-card","public-name","public-map","public-map-raster")):
                    return None
                if ids["public-name"]["name"]!="Paper illustration":return None
                states_=state(self.c,ref)
                if 1 not in states_ or 12 not in states_:return None
                if self.xdo("getwindowfocus").lower()!=str(wid).lower():return None
            return ref,tree
        if not settled_player:
            ref,tree=wait(ready,20)
            (out/(name+".json")).write_text(json.dumps(tree,indent=2,ensure_ascii=False)+"\n")
            time.sleep(.2);self.run("import","-window",wid,str(out/(name+".png")))
            return tree

        # Player captures gate on the exact intended card, active X11/AT-SPI
        # focus, and a visually rendered title. Then require three consecutive
        # identical full-window captures with the same accessible identities.
        # This rejects both an unfocused pre-paint frame and a stable stale
        # frame that happens to retain the new accessibility subtree.
        image_path=out/(name+".png")
        prior_hash=None;prior_signature=None;stable=0
        deadline=time.monotonic()+20
        while time.monotonic()<deadline:
            current=ready()
            if not current:
                prior_hash=prior_signature=None;stable=0;time.sleep(.12);continue
            ref,tree=current
            signature=[(row["ref"],row["id"],row["name"],row["depth"]) for row in tree]
            self.run("import","-window",wid,str(image_path))
            with Image.open(image_path) as captured:
                rgb=captured.convert("RGB")
                title_pixels=Counter(rgb.getdata())[(242,229,205)]
                dimensions=rgb.size
                pixel_hash_=hashlib.sha256(repr(dimensions).encode()+rgb.tobytes()).hexdigest()
            if title_pixels<100:
                prior_hash=prior_signature=None;stable=0;time.sleep(.12);continue
            if pixel_hash_==prior_hash and signature==prior_signature:
                stable+=1
            else:
                stable=1
            prior_hash,prior_signature=pixel_hash_,signature
            if stable>=3:
                (out/(name+".json")).write_text(json.dumps(tree,indent=2,ensure_ascii=False)+"\n")
                return tree
            time.sleep(.18)
        raise AssertionError("Timed out waiting for focused, rendered, stable player card: "+name)
    def close_native(self):
        if self.native.poll()is None:self.native.terminate()
        self.native.wait(timeout=8)
        time.sleep(.3)
    def close(self):
        for p in reversed(self.procs):
            if p.poll()is None:p.terminate()
        for p in reversed(self.procs):
            try:p.wait(timeout=8)
            except subprocess.TimeoutExpired:p.kill();p.wait()
        for f in self.logs:f.close()


def has(desk,key):
    return node(desk.c,desk.gm_ref,key)
def named_once(desk,name):
    tree=walk(desk.c,desk.gm_ref)
    matches=[row for row in tree if row["name"]==name]
    return matches[0] if len(matches)==1 else None
def enabled_click(desk,key,name):
    row=has(desk,key)
    if not row or row["name"]!=name or 8 not in state(desk.c,row["ref"]):return None
    if ACTION not in call(desk.c,row["ref"],A,"GetInterfaces")[0]:return None
    actions=[call(desk.c,row["ref"],ACTION,"GetName",GLib.Variant("(i)",(i,)))[0]
             for i in range(props(desk.c,row["ref"],ACTION)["NActions"])]
    return row if actions.count("click")==1 else None
def place(desk,x=.5,y=.5):
    desk.action("artwork-outline-arm-point","Choose artwork point")
    # The arm-point click remounts the draft into its Armed phase. Do not
    # infer admission from a canvas or Preview key that exists in Form too.
    wait(lambda:named_once(desk,"Choose a normalized point inside the current artwork."),20)
    canvas=wait(lambda:has(desk,"gm-map-canvas"))
    # Component coordinates are in the actual X11 screen. Click the visible
    # center of the artwork at fit, not a synthetic method call.
    box=call(desk.c,canvas["ref"],COMPONENT,"GetExtents",GLib.Variant("(u)",(0,)))[0]
    px,py,w,h=box
    artw=min(w,h*400/300);arth=min(h,w*300/400)
    desk.xdo("mousemove",round(px+(w-artw)/2+artw*x),round(py+(h-arth)/2+arth*y))
    desk.xdo("click",1)
    # The point is accepted only when the exact selection message appears and
    # the uniquely keyed Preview control is enabled with one click action.
    def selected_and_preview_admitted():
        tree=walk(desk.c,desk.gm_ref)
        if not any(row["name"]=="Point selected on artwork." for row in tree):return None
        return enabled_click(desk,"artwork-outline-preview","Preview decorative outline")
    wait(selected_and_preview_admitted,20)
def input_(desk,key,value):
    field=wait(lambda:has(desk,key))
    assert call(desk.c,field["ref"],COMPONENT,"GrabFocus")[0]
    wait(lambda:12 in state(desk.c,field["ref"]))
    desk.xdo("key","ctrl+a"); desk.xdo("type","--delay",20,value)
def photo(desk,title,name,predicate=lambda t:True):
    return desk.snapshot(title,name,predicate)
def text_has(tree,value):
    return value in json.dumps(tree,ensure_ascii=False)
def pixel_hash(path):
    return hashlib.sha256(Image.open(path).convert("RGB").tobytes()).hexdigest()
def colors(name):
    with Image.open(out/(name+".png")) as im:
        return Counter(im.convert("RGB").getdata())
MINT=(134,200,183);LAVENDER=(195,175,224);OCHRE=(213,199,142)

with tempfile.TemporaryDirectory(prefix="campaign-outlines-x11-") as private:
    desk=Desktop(Path(private))
    try:
        desk.start()
        pkg,mid,legacy,baseline=seed("normal")
        desk.open("normal",pkg)
        desk.action("stage-map","Stage saved map","presentation.stage")
        desk.action("play","Play","presentation.play")
        desk.action("pause","Pause","presentation.pause")
        from presenter_mode_proof import return_gm_after_play
        return_gm_after_play(desk.c,desk.gm_ref)
        before=desk.snapshot("Player preview","player-before",lambda t:text_has(t,"Paper illustration"),settled_player=True)
        assert mid not in json.dumps(before) and legacy["id"] not in json.dumps(before)
        desk.action("map-decorations","Private outlines","template.list")
        desk.action("shell-mode-presenter","Presenter workspace")
        wait(lambda:not has(desk,"artwork-outlines-add"))
        desk.action("shell-mode-gm","GM workspace")
        wait(lambda:has(desk,"map-decorations") and has(desk,"map-decorations")["name"]=="Private outlines")
        desk.action("map-decorations","Private outlines","template.list")
        desk.action("artwork-outlines-add","Add decorative annotation")
        input_(desk,"artwork-outline-size","32")
        place(desk)
        desk.preview_once(mid,1,dict(kind="circle",radius=32.,units="imagePixels"),dict(x=.5,y=.5),new_point=True)
        photo(desk,"Campaign Manager","gm-preview",lambda t:text_has(t,"Verified outline on artwork"))
        desk.action("artwork-outline-cancel","Cancel draft")
        desk.action("artwork-outlines-add","Add decorative annotation")
        input_(desk,"artwork-outline-size","40")
        place(desk,.42,.55)
        selected_origin=desk.preview_once(mid,1,dict(kind="circle",radius=40.,units="imagePixels"),dict(x=.42,y=.55),new_point=True)
        desk.action("artwork-outline-confirm","Confirm retained outline","template.create")
        wait(lambda:has(desk,"artwork-outlines-edit-1"))
        photo(desk,"Campaign Manager","gm-retained")
        desk.action("artwork-outlines-edit-1","Edit outline")
        desk.action("artwork-outline-sector","Circular sector")
        wait(lambda:has(desk,"artwork-outline-rotation") and has(desk,"artwork-outline-opening"))
        photo(desk,"Campaign Manager","gm-sector-form",lambda t:any(r["id"]=="artwork-outline-rotation" for r in t) and any(r["id"]=="artwork-outline-opening" for r in t))
        input_(desk,"artwork-outline-size","35")
        input_(desk,"artwork-outline-rotation","40")
        input_(desk,"artwork-outline-opening","110")
        sector_shape=dict(kind="cone",range=35.,units="imagePixels",directionDegrees=40.,apertureDegrees=110.)
        desk.preview_once(mid,2,sector_shape,selected_origin)
        desk.action("artwork-outline-ochre","Ochre")
        photo(desk,"Campaign Manager","gm-sector-preview",lambda t:text_has(t,"Verified outline on artwork"))
        desk.action("artwork-outline-confirm","Confirm retained outline","template.update")
        wait(lambda:has(desk,"artwork-outlines-edit-1"))
        # An unchanged exact edit is a no-op; no extra authored revision.
        desk.action("artwork-outlines-edit-1","Edit outline")
        desk.preview_once(mid,3,sector_shape,selected_origin)
        desk.action("artwork-outline-confirm","Confirm retained outline","template.update")
        wait(lambda:has(desk,"artwork-outlines-remove-1"))
        desk.action("artwork-outlines-remove-1","Review remove…")
        desk.action("artwork-outline-confirm-remove","Confirm removal","template.remove")
        wait(lambda:has(desk,"artwork-outlines-add") and not has(desk,"artwork-outlines-edit-1"))
        desk.action("map-decorations","Close outlines")
        desk.action("toggle-map-authoring","Edit map")
        desk.action("map-undo","Undo last campaign edit","history.undo")
        desk.action("save-campaign","Save","campaign.save")
        after=desk.snapshot("Player preview","player-held",lambda t:text_has(t,"Paper illustration"),settled_player=True)
        assert pixel_hash(out/"player-before.png")==pixel_hash(out/"player-held.png")
        assert mid not in json.dumps(after) and legacy["id"] not in json.dumps(after)
        # Verify the actual rendered decoration pixels, not merely form/tree
        # captions. The old accepted circle and changed local tint coexist.
        assert colors("gm-preview")[LAVENDER]>10
        assert colors("gm-retained")[MINT]>10
        rendered=colors("gm-sector-preview")
        assert rendered[MINT]>10 and rendered[OCHRE]>10
        player_colors=colors("player-held")
        assert all(player_colors[c]==0 for c in (MINT,LAVENDER,OCHRE))
        wire=rows(desk.wire)
        for method,count_ in {"template.preview":4,"template.create":1,"template.update":2,"template.remove":1,"history.undo":1,"campaign.save":1}.items():
            assert len(sent(wire,method))==count_ and all(a["ok"] for a in ack(wire,method)),method
        new=ack(wire,"template.create")[0]["result"]["template"]
        updated_ack,no_op=[r["result"] for r in ack(wire,"template.update")]
        updated=updated_ack["template"]
        assert no_op==updated_ack
        assert mid not in json.dumps(after) and new["id"] not in json.dumps(after)
        held=ack(wire,"presentation.pause")[0]["result"]["live"]
        assert live_frames(wire) and all(f==held for f in live_frames(wire))
        assert new["shape"]=={"kind":"circle","radius":40.0,"units":"imagePixels"},new
        assert new["origin"]==updated["origin"] and updated["id"]==new["id"]
        assert updated["shape"]=={"kind":"cone","range":35.0,"units":"imagePixels","directionDegrees":40.0,"apertureDegrees":110.0}
        assert abs(new["origin"]["x"]-.42)<.01 and abs(new["origin"]["y"]-.55)<.01,new
        assert "origin" not in sent(wire,"template.update")[0]["params"]
        assert all(x["params"]["origin"]["kind"]=="point" and x["params"]["origin"]["snap"] is False for x in sent(wire,"template.preview")+sent(wire,"template.create"))
        for m in ("map.update","map.snap","token.move","map.visibility.set","map.fog.paint"):
            assert not sent(wire,m),m
        desk.action("stop","Stop","presentation.stop");desk.close_native()
        result=readback(pkg);c=result[1]["campaign"]
        assert c["maps"][0]["templates"]==[legacy,updated],c["maps"][0]["templates"]
        c["maps"][0]["templates"]=baseline["maps"][0]["templates"];c["updatedAt"]=baseline["updatedAt"]
        assert c==baseline and result[2]["live"]==held and result[-1] is None
        # Fresh application and host: retained private outlines loaded again,
        # exact public picture unchanged, no automatic mutation.
        desk.open("reopen",pkg)
        desk.action("map-decorations","Private outlines","template.list")
        photo(desk,"Campaign Manager","gm-reopened",lambda t:text_has(t,new["id"]))
        assert not sent(rows(desk.wire),"template.create")
        desk.close_native()
        pkg,mid,legacy,baseline=seed("bad-ack")
        desk.open("recovery",pkg,"bad-ack")
        desk.action("map-decorations","Private outlines","template.list")
        desk.action("artwork-outlines-add","Add decorative annotation")
        input_(desk,"artwork-outline-size","29")
        place(desk)
        desk.preview_once(mid,1,dict(kind="circle",radius=29.,units="imagePixels"),dict(x=.5,y=.5),new_point=True)
        desk.action("artwork-outline-confirm","Confirm retained outline","template.create")
        photo(desk,"Campaign Manager","gm-recovery",lambda t:text_has(t,"Retained private atlas input") and text_has(t,"Artwork pixel size: 29"))
        desk.action("refresh-host",None,"campaign.inspect")
        photo(desk,"Campaign Manager","gm-refreshed",lambda t:text_has(t,"Retained private atlas input") and text_has(t,"point Some"))
        desk.action("discard-retained-atlas","Discard retained atlas draft")
        desk.action("save-campaign","Save","campaign.save")
        recovery=rows(desk.wire);assert len(sent(recovery,"template.create"))==1
        created=ack(recovery,"template.create")[0]["result"]["template"]
        desk.close_native()
        result=readback(pkg);c=result[1]["campaign"]
        assert c["maps"][0]["templates"]==[legacy,created]
        c["maps"][0]["templates"]=baseline["maps"][0]["templates"];c["updatedAt"]=baseline["updatedAt"]
        assert c==baseline and result[-1] is None
    except Exception:
        try:
            photo(desk,"Campaign Manager","failure-gm")
        except Exception:pass
        raise
    finally:
        desk.close()
print(f"Actual native decorative artwork preview/cancel/create/edit/remove/undo/reopen, held pixels and malformed acknowledgement recovery: {out}")
