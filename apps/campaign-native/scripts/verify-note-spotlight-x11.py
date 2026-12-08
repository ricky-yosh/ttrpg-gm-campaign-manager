#!/usr/bin/python3
"""Actual v30 reviewed temporary note image spotlight, Pause/Next/Clear and restart; no host proxy.

Pass exact sibling campaign-native path and new evidence directory.
Works with default-off optimized release and normal development binary.
"""
from importlib.util import spec_from_file_location, module_from_spec
from pathlib import Path
spec = spec_from_file_location("sibling_proof", Path(__file__).with_name("verify-optimized-candidate-x11.py"))
common = module_from_spec(spec)
spec.loader.exec_module(common)
from gi.repository import Gio, GLib
from presenter_mode_proof import return_gm_after_play, wait_mode
import argparse, base64, io, json, os, select, subprocess, tempfile, time
from PIL import Image, ImageChops

A, ACTION, COMPONENT, TEXT = common.A, common.ACTION, common.COMPONENT, common.TEXT
PROPERTIES, DBUS, REGISTRY = common.PROPERTIES, common.DBUS, common.REGISTRY
EDITABLE, ENABLED, FOCUSED = common.EDITABLE, common.ENABLED, common.FOCUSED
digest, connect, call, props = common.digest, common.connect, common.call, common.props
children, states, tree, wait, rpc = common.children, common.states, common.tree, common.wait, common.rpc
FIRST_CAMPAIGN = "Synthetic note image spotlight"

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("native", type=Path)
    parser.add_argument("evidence", type=Path)
    args = parser.parse_args()
    native = args.native.absolute()
    host = native.with_name("campaign")
    assert native.name == "campaign-native" and native.is_file() and host.is_file()
    assert not native.is_symlink() and not host.is_symlink(), "Pass actual sibling executable files"
    assert os.access(native,os.X_OK) and os.access(host,os.X_OK)
    out = args.evidence.absolute()
    out.mkdir(parents=True, exist_ok=False)
    hashes = {str(p):digest(p) for p in (native,host)}
    package = out/"synthetic.campaign"
    processes, logs = [], []
    report = dict(candidate=hashes, script=digest(Path(__file__)), helper=digest(Path(common.__file__)), launches=[], scope="private X11, no host proxy; not physical display certification")
    # Tool paths belong to verifier only; no inherited app debug or workload flags.
    env = {k:v for k,v in os.environ.items() if not k.startswith("CAMPAIGN_")}
    for key in ("DISPLAY","WAYLAND_DISPLAY","WAYLAND_SOCKET","XAUTHORITY","AT_SPI_BUS_ADDRESS",
                "DBUS_SESSION_BUS_ADDRESS","DBUS_STARTER_ADDRESS","DBUS_STARTER_BUS_TYPE",
                "DESKTOP_STARTUP_ID","XDG_ACTIVATION_TOKEN"):
        env.pop(key,None)
    xvfb = os.environ.get("CAMPAIGN_XVFB","Xvfb")
    xdotool = os.environ.get("CAMPAIGN_XDOTOOL","xdotool")
    wm = os.environ.get("CAMPAIGN_X11_WM","xfwm4")
    def log(label):
        stream = (out/label).open("w")
        logs.append(stream)
        return stream
    def launch(argv, **kw):
        p = subprocess.Popen(argv, env=env, **kw)
        processes.append(p)
        return p
    def run(*argv, required=True):
        return subprocess.run([str(x) for x in argv],env=env,text=True,capture_output=True,check=required,timeout=20).stdout.strip()
    def xdo(*argv, required=True):
        return run(xdotool,*argv,required=required)
    def window(title):
        found = xdo("search","--onlyvisible","--name",f"^{title}$",required=False).splitlines()
        if not found:return None
        assert len(found) == 1, (title,found)
        return found[0]
    def capture(wid,label):
        path = out/(label+".png")
        run("import","-window",wid,path)
        return path
    def store(label,data):
        (out/(label+".json")).write_text(json.dumps(data,indent=2,ensure_ascii=False)+"\n")
    def firstline(p):
        assert select.select([p.stdout],[],[],15)[0], p.args
        value = p.stdout.readline().strip()
        assert value, p.args
        return value

    with tempfile.TemporaryDirectory(prefix="campaign-candidate-x11-") as private:
        private = Path(private)
        for name in ("runtime","cache","config","data","state","home","caller"):
            (private/name).mkdir(mode=0o700)
        env.update(XDG_RUNTIME_DIR=str(private/"runtime"), XDG_CACHE_HOME=str(private/"cache"),
                   XDG_CONFIG_HOME=str(private/"config"), XDG_DATA_HOME=str(private/"data"),
                   XDG_STATE_HOME=str(private/"state"), HOME=str(private/"home"),
                   GSETTINGS_BACKEND="memory", NO_AT_BRIDGE="0")
        try:
            display = launch([xvfb,"-displayfd","1","-screen","0","3200x2300x24","-nolisten","tcp","-ac"],
                             stdout=subprocess.PIPE,stderr=log("xvfb.log"),text=True)
            number = firstline(display)
            assert number.isdigit()
            env["DISPLAY"] = ":"+number
            bus = launch(["dbus-daemon","--session","--nofork","--print-address=1"],
                         stdout=subprocess.PIPE,stderr=log("dbus.log"),text=True)
            env["DBUS_SESSION_BUS_ADDRESS"] = firstline(bus)
            session = connect(env["DBUS_SESSION_BUS_ADDRESS"])
            bus_ref = ("org.a11y.Bus","/org/a11y/bus")
            call(session,bus_ref,PROPERTIES,"Set",GLib.Variant("(ssv)",("org.a11y.Status","IsEnabled",GLib.Variant("b",True))))
            env["AT_SPI_BUS_ADDRESS"] = call(session,bus_ref,"org.a11y.Bus","GetAddress")[0]
            access = connect(env["AT_SPI_BUS_ADDRESS"])
            children(access,REGISTRY)
            launch([wm,"--compositor=off","--replace"],stdout=log("wm.log"),stderr=subprocess.STDOUT)
            wait(lambda:"# 0x" in run("xprop","-root","_NET_SUPPORTING_WM_CHECK",required=False),"private window manager")

            def start(label, reopen=False):
                argv = [str(native)] + ([str(package)] if reopen else [])
                p = launch(argv,cwd=private/"caller",stdout=log(label+".log"),stderr=subprocess.STDOUT)
                assert os.path.samefile(f"/proc/{p.pid}/exe",native)
                report["launches"].append(dict(label=label,argv=argv,pid=p.pid,cwd=str(private/"caller")))
                wid = wait(lambda:window("Campaign Manager"),"GM window")
                xdo("windowsize",wid,1900,2100)
                xdo("windowmove",wid,10,10)
                xdo("windowactivate","--sync",wid)
                def registered():
                    for ref in children(access,REGISTRY):
                        pid = call(access,(DBUS,"/org/freedesktop/DBus"),DBUS,"GetConnectionUnixProcessID",GLib.Variant("(s)",(ref[0],)))[0]
                        if pid == p.pid:return ref
                app = wait(registered,"exact native AT-SPI application")
                def native_ref(title):
                    matches = [c for c in children(access,app) if props(access,c).get("Name")==title]
                    assert len(matches)<=1
                    return matches[0] if matches else None
                gm = wait(lambda:native_ref("Campaign Manager"),"GM accessibility tree")
                def sibling():
                    # The worker thread creates the child, and procfs task
                    # children is optional in Linux kernels. Query direct
                    # children by parent PID, then verify procfs identity.
                    child_pids = run("ps","-o","pid=","--ppid",p.pid,required=False).split()
                    for pid in child_pids:
                        try:
                            if os.path.samefile(f"/proc/{pid}/exe",host):
                                argv = Path(f"/proc/{pid}/cmdline").read_bytes().rstrip(b"\0").split(b"\0")
                                assert argv == [os.fsencode(host),b"serve"],argv
                                status = Path(f"/proc/{pid}/status").read_text().splitlines()
                                assert f"PPid:\t{p.pid}" in status,status
                                return dict(pid=int(pid),argv=[os.fsdecode(x) for x in argv])
                        except FileNotFoundError:pass
                    return None
                report["launches"][-1]["sibling"] = wait(sibling,"actual sibling host child")
                return p,wid,gm,native_ref

            def rows(full=False):
                return tree(access,gm,full)
            def keyed(key):
                matches = [r for r in rows() if r["id"]==key]
                assert len(matches)<=1,(key,matches)
                return tuple(matches[0]["ref"]) if matches else None
            def enabled(key):
                return (ref:=keyed(key)) and ENABLED in states(access,ref)
            def value(key):
                ref = keyed(key)
                return props(access,ref).get("Name") if ref else None
            def text_present(text):
                return any(r["name"]==text for r in rows())
            def click(key):
                # Two enabled observations, then exactly one action. Never retry the action.
                ref = wait(lambda:keyed(key) if enabled(key) else None,key+" enabled")
                time.sleep(.18)
                ref = wait(lambda:keyed(key) if enabled(key) else None,key+" admitted")
                actions = [call(access,ref,ACTION,"GetName",GLib.Variant("(i)",(i,)))[0]
                           for i in range(props(access,ref,ACTION)["NActions"])]
                assert "click" in actions,(key,actions)
                assert call(access,ref,ACTION,"DoAction",GLib.Variant("(i)",(actions.index("click"),)))[0],key
            def replace(key,text):
                ref = wait(lambda:keyed(key) if enabled(key) else None,key)
                assert EDITABLE in states(access,ref)
                assert call(access,ref,COMPONENT,"GrabFocus")[0]
                wait(lambda:FOCUSED in states(access,keyed(key)),key+" focused")
                xdo("key","ctrl+a")
                time.sleep(.15)
                xdo("type","--clearmodifiers",text)
                wait(lambda:call(access,keyed(key),TEXT,"GetText",GLib.Variant("(ii)",(0,-1)))[0]==text,key+" exact input")
            def read_mode():
                return enabled("npc-edit") and not keyed("description-field")
            COLOR=(205,27,183)
            BORDER=(31,181,237)
            def image_count(path):
                with Image.open(path) as image:
                    bands=image.convert("RGB").split()
                    masks=[band.point([255 if abs(v-t)<=8 else 0 for v in range(256)]) for band,t in zip(bands,COLOR)]
                    return ImageChops.multiply(ImageChops.multiply(masks[0],masks[1]),masks[2]).histogram()[255]
            def measure(wid,label,present):
                def ready():
                    path=capture(wid,"sample")
                    count=image_count(path)
                    return (count,) if (count>500 if present else count<60) else None
                count=wait(ready,label)
                path=capture(wid,label)
                if present:
                    with Image.open(path) as image:
                        bands=image.convert("RGB").split()
                        masks=[band.point([255 if abs(v-t)<=12 else 0 for v in range(256)]) for band,t in zip(bands,BORDER)]
                        box=ImageChops.multiply(ImageChops.multiply(masks[0],masks[1]),masks[2]).getbbox()
                        assert box is not None, label
                        x0,y0,x1,y1=box
                        assert x0>2 and y0>2 and x1<image.width-2 and y1<image.height-2, (label,box,image.size)
                        assert abs((x1-x0)/(y1-y0)-120/90)<.08,(label,box)
                        report.setdefault("imageBounds",{})[label]=box
                report.setdefault("measurements",{})[label]=count[0]
            def same(a,b):
                assert ImageChops.difference(Image.open(out/(a+".png")).convert("RGB"),Image.open(out/(b+".png")).convert("RGB")).getbbox() is None
            def seed():
                with subprocess.Popen([host,"serve"],env=env,stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True) as proc:
                    rev=serial=0
                    def call_host(method,params):
                        nonlocal rev,serial
                        serial+=1
                        proc.stdin.write(json.dumps(dict(jsonrpc="2.0",id=serial,method=method,params=params))+"\n");proc.stdin.flush()
                        result=json.loads(proc.stdout.readline());assert "result" in result,result
                        value=result["result"]
                        if isinstance(value,dict):rev=value.get("revision",rev)
                        return value
                    def edit(method,**params):return call_host(method,dict(expectedRevision=rev,**params))
                    c=edit("campaign.new",name=FIRST_CAMPAIGN)["campaign"]
                    npc=edit("npc.create",name="PRIVATE NOTE OWNER")["npc"]
                    raw=io.BytesIO();raster=Image.new("RGB",(120,90),BORDER);raster.paste(COLOR,(8,8,112,82));raster.save(raw,format="PNG")
                    image=call_host("asset.prepareImage",dict(base64=base64.b64encode(raw.getvalue()).decode()))["dataUrl"]
                    notes=[{"type":"p","children":[{"text":"PRIVATE NOTE CONTENT"}]},
                           {"type":"img","url":image,"alt":"PRIVATE ALT","caption":[{"text":"PRIVATE CAPTION"}],"children":[{"text":""}]}]
                    npc=edit("npc.update",npcId=npc["id"],notes=notes)["npc"]
                    edit("campaign.save",path=str(package))
                    ws=call_host("workspace.status",{})
                    call_host("workspace.apply",dict(campaignId=c["id"],expectedWorkspaceRevision=ws["workspaceRevision"],action=dict(kind="open",destination=dict(kind="record",recordKind="npc",recordId=npc["id"]))))
                    before=call_host("campaign.inspect",{})["campaign"]
                    proc.stdin.close();assert proc.wait(timeout=8)==0
                    return npc,before
            def close(p,wid):
                xdo("windowactivate","--sync",wid)
                xdo("key","alt+F4")
                assert p.wait(timeout=30)==0,"normal native exit"
                wait(lambda:not window("Campaign Manager"),"GM window closed")
                child = report["launches"][-1]["sibling"]["pid"]
                def child_gone():
                    try:return not os.path.samefile(f"/proc/{child}/exe",host)
                    except FileNotFoundError:return True
                wait(child_gone,"sibling host exited")

            npc,before=seed()
            p,gm_wid,gm,native_ref=start("open",True)
            click("open-campaign");wait(read_mode,"NPC read-only notes")
            click("stage-blank");click("play")
            player=wait(lambda:window("Player preview"),"player window")
            xdo("windowmove",player,2000,30);xdo("windowactivate","--sync",gm_wid)
            return_gm_after_play(access,gm)
            click("pause")
            measure(player,"held-blank-before",False)
            click("note-spotlight-toggle")
            click("note-spotlight-select-0")
            wait(lambda:enabled("note-spotlight-confirm") and keyed("note-spotlight-review-raster"),"exact reviewed raster")
            capture(gm_wid,"explicit-review")
            measure(player,"held-before-confirm",False);same("held-blank-before","held-before-confirm")
            click("note-spotlight-confirm")
            wait(lambda:enabled("note-spotlight-clear"),"confirmed Next-only image")
            capture(gm_wid,"confirmed-next")
            measure(player,"held-after-confirm",False);same("held-blank-before","held-after-confirm")
            click("resume")
            measure(player,"player-image",True)
            click("pause")
            measure(player,"held-image-before-clear",True)
            click("note-spotlight-clear")
            wait(lambda:not keyed("note-spotlight-clear"),"Next cleared")
            capture(gm_wid,"cleared-next")
            measure(player,"held-image-after-clear",True);same("held-image-before-clear","held-image-after-clear")
            assert value("dirty-indicator")=="NATIVE RUNE"
            click("stop");wait(lambda:not window("Player preview"),"player stopped")
            close(p,gm_wid)
            opened,status,live=rpc(host,env,[("campaign.open",dict(path=str(package),expectedRevision=0)),("presentation.status",{}),("presentation.live",{})])
            assert opened["campaign"]==before
            assert live is None and status["checkpointPaused"]
            assert status["live"]["spotlight"]=={"kind":"image","imageUrl":npc["notes"][1]["url"],"width":120,"height":90}
            assert "PRIVATE" not in json.dumps(status["live"]) and "spotlight" not in status["next"]
            store("stopped-checkpoint",dict(campaign=opened,status=status,live=live))
            p,gm_wid,gm,native_ref=start("reopen",True)
            click("open-campaign");wait(read_mode,"fresh notes")
            assert not window("Player preview")
            click("play")
            player=wait(lambda:window("Player preview"),"restored player window")
            xdo("windowmove",player,2000,30);xdo("windowactivate","--sync",gm_wid)
            wait_mode(access,gm,"presenter")
            measure(player,"restored-held-image",True)
            click("resume")
            measure(player,"resume-cleared",False)
            click("stop");wait(lambda:not window("Player preview"),"clean player stopped")
            wait_mode(access,gm,"gm")
            close(p,gm_wid)
            final,checkpoint=rpc(host,env,[("campaign.open",dict(path=str(package),expectedRevision=0)),("presentation.status",{})])
            assert final["campaign"]==before and "spotlight" not in checkpoint["live"] and "spotlight" not in checkpoint["next"]
            store("fresh-final",dict(campaign=final,status=checkpoint))
            report["passed"] = True
        except Exception as error:
            report["passed"] = False
            report["error"] = repr(error)
            try:
                if wid := window("Campaign Manager"):capture(wid,"failed-gm")
                store("failed-tree",rows(True))
            except Exception:pass
            raise
        finally:
            for p in reversed(processes):
                if p.poll() is None:p.terminate()
            for p in reversed(processes):
                try:p.wait(timeout=8)
                except subprocess.TimeoutExpired:p.kill();p.wait()
            for stream in logs:stream.close()
            report["candidateAfter"] = {str(p):digest(p) for p in (native,host)}
            report["images"] = {p.name:digest(p) for p in sorted(out.glob("*.png"))}
            store("report",report)
            assert report["candidateAfter"]==hashes
    print("PASS: explicit saved note image review, paused Next/held Live, Clear and frozen restart")


if __name__ == "__main__":
    main()
