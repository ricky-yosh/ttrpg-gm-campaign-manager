#!/usr/bin/python3
"""Event-driven X11 proof of held/revoked/resumed public card frames.

The full GM card authoring journey remains in verify-public-cards.py. This
helper seeds equivalent synthetic saved cards, then drives only the actual
two-window presentation flow through exact AT-SPI actions.
"""
import hashlib
import json
import os
from pathlib import Path
from collections import Counter
import select
import subprocess
import sys
import tempfile
import time

# Transparent worker relay. Every real request is forwarded once and both the
# exact payload and acknowledgement are retained for evidence.
if len(sys.argv) > 1 and sys.argv[1] == "serve":
    child = subprocess.Popen([os.environ["CAMPAIGN_REAL_HOST"], "serve"], stdin=subprocess.PIPE,
                             stdout=subprocess.PIPE, text=True)
    try:
        with open(os.environ["CAMPAIGN_PUBLIC_CARD_WIRE"], "w", buffering=1) as trace:
            for line in sys.stdin:
                request = json.loads(line)
                trace.write(json.dumps({"phase":"sent", "method":request["method"], "params":request["params"]})+"\n")
                child.stdin.write(line); child.stdin.flush()
                response = child.stdout.readline()
                if not response: break
                row = json.loads(response)
                trace.write(json.dumps({"phase":"ack", "method":request["method"], "ok":"result" in row,
                                        "result":row.get("result"), "error":row.get("error")})+"\n")
                sys.stdout.write(response); sys.stdout.flush()
    finally:
        child.stdin.close()
        try: child.wait(timeout=8)
        except subprocess.TimeoutExpired: child.kill(); child.wait()
    raise SystemExit(0)

from gi.repository import Gio, GLib
from PIL import Image

APP = Path(__file__).resolve().parent.parent
HOST = Path(os.environ.get("CAMPAIGN_HOST", APP.parent.parent / "target/debug/campaign")).resolve()
NATIVE = Path(os.environ.get("CAMPAIGN_NATIVE_BIN", APP / "target/debug/campaign-native")).resolve()
OUT = Path(sys.argv[1]).resolve()
OUT.mkdir(parents=True, exist_ok=True)
SCRIPT = Path(__file__).resolve()
HASHES = {"host":hashlib.sha256(HOST.read_bytes()).hexdigest(), "native":hashlib.sha256(NATIVE.read_bytes()).hexdigest(),
          "mainVerifier":hashlib.sha256((APP/"scripts/verify-public-cards.py").read_bytes()).hexdigest(),
          "playerVerifier":hashlib.sha256(SCRIPT.read_bytes()).hexdigest()}
ITEM_TITLE = "Lantern of the quay"
ITEM_DESC = "Literal <img> · a small amber light."
THREAD_TITLE = "Harbor reminder"
THREAD_DESC = "A simple public promise."
PRIVATE = ["PRIVATE_ITEM_NAME", "PRIVATE_ITEM_DESCRIPTION", "PRIVATE_ITEM_NOTES",
           "PRIVATE_THREAD_TITLE", "PRIVATE_LEGACY_REMINDER", "PRIVATE_THREAD_NOTE",
           "PRIVATE_THREAD_SECRET", "PRIVATE_ARCHIVED_ITEM"]

A="org.a11y.atspi.Accessible"; ACTION="org.a11y.atspi.Action"; TEXT="org.a11y.atspi.Text"; COMPONENT="org.a11y.atspi.Component"
PROPS="org.freedesktop.DBus.Properties"; DBUS="org.freedesktop.DBus"; DBUS_PATH="/org/freedesktop/DBus"
REGISTRY=("org.a11y.atspi.Registry","/org/a11y/atspi/accessible/root")
ENABLED,FOCUSABLE=8,11; BUTTON=43
PROCS=[]; LOGS=[]

def jsonable(value):
    return json.dumps(value,ensure_ascii=False,default=lambda v:sorted(v) if isinstance(v,(set,frozenset)) else str(v))

def connect(address):
    flags=Gio.DBusConnectionFlags.AUTHENTICATION_CLIENT|Gio.DBusConnectionFlags.MESSAGE_BUS_CONNECTION
    return Gio.DBusConnection.new_for_address_sync(address,flags,None,None)
def call(conn,ref,iface,method,args=None,timeout=3000):
    return conn.call_sync(*ref,iface,method,args,None,Gio.DBusCallFlags.NONE,timeout,None).unpack()
def props(conn,ref,iface=A): return call(conn,ref,PROPS,"GetAll",GLib.Variant("(s)",(iface,)))[0]
def children(conn,ref): return [tuple(x) for x in call(conn,ref,A,"GetChildren")[0]]
def state(conn,ref):
    words=call(conn,ref,A,"GetState")[0]
    return {32*w+b for w,word in enumerate(words) for b in range(32) if word&(1<<b)}
def node(conn,ref):
    p=props(conn,ref); interfaces=call(conn,ref,A,"GetInterfaces")[0]
    row={"ref":list(ref),"name":p.get("Name",""),"id":p.get("AccessibleId",""),"role":call(conn,ref,A,"GetRole")[0],"states":state(conn,ref),"interfaces":interfaces}
    if ACTION in interfaces:
        n=props(conn,ref,ACTION)["NActions"]; assert 0<=n<=32
        row["actions"]=[call(conn,ref,ACTION,"GetName",GLib.Variant("(i)",(i,)))[0] for i in range(n)]
    if TEXT in interfaces: row["text"]=call(conn,ref,TEXT,"GetText",GLib.Variant("(ii)",(0,-1)))[0]
    if COMPONENT in interfaces: row["rect"]=call(conn,ref,COMPONENT,"GetExtents",GLib.Variant("(u)",(0,)))[0]
    return row
