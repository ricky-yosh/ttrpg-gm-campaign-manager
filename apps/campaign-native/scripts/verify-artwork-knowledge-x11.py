#!/usr/bin/env python3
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
    p.stdin.close();assert p.wait()==0
display=os.environ.get("CAMPAIGN_X11_TEST_DISPLAY",":108")
env=dict(os.environ,DISPLAY=display)
for name in ["WAYLAND_DISPLAY","WAYLAND_SOCKET","XAUTHORITY"]:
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
        if result:=fn():return result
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
wm_process=native=None
try:
    time.sleep(.7)
    wm_process=subprocess.Popen(["dbus-run-session","--",wm,"--compositor=off","--replace"],env=env,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL,start_new_session=True)
    wait(lambda:"# 0x" in command("xprop","-root","_NET_SUPPORTING_WM_CHECK",required=False))
    with (out/"native.log").open("w") as log:native=subprocess.Popen([binary],env=native_env,stdout=log,stderr=subprocess.STDOUT)
    gm=wait(lambda:window("Campaign Manager"))
    xdo("windowsize",gm,1600,1500);xdo("windowmove",gm,10,10);xdo("windowactivate","--sync",gm)
    time.sleep(1)
    click(gm,560,89,.1);xdo("type","--delay",6,package);click(gm,920,89,1.5)
    wait(lambda:count("campaign.open")==1)
    click(gm,120,378,1.5)
    wait(lambda:count("npc.get")>=2)
    capture(gm,"npc-focused")
    click(gm,335,481)
    capture(gm,"artwork-open")
    click(gm,560,542,.1);xdo("type","--delay",6,image)
    click(gm,420,598,1.0)
    capture(gm,"prepared")
    assert count("npc.update")==0 and count("campaign.save")==0
    click(gm,1555,85,.5)
    assert count("npc.update")==0 and count("campaign.save")==0
    click(gm,335,628,1.0)
    wait(lambda:count("npc.update")==1)
    click(gm,700,511,1.0)
    wait(lambda:count("knowledge.get")>=1)
    capture(gm,"knowledge-ready")
    # Known control coordinates independently established by actual rendered UI.
    click(gm,440,585,1.0)
    wait(lambda:count("knowledge.set")==1)
    capture(gm,"knowledge-working")
    click(gm,1555,85,1.0);wait(lambda:count("campaign.save")==1)
    capture(gm,"saved")
    assert not window("Player preview")
finally:
    if native and native.poll() is None:native.terminate();native.wait(timeout=10)
    if wm_process and wm_process.poll() is None:os.killpg(wm_process.pid,signal.SIGTERM);wm_process.wait(timeout=10)
    xv.terminate();xv.wait(timeout=10)
actual=run_host([("campaign.open",dict(path=str(package),expectedRevision=0)),("npc.get",dict(npcId=npc["id"])),
                 ("knowledge.get",dict(target=dict(kind="npc",id=npc["id"]))),("presentation.npc",dict(npcId=npc["id"])),("presentation.live",{})])
record=actual[1]["npc"]
assert record["presentation"]["banner"]["url"].startswith("data:image/webp;base64,")
assert record["presentation"]["portrait"] is None and record["notes"]==notes
assert actual[2]["state"]=="known"
assert "PRIVATE_ARTWORK_X11_CANARY" not in json.dumps(actual[3]) and "banner" not in actual[3]
assert actual[4] is None
print("Actual X11 artwork prepared/applied separately, classification saved, no private banner or note projected:",package)
