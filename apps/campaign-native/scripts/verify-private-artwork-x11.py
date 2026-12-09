#!/usr/bin/python3
"""Actual v28 private faction banner and GM-only NPC focal crop; no host proxy.

Pass exact sibling campaign-native path and new evidence directory.
Works with default-off optimized release and normal development binary.
"""
from importlib.util import spec_from_file_location, module_from_spec
from pathlib import Path
spec = spec_from_file_location("sibling_proof", Path(__file__).with_name("verify-optimized-candidate-x11.py"))
common = module_from_spec(spec)
spec.loader.exec_module(common)
from gi.repository import Gio, GLib
from presenter_mode_proof import return_gm_after_play
import argparse, base64, io, json, os, select, subprocess, tempfile, time
from PIL import Image, ImageChops

A, ACTION, COMPONENT, TEXT = common.A, common.ACTION, common.COMPONENT, common.TEXT
PROPERTIES, DBUS, REGISTRY = common.PROPERTIES, common.DBUS, common.REGISTRY
EDITABLE, ENABLED, FOCUSED = common.EDITABLE, common.ENABLED, common.FOCUSED
digest, connect, call, props = common.digest, common.connect, common.call, common.props
children, states, tree, wait, rpc = common.children, common.states, common.tree, common.wait, common.rpc
FIRST_CAMPAIGN = "Synthetic private artwork"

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
            def wait_focal_y(percent, description):
                expected=(f"GM-only crop • 50% horizontal, {percent}% vertical · "
                          "Apply page to preview; does not affect players.")
                wait(lambda:expected if any(r["name"]==expected for r in rows()) else None,
                     description)
            def click(key):
                # Two enabled observations, then exactly one action. A Rune
                # remount can invalidate an AT-SPI ref between the final
                # Enabled read and Action introspection. Retry only those
                # read-only admissions; never retry DoAction.
                ref = wait(lambda:keyed(key) if enabled(key) else None,key+" enabled")
                time.sleep(.18)
                deadline = time.monotonic()+5
                while time.monotonic()<deadline:
                    try:
                        ref = keyed(key)
                        if not ref or ENABLED not in states(access,ref):
                            time.sleep(.06); continue
                        interfaces = call(access,ref,A,"GetInterfaces")[0]
                        if ACTION not in interfaces:
                            time.sleep(.06); continue
                        count = props(access,ref,ACTION)["NActions"]
                        actions = [call(access,ref,ACTION,"GetName",GLib.Variant("(i)",(i,)))[0]
                                   for i in range(count)]
                    except GLib.Error as error:
                        # The stale ref is a pre-dispatch observation failure.
                        # Reacquire on the next iteration; propagate unrelated
                        # AT-SPI errors without any action dispatch.
                        if "UnknownInterface" not in str(error) and "UnknownObject" not in str(error):
                            raise
                        time.sleep(.06); continue
                    if actions.count("click") != 1:
                        raise AssertionError((key,actions))
                    # This is the only mutating call in the loop; any error
                    # propagates and can never cause an automatic replay.
                    assert call(access,ref,ACTION,"DoAction",GLib.Variant("(i)",(actions.index("click"),)))[0],key
                    return
                raise AssertionError(key+" did not retain an enabled Action interface before one dispatch")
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
            COLORS={"center":(205,27,183),"edge":(233,211,19),"portrait":(31,181,237),
                    "guild":(236,91,123),"private":(19,214,142)}
            def color_count(path,color):
                with Image.open(path) as image:
                    bands=image.convert("RGB").split()
                    masks=[band.point([255 if abs(v-t)<=8 else 0 for v in range(256)]) for band,t in zip(bands,color)]
                    return ImageChops.multiply(ImageChops.multiply(masks[0],masks[1]),masks[2]).histogram()[255]
            def measure(wid,label,present,absent):
                def ready():
                    path=capture(wid,"sample")
                    counts={key:color_count(path,color) for key,color in COLORS.items()}
                    return counts if all(counts[k]>500 for k in present) and all(counts[k]<80 for k in absent) else None
                counts=wait(ready,label)
                capture(wid,label)
                report.setdefault("measurements",{})[label]=counts
            def seed():
                with subprocess.Popen([host,"serve"],env=env,stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True) as proc:
                    rev=serial=0
                    def call_host(method,params):
                        nonlocal rev,serial
                        serial+=1
                        proc.stdin.write(json.dumps(dict(jsonrpc="2.0",id=serial,method=method,params=params))+"\n");proc.stdin.flush()
                        result=json.loads(proc.stdout.readline())
                        assert "result" in result,result
                        value=result["result"]
                        if isinstance(value,dict):rev=value.get("revision",rev)
                        return value
                    def edit(method,**params):
                        return call_host(method,dict(expectedRevision=rev,**params))
                    def art(color,edges=False):
                        raster=Image.new("RGB",(120,120),COLORS[color])
                        if edges:
                            raster.paste(COLORS["edge"],(0,0,120,45));raster.paste(COLORS["edge"],(0,75,120,120))
                        raw=io.BytesIO();raster.save(raw,format="PNG")
                        return dict(type="img",url=call_host("asset.prepareImage",dict(base64=base64.b64encode(raw.getvalue()).decode()))["dataUrl"])
                    campaign=edit("campaign.new",name=FIRST_CAMPAIGN)["campaign"]
                    npc=edit("npc.create",name="Synthetic guide")["npc"]
                    p=npc["presentation"]
                    p["banner"]=art("center",True);p["portrait"]=art("portrait")
                    npc=edit("npc.update",npcId=npc["id"],presentation=p)["npc"]
                    faction=edit("faction.create",name="Synthetic guild")["faction"]
                    faction["image"]=art("guild")
                    faction=edit("faction.update",faction=faction)["faction"]
                    edit("campaign.save",path=str(package))
                    ws=call_host("workspace.status",{})
                    tabs={}
                    for key,record in (("faction",faction),("npc",npc)):
                        ws=call_host("workspace.apply",dict(campaignId=campaign["id"],expectedWorkspaceRevision=ws["workspaceRevision"],action=dict(kind="open",destination=dict(kind="record",recordKind=key,recordId=record["id"]))))
                        tabs[key]=ws["state"]["working"]["tree"]["activeTab"]
                    proc.stdin.close();assert proc.wait(timeout=8)==0
                    return npc,faction,tabs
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

            npc,faction,tabs=seed()
            image_path=out/"private-faction-banner.png"
            Image.new("RGB",(150,70),COLORS["private"]).save(image_path)
            p,gm_wid,gm,native_ref=start("open",True)
            click("open-campaign")
            wait(read_mode,"NPC read-only dossier")
            measure(gm_wid,"npc-center-default",["center","portrait"],["edge","private","guild"])
            click("npc-edit")
            click("npc-focal-NpcBanner-up")
            wait_focal_y(40,"one explicit focal-up step before discard")
            click("discard")
            wait(read_mode,"cancel crop draft")
            measure(gm_wid,"npc-cancel",["center","portrait"],["edge","private","guild"])
            click("npc-edit")
            for expected_y in (40,30,20,10,0):
                click("npc-focal-NpcBanner-up")
                wait_focal_y(expected_y,f"single focal-up receipt at {expected_y}%")
            capture(gm_wid,"npc-local-crop-draft")
            click("apply")
            wait(read_mode,"accepted crop")
            measure(gm_wid,"npc-top-crop",["edge","portrait"],["center","private","guild"])
            assert value("dirty-indicator")=="UNSAVED CHANGES"
            click("save-campaign")
            wait(lambda:value("dirty-indicator")=="NATIVE RUNE","explicit crop Save")
            click("t-tab-"+str(tabs["faction"]))
            wait(lambda:enabled("dossier-edit"),"faction read")
            measure(gm_wid,"faction-before",["guild"],["private","center","edge","portrait"])
            click("stage-faction");click("play")
            player=wait(lambda:window("Player preview"),"player window")
            xdo("windowmove",player,2000,30);xdo("windowactivate","--sync",gm_wid)
            return_gm_after_play(access,gm)
            click("pause")
            measure(player,"faction-held-before",["guild"],["private","center","edge","portrait"])
            click("dossier-edit")
            click("artwork-slot-FactionBanner")
            replace("record-artwork-path",str(image_path))
            click("record-artwork-prepare")
            wait(lambda:enabled("record-artwork-apply"),"prepared private banner")
            click("record-artwork-apply")
            wait(lambda:enabled("dossier-apply"),"staged banner in dossier")
            capture(gm_wid,"faction-banner-draft")
            click("dossier-apply")
            wait(lambda:enabled("dossier-edit"),"accepted private faction banner")
            measure(gm_wid,"faction-banner-applied",["guild","private"],["center","edge","portrait"])
            click("save-campaign")
            wait(lambda:value("dirty-indicator")=="NATIVE RUNE","private faction banner Save")
            measure(player,"faction-held-after",["guild"],["private","center","edge","portrait"])
            assert digest(out/"faction-held-before.png")==digest(out/"faction-held-after.png") or ImageChops.difference(Image.open(out/"faction-held-before.png").convert("RGB"),Image.open(out/"faction-held-after.png").convert("RGB")).getbbox() is None
            click("stop")
            wait(lambda:not window("Player preview"),"player stopped")
            close(p,gm_wid)
            opened,npc_public,faction_public=rpc(host,env,[("campaign.open",dict(path=str(package),expectedRevision=0)),("presentation.npc",dict(npcId=npc["id"])),("presentation.faction",dict(factionId=faction["id"]))])
            accepted=opened["campaign"]
            assert accepted["npcs"][0]["presentation"]["gmBannerFocal"]=={"x":0.5,"y":0.0}
            assert accepted["npcs"][0]["presentation"]["banner"]==npc["presentation"]["banner"]
            assert npc_public["portraitUrl"]==npc["presentation"]["portrait"]["url"]
            assert faction_public["imageUrl"]==faction["image"]["url"]
            assert accepted["factions"][0]["gmBanner"]["url"]!=faction_public["imageUrl"]
            assert "gmBanner" not in faction_public and "gmBannerFocal" not in npc_public
            store("fresh-readback",dict(campaign=opened,npc_public=npc_public,faction_public=faction_public))
            p,gm_wid,gm,native_ref=start("reopen",True)
            click("open-campaign")
            wait(lambda:enabled("dossier-edit"),"fresh faction read")
            measure(gm_wid,"faction-fresh",["guild","private"],["center","edge","portrait"])
            click("t-tab-"+str(tabs["npc"]))
            wait(read_mode,"fresh NPC read")
            measure(gm_wid,"npc-fresh",["edge","portrait"],["center","private","guild"])
            close(p,gm_wid)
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
    print("PASS: persisted private faction banner and GM-only focal crop, actual rendering and player isolation")


if __name__ == "__main__":
    main()