def walk(conn,ref):
    rows=[];seen=set()
    def rec(cur,depth):
        assert cur not in seen and depth<80 and len(seen)<3000
        seen.add(cur); r=node(conn,cur); r["depth"]=depth; rows.append(r)
        for child in children(conn,cur): rec(child,depth+1)
    rec(tuple(ref),0); return rows
def wait(fn,what,seconds=20):
    end=time.monotonic()+seconds
    while time.monotonic()<end:
        try:
            value=fn()
            if value: return value
        except (GLib.Error,AssertionError,KeyError,IndexError,OSError): pass
        time.sleep(.1)
    raise AssertionError("Timed out waiting for "+what)
def keyed(conn,ref,key):
    found=[r for r in walk(conn,ref) if r["id"]==key]
    assert len(found)==1,(key,found)
    return found[0]
def click(conn,ref,key):
    r=wait(lambda:row if (row:=keyed(conn,ref,key)) and row["role"] in (BUTTON,37,62)
           and ENABLED in row["states"] and "click" in row.get("actions",[]) else None,
           "unique enabled click action "+key)
    assert r["role"] in (BUTTON,37,62) and ENABLED in r["states"] and "click" in r.get("actions",[]),r
    i=r["actions"].index("click")
    assert call(conn,tuple(r["ref"]),ACTION,"DoAction",GLib.Variant("(i)",(i,)))[0]
    return r
def capture_tree(conn,ref,name):
    rows=wait(lambda:walk(conn,ref),"accessible tree")
    (OUT/(name+".json")).write_text(json.dumps(json.loads(jsonable(rows)),ensure_ascii=False,indent=2)+"\n")
    return rows
def assert_public_frame(rows,title,description,forbidden_title,forbidden_description):
    names=[r for r in rows if r["id"]=="public-name"]
    descriptions=[r for r in rows if r["id"]=="public-description"]
    assert len(names)==len(descriptions)==1,(names,descriptions)
    assert names[0]["name"]==title,names[0]
    assert descriptions[0]["name"]==description,descriptions[0]
    assert any(r["id"]=="public-spotlight" for r in rows),"Expected public Spotlight label"
    serialized=jsonable(rows)
    assert forbidden_title not in serialized and forbidden_description not in serialized,serialized
def capture_stable_player(conn,ref,wid,xdo,run,name,title,description,forbidden_title,forbidden_description):
    image_path=OUT/(name+".png"); tree_path=OUT/(name+".json")
    prior_hash=prior_signature=None; stable=0; deadline=time.monotonic()+25
    while time.monotonic()<deadline:
        rows=walk(conn,ref)
        try:
            assert_public_frame(rows,title,description,forbidden_title,forbidden_description)
            focused=xdo("getwindowfocus").lower()==str(wid).lower()
        except (AssertionError,GLib.Error):
            focused=False
        if not focused:
            prior_hash=prior_signature=None;stable=0;time.sleep(.15);continue
        signature=[(r["ref"],r["id"],r["name"],r["depth"]) for r in rows]
        run("import","-window",wid,str(image_path))
        with Image.open(image_path) as im:
            rgb=im.convert("RGB"); dimensions=rgb.size
            current_hash=hashlib.sha256(repr(dimensions).encode()+rgb.tobytes()).hexdigest()
            rendered_title=Counter(rgb.getdata())[(242,229,205)]
        if rendered_title<100:
            prior_hash=prior_signature=None;stable=0;time.sleep(.15);continue
        if current_hash==prior_hash and signature==prior_signature:stable+=1
        else:stable=1
        prior_hash,prior_signature=current_hash,signature
        if stable>=3:
            tree_path.write_text(json.dumps(json.loads(jsonable(rows)),ensure_ascii=False,indent=2)+"\n")
            return rows
        time.sleep(.18)
    raise AssertionError("Timed out waiting for focused, rendered, stable public card: "+name)
def relay_rows(path):
    if not path.exists(): return []
    return [json.loads(x) for x in path.read_text().splitlines() if x.endswith("}")]
def count(rows,method,phase): return sum(r["method"]==method and r["phase"]==phase for r in rows)
def ack(conn,ref,wire,method,before):
    row=wait(lambda: (lambda matches: matches[before] if len(matches)>before else None)(
                  [r for r in relay_rows(wire) if r["phase"]=="ack" and r["method"]==method]),
              "one exact "+method+" acknowledgement",60)
    assert row["ok"],row
    return row
