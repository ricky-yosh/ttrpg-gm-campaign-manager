#!/usr/bin/python3
"""Actual pointer/text and screenshots on an isolated X11 desktop, synthetic NPC artwork only."""
import base64
import json
import os
from pathlib import Path
import signal
import subprocess
import sys
import tempfile
import time
from gi.repository import Gio, GLib

app=Path(__file__).resolve().parent.parent
host=Path(os.environ.get("CAMPAIGN_HOST", app.parent.parent/"target/debug/campaign")).resolve()
binary=Path(os.environ.get("CAMPAIGN_NATIVE_BIN", app/"target/debug/campaign-native")).resolve()
out=Path(sys.argv[1]).resolve()
out.mkdir(parents=True,exist_ok=True)
work=Path(tempfile.mkdtemp(prefix="artwork-x11-",dir=out))
package=work/"synthetic.campaign"
image=work/"banner.png"
image.write_bytes(base64.b64decode("iVBORw0KGgoAAAANSUhEUgAAAAQAAAAECAYAAACp8Z5+AAAAFklEQVR4nGOQS9nyH4T/MzCAMQPpAgBxxCGZy1uojAAAAABJRU5ErkJggg=="))
def run_host(requests):
    rows=[json.loads(x) for x in subprocess.check_output([host,"run"],text=True,input="".join(json.dumps(dict(method=m,params=p))+"\n" for m,p in requests)).splitlines()]
    assert all("result" in x for x in rows),rows
    return [x["result"] for x in rows]
