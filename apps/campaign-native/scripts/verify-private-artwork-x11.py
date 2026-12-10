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
            focal_timeline=[]
            def focal_up_once(previous, target, physical_candidate=False):
                prior_crop=("Default" if previous==50 else
                            f"50% horizontal, {previous}% vertical")
                next_crop=f"50% horizontal, {target}% vertical"
                expected=(f"GM-only crop • {prior_crop} · "
                          "Apply page to preview; does not affect players.")
                next_label=(f"GM-only crop • {next_crop} · "
                            "Apply page to preview; does not affect players.")
                def banner_panel_rows():
                    panels=[r for r in rows() if r["id"]=="npc-focal-NpcBanner"]
                    assert len(panels)==1,("unique NPC banner crop panel",panels)
                    # Query the exact current panel subtree so the Portrait's
                    # identical Default label cannot satisfy this receipt.
                    return tree(access,tuple(panels[0]["ref"]),True)
                def observe(label):
                    current=banner_panel_rows()
                    whole=rows(True)
                    labels=[r for r in current if r["name"]==expected]
                    matches=[r for r in current if r["id"]=="npc-focal-NpcBanner-up"]
                    assert len(labels)==1,(label,"expected focal label",labels)
                    assert len(matches)==1,(label,"unique focal-up control",matches)
                    button=matches[0]
                    assert button["name"]=="Up" and ENABLED in button["states"] and ACTION in button["interfaces"],(label,button)
                    status=[r["name"] for r in whole if r["id"]=="status"]
                    assert len(status)==1,(label,"status",status)
                    return {"phase":label,"atMonotonic":time.monotonic(),"expected":expected,
                            "control":button,"status":status[0]}
                before=observe(f"{previous}-before")
                click_type="atspi-single-dispatch"
                physical={"eligible":False,"reason":"not selected for physical diagnostic"}
                physical_ready=False
                entry={"previous":previous,"target":target,"clickType":click_type,
                       "dispatchResult":None,"before":before,"physical":physical,"postObservations":[]}
                focal_timeline.append(entry)
                store("focal-up-timeline",{"events":focal_timeline})
                if physical_candidate:
                    # Only use physical X input if the exact control lies wholly
                    # inside the focused GM window and no player window overlaps.
                    try:
                        gm_geometry=dict((k,int(v)) for k,v in
                            (item.split("=",1) for item in xdo("getwindowgeometry","--shell",gm_wid).splitlines()
                             if "=" in item))
                        extents=call(access,tuple(before["control"]["ref"]),COMPONENT,"GetExtents",GLib.Variant("(u)",(0,)))[0]
                        ex,ey,ew,eh=map(int,extents)
                        display_width,display_height=map(int,xdo("getdisplaygeometry").split())
                        player=window("Player preview")
                        overlap=False
                        if player:
                            pg=dict((k,int(v)) for k,v in
                                (item.split("=",1) for item in xdo("getwindowgeometry","--shell",player).splitlines()
                                 if "=" in item))
                            overlap=(ex < pg.get("X",0)+pg.get("WIDTH",0) and ex+ew > pg.get("X",0)
                                     and ey < pg.get("Y",0)+pg.get("HEIGHT",0) and ey+eh > pg.get("Y",0))
                        inside=(ew>0 and eh>0 and ex>=gm_geometry["X"] and ey>=gm_geometry["Y"]
                                and ex+ew<=gm_geometry["X"]+gm_geometry["WIDTH"]
                                and ey+eh<=gm_geometry["Y"]+gm_geometry["HEIGHT"]
                                and ex>=0 and ey>=0 and ex+ew<=display_width and ey+eh<=display_height)
                        physical.update(extents=[ex,ey,ew,eh],gmGeometry=gm_geometry,
                                        display=[display_width,display_height],playerWindow=player,
                                        overlapsPlayer=overlap,fullyVisibleInsideGm=inside)
                        if inside and not overlap:
                            xdo("windowactivate","--sync",gm_wid)
                            focus=xdo("getwindowfocus")
                            physical["focusedWindow"]=focus
                            if int(focus,0)==int(gm_wid,0):
                                # Re-read after focus; require same live ref and
                                # exact previous label before pointer placement.
                                fresh=observe("physical-current-pre-dispatch")
                                assert fresh["control"]["ref"]==before["control"]["ref"],(before,fresh)
                                x, y=ex+ew//2, ey+eh//2
                                xdo("mousemove","--sync",str(x),str(y))
                                pointer=dict((k,int(v)) for k,v in
                                    (item.split("=",1) for item in xdo("getmouselocation","--shell").splitlines()
                                     if "=" in item))
                                physical["pointer"]=pointer
                                assert pointer.get("X")==x and pointer.get("Y")==y
                                assert ex<=x<ex+ew and ey<=y<ey+eh
                                positioned=observe("physical-positioned-pre-dispatch")
                                assert positioned["control"]["ref"]==before["control"]["ref"]
                                focus_now=xdo("getwindowfocus")
                                physical["focusedWindowImmediatelyBeforeDispatch"]=focus_now
                                assert int(focus_now,0)==int(gm_wid,0)
                                physical_ready=True
                            else:
                                physical["reason"]="GM window did not retain X input focus"
                        else:
                            physical["reason"]="control not wholly visible in GM or overlaps Player"
                    except (GLib.Error,OSError,KeyError,ValueError) as error:
                        physical["reason"]="physical guard failed: "+str(error)
                        click_type="atspi-single-dispatch"
                if physical_ready:
                    # This is intentionally outside the fallback-catching
                    # preflight block: an uncertain physical dispatch must
                    # never trigger an AT-SPI replay.
                    xdo("click","1")
                    physical["eligible"]=True
                    physical["dispatched"]=True
                    click_type="single-physical-x-click"
                    dispatch_ok=True
                else:
                    dispatch_ok=dispatch_focal_up_once(before["control"]["ref"])
                entry["clickType"]=click_type
                entry["dispatchResult"]=dispatch_ok
                store("focal-up-timeline",{"events":focal_timeline})
                deadline=time.monotonic()+4
                while time.monotonic()<deadline:
                    try:
                        current=observe("post-dispatch")
                    except AssertionError as error:
                        # The expected prior label disappears only if the
                        # interface advances or remounts; record the mismatch
                        # without dispatching again.
                        current={"phase":"post-dispatch-observation","atMonotonic":time.monotonic(),"error":str(error),
                                 "visibleFocalLabels":[r["name"] for r in banner_panel_rows()
                                    if r["name"].startswith("GM-only crop • ")]}
                        entry.setdefault("postObservations",[]).append(current)
                        if next_label in current["visibleFocalLabels"]:
                            break
                        time.sleep(.12)
                        continue
                    entry.setdefault("postObservations",[]).append(current)
                    time.sleep(.12)
                store("focal-up-timeline",{"events":focal_timeline})
                wait(lambda:next_label if any(r["name"]==next_label for r in banner_panel_rows()) else None,
                     f"single NPC banner focal-up receipt at {target}%")
            def dispatch_focal_up_once(expected_ref):
                # Current exact control/readiness is checked before a single
                # dispatch. A false result is recorded; it is never replayed.
                ref=keyed("npc-focal-NpcBanner-up")
                assert ref==tuple(expected_ref),("focal-up ref changed",expected_ref,ref)
                assert props(access,ref).get("Name")=="Up"
                assert ENABLED in states(access,ref)
                interfaces=call(access,ref,A,"GetInterfaces")[0]
                assert ACTION in interfaces,(ref,interfaces)
                count=props(access,ref,ACTION)["NActions"]
                names=[call(access,ref,ACTION,"GetName",GLib.Variant("(i)",(i,)))[0]
                       for i in range(count)]
                assert names.count("click")==1,(ref,names)
                return bool(call(access,ref,ACTION,"DoAction",GLib.Variant("(i)",(names.index("click"),)))[0])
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
                    result=call(access,ref,ACTION,"DoAction",GLib.Variant("(i)",(actions.index("click"),)))[0]
                    assert result,key
                    return bool(result)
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
            def artwork_observation(label):
                # One coherent fresh tree walk per observation; retain only
                # exact artwork controls, current status, and footer witness.
                snapshot=tree(access,gm,True)
                def unique(key):
                    found=[r for r in snapshot if r["id"]==key]
                    assert len(found)<=1,(label,key,found)
                    return found[0] if found else None
                keys=("record-artwork-path","record-artwork-prepare","record-artwork-cancel-prepare",
                      "record-artwork-apply","record-artwork-artwork",
                      "cancel-pending-artwork","no-artwork-preparation","status")
                return {"label":label,"atMonotonic":time.monotonic(),
                    "controls":{key:unique(key) for key in keys},
                    "slotLabels":[r for r in snapshot if r["name"]=="Faction banner (GM only)"],
                    "artworkStatus":[r["name"] for r in snapshot if r["name"] in
                        ("No accepted artwork","Preparing artwork…") or r["name"].startswith("Prepared replacement · ")]}
            def prepare_banner_once(path):
                before=artwork_observation("before-dispatch")
                b=before["controls"]
                assert b["record-artwork-path"] and b["record-artwork-path"].get("text")==str(path),b
                assert len(before["slotLabels"])==1,before["slotLabels"]
                button=b["record-artwork-prepare"]
                assert button and button["name"]=="Prepare image" and ENABLED in button["states"] and ACTION in button["interfaces"],button
                # Immediately reacquire and verify the same enabled control and
                # exact path/slot before the existing no-replay click helper.
                current=artwork_observation("current-before-dispatch")
                c=current["controls"]
                assert c["record-artwork-path"] and c["record-artwork-path"].get("text")==str(path),c
                assert len(current["slotLabels"])==1
                now=c["record-artwork-prepare"]
                assert now and now["ref"]==button["ref"] and now["name"]=="Prepare image" and ENABLED in now["states"] and ACTION in now["interfaces"],now
                store("private-artwork-prepare-observations",{"observations":[before,current],"dispatch":"not yet dispatched"})
                click("record-artwork-prepare")
                observations=[before,current,artwork_observation("after-dispatch")]
                deadline=time.monotonic()+30
                while time.monotonic()<deadline:
                    # Poll at a bounded rate; collect error/completion witness
                    # even if the pending state is too brief to observe.
                    time.sleep(.25)
                    observations.append(artwork_observation("after-dispatch-poll"))
                    cur=observations[-1]["controls"]
                    art_status=observations[-1]["artworkStatus"]
                    if any(s=="No accepted artwork" or s.startswith("Prepared replacement · ") for s in art_status):
                        # Continue briefly after completion for stable status.
                        if len(observations)>3 and observations[-2]["artworkStatus"]==art_status:
                            break
                store("private-artwork-prepare-observations",{"observations":observations,"dispatch":"one click dispatched; no replay"})
                return observations[-1]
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
            focal_up_once(50,40)
            click("discard")
            wait(read_mode,"cancel crop draft")
            measure(gm_wid,"npc-cancel",["center","portrait"],["edge","private","guild"])
            click("npc-edit")
            for expected_y in (40,30,20,10,0):
                focal_up_once(expected_y+10,expected_y,physical_candidate=(expected_y==20))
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
            prepare_banner_once(image_path)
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