def seed(name):
    package=Path(tempfile.mkdtemp(prefix=name+"-",dir=OUT))/(name+".campaign")
    p=subprocess.Popen([HOST,"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
    serial=rev=0
    def call_seed(method,**params):
        nonlocal serial,rev
        serial+=1;p.stdin.write(json.dumps(dict(jsonrpc="2.0",id=serial,method=method,params=params))+"\n");p.stdin.flush()
        row=json.loads(p.stdout.readline());assert row.get("id")==serial and "result" in row,row
        result=row["result"]
        if isinstance(result,dict):rev=result.get("revision",rev)
        return result
    def edit(method,**params):return call_seed(method,expectedRevision=rev,**params)
    edit("campaign.new",name="Synthetic explicit player cards")
    item=edit("item.create",name=PRIVATE[0])["item"]
    item["description"]=PRIVATE[1];item["gmNotes"]=PRIVATE[2]
    item=edit("item.update",item=item)["item"]
    thread=edit("thread.create",title=PRIVATE[3])["thread"]
    thread["playerReminder"]=PRIVATE[4];thread["currentSituation"]=[{"type":"p","children":[{"text":PRIVATE[5],"bold":True}]}]
    thread["gmPossibilities"]=[{"type":"future","opaque":{"keep":True},"children":[{"text":PRIVATE[6]}]}]
    thread=edit("thread.update",thread=thread)["thread"]
    archived=edit("item.create",name=PRIVATE[7])["item"]
    target={"kind":"item","id":archived["id"]}
    edit("record.publicCard.set",target=target,card={"title":"Archived public title","description":"Archived public card"})
    edit("record.publicCard.reveal",target=target,revealed=True);edit("record.archive",target=target)
    edit("record.publicCard.set",target={"kind":"item","id":item["id"]},card={"title":ITEM_TITLE,"description":ITEM_DESC})
    edit("record.publicCard.reveal",target={"kind":"item","id":item["id"]},revealed=True)
    edit("record.publicCard.set",target={"kind":"thread","id":thread["id"]},card={"title":THREAD_TITLE,"description":THREAD_DESC})
    edit("record.publicCard.reveal",target={"kind":"thread","id":thread["id"]},revealed=True)
    edit("campaign.save",path=str(package));original=call_seed("campaign.inspect")["campaign"]
    w=call_seed("workspace.status")
    def ws(action):
        nonlocal w
        w=call_seed("workspace.apply",campaignId=w["campaignId"],expectedWorkspaceRevision=w["workspaceRevision"],action=action);return w
    ws({"kind":"open","destination":{"kind":"directory","directory":"items"}})
    ws({"kind":"open","destination":{"kind":"record","recordKind":"item","recordId":item["id"]}})
    wt=ws({"kind":"open","destination":{"kind":"record","recordKind":"thread","recordId":thread["id"]}})
    def tabs(tree):return tree["tabs"] if tree["kind"]=="pane" else tabs(tree["first"])+tabs(tree["second"])
    ts=tabs(wt["state"]["working"]["tree"])
    item_tab=next(t["id"] for t in ts if t["destination"].get("recordId")==item["id"])
    thread_tab=next(t["id"] for t in ts if t["destination"].get("recordId")==thread["id"])
    ws({"kind":"focus","tabId":item_tab});p.stdin.close();assert p.wait(timeout=8)==0
    return package,item,thread,archived,original,item_tab,thread_tab

def readback(package,item,thread,host):
    req=[("campaign.open",dict(path=str(package),expectedRevision=0)),("item.get",dict(itemId=item["id"])),
         ("thread.get",dict(threadId=thread["id"])),("presentation.status",{}),("presentation.live",{})]
    rows=[json.loads(x) for x in subprocess.check_output([str(host),"run"],input="".join(json.dumps(dict(method=m,params=p))+"\n" for m,p in req),text=True).splitlines()]
    assert all("result" in x for x in rows),rows
    return [x["result"] for x in rows]

# Full X11 and AT-SPI session, isolated from the user's display and profile.
def proof():
    xvfb=os.environ["CAMPAIGN_XVFB"];xdotool=os.environ["CAMPAIGN_XDOTOOL"]
    for case in ("held-before","held-after","resumed"):
        package,item,thread,archived,original,item_tab,thread_tab=seed(case)
        wire=OUT/(case+"-wire.jsonl")
        with tempfile.TemporaryDirectory(prefix="public-card-a11y-") as d:
            root=Path(d)
            for n in ("runtime","cache","config","data","state","home"):(root/n).mkdir(mode=0o700)
            env=dict(os.environ,HOME=str(root/"home"),XDG_RUNTIME_DIR=str(root/"runtime"),XDG_CACHE_HOME=str(root/"cache"),
                     XDG_CONFIG_HOME=str(root/"config"),XDG_DATA_HOME=str(root/"data"),XDG_STATE_HOME=str(root/"state"),GSETTINGS_BACKEND="memory",NO_AT_BRIDGE="0")
            for n in ("DISPLAY","WAYLAND_DISPLAY","WAYLAND_SOCKET","XAUTHORITY","AT_SPI_BUS_ADDRESS","DBUS_SESSION_BUS_ADDRESS","DBUS_STARTER_ADDRESS","DBUS_STARTER_BUS_TYPE","CAMPAIGN_DEVELOPMENT_FIXTURE_PATH"):env.pop(n,None)
            def run(*args,timeout=15):return subprocess.run([str(x) for x in args],env=env,text=True,stdout=subprocess.PIPE,stderr=subprocess.DEVNULL,check=True,timeout=timeout).stdout.strip()
            def launch(args,**kwargs):
                p=subprocess.Popen(args,env=env,**kwargs);PROCS.append(p);return p
            def startup(p):
                ready,_,_=select.select([p.stdout],[],[],10);assert ready,"helper startup timed out";line=p.stdout.readline().strip();assert line;return line
            xv=launch([xvfb,"-displayfd","1","-screen","0","2500x1640x24","-nolisten","tcp","-ac"],stdout=subprocess.PIPE,stderr=subprocess.DEVNULL,text=True)
            display=startup(xv);env["DISPLAY"]=":"+display
            bus=launch(["dbus-daemon","--session","--nofork","--print-address=1"],stdout=subprocess.PIPE,stderr=subprocess.DEVNULL,text=True)
            env["DBUS_SESSION_BUS_ADDRESS"]=startup(bus)
            session=connect(env["DBUS_SESSION_BUS_ADDRESS"]);busref=("org.a11y.Bus","/org/a11y/bus")
            call(session,busref,PROPS,"Set",GLib.Variant("(ssv)",("org.a11y.Status","IsEnabled",GLib.Variant("b",True))))
            env["AT_SPI_BUS_ADDRESS"]=call(session,busref,"org.a11y.Bus","GetAddress")[0];access=connect(env["AT_SPI_BUS_ADDRESS"]);children(access,REGISTRY)
            wm=launch([os.environ.get("CAMPAIGN_X11_WM","xfwm4"),"--compositor=off","--replace"],stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
            wait(lambda:run("xprop","-root","_NET_SUPPORTING_WM_CHECK") if "# 0x" in run("xprop","-root","_NET_SUPPORTING_WM_CHECK") else None,"window manager")
            env.update(CAMPAIGN_HOST=str(SCRIPT),CAMPAIGN_REAL_HOST=str(HOST),CAMPAIGN_PUBLIC_CARD_WIRE=str(wire))
            app=launch([NATIVE,str(package)],stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
            def window(title):
                result=subprocess.run([str(xdotool),"search","--onlyvisible","--name",f"^{title}$"],env=env,text=True,stdout=subprocess.PIPE,stderr=subprocess.DEVNULL,check=False)
                return next(iter(result.stdout.splitlines()),None)
            gmwid=wait(lambda:window("Campaign Manager"),"GM window");run(xdotool,"windowsize",gmwid,1600,1500);run(xdotool,"windowmove",gmwid,10,10);run(xdotool,"windowactivate","--sync",gmwid)
            def native_app():
                for ref in children(access,REGISTRY):
                    pid=call(access,(DBUS,DBUS_PATH),DBUS,"GetConnectionUnixProcessID",GLib.Variant("(s)",(ref[0],)))[0]
                    if pid==app.pid:return ref
            appref=wait(native_app,"native accessibility app")
            def wins():return {props(access,r).get("Name"):r for r in children(access,appref)}
            gmref=wait(lambda:wins().get("Campaign Manager"),"GM accessibility window")
            def wwire():return relay_rows(wire)
            def n(method,phase="ack"):return count(wwire(),method,phase)
            # Open the exact fresh package in the visible native app.
            def xdo(*args):return run(xdotool,*args)
            def type_value(key,value):
                r=wait(lambda:keyed(access,gmref,key),"input "+key)
                assert "rect" in r and r["id"]==key,r
                x,y,w,h=r["rect"]
                xdo("windowactivate","--sync",gmwid);xdo("mousemove",round(x+w/2),round(y+h/2),"click",1)
                xdo("key","--clearmodifiers","ctrl+a");xdo("type","--clearmodifiers","--delay","12",str(value))
            wait(lambda:keyed(access,gmref,"open-path"),"package path field")
            type_value("open-path",package)
            capture_tree(access,gmref,"open-path-before-dispatch")
            run("import","-window",gmwid,str(OUT/"open-path-before-dispatch.png"))
            wait(lambda:r if (r:=keyed(access,gmref,"open-campaign")) and ENABLED in r["states"] else None,"enabled exact Open action",12)
            b=n("campaign.open","sent");click(access,gmref,"open-campaign");openack=ack(access,gmref,wire,"campaign.open",b)
            assert openack["ok"]
            open_request=next(r for r in reversed(relay_rows(wire)) if r["phase"]=="sent" and r["method"]=="campaign.open")
            assert open_request["params"]=={"responseView":"overview","path":str(package),"expectedRevision":0,"discardChanges":False},open_request
            wait(lambda:row if (row:=keyed(access,gmref,"active-path"))["name"]==str(package) else None,"exact active package label")
            def action(key,method,expected=None):
                before=n(method,"sent");click(access,gmref,key);row=ack(access,gmref,wire,method,before)
                if expected is not None:assert row.get("result")==expected,(key,row,expected)
                assert n(method,"sent")==before+1 and n(method,"ack")==before+1
                return row
            # Stage only the saved item card, then enter the actual Presenter.
            b=n("presentation.stage","sent");click(access,gmref,"stage-item-card");ack(access,gmref,wire,"presentation.stage",b)
            play_ack=action("play","presentation.play")
            assert play_ack["result"]["status"]=="live"
            from presenter_mode_proof import wait_mode
            wait_mode(access,gmref,"presenter")
            playerref=wait(lambda:wins().get("Player preview"),"actual Player preview window",35)
            playerwid=wait(lambda:window("Player preview"),"Player preview native window")
            run(xdotool,"windowsize",playerwid,720,520);run(xdotool,"windowmove",playerwid,1720,30)
            # Composition and source admission are event-driven and exact.
            click(access,gmref,"presenter-compose-mode")
            source=wait(lambda:keyed(access,gmref,"presenter-layer-source-0-spotlight"),"first exact Spotlight source",35)
            assert source["name"]=="Spotlight" and ENABLED in source["states"] and "click" in source.get("actions",[]),source
            viewport=keyed(access,gmref,"presenter-scroll")
            vx,vy,vw,vh=viewport["rect"];sx,sy,sw,sh=source["rect"]
            assert sx>=vx and sx+sw<=vx+vw and sy>=vy and sy+sh<=vy+vh,(viewport,source)
            b=n("presentation.layers.apply","sent");click(access,gmref,"presenter-layer-source-0-spotlight");ack(access,gmref,wire,"presentation.layers.apply",b)
            pause_ack=action("pause","presentation.pause")
            assert pause_ack["result"]["status"]=="paused" and pause_ack["result"]["checkpointPaused"]
            # Capture the same semantic paused item frame on each independent fixture.
            xdo("windowactivate","--sync",playerwid)
            heldrows=capture_stable_player(access,playerref,playerwid,xdo,run,case+"-held",ITEM_TITLE,ITEM_DESC,THREAD_TITLE,THREAD_DESC)
            assert_public_frame(heldrows,ITEM_TITLE,ITEM_DESC,THREAD_TITLE,THREAD_DESC)
            assert not any(c in jsonable(heldrows) for c in PRIVATE+[item["id"],thread["id"],archived["id"]])
            if case!="held-before":
                # Hide saved item while paused; exact single Save, then select
                # the remaining Thread source while the held player frame stays frozen.
                xdo("windowactivate","--sync",gmwid);wait_mode(access,gmref,"presenter");click(access,gmref,"shell-mode-gm");wait_mode(access,gmref,"gm")
                # Qualify each action separately after exact GM mode. The
                # window tree may remount on a heartbeat; do not dispatch
                # against the old tab ref from a previous full traversal.
                def qualified_gm_click(key,name,roles,scope):
                    wire_floor=len(wwire())//2
                    paused=pause_ack["result"]
                    keys=(key,"active-path","shell-mode-gm","shell-mode-presenter","presenter-elapsed")
                    def idle():
                        rows=wwire()
                        if len(rows)%2 or len(rows)//2<=wire_floor:return None
                        q,a=rows[-2:]
                        if not (q["phase"]=="sent" and a["phase"]=="ack" and q["method"]==a["method"]=="presentation.heartbeat" and a["ok"]):return None
                        value=a["result"]
                        assert q["params"]==dict(campaignId=paused["campaignId"],expectedPresentationRevision=paused["presentationRevision"])
                        assert value["campaignId"]==paused["campaignId"] and value["presentationRevision"]==paused["presentationRevision"] and value["checkpointed"]
                        return len(rows)//2,value["elapsedMs"]
                    def admitted():
                        beat=idle()
                        if beat is None:return None
                        current=walk(access,gmref)
                        matches={k:[row for row in current if row["id"]==k] for k in keys}
                        if not all(len(v)==1 for v in matches.values()):return None
                        refs={k:v[0]["ref"] for k,v in matches.items()}
                        def sample():
                            rows={k:node(access,tuple(ref)) for k,ref in refs.items()}
                            if any(row["id"]!=k for k,row in rows.items()):return None
                            b=rows[key]
                            if not (b["name"]==name and b["role"] in roles and ENABLED in b["states"] and "click" in b.get("actions",[])
                                    and rows["active-path"]["name"]==str(package)
                                    and 20 in rows["shell-mode-gm"]["states"] and 20 not in rows["shell-mode-presenter"]["states"]
                                    and rows["presenter-elapsed"]["name"]==f"Checkpoint elapsed: {beat[1]//1000} s"):
                                return None
                            return rows
                        first=sample();second=sample() if first is not None else None
                        if second is None:return None
                        def identity(rows):
                            return {k:(tuple(row["ref"]),row["id"],row["name"],row["role"],tuple(row.get("actions",[]))) for k,row in rows.items()}
                        if identity(first)!=identity(second) or idle()!=beat:return None
                        return beat,first,second
                    beat,first,second=wait(admitted,"stable exact "+scope+" after fresh heartbeat",25)
                    assert idle()==beat
                    b=second[key]
                    receipt=dict(scope=scope,heartbeatPair=beat[0],elapsedMs=beat[1],wireFloor=wire_floor,first=first,second=second,
                                 workspaceActionsBefore=n("workspace.apply","sent"),revealActionsBefore=n("record.publicCard.reveal","sent"))
                    try:
                        assert call(access,tuple(b["ref"]),ACTION,"DoAction",GLib.Variant("(i)",(b["actions"].index("click"),)))[0]
                    finally:
                        (OUT/(case+"-qualified-"+scope+".json")).write_text(jsonable(receipt)+"\n")
                focus_before=n("workspace.apply","sent")
                qualified_gm_click(f"t-tab-{item_tab}",item["name"],(BUTTON,37,62),"item-tab")
                focused=ack(access,gmref,wire,"workspace.apply",focus_before)
                assert n("workspace.apply","sent")==n("workspace.apply","ack")==focus_before+1
                focus_request=[r for r in wwire() if r["phase"]=="sent" and r["method"]=="workspace.apply"][-1]
                assert focus_request["params"]["action"]==dict(kind="focus",tabId=item_tab)
                workspace=focused["result"]["state"]["working"];pane=workspace["tree"]
                assert pane["kind"]=="pane" and pane["id"]==workspace["focusedPane"] and pane["activeTab"]==item_tab
                assert next(t["destination"] for t in pane["tabs"] if t["id"]==item_tab)==dict(kind="record",recordKind="item",recordId=item["id"])
                qualified_gm_click("public-card-open","Separate public card…",(BUTTON,),"card-open")
                assert n("workspace.apply","sent")==focus_before+1 and n("record.publicCard.reveal","sent")==0
                reveal_before=n("record.publicCard.reveal","sent")
                qualified_gm_click("public-card-permission","Hide card",(BUTTON,),"card-hide")
                reveal_ack=ack(access,gmref,wire,"record.publicCard.reveal",reveal_before)
                assert n("record.publicCard.reveal","sent")==n("record.publicCard.reveal","ack")==reveal_before+1
                # The acknowledgement precedes native adoption of the full
                # owner readback. Saving immediately can race heartbeat or
                # recovery work; an AT-SPI DoAction success alone is not a
                # host admission. Qualify the exact adopted owner and a
                # newly observed idle heartbeat before one Save action.
                target={"kind":"item","id":item["id"]}
                card={"title":ITEM_TITLE,"description":ITEM_DESC,"revealed":False}
                assert reveal_ack["result"]==dict(target=target,publicCard=card,revision=2)
                def complete_pairs():
                    rows=wwire()
                    if len(rows)%2:return None
                    pairs=list(zip(rows[::2],rows[1::2],strict=True))
                    assert all(q["phase"]=="sent" and a["phase"]=="ack" and q["method"]==a["method"] and a["ok"] for q,a in pairs)
                    return pairs
                def exact_dirty_owner():
                    pairs=complete_pairs()
                    if pairs is None:return None
                    matches=[i for i,(q,a) in enumerate(pairs,1) if q["method"]=="record.publicCard.reveal"]
                    assert len(matches)==1
                    i=matches[0]
                    focus_matches=[(j,q,a) for j,(q,a) in enumerate(pairs[:i-1],1) if q["method"]=="workspace.apply"]
                    assert focus_matches
                    focus_i,*focus=focus_matches[-1]
                    assert focus[0]["params"]["action"]==dict(kind="focus",tabId=item_tab)
                    assert not any(q["method"]=="workspace.apply" for q,a in pairs[i:])
                    workspace=focus[1]["result"]["state"]["working"]
                    pane=workspace["tree"]
                    assert pane["kind"]=="pane" and pane["id"]==workspace["focusedPane"] and pane["activeTab"]==item_tab
                    assert next(t["destination"] for t in pane["tabs"] if t["id"]==item_tab)==dict(kind="record",recordKind="item",recordId=item["id"])
                    reads={q["method"]:(j,q,a) for j,(q,a) in enumerate(pairs,1) if j>i and q["method"] in
                           ("campaign.inspect","item.get","record.publicCard.get","item.list","record.lifecycle.get")}
                    if len(reads)!=5:return None
                    overview=reads["campaign.inspect"][2]["result"]
                    assert overview["revision"]==2 and overview["dirty"] and overview["path"]==str(package)
                    assert focus[0]["params"]["campaignId"]==focus[1]["result"]["campaignId"]==overview["campaign"]["id"]
                    accepted_item=reads["item.get"][2]["result"]
                    assert accepted_item["revision"]==2 and accepted_item["item"]==dict(item,publicCard=card)
                    item_list=reads["item.list"][2]["result"]
                    assert item_list["revision"]==2 and [x for x in item_list["items"] if x["id"]==item["id"]]==[accepted_item["item"]]
                    q,a=reads["record.publicCard.get"][1:]
                    assert q["params"]==dict(target=target) and a["result"]==reveal_ack["result"]
                    life=reads["record.lifecycle.get"][2]["result"]
                    assert life["revision"]==2 and life["record"]["target"]==target and life["record"]["status"]=="active"
                    return dict(reveal=i,focus=focus_i,readbacks={k:v[0] for k,v in reads.items()},campaignId=overview["campaign"]["id"])
                owner=wait(exact_dirty_owner,"exact dirty hidden-card owner readback")
                def recovery_receipt():
                    pairs=complete_pairs()
                    if pairs is None:return None
                    for i,(q,a) in enumerate(pairs,1):
                        if i<=max(owner["readbacks"].values()) or q["method"]!="recovery.autoCheckpoint":continue
                        if q["params"]==dict(draftFields=[],expectedRevision=2):
                            r=a["result"]
                            assert r["campaignId"]==owner["campaignId"] and r["capturedRevision"]==2 and r["source"]["packagePath"]==str(package)
                            return i
                    return None
                recovery=wait(recovery_receipt,"exact dirty accepted-owner automatic recovery checkpoint",25)
                tab_key=f"t-tab-{item_tab}"
                keys=("save-campaign","active-path","dirty-indicator","public-card-permission","presenter-elapsed",tab_key)
                def heartbeat_idle(after):
                    pairs=complete_pairs()
                    if pairs is None or len(pairs)<=after:return None
                    q,a=pairs[-1]
                    if q["method"]!="presentation.heartbeat":return None
                    r=a["result"]
                    assert q["params"]==dict(campaignId=owner["campaignId"],expectedPresentationRevision=pause_ack["result"]["presentationRevision"])
                    assert r["campaignId"]==owner["campaignId"] and r["presentationRevision"]==pause_ack["result"]["presentationRevision"] and r["checkpointed"]
                    return len(pairs),r["elapsedMs"]
                baseline=max(recovery,len(wwire())//2)
                before=n("campaign.save","sent")
                assert before==0
                def qualified():
                    beat=heartbeat_idle(baseline)
                    if beat is None:return None
                    def sample():
                        # Take a fresh unique current mounted-tree snapshot on
                        # each observation; never pin a pre-heartbeat ref.
                        tree=walk(access,gmref)
                        matches={k:[r for r in tree if r["id"]==k] for k in keys}
                        if not all(len(v)==1 for v in matches.values()):return None
                        rows={k:v[0] for k,v in matches.items()}
                        if rows[tab_key]["name"]!=item["name"] or 23 not in rows[tab_key]["states"] or sum(r["id"].startswith("t-tab-") and 23 in r["states"] for r in tree)!=1:return None
                        save=rows["save-campaign"];permission=rows["public-card-permission"]
                        if not (save["name"]=="Save" and save["role"]==BUTTON and ENABLED in save["states"]
                                and "click" in save.get("actions",[]) and rows["active-path"]["name"]==str(package)
                                and rows["dirty-indicator"]["name"]=="UNSAVED CHANGES"
                                and permission["name"]=="Reveal card" and permission["role"]==BUTTON
                                and ENABLED in permission["states"] and "click" in permission.get("actions",[])
                                and rows["presenter-elapsed"]["name"]==f"Checkpoint elapsed: {beat[1]//1000} s"):
                            return None
                        return rows
                    first=sample();second=sample() if first is not None else None
                    if second is None:return None
                    def identity(rows):
                        return {k:(tuple(r["ref"]),r["id"],r["name"],r["role"],tuple(r.get("actions",[]))) for k,r in rows.items()}
                    if identity(first)!=identity(second) or heartbeat_idle(baseline)!=beat:return None
                    return beat,first,second
                beat,first,second=wait(qualified,"two exact adopted-owner Save observations after a fresh heartbeat",25)
                assert heartbeat_idle(baseline)==beat and n("campaign.save","sent")==before
                save=second["save-campaign"]
                current=node(access,tuple(save["ref"]))
                assert current["id"]==save["id"] and current["name"]==save["name"] and current["role"]==save["role"] and current.get("actions")==save.get("actions") and ENABLED in current["states"]
                assert heartbeat_idle(baseline)==beat
                receipt=dict(owner=owner,recoveryPair=recovery,heartbeatPair=beat[0],elapsedMs=beat[1],beforeSaveCount=before,first=first,second=second)
                try:
                    assert call(access,tuple(save["ref"]),ACTION,"DoAction",GLib.Variant("(i)",(save["actions"].index("click"),)))[0]
                finally:
                    (OUT/(case+"-qualified-save.json")).write_text(jsonable(receipt)+"\n")
                saved=ack(access,gmref,wire,"campaign.save",before)
                assert n("campaign.save","sent")==before+1 and n("campaign.save","ack")==before+1
                assert [r["params"] for r in wwire() if r["phase"]=="sent" and r["method"]=="campaign.save"]==[dict(responseView="overview",expectedRevision=2)]
                assert saved["result"]["revision"]==3 and saved["result"]["path"]==str(package) and not saved["result"]["dirty"]
                # Thread has already an explicitly saved/revealed card.
                b=n("presentation.stage","sent");click(access,gmref,f"t-tab-{thread_tab}");click(access,gmref,"stage-thread-card");ack(access,gmref,wire,"presentation.stage",b)
                click(access,gmref,"shell-mode-presenter");wait_mode(access,gmref,"presenter")
                click(access,gmref,"presenter-compose-mode")
                source=wait(lambda:keyed(access,gmref,"presenter-layer-source-0-spotlight"),"Thread Spotlight after item hide")
                assert source["name"]=="Spotlight" and ENABLED in source["states"]
                viewport=keyed(access,gmref,"presenter-scroll")
                vx,vy,vw,vh=viewport["rect"];sx,sy,sw,sh=source["rect"]
                assert sx>=vx and sx+sw<=vx+vw and sy>=vy and sy+sh<=vy+vh,(viewport,source)
                b=n("presentation.layers.apply","sent");click(access,gmref,"presenter-layer-source-0-spotlight");thread_layer_ack=ack(access,gmref,wire,"presentation.layers.apply",b)
                held_item={"kind":"item","title":ITEM_TITLE,"description":ITEM_DESC}
                pending_thread={"kind":"thread","title":THREAD_TITLE,"description":THREAD_DESC}
                assert thread_layer_ack["result"]["status"]=="paused" and thread_layer_ack["result"]["checkpointPaused"]
                assert thread_layer_ack["result"]["live"]["base"]==held_item and thread_layer_ack["result"]["live"]["spotlight"]==held_item
                assert thread_layer_ack["result"]["next"]["base"]==pending_thread and thread_layer_ack["result"]["next"]["spotlight"]==pending_thread
                xdo("windowactivate","--sync",playerwid)
                held_after=capture_stable_player(access,playerref,playerwid,xdo,run,case+"-held-after-hide",ITEM_TITLE,ITEM_DESC,THREAD_TITLE,THREAD_DESC)
                assert_public_frame(held_after,ITEM_TITLE,ITEM_DESC,THREAD_TITLE,THREAD_DESC)
                assert not any(c in jsonable(held_after) for c in PRIVATE+[item["id"],thread["id"],archived["id"]])
                if case=="resumed":
                    xdo("windowactivate","--sync",gmwid)
                    resume_ack=action("resume","presentation.resume")
                    assert resume_ack["result"]["status"]=="live" and not resume_ack["result"]["checkpointPaused"]
                    assert resume_ack["result"]["live"]["base"]==pending_thread and resume_ack["result"]["live"]["spotlight"]==pending_thread
                    xdo("windowactivate","--sync",playerwid)
                    resumed=capture_stable_player(access,playerref,playerwid,xdo,run,case+"-resumed",THREAD_TITLE,THREAD_DESC,ITEM_TITLE,ITEM_DESC)
                    assert_public_frame(resumed,THREAD_TITLE,THREAD_DESC,ITEM_TITLE,ITEM_DESC)
                    assert not any(c in jsonable(resumed) for c in PRIVATE+[item["id"],thread["id"],archived["id"]])
            # Close the actual player run after preserving evidence; no further
            # publication actions are automatically retried.
            app.terminate()
            try:app.wait(timeout=8)
            except subprocess.TimeoutExpired:app.kill();app.wait()
            for process in (wm,bus,xv):
                if process.poll() is None:process.terminate()
            for process in (wm,bus,xv):
                try:process.wait(timeout=4)
                except subprocess.TimeoutExpired:process.kill();process.wait()
        opened,irec,trec,status,live=readback(package,item,thread,HOST)
        trace=relay_rows(wire)
        assert len(trace)%2==0
        for sent,received in zip(trace[::2],trace[1::2]):
            assert sent["phase"]=="sent" and received["phase"]=="ack" and sent["method"]==received["method"] and received["ok"],(case,sent,received)
        item_expected=dict(item,publicCard={"title":ITEM_TITLE,"description":ITEM_DESC,"revealed":case=="held-before"})
        thread_expected=dict(thread,publicCard={"title":THREAD_TITLE,"description":THREAD_DESC,"revealed":True})
        assert irec["item"]==item_expected,(case,irec["item"],item_expected)
        assert trec["thread"]==thread_expected,(case,trec["thread"],thread_expected)
        compare=json.loads(json.dumps(opened["campaign"]))
        for key in ("items","threads","updatedAt"):compare[key]=original[key]
        assert compare==original
        if case=="held-before":
            assert status["status"]=="stopped" and status["checkpointPaused"] and live is None
            expected={"kind":"item","title":ITEM_TITLE,"description":ITEM_DESC}
            assert status["live"]["kind"]=="composition" and status["live"]["base"]==expected and status["live"]["spotlight"]==expected
            assert status["next"]["kind"]=="composition" and status["next"]["base"]==expected and status["next"]["spotlight"]==expected
            trace=relay_rows(wire)
            for method,total in (("presentation.stage",1),("presentation.play",1),("presentation.layers.apply",1),("presentation.pause",1),("presentation.resume",0),("presentation.stop",0),("campaign.save",0),("record.publicCard.set",0)):
                assert count(trace,method,"sent")==total and count(trace,method,"ack")==total,(case,method,trace)
        elif case=="held-after":
            assert status["status"]=="stopped" and status["checkpointPaused"] and live is None,status
            held={"kind":"item","title":ITEM_TITLE,"description":ITEM_DESC}
            assert status["live"]["kind"]=="composition" and status["live"]["base"]==held and status["live"]["spotlight"]==held
            expected={"kind":"thread","title":THREAD_TITLE,"description":THREAD_DESC}
            assert status["next"]["kind"]=="composition" and status["next"]["base"]==expected and status["next"]["spotlight"]==expected
        else:
            assert status["status"]=="stopped" and not status["checkpointPaused"] and live is None
            expected={"kind":"thread","title":THREAD_TITLE,"description":THREAD_DESC}
            assert status["live"]["kind"]=="composition" and status["live"]["base"]==expected and status["live"]["spotlight"]==expected
            assert status["next"]["kind"]=="composition" and status["next"]["base"]==expected and status["next"]["spotlight"]==expected
        assert "PRIVATE_" not in json.dumps(status["live"]) and "PRIVATE_" not in json.dumps(status["next"])
        if case!="held-before":
            assert count(trace,"presentation.layers.apply","sent")==2
            assert count(trace,"presentation.layers.apply","ack")==2
            assert count(trace,"campaign.save","sent")==1 and count(trace,"campaign.save","ack")==1
            assert count(trace,"record.publicCard.reveal","sent")==1 and count(trace,"record.publicCard.reveal","ack")==1
            assert count(trace,"record.publicCard.set","sent")==0 and count(trace,"record.publicCard.set","ack")==0
            reveal_request=next(r for r in trace if r["phase"]=="sent" and r["method"]=="record.publicCard.reveal")
            assert reveal_request["params"]=={"expectedRevision":1,"revealed":False,"target":{"kind":"item","id":item["id"]}}
            save_request=next(r for r in trace if r["phase"]=="sent" and r["method"]=="campaign.save")
            assert save_request["params"]=={"responseView":"overview","expectedRevision":2}
            save_ack=next(r for r in trace if r["phase"]=="ack" and r["method"]=="campaign.save")
            assert save_ack["result"]["path"]==str(package) and save_ack["result"]["revision"]==3
            layers=[r["params"]["action"] for r in trace if r["phase"]=="sent" and r["method"]=="presentation.layers.apply"]
            assert layers==[
                {"kind":"setSpotlight","selection":{"kind":"item","itemId":item["id"]}},
                {"kind":"setSpotlight","selection":{"kind":"thread","threadId":thread["id"]}},
            ],(case,layers)
            stages=[r["params"]["selection"] for r in trace if r["phase"]=="sent" and r["method"]=="presentation.stage"]
            assert stages==[{"kind":"item","itemId":item["id"]},{"kind":"thread","threadId":thread["id"]}],(case,stages)
            expected_counts=(("presentation.stage",2),("presentation.play",1),("presentation.pause",1),
                             ("presentation.resume",0 if case=="held-after" else 1),("presentation.stop",0))
            for method,total in expected_counts:
                assert count(trace,method,"sent")==total and count(trace,method,"ack")==total,(case,method,trace)
            assert count(trace,"item.update","sent")==count(trace,"thread.update","sent")==0
        (OUT/(case+"-report.json")).write_text(json.dumps({"package":str(package),"fixture":"synthetic fresh package","hashes":HASHES,"wireRows":len(relay_rows(wire)),"status":status["status"]},indent=2)+"\n")
    before=Image.open(OUT/"held-before-held.png").convert("RGBA")
    after=Image.open(OUT/"held-after-held-after-hide.png").convert("RGBA")
    assert before.size==after.size and before.tobytes()==after.tobytes(),"Paused held pixels changed after saved item revocation in independent fresh fixtures"
    resumed_hold=Image.open(OUT/"resumed-held.png").convert("RGBA")
    resumed_after=Image.open(OUT/"resumed-held-after-hide.png").convert("RGBA")
    assert resumed_hold.size==resumed_after.size and resumed_hold.tobytes()==resumed_after.tobytes(),"Paused resumed-case pixels changed before Resume"
    playing=Image.open(OUT/"resumed-resumed.png").convert("RGBA")
    assert playing.tobytes()!=resumed_hold.tobytes(),"Resume did not change the player frame"
    current_hashes={"host":hashlib.sha256(HOST.read_bytes()).hexdigest(),"native":hashlib.sha256(NATIVE.read_bytes()).hexdigest(),
                    "mainVerifier":hashlib.sha256((APP/"scripts/verify-public-cards.py").read_bytes()).hexdigest(),
                    "playerVerifier":hashlib.sha256(SCRIPT.read_bytes()).hexdigest()}
    assert current_hashes==HASHES,(HASHES,current_hashes)
    return True

if __name__=="__main__":
    try:
        proof()
        print("AT-SPI public-card held/revoked/resumed journeys passed:",OUT)
    finally:
        for process in reversed(PROCS):
            if process.poll() is None:
                process.terminate()
                try:process.wait(timeout=4)
                except subprocess.TimeoutExpired:process.kill();process.wait()
        for log in LOGS:log.close()