with subprocess.Popen([host,"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True) as p:
    serial=rev=0
    def call(method,**params):
        global serial,rev
        serial+=1
        p.stdin.write(json.dumps(dict(jsonrpc="2.0",id=serial,method=method,params=params))+"\n");p.stdin.flush()
        row=json.loads(p.stdout.readline());assert "result" in row,row
        r=row["result"]
        if isinstance(r,dict):rev=r.get("revision",rev)
        return r
    call("campaign.new",name="Actual artwork and knowledge (synthetic)",expectedRevision=rev)
    npc=call("npc.create",name="Guide",expectedRevision=rev)["npc"]
    npc["presentation"]["playerDescription"]="An ordinary guide."
    notes=[{"type":"p","children":[{"text":"PRIVATE_ARTWORK_X11_CANARY"}]}]
    npc=call("npc.update",npcId=npc["id"],presentation=npc["presentation"],notes=notes,expectedRevision=rev)["npc"]
    call("campaign.save",path=str(package),expectedRevision=rev)
    ws=call("workspace.status")
    call("workspace.apply",campaignId=ws["campaignId"],expectedWorkspaceRevision=ws["workspaceRevision"],action=dict(kind="open",destination=dict(kind="record",recordKind="npc",recordId=npc["id"])))
    p.stdin.close();assert p.wait()==0
display=os.environ.get("CAMPAIGN_X11_TEST_DISPLAY",":108")
for name in ("runtime","cache","config","data"):
    (work/name).mkdir(mode=0o700)
env=dict(os.environ,DISPLAY=display,XDG_RUNTIME_DIR=str(work/"runtime"),XDG_CACHE_HOME=str(work/"cache"),
         XDG_CONFIG_HOME=str(work/"config"),XDG_DATA_HOME=str(work/"data"),GSETTINGS_BACKEND="memory",NO_AT_BRIDGE="0")
for name in ["WAYLAND_DISPLAY","WAYLAND_SOCKET","XAUTHORITY","AT_SPI_BUS_ADDRESS","DBUS_SESSION_BUS_ADDRESS","DBUS_STARTER_ADDRESS","DBUS_STARTER_BUS_TYPE"]:
    env.pop(name,None)
xvfb=os.environ.get("CAMPAIGN_XVFB","Xvfb")
xdotool=os.environ.get("CAMPAIGN_XDOTOOL","xdotool")
wm=os.environ.get("CAMPAIGN_X11_WM","xfwm4")
wire=out/"wire.jsonl"
native_env=dict(env,CAMPAIGN_HOST=str(app/"scripts/worker-host-proxy.py"),CAMPAIGN_REAL_HOST=str(host),CAMPAIGN_WORKER_TEST_MODE="pass-through",CAMPAIGN_WORKER_TEST_LOG=str(wire))
native_env.pop("CAMPAIGN_DEVELOPMENT_FIXTURE_PATH",None)
def command(*args,required=True):
    return subprocess.run([str(a) for a in args],env=env,text=True,stdout=subprocess.PIPE,stderr=subprocess.DEVNULL,check=required).stdout.strip()
def xdo(*args,required=True):return command(xdotool,*args,required=required)
def wait(fn,seconds=15):
    end=time.monotonic()+seconds
    while time.monotonic()<end:
        try:
            if result:=fn():return result
        except GLib.Error:pass
        time.sleep(.1)
    raise AssertionError("Timed out waiting for actual native action")
def window(title):return next(iter(xdo("search","--onlyvisible","--name",f"^{title}$",required=False).splitlines()),None)
def count(method):
    if not wire.exists():return 0
    return sum(row.get("phase")=="ack" and row.get("ok") and row["method"]==method for row in [json.loads(x) for x in wire.read_text().splitlines() if x.endswith("}")])
def click(wid,x,y,delay=.65):
    xdo("mousemove","--window",wid,x,y,"click",1);time.sleep(delay)
def capture(wid,name):subprocess.run(["import","-window",wid,str(out/(name+".png"))],env=env,check=True)
xv=subprocess.Popen([xvfb,display,"-screen","0","1800x1640x24","-nolisten","tcp","-ac"],stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
wm_process=native=bus=None
A="org.a11y.atspi.Accessible"; ACTION="org.a11y.atspi.Action"; COMPONENT="org.a11y.atspi.Component"
PROPS="org.freedesktop.DBus.Properties"; REGISTRY=("org.a11y.atspi.Registry","/org/a11y/atspi/accessible/root")
def connect(address):
    flags=Gio.DBusConnectionFlags.AUTHENTICATION_CLIENT|Gio.DBusConnectionFlags.MESSAGE_BUS_CONNECTION
    return Gio.DBusConnection.new_for_address_sync(address,flags,None,None)
def rpc(c,ref,iface,method,args=None):
    return c.call_sync(*ref,iface,method,args,None,Gio.DBusCallFlags.NONE,3000,None).unpack()
def props(c,ref):return rpc(c,ref,PROPS,"GetAll",GLib.Variant("(s)",(A,)))[0]
def children(c,ref):return [tuple(x) for x in rpc(c,ref,A,"GetChildren")[0]]
try:
    time.sleep(.7)
    bus=subprocess.Popen(["dbus-daemon","--session","--nofork","--print-address=1"],env=env,stdout=subprocess.PIPE,stderr=subprocess.DEVNULL,text=True)
    env["DBUS_SESSION_BUS_ADDRESS"]=bus.stdout.readline().strip()
    assert env["DBUS_SESSION_BUS_ADDRESS"]
    session=connect(env["DBUS_SESSION_BUS_ADDRESS"])
    bus_ref=("org.a11y.Bus","/org/a11y/bus")
    rpc(session,bus_ref,PROPS,"Set",GLib.Variant("(ssv)",("org.a11y.Status","IsEnabled",GLib.Variant("b",True))))
    env["AT_SPI_BUS_ADDRESS"]=rpc(session,bus_ref,"org.a11y.Bus","GetAddress")[0]
    access=connect(env["AT_SPI_BUS_ADDRESS"]);children(access,REGISTRY)
    native_env.update(DBUS_SESSION_BUS_ADDRESS=env["DBUS_SESSION_BUS_ADDRESS"],AT_SPI_BUS_ADDRESS=env["AT_SPI_BUS_ADDRESS"])
    wm_process=subprocess.Popen([wm,"--compositor=off","--replace"],env=env,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL,start_new_session=True)
    wait(lambda:"# 0x" in command("xprop","-root","_NET_SUPPORTING_WM_CHECK",required=False))
    with (out/"native.log").open("w") as log:native=subprocess.Popen([binary],env=native_env,stdout=log,stderr=subprocess.STDOUT)
    gm=wait(lambda:window("Campaign Manager"))
    xdo("windowsize",gm,1600,1500);xdo("windowmove",gm,10,10);xdo("windowactivate","--sync",gm)
    def registered():
        for ref in children(access,REGISTRY):
            pid=rpc(access,("org.freedesktop.DBus","/org/freedesktop/DBus"),"org.freedesktop.DBus","GetConnectionUnixProcessID",GLib.Variant("(s)",(ref[0],)))[0]
            if pid==native.pid:return ref
    app_ref=wait(registered)
    def frame():
        return next((r for r in children(access,app_ref) if props(access,r).get("Name")=="Campaign Manager"),None)
    gm_ref=wait(frame)
    def keyed(key):
        found=[]
        def walk(ref):
            if props(access,ref).get("AccessibleId")==key:found.append(ref)
            for child in children(access,ref):walk(child)
        walk(gm_ref)
        assert len(found)<=1,(key,found)
        return found[0] if found else None
    def enabled(ref):
        words=rpc(access,ref,A,"GetState")[0]
        return bool(words[0]&(1<<8))
    def tap(key):
        ref=wait(lambda:r if (r:=keyed(key)) and enabled(r) else None)
        assert props(access,ref).get("Name"),key
        assert rpc(access,ref,ACTION,"GetName",GLib.Variant("(i)",(0,)))[0]=="click",key
        assert rpc(access,ref,ACTION,"DoAction",GLib.Variant("(i)",(0,)))[0],key
        time.sleep(.35)
    def field(key,value):
        ref=wait(lambda:keyed(key))
        assert rpc(access,ref,COMPONENT,"GrabFocus")[0]
        wait(lambda:bool(rpc(access,keyed(key),A,"GetState")[0][0]&(1<<12)))
        xdo("key","ctrl+a");xdo("type","--clearmodifiers","--delay",6,value)
        wait(lambda:rpc(access,keyed(key),"org.a11y.atspi.Text","GetText",GLib.Variant("(ii)",(0,-1)))[0]==str(value))
    time.sleep(1)
    field("open-path",package)
    tap("open-campaign");wait(lambda:count("campaign.open")==1)
    wait(lambda:count("npc.get")>=1)
    wait(lambda:keyed("npc-edit"))
    capture(gm,"npc-focused")
    tap("npc-edit")
    tap("artwork-slot-NpcBanner")
    wait(lambda:keyed("record-artwork-path"))
    time.sleep(.7)
    capture(gm,"artwork-open")
    field("record-artwork-path",image)
    tap("record-artwork-prepare")
    wait(lambda:r if (r:=keyed("record-artwork-apply")) and enabled(r) else None)
    capture(gm,"prepared")
    assert count("npc.update")==0 and count("campaign.save")==0
    tap("save-campaign")
    assert count("npc.update")==0 and count("campaign.save")==0
    tap("record-artwork-apply")
    wait(lambda:keyed("description-field"))
    capture(gm,"artwork-staged")
    assert count("npc.update")==0 and count("campaign.save")==0
    tap("save-campaign")
    assert count("npc.update")==0 and count("campaign.save")==0
    tap("apply")
    wait(lambda:count("npc.update")==1)
    tap("knowledge-refresh")
    wait(lambda:count("knowledge.get")>=1)
    capture(gm,"knowledge-ready")
    tap("party-knowledge-known")
    wait(lambda:count("knowledge.set")==1)
    capture(gm,"knowledge-working")
    tap("save-campaign");wait(lambda:count("campaign.save")==1)
    capture(gm,"saved")
    assert not window("Player preview")
finally:
    if native and native.poll() is None:native.terminate();native.wait(timeout=10)
    if wm_process and wm_process.poll() is None:os.killpg(wm_process.pid,signal.SIGTERM);wm_process.wait(timeout=10)
    if bus and bus.poll() is None:bus.terminate();bus.wait(timeout=10)
    xv.terminate();xv.wait(timeout=10)
actual=run_host([("campaign.open",dict(path=str(package),expectedRevision=0)),("npc.get",dict(npcId=npc["id"])),
                 ("knowledge.get",dict(target=dict(kind="npc",id=npc["id"]))),("presentation.npc",dict(npcId=npc["id"])),("presentation.live",{})])
record=actual[1]["npc"]
assert record["presentation"]["banner"]["url"].startswith("data:image/webp;base64,")
assert record["presentation"]["portrait"] is None and record["notes"]==notes
assert actual[2]["state"]=="known"
assert "PRIVATE_ARTWORK_X11_CANARY" not in json.dumps(actual[3]) and "banner" not in actual[3]
assert actual[4] is None
print("Actual X11 artwork prepared and staged in explicit NPC page, one page apply, classification saved, no private banner or note projected:",package)
