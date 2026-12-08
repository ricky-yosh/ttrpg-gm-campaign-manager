#!/usr/bin/python3
"""Actual Linux native Open/Apply/Save/reopen above the old 128 MiB aggregate limit.

Only synthetic random raster data is created; no original package is opened.
Pass the exact sibling GUI executable and an unused evidence directory.
"""
import argparse
import base64
import hashlib
import io
import json
import os
from pathlib import Path
import random
import select
import subprocess
import tempfile
import time
from importlib.util import spec_from_file_location, module_from_spec

from gi.repository import GLib
from PIL import Image

spec = spec_from_file_location("native_x11", Path(__file__).with_name("verify-optimized-candidate-x11.py"))
common = module_from_spec(spec)
spec.loader.exec_module(common)
LIMIT = 128 * 1024 * 1024
RECORDS = 11
NAME = "Synthetic large transport"
NPC = "Synthetic guide"
DESCRIPTION = "Saved through large aggregate transport"


def rpc(host, env, requests):
    """Independent ordinary host readback, without continuation opt-in."""
    with subprocess.Popen([host, "serve"], env=env, stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE, text=True) as child:
        for number, (method, params) in enumerate(requests, 1):
            child.stdin.write(json.dumps(dict(jsonrpc="2.0", id=number, method=method, params=params))+"\n")
            child.stdin.flush()
            line = child.stdout.readline()
            reply = json.loads(line)
            assert reply["id"] == number and "result" in reply, (method, reply.get("error"))
            yield reply["result"], len(line.encode())
        child.stdin.close()
        assert child.wait(timeout=30) == 0


