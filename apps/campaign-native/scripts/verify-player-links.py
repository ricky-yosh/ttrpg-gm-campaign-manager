#!/usr/bin/python3
"""Actual Linux X11/AT-SPI per-edge permissions, saved-only held player summaries.
Fresh synthetic package only; a real host pass-through records and injects
controlled synthetic reply errors for the uncertainty journey.
Requires system Python with Gio/GLib and Pillow, private Xvfb, xfwm4,
xdotool, xprop, D-Bus, AT-SPI services and ImageMagick import.
"""
import base64
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from PIL import Image
from presenter_mode_proof import return_gm_after_play, wait_mode

app=Path(__file__).resolve().parent.parent
host=Path(os.environ.get("CAMPAIGN_PLAYER_LINK_REAL_HOST",os.environ.get("CAMPAIGN_HOST",app.parent.parent/"target/debug/campaign"))).resolve()
binary=Path(os.environ.get("CAMPAIGN_NATIVE_BIN",app/"target/debug/campaign-native")).resolve()


def proxy():
    mode=os.environ["CAMPAIGN_PLAYER_LINK_PROXY"]
    p=subprocess.Popen([host,"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
    mutated=False
    try:
        with open(os.environ["CAMPAIGN_PLAYER_LINK_WIRE"],"w",buffering=1) as log:
            for line in sys.stdin:
                req=json.loads(line);m=req["method"];entry=dict(method=m,phase="sent")
                if m=="playerLink.set":entry["params"]=req["params"]
                log.write(json.dumps(entry)+"\n")
                p.stdin.write(line);p.stdin.flush()
                response=p.stdout.readline()
                if not response:break
                r=json.loads(response);ok="result" in r
                if ok and m=="playerLink.set":
                    mutated=True
                    if mode=="bad-ack":
                        r["result"]["links"]=[];response=json.dumps(r)+"\n"
                    if mode=="bad-shape":
                        r["result"]={"unsupported":True};response=json.dumps(r)+"\n"
                    if mode=="drop-ack":
                        log.write(json.dumps(dict(method=m,phase="dropped"))+"\n");break
                if ok and m=="playerLink.list" and mutated and mode=="bad-readback":
                    r["result"]["links"]=[];response=json.dumps(r)+"\n";mutated=False
                sys.stdout.write(response);sys.stdout.flush()
                entry=dict(method=m,phase="ack",ok=ok)
                if m in ("playerLink.set","playerLink.list","presentation.live","presentation.pause","presentation.resume","presentation.stage","presentation.play"):
                    entry["result" if ok else "error"]=r["result" if ok else "error"]
                log.write(json.dumps(entry)+"\n")
    except BrokenPipeError:pass
    finally:
        p.stdin.close()
        try:p.wait(timeout=4)
        except subprocess.TimeoutExpired:p.kill();p.wait()


if os.environ.get("CAMPAIGN_PLAYER_LINK_PROXY"):
    proxy();sys.exit()

out=Path(sys.argv[1]).resolve() if len(sys.argv)>1 else Path(tempfile.mkdtemp(prefix="native-player-link-"))
out.mkdir(parents=True,exist_ok=True)

def seed(name):
    work=Path(tempfile.mkdtemp(prefix=name+"-",dir=out));package=work/"synthetic.campaign"
    art=work/"map.png";Image.new("RGB",(16,16),"#426557").save(art)
    p=subprocess.Popen([host,"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
    serial=rev=0
    def call(method,**params):
        nonlocal serial,rev
        serial+=1;p.stdin.write(json.dumps(dict(jsonrpc="2.0",id=serial,method=method,params=params))+"\n");p.stdin.flush()
        row=json.loads(p.stdout.readline());assert "result" in row,row
        r=row["result"];rev=r.get("revision",rev) if isinstance(r,dict) else rev;return r
    def edit(method,**params):return call(method,expectedRevision=rev,**params)
    edit("campaign.new",name="PRIVATE_CAMPAIGN_CANARY")
    faction=edit("faction.create",name="Harbor Guild")["faction"];parent=edit("faction.create",name="Public Parent")["faction"]
    rival=edit("faction.create",name="PRIVATE_UNKNOWN_RIVAL")["faction"]
    faction["gmNotes"]="PRIVATE_FACTION_NOTES";faction["description"]="Ordinary traders.";edit("faction.update",faction=faction)
    scout=edit("npc.create",name="Public Scout")["npc"];friend=edit("npc.create",name="PRIVATE_NONMEMBER")["npc"]
    edit("faction.affiliation.set",npcId=scout["id"],factionId=faction["id"],affiliation={"label":"Member","classification":{"kind":"member","role":"PRIVATE_MEMBER_ROLE"}})
    edit("faction.affiliation.set",npcId=friend["id"],factionId=faction["id"],affiliation={"label":"Friendly","classification":{"kind":"nonMember"}})
    edit("faction.structure.set",factionId=faction["id"],structure={"parentId":parent["id"],"allies":[],"rivals":[{"targetId":rival["id"],"label":"PRIVATE_RIVAL_LABEL"}]})
    loc=edit("location.create",name="Harbor")["location"];loc["publicDescription"]="A public harbor.";loc["gmNotes"]="PRIVATE_LOCATION_NOTES";edit("location.update",location=loc)
    prepared=call("asset.prepareImage",base64=base64.b64encode(art.read_bytes()).decode())
    map_id=edit("map.create",name="PRIVATE_MAP_NAME",kind="City",image={"type":"img","url":prepared["dataUrl"]},width=16,height=16,locationIds=[loc["id"]],pins=[
        {"id":"PIN_VISIBLE_PRIVATE","x":.25,"y":.25,"label":"PRIVATE_PIN_LABEL","locationId":loc["id"],"destinationMapId":None},
        {"id":"PIN_HIDDEN_PRIVATE","x":.75,"y":.75,"label":"PRIVATE_HIDDEN_LABEL","locationId":loc["id"],"destinationMapId":None}],party=None)["map"]["id"]
    for kind,identity,state in (("faction",faction["id"],"known"),("faction",parent["id"],"known"),("npc",scout["id"],"known"),("location",loc["id"],"visited")):
        edit("knowledge.set",target={"kind":kind,"id":identity},state=state)
    edit("map.visibility.setTitle",mapId=map_id,publicTitle="Public Passage")
    edit("map.visibility.set",mapId=map_id,target={"kind":"pin","pinId":"PIN_VISIBLE_PRIVATE"},visible=True,publicLabel="PRIVATE_PUBLIC_PIN_LABEL")
    edit("map.fog.paint",mapId=map_id,mode="reveal",rects=[{"min":{"x":0,"y":0},"max":{"x":.5,"y":.5}}])
    edit("campaign.save",path=str(package))
    original=call("campaign.inspect")["campaign"]
    def ws(action):
        w=call("workspace.status")
        return call("workspace.apply",campaignId=w["campaignId"],expectedWorkspaceRevision=w["workspaceRevision"],action=action)
    wf=ws({"kind":"open","destination":{"kind":"record","recordKind":"faction","recordId":faction["id"]}})
    wl=ws({"kind":"open","destination":{"kind":"record","recordKind":"location","recordId":loc["id"]}})
    def all_tabs(n):return n["tabs"] if n["kind"]=="pane" else all_tabs(n["first"])+all_tabs(n["second"])
    tabs=all_tabs(wl["state"]["working"]["tree"])
    ft=next(t["id"] for t in tabs if t["destination"].get("recordId")==faction["id"])
    lt=next(t["id"] for t in tabs if t["destination"].get("recordId")==loc["id"])
    ws({"kind":"focus","tabId":ft})
    p.stdin.close();assert p.wait()==0
    ids=dict(faction=faction["id"],parent=parent["id"],scout=scout["id"],location=loc["id"],map=map_id,pin="PIN_VISIBLE_PRIVATE",ft=ft,lt=lt)
    return work,package,ids,original

def readback(pkg,ids):
    calls=[("campaign.open",dict(path=str(pkg),expectedRevision=0)),("playerLink.list",{}),("presentation.faction",dict(factionId=ids["faction"])),("presentation.location",dict(locationId=ids["location"])),("presentation.status",{}),("presentation.live",{})]
    raw="".join(json.dumps(dict(method=m,params=p))+"\n"for m,p in calls)
    rows=[json.loads(l)for l in subprocess.check_output([host,"run"],input=raw,text=True).splitlines()]
    assert all("result"in r for r in rows),rows
    return [r["result"]for r in rows]


# Genuine OS windows and AT-SPI actions rather than time-sensitive static
# clicks: elapsed-only heartbeat may temporarily disable a control. Wait
# for exact named enabled action, and never issue a second action after a
# request was observed sent (even if its result was lost).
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
        for name in ("runtime","cache","config","data"):(private/name).mkdir(mode=0o700)
        self.env=dict(os.environ,XDG_RUNTIME_DIR=str(private/"runtime"),XDG_CACHE_HOME=str(private/"cache"),XDG_CONFIG_HOME=str(private/"config"),XDG_DATA_HOME=str(private/"data"),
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
        env=dict(self.env,CAMPAIGN_HOST=str(Path(__file__).resolve()),CAMPAIGN_PLAYER_LINK_REAL_HOST=str(host),CAMPAIGN_PLAYER_LINK_PROXY=mode,CAMPAIGN_PLAYER_LINK_WIRE=str(self.wire))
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
        def try_action():
            # Never retry an action after observing *any* request sent.
            if method and len(sent(rows(self.wire),method))>before:return True
            r=node(self.c,self.gm_ref,key)
            if not r or (label is not None and r["name"]!=label) or 8 not in state(self.c,r["ref"]):return False
            interfaces=call(self.c,r["ref"],A,"GetInterfaces")[0]
            if ACTION not in interfaces:return False
            count=props(self.c,r["ref"],ACTION)["NActions"]
            for i in range(count):
                if call(self.c,r["ref"],ACTION,"GetName",GLib.Variant("(i)",(i,)))[0]=="click":
                    if call(self.c,r["ref"],ACTION,"DoAction",GLib.Variant("(i)",(i,)))[0]:
                        if not method:return True
                        # The window may have become inert due to heartbeat
                        # before handling. Wait for wire start; if absent,
                        # repeat only the exact still-available named action.
                        end=time.monotonic()+1.2
                        while time.monotonic()<end:
                            if len(sent(rows(self.wire),method))>before:return True
                            time.sleep(.06)
                        return False
            return False
        wait(try_action,20)
        if method:
            wait(lambda:len(ack(rows(self.wire),method))>before or any(x["phase"]=="dropped"and x["method"]==method for x in rows(self.wire)),20)
            assert len(sent(rows(self.wire),method))==before+1
        time.sleep(.45)
    def disabled(self,key,label):
        r=wait(lambda:node(self.c,self.gm_ref,key))
        assert r["name"]==label and 8 not in state(self.c,r["ref"]) and ACTION not in call(self.c,r["ref"],A,"GetInterfaces")[0],r
    def snapshot(self,title,name,predicate=lambda tree:True):
        wid=wait(lambda:self.window(title));self.xdo("windowactivate","--sync",wid)
        def ready():
            ref=self.root(title)
            if not ref:return None
            tree=walk(self.c,ref,True)
            return tree if predicate(tree)else None
        tree=wait(ready,20)
        (out/(name+".json")).write_text(json.dumps(tree,indent=2,ensure_ascii=False)+"\n")
        time.sleep(.2);self.run("import","-window",wid,str(out/(name+".png")))
        return tree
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

def player_summaries(tree):
    return [row["name"]for row in tree if row["id"].startswith("public-link-")]
def public_only(tree,ids):
    serial=json.dumps(tree,ensure_ascii=False)
    assert "PRIVATE_"not in serial and all(ids[k]not in serial for k in ("faction","parent","scout","location","map","pin"))
    assert all(7 not in r["states"]and ACTION not in r["interfaces"]and "org.a11y.atspi.EditableText"not in r["interfaces"]for r in tree)

with tempfile.TemporaryDirectory(prefix="campaign-link-x11-")as private:
    desk=Desktop(Path(private))
    try:
        desk.start()
        work,pkg,ids,original=seed("full")
        desk.open("full",pkg)
        desk.action("player-link-refresh","Read player-link permissions","playerLink.list")
        desk.disabled("player-link-set-1","Authorize player link")
        desk.action("player-link-set-0","Authorize player link","playerLink.set")
        desk.action("player-link-set-2","Authorize player link","playerLink.set")
        desk.action("stage-faction","Stage saved faction","presentation.stage");desk.action("play","Play","presentation.play")
        wait_mode(desk.c,desk.gm_ref,"presenter");return_gm_after_play(desk.c,desk.gm_ref)
        before=desk.snapshot("Player preview","player-before-save",lambda t:player_summaries(t)==[] and any(r["id"]=="public-name"and r["name"]=="Harbor Guild"for r in t));assert player_summaries(before)==[];public_only(before,ids)
        desk.action("save-campaign","Save","campaign.save")
        faction=desk.snapshot("Player preview","player-faction",lambda t:player_summaries(t)==["Parent faction: Public Parent","Member: Public Scout"])
        assert player_summaries(faction)==["Parent faction: Public Parent","Member: Public Scout"];public_only(faction,ids)
        desk.action("pause","Pause","presentation.pause")
        desk.action("player-link-refresh","Read player-link permissions","playerLink.list")
        desk.action("player-link-set-0","Revoke player link","playerLink.set")
        desk.action("save-campaign","Save","campaign.save")
        held=desk.snapshot("Player preview","player-held-faction",lambda t:player_summaries(t)==player_summaries(faction))
        assert player_summaries(held)==player_summaries(faction);public_only(held,ids)
        desk.action("resume","Resume","presentation.resume")
        member_only=desk.snapshot("Player preview","player-member",lambda t:player_summaries(t)==["Member: Public Scout"])
        assert player_summaries(member_only)==["Member: Public Scout"];public_only(member_only,ids)
        desk.action("pause","Pause","presentation.pause")
        desk.action(f"t-tab-{ids['lt']}",None,"workspace.apply")
        desk.action("player-link-refresh","Read player-link permissions","playerLink.list")
        desk.disabled("player-link-set-1","Authorize player link")
        desk.action("player-link-set-0","Authorize player link","playerLink.set")
        desk.action("player-link-set-2","Authorize player link","playerLink.set")
        desk.action("stage-location","Stage saved location","presentation.stage")
        desk.action("save-campaign","Save","campaign.save")
        held=desk.snapshot("Player preview","player-held-location",lambda t:player_summaries(t)==["Member: Public Scout"])
        assert player_summaries(held)==["Member: Public Scout"];public_only(held,ids)
        desk.action("resume","Resume","presentation.resume")
        location=desk.snapshot("Player preview","player-location",lambda t:player_summaries(t)==["Map of: Public Passage","Appears on: Public Passage"])
        assert player_summaries(location)==["Map of: Public Passage","Appears on: Public Passage"];public_only(location,ids)
        desk.action("player-link-refresh","Read player-link permissions","playerLink.list")
        desk.disabled("player-link-set-1","Authorize player link")
        gm=desk.snapshot("Campaign Manager","gm-location")
        assert "Exact pin must be visible" in json.dumps(gm)
        desk.action("stop","Stop","presentation.stop");wait(lambda:not desk.window("Player preview")and not desk.root("Player preview"))
        wire=rows(desk.wire);desk.close_native()
        parent_link=dict(kind="factionParent",childId=ids["faction"],parentId=ids["parent"])
        member=dict(kind="factionMember",npcId=ids["scout"],factionId=ids["faction"])
        map_of=dict(kind="mapOf",locationId=ids["location"],mapId=ids["map"])
        appears=dict(kind="appearsOn",locationId=ids["location"],mapId=ids["map"],pinId="PIN_VISIBLE_PRIVATE")
        assert [(r["params"]["link"],r["params"]["revealed"])for r in sent(wire,"playerLink.set")]==[(parent_link,True),(member,True),(parent_link,False),(map_of,True),(appears,True)]
        assert all(x["ok"]for x in ack(wire,"playerLink.set"))
        assert len(sent(wire,"campaign.save"))==3 and len(sent(wire,"presentation.stage"))==2
        for m in ("knowledge.set","npc.update","faction.update","location.update","faction.affiliation.set","faction.structure.set","map.visibility.set","map.fog.paint","map.update"):
            assert not sent(wire,m),m
        faction_full=[{"kind":"parent","name":"Public Parent"},{"kind":"member","name":"Public Scout"}]
        faction_member=[{"kind":"member","name":"Public Scout"}]
        location_full=[{"kind":"mapOf","name":"Public Passage"},{"kind":"appearsOn","name":"Public Passage"}]
        live=live_frames(wire)
        assert live[0]["kind"]=="faction"and "links"not in live[0],live
        assert any(f.get("links")==faction_full for f in live),live
        assert live[-1]["kind"]=="location"and live[-1]["links"]==location_full,live
        assert not any("PRIVATE_" in json.dumps(f)for f in live)
        r=readback(pkg,ids)
        assert r[1]["links"]==[member,map_of,appears]and r[2]["links"]==faction_member and r[3]["links"]==location_full
        saved=r[0]["campaign"];saved.pop("updatedAt");saved.pop("playerLinkReveals");original.pop("updatedAt")
        assert saved==original and r[-1] is None
        # Reopened exact saved checkpoint explicitly Play restores public-only.
        desk.open("reopen",pkg);desk.action("play","Play","presentation.play");wait_mode(desk.c,desk.gm_ref,"presenter")
        opened=desk.snapshot("Player preview","player-restored",lambda t:player_summaries(t)==player_summaries(location))
        assert player_summaries(opened)==player_summaries(location);public_only(opened,ids)
        desk.action("stop","Stop","presentation.stop");desk.close_native()
        for mode in ("bad-ack","bad-shape","drop-ack","bad-readback"):
            w,p,i,_=seed(mode)
            desk.open(mode,p,mode);desk.action("player-link-refresh","Read player-link permissions","playerLink.list")
            desk.action("player-link-set-0","Authorize player link","playerLink.set")
            t=desk.snapshot("Campaign Manager",mode+"-recovery",lambda t:any(x in " ".join(r["name"]for r in t if r["id"]=="status").lower()for x in ("reconcile","refresh","no automatic retry")))
            status=" ".join(r["name"]for r in t if r["id"]=="status").lower()
            assert any(x in status for x in ("reconcile","refresh","no automatic retry")),status
            # This is a synthetic uncertain acknowledgement; authoritative
            # Save must be disabled, never send a second mutation.
            save=wait(lambda:node(desk.c,desk.gm_ref,"save-campaign"))
            assert ACTION not in call(desk.c,save["ref"],A,"GetInterfaces")[0] or 8 not in state(desk.c,save["ref"])
            wire=rows(desk.wire);desk.close_native()
            assert len(sent(wire,"playerLink.set"))==1 and not sent(wire,"campaign.save")
            assert readback(p,i)[1]["links"]==[]
    finally:desk.close()
print("Actual native X11/AT-SPI exact faction/location authorization, saved-only held projection, public read-only summaries and uncertainty verified:",out)