def seed(host, env, package):
    pixels = random.Random(32007).randbytes(1800*1800*3)
    output = io.BytesIO()
    Image.frombytes("RGB", (1800,1800), pixels).save(output, format="PNG", compress_level=1)
    png = output.getvalue()
    assert len(png) < 10*1024*1024
    data = "data:image/png;base64,"+base64.b64encode(png).decode()
    assert len(data)*RECORDS > LIMIT
    rev = 0
    with subprocess.Popen([host,"serve"],env=env,stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True) as child:
        serial = 0
        def request(method, **params):
            nonlocal rev, serial
            serial += 1
            child.stdin.write(json.dumps(dict(jsonrpc="2.0",id=serial,method=method,params=params))+"\n")
            child.stdin.flush()
            reply = json.loads(child.stdout.readline())
            assert reply["id"] == serial and "result" in reply, (method,reply.get("error"))
            result = reply["result"]
            rev = result.get("revision", rev)
            return result
        cid = request("campaign.new",name=NAME,expectedRevision=rev)["campaign"]["id"]
        npc = request("npc.create",name=NPC,expectedRevision=rev)["npc"]
        ids = []
        for i in range(RECORDS):
            result = request("map.create",name=f"Synthetic map {i}",kind="City",
                             image=dict(type="img",url=data),width=1800,height=1800,expectedRevision=rev)
            ids.append(result["map"]["id"])
        saved = request("campaign.save",path=str(package),expectedRevision=rev)
        assert saved["dirty"] is False and len(saved["campaign"]["maps"]) == RECORDS
        assert all(m["image"]["url"] == data for m in saved["campaign"]["maps"])
        del saved
        ws = request("workspace.status")
        for action in (dict(kind="open",destination=dict(kind="record",recordKind="npc",recordId=npc["id"])),dict(kind="saveLayout")):
            ws = request("workspace.apply",campaignId=cid,expectedWorkspaceRevision=ws["workspaceRevision"],action=action)
        child.stdin.close()
        assert child.wait(timeout=30) == 0
    assert len(list((package/"assets").iterdir())) == 1
    return npc["id"], ids, hashlib.sha256(data.encode()).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("native", type=Path)
    parser.add_argument("evidence", type=Path)
    args = parser.parse_args()
    native = args.native.absolute()
    host = native.with_name("campaign")
    assert native.name == "campaign-native" and native.is_file() and host.is_file()
    out = args.evidence.absolute()
    out.mkdir(parents=True,exist_ok=False)
    package = out/"synthetic.campaign"
    env = {k:v for k,v in os.environ.items() if not k.startswith("CAMPAIGN_")}
    for key in ("DISPLAY","WAYLAND_DISPLAY","WAYLAND_SOCKET","XAUTHORITY","AT_SPI_BUS_ADDRESS","DBUS_SESSION_BUS_ADDRESS"):
        env.pop(key,None)
    processes, logs = [], []
    report = dict(host=common.digest(host), native=common.digest(native), script=common.digest(Path(__file__)), frames={})
    xvfb = os.environ.get("CAMPAIGN_XVFB","Xvfb")
    xdotool = os.environ.get("CAMPAIGN_XDOTOOL","xdotool")
    wm = os.environ.get("CAMPAIGN_X11_WM","xfwm4")
    def launch(argv, label, **kwargs):
        log = (out/(label+".log")).open("w")
        logs.append(log)
        p = subprocess.Popen(argv,env=env,stderr=log,**kwargs)
        processes.append(p)
        return p
    def run(*argv, required=True):
        return subprocess.run([str(x) for x in argv],env=env,text=True,capture_output=True,check=required,timeout=20).stdout.strip()
    def xdo(*argv, required=True):
        return run(xdotool,*argv,required=required)
    def firstline(p):
        assert select.select([p.stdout],[],[],15)[0]
        return p.stdout.readline().strip()
    def window():
        return next(iter(xdo("search","--onlyvisible","--name","^Campaign Manager$",required=False).splitlines()),None)

    with tempfile.TemporaryDirectory(prefix="large-native-x11-") as private:
        private = Path(private)
        for name in ("runtime","cache","config","data","state","home","caller"):
            (private/name).mkdir(mode=0o700)
        env.update(XDG_RUNTIME_DIR=str(private/"runtime"),XDG_CACHE_HOME=str(private/"cache"),
                   XDG_CONFIG_HOME=str(private/"config"),XDG_DATA_HOME=str(private/"data"),
                   XDG_STATE_HOME=str(private/"state"),HOME=str(private/"home"),NO_AT_BRIDGE="0",GSETTINGS_BACKEND="memory")
        try:
            npc, ids, image_hash = seed(host,env,package)
            display = launch([xvfb,"-displayfd","1","-screen","0","2400x2000x24","-nolisten","tcp","-ac"],"xvfb",stdout=subprocess.PIPE,text=True)
            env["DISPLAY"] = ":"+firstline(display)
            bus = launch(["dbus-daemon","--session","--nofork","--print-address=1"],"dbus",stdout=subprocess.PIPE,text=True)
            env["DBUS_SESSION_BUS_ADDRESS"] = firstline(bus)
            session = common.connect(env["DBUS_SESSION_BUS_ADDRESS"])
            bus_ref = ("org.a11y.Bus","/org/a11y/bus")
            common.call(session,bus_ref,common.PROPERTIES,"Set",GLib.Variant("(ssv)",("org.a11y.Status","IsEnabled",GLib.Variant("b",True))))
            access = common.connect(common.call(session,bus_ref,"org.a11y.Bus","GetAddress")[0])
            common.children(access,common.REGISTRY)
            launch([wm,"--compositor=off","--replace"],"wm",stdout=subprocess.DEVNULL)
            common.wait(lambda:"# 0x" in run("xprop","-root","_NET_SUPPORTING_WM_CHECK",required=False),"private window manager")
            app = launch([str(native),str(package)],"native",stdout=subprocess.DEVNULL,cwd=private/"caller")
            wid = common.wait(window,"GM window")
            xdo("windowsize",wid,1900,1800)
            xdo("windowactivate","--sync",wid)
            def registered():
                for ref in common.children(access,common.REGISTRY):
                    pid = common.call(access,(common.DBUS,"/org/freedesktop/DBus"),common.DBUS,"GetConnectionUnixProcessID",GLib.Variant("(s)",(ref[0],)))[0]
                    if pid == app.pid:
                        return ref
            ref = common.wait(registered,"native application")
            gm = common.wait(lambda:next((c for c in common.children(access,ref) if common.props(access,c).get("Name")=="Campaign Manager"),None),"GM tree")
            def rows():
                return common.tree(access,gm)
            def keyed(key):
                return next((tuple(r["ref"]) for r in rows() if r["id"]==key),None)
            def enabled(key):
                return (r:=keyed(key)) and common.ENABLED in common.states(access,r)
            def value(key):
                r=keyed(key)
                return common.props(access,r).get("Name") if r else None
            def text_present(text):
                return any(r["name"]==text for r in rows())
            def click(key):
                r = common.wait(lambda:keyed(key) if enabled(key) else None,key,150)
                actions = [common.call(access,r,common.ACTION,"GetName",GLib.Variant("(i)",(i,)))[0]
                           for i in range(common.props(access,r,common.ACTION)["NActions"])]
                assert "click" in actions
                assert common.call(access,r,common.ACTION,"DoAction",GLib.Variant("(i)",(actions.index("click"),)))[0]
            def capture(label):
                path=out/(label+".png")
                run("import","-window",wid,path)
                report["frames"][label]=common.digest(path)
            click("open-campaign")
            common.wait(lambda:enabled("npc-edit") and text_present(NPC),"large campaign open and map list accepted",150)
            assert value("dirty-indicator")=="NATIVE RUNE"
            # Verify exact sibling, not a substituted host.
            children=run("ps","-o","pid=","--ppid",app.pid,required=False).split()
            sibling=next(pid for pid in children if os.path.samefile(f"/proc/{pid}/exe",host))
            assert Path(f"/proc/{sibling}/cmdline").read_bytes().split(b"\0")[:2]==[os.fsencode(host),b"serve"]
            capture("opened")
            click("npc-edit")
            field=common.wait(lambda:keyed("description-field") if enabled("description-field") else None,"description")
            assert common.call(access,field,common.COMPONENT,"GrabFocus")[0]
            common.wait(lambda:common.FOCUSED in common.states(access,keyed("description-field")),"focus")
            xdo("key","ctrl+a")
            xdo("type","--clearmodifiers",DESCRIPTION)
            common.wait(lambda:common.call(access,keyed("description-field"),common.TEXT,"GetText",GLib.Variant("(ii)",(0,-1)))[0]==DESCRIPTION,"exact edit")
            click("apply")
            common.wait(lambda:enabled("npc-edit") and text_present(DESCRIPTION) and value("dirty-indicator")=="UNSAVED CHANGES","large inspection after Apply",150)
            capture("applied")
            click("save-campaign")
            common.wait(lambda:enabled("npc-edit") and value("dirty-indicator")=="NATIVE RUNE","large Save acknowledged",150)
            capture("saved")
            xdo("key","alt+F4")
            assert app.wait(timeout=30)==0
            def child_no_longer_executing():
                # A container reaper may retain a zombie PID. The exact
                # sibling executable must no longer be running.
                try:
                    return not os.path.samefile(f"/proc/{sibling}/exe",host)
                except FileNotFoundError:
                    return True
            common.wait(child_no_longer_executing,"sibling no longer executing")
            for (result,size), method in zip(rpc(host,env,[("campaign.open",dict(path=str(package),expectedRevision=0)),("campaign.inspect",{}),("map.list",{}),("npc.get",dict(npcId=npc)),("presentation.live",{})]),("open","inspect","map.list","npc.get","live"),strict=True):
                if method in ("open","inspect","map.list"):
                    maps = result["maps"] if method=="map.list" else result["campaign"]["maps"]
                    assert size > LIMIT and [m["id"] for m in maps]==ids
                    assert all(hashlib.sha256(m["image"]["url"].encode()).hexdigest()==image_hash for m in maps)
                    report[method+"Bytes"]=size
                elif method=="npc.get":
                    assert result["npc"]["presentation"]["playerDescription"]==DESCRIPTION
                else:
                    assert result is None
            assert len(list((package/"assets").iterdir()))==1
            report.update(passed=True,records=RECORDS,assetCount=1)
            (out/"report.json").write_text(json.dumps(report,indent=2)+"\n")
            print("PASS actual large native Open/Apply/Save and independent exact readback",out)
        finally:
            for p in reversed(processes):
                if p.poll() is None:
                    p.terminate()
                    try:p.wait(timeout=5)
                    except subprocess.TimeoutExpired:p.kill();p.wait()
            for log in logs:log.close()


if __name__ == "__main__":
    main()
