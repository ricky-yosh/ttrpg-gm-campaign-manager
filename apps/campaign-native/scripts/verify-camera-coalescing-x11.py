#!/usr/bin/env python3
"""Actual synthetic GM wheel/middle-pan coalescing and sticky local Stop.

Runs the owned real CLI through a pass-through proxy with delayed exact
workspace camera receipts and one known unchanged validation rejection.
Uses an isolated Xvfb desktop and a fresh synthetic map package only.
"""
import importlib.util
import json
import math
import os
from pathlib import Path
import select
import subprocess
import sys
import time

SCRIPT = Path(__file__).resolve()
APP = SCRIPT.parent.parent
ROOT = APP.parent.parent
SPEC = importlib.util.spec_from_file_location("deadline_verifier", SCRIPT.with_name("verify-long-deadline-x11.py"))
HELPERS = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(HELPERS)
DELAY = 4.5
GM_BOUNDS = (20, 20, 1520, 1280)
CANVAS = (282, 695, 1480, 965)  # relative to GM capture
CENTER = (881, 830)
PLAY, STOP = (1268, 211), (1467, 211)


def proxy():
    child = subprocess.Popen([os.environ["CAMPAIGN_CAMERA_REAL_HOST"], "serve"],
                             stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
    counts = {}
    cameras = 0
    try:
        with Path(os.environ["CAMPAIGN_CAMERA_TRACE"]).open("x", buffering=1) as log:
            def emit(method, phase, occurrence, **changes):
                log.write(json.dumps(dict(method=method, phase=phase, occurrence=occurrence,
                                          monotonic=time.monotonic(), **changes)) + "\n")
            for line in sys.stdin:
                request = json.loads(line)
                method = request["method"]
                counts[method] = counts.get(method, 0) + 1
                occurrence = counts[method]
                action = request.get("params", {}).get("action", {})
                is_camera = method == "workspace.apply" and action.get("kind") == "setPosition" and action["position"].get("camera") is not None
                extra = {}
                if is_camera:
                    cameras += 1
                    extra = {"cameraIndex": cameras, "camera": action["position"]["camera"],
                             "workspaceRevision": request["params"]["expectedWorkspaceRevision"]}
                emit(method, "sent", occurrence, **extra)
                if is_camera and cameras == 3:
                    # Synthetic known rejection before dispatch, no real host
                    # mutation. The actual app must roll back and not retry.
                    response = json.dumps({"jsonrpc":"2.0", "id":request["id"], "error":{
                        "code":-32000, "message":"Synthetic unchanged camera rejection", "data":{"code":"validation"}}}) + "\n"
                    emit(method,"delayed_rejection",occurrence,**extra)
                    time.sleep(2.5)
                else:
                    child.stdin.write(line)
                    child.stdin.flush()
                    response = child.stdout.readline()
                    assert response, "Real fixture host closed before acknowledgement."
                reply = json.loads(response)
                assert reply["id"] == request["id"]
                if is_camera and cameras in (1, 4):
                    assert "result" in reply
                    emit(method,"delayed",occurrence,**extra)
                    time.sleep(DELAY)
                sys.stdout.write(response)
                sys.stdout.flush()
                result = reply.get("result")
                ack = {"ok":"result" in reply, **extra}
                if is_camera and isinstance(result, dict):
                    ack["acceptedRevision"] = result["workspaceRevision"]
                if method == "presentation.stop" and isinstance(result, dict):
                    ack["status"] = result["status"]
                emit(method,"ack",occurrence,**ack)
    except BrokenPipeError:
        pass
    finally:
        child.stdin.close()
        child.stdout.close()
        try:
            child.wait(timeout=5)
        except subprocess.TimeoutExpired:
            child.kill()
            child.wait(timeout=5)


def seed(host, path):
    env = dict(os.environ, CAMPAIGN_HOST=str(host))
    ids = json.loads(subprocess.check_output([sys.executable, SCRIPT.with_name("map-fixture.py"), path], env=env, text=True))
    with HELPERS.Host(host) as cli:
        cli.edit("campaign.open", path=str(path))
        ws = cli.call("workspace.status")
        destination = {"kind":"record", "recordKind":"map", "recordId":ids["map"]}
        cli.call("workspace.apply", campaignId=ws["campaignId"], expectedWorkspaceRevision=ws["workspaceRevision"],
                 action={"kind":"open", "destination":destination})
        status = cli.call("presentation.status")
        staged = cli.call("presentation.stage", campaignId=status["campaignId"],
                          expectedPresentationRevision=status["presentationRevision"], selection={"kind":"map", "mapId":ids["map"]})
        assert staged["status"] == "stopped" and cli.call("presentation.live") is None
        before = cli.call("campaign.inspect")
        return ids, before["campaign"], staged["live"], cli.call("history.status")["history"]


def main():
    from PIL import ImageGrab, ImageChops
    if len(sys.argv) != 2:
        raise SystemExit("usage: verify-camera-coalescing-x11.py NEW_EVIDENCE_DIRECTORY")
    host = Path(os.environ.get("CAMPAIGN_HOST", ROOT / "target/debug/campaign")).resolve(strict=True)
    binary = Path(os.environ.get("CAMPAIGN_NATIVE_BIN", APP / "target/debug/campaign-native")).resolve(strict=True)
    out = Path(sys.argv[1]).resolve()
    out.mkdir(parents=True, exist_ok=False)
    path = out / "synthetic.campaign"
    wire = out / "wire.jsonl"
    ids, original, public_frame, original_history = seed(host, path)
    env = dict(os.environ)
    for key in ("DISPLAY","WAYLAND_DISPLAY","WAYLAND_SOCKET","XAUTHORITY","CAMPAIGN_DEVELOPMENT_FIXTURE_PATH"):
        env.pop(key,None)
    env.update(XDG_SESSION_TYPE="x11",CAMPAIGN_HOST=str(SCRIPT),CAMPAIGN_CAMERA_PROXY="1",
               CAMPAIGN_CAMERA_REAL_HOST=str(host),CAMPAIGN_CAMERA_TRACE=str(wire))
    xvfb = os.environ.get("CAMPAIGN_XVFB","Xvfb")
    xdotool = os.environ.get("CAMPAIGN_XDOTOOL","xdotool")
    with (out / "xvfb.log").open("w") as log:
        server = subprocess.Popen([xvfb,"-displayfd","1","-screen","0","2400x1400x24","-nolisten","tcp","-ac"],
                                  stdout=subprocess.PIPE,stderr=log,env=env,text=True)
    native = None
    try:
        assert select.select([server.stdout],[],[],15)[0]
        number = server.stdout.readline().strip()
        assert number.isdecimal()
        env["DISPLAY"] = ":"+number
        def xdo(*args, required=True):
            return subprocess.run([xdotool,*map(str,args)],env=env,text=True,stdout=subprocess.PIPE,
                                  stderr=subprocess.DEVNULL,check=required).stdout.strip()
        def window(title):
            return next(iter(xdo("search","--onlyvisible","--name",f"^{title}$",required=False).splitlines()),None)
        def click(gm,point):
            xdo("mousemove","--window",gm,*point,"click",1)
        def rows():
            return HELPERS.trace(wire) if wire.exists() else []
        def event(method,phase,occurrence=1):
            return next((r for r in rows() if r["method"]==method and r["phase"]==phase and r["occurrence"]==occurrence),None)
        def camera(index,phase):
            return next((r for r in rows() if r.get("cameraIndex")==index and r["phase"]==phase),None)
        def wait(fn,description,seconds=20):
            return HELPERS.wait_for(fn,description,seconds)
        def ack(index):
            row=wait(lambda:camera(index,"ack"),f"camera {index} ack")
            assert row["ok"],row
            return row
        def gm_image():
            return ImageGrab.grab(bbox=GM_BOUNDS,xdisplay=env["DISPLAY"]).convert("RGB")
        def crop():
            return gm_image().crop(CANVAS)
        def save(name,image=None):
            (image or gm_image()).save(out/f"{name}.png")
        def same(left,right):
            return ImageChops.difference(left,right).getbbox() is None
        def wheel(count=1,direction=4):
            xdo("mousemove","--window",gm,*CENTER,"click","--repeat",count,"--delay",50,direction)
        with (out/"native.log").open("w") as log:
            native=subprocess.Popen([binary],env=env,stdout=log,stderr=subprocess.STDOUT,start_new_session=True)
        gm=wait(lambda:window("Campaign Manager"),"GM window")
        xdo("windowsize",gm,1500,1260);xdo("windowmove",gm,20,20);xdo("windowfocus",gm)
        time.sleep(1.5)
        click(gm,(450,89));xdo("type","--delay",7,path);click(gm,(864,89))
        assert wait(lambda:event("campaign.open","ack"),"Open")["ok"]
        # Actual GM raster, not a click receipt alone.
        def artwork_visible():
            image=crop()
            pixels=image.get_flattened_data() if hasattr(image,"get_flattened_data") else image.getdata()
            return sum(r>150 and g<70 and b>100 for r,g,b in pixels)>1000
        wait(artwork_visible,"map artwork mounted")
        time.sleep(.5);save("initial")
        wheel()
        first=wait(lambda:camera(1,"delayed"),"first delayed camera checkpoint")
        z1=first["camera"]["zoom"]
        assert 1<z1<2
        first_visual=crop()
        # All three rapid wheel gestures occur while the prior host reply is
        # withheld; the native canvas must continue accepting camera input.
        wheel(3)
        time.sleep(.3)
        burst=crop();assert not same(first_visual,burst);save("burst-during-first-ack",burst)
        assert not camera(1,"ack")
        # Hold a real middle pan across the old acknowledgement. Its local
        # image must not reset to the acknowledged earlier zoom/center.
        def magenta_boundary(image):
            # The synthetic artwork's center edge follows the real pan by
            # exactly +40px. Wait for the actual newly drawn raster, rather
            # than assuming one fixed sleep caught the pointer event.
            y=image.height//2
            return next((x for x in range(image.width) if (lambda rgb:rgb[0]>150 and rgb[1]<70 and rgb[2]>100)(image.getpixel((x,y)))),None)
        base_edge=magenta_boundary(burst)
        assert base_edge is not None
        xdo("mousemove","--window",gm,*CENTER,"mousedown",2,"sleep",.1,"mousemove","--window",gm,CENTER[0]+40,CENTER[1]+13)
        def pan_visible():
            image=crop();edge=magenta_boundary(image)
            return image if edge is not None and abs(edge-base_edge-40)<=3 else None
        mid=wait(pan_visible,"actual middle-pan raster before old acknowledgement",seconds=3)
        save("mid-pan-before-ack",mid)
        assert not same(burst,mid) and not camera(1,"ack")
        a1=ack(1);time.sleep(.3)
        after=crop();save("mid-pan-after-ack",after)
        assert same(mid,after),"Old camera acknowledgement reset an active pan."
        assert camera(2,"sent") is None,"Intermediate checkpoint dispatched before pan release."
        xdo("mousemove","--window",gm,CENTER[0]+60,CENTER[1]+20,"sleep",.1,"mouseup",2)
        a2=ack(2);time.sleep(.5)
        expected_zoom=z1**4
        assert math.isclose(a2["camera"]["zoom"],expected_zoom,rel_tol=1e-9), (a2,expected_zoom)
        assert a2["camera"]["x"]!=a1["camera"]["x"] or a2["camera"]["y"]!=a1["camera"]["y"]
        assert a2["acceptedRevision"]==a1["acceptedRevision"]+1
        compact_calls=[r["method"] for r in rows() if r["phase"]=="sent" and camera(1,"sent")["monotonic"]<=r["monotonic"]<=a2["monotonic"]]
        assert compact_calls==["workspace.apply","workspace.apply"],compact_calls
        settled=crop();save("settled")
        # Explicit unchanged rejection must restore the last accepted view;
        # no replay or unrelated campaign/Presenter refresh operation.
        wheel(direction=5)
        wait(lambda:camera(3,"delayed_rejection"),"unchanged rejection withheld")
        wait(lambda:not same(settled,crop()),"visible speculative zoom before rejection",seconds=2.2)
        assert not camera(3,"ack");save("speculative-before-rejection")
        rejected=wait(lambda:camera(3,"ack"),"known camera rejection")
        assert not rejected["ok"]
        wait(lambda:same(settled,crop()),"known rejection rolled back canvas")
        time.sleep(.35);assert camera(4,"sent") is None;save("rejected-rollback")
        # Play the saved, independent public view; GM camera must never crop
        # or expose it. Stage was performed on the real fixture before Open.
        click(gm,PLAY);assert wait(lambda:event("presentation.play","ack"),"Play")["ok"]
        player=wait(lambda:window("Player preview"),"actual player window")
        xdo("windowsize",player,820,800);xdo("windowmove",player,1550,40);xdo("windowfocus",gm)
        # Accepted stopped Play enters Presenter. The documented keyboard
        # shortcut explicitly returns to the exact private map before the
        # existing wheel/pan and sticky Stop journey.
        xdo("key","ctrl+alt+p")
        wait(artwork_visible,"GM map artwork restored after automatic Presenter entry")
        time.sleep(.7);save("player-before-stop",ImageGrab.grab(bbox=(1550,40,2370,840),xdisplay=env["DISPLAY"]))
        # Read the real current Live shell button position before the timed
        # camera hold; status-dependent wrap can change the old fixed point.
        live_shell=gm_image()
        save("live-gm",live_shell)
        button_crop=live_shell.crop((900,184,1500,258)).resize((1800,222))
        button_crop.save(out/"live-shell-geometry.png")
        words=subprocess.check_output(["tesseract",str(out/"live-shell-geometry.png"),"stdout","--psm","6","tsv"],stderr=subprocess.DEVNULL,text=True)
        matches=[r.split("\t") for r in words.splitlines() if r.endswith("\tStop")]
        assert len(matches)==1,matches
        left,top,width,height=map(int,matches[0][6:10])
        stop_point=(900+(left+width//2)//3,184+(top+height//2)//3)
        (out/"stop-geometry.json").write_text(json.dumps({"liveStop":stop_point}))
        wheel()
        d4=wait(lambda:camera(4,"delayed"),"second delayed camera checkpoint")
        wheel(2,direction=5);time.sleep(.25)
        assert not camera(4,"ack")
        before_stop=time.monotonic();click(gm,stop_point)
        wait(lambda:not window("Player preview"),"immediate local Stop",seconds=5)
        closed=time.monotonic();save("stop-before-camera-ack")
        def stopped_while_closed():
            assert not window("Player preview"),"Player resurrected after Stop."
            return event("presentation.stop","ack")
        stopped=wait(stopped_while_closed,"authoritative Stop")
        a4=ack(4);assert stopped["ok"] and stopped["status"]=="stopped"
        stop_sent=event("presentation.stop","sent")
        assert d4["monotonic"]<=before_stop<=closed<a4["monotonic"]<stop_sent["monotonic"]<stopped["monotonic"]
        # The newest explicit camera gesture may checkpoint only after Stop.
        a5=ack(5);assert camera(5,"sent")["monotonic"]>stopped["monotonic"]
        assert a5["acceptedRevision"]==a4["acceptedRevision"]+1
        time.sleep(.6);assert not window("Player preview") and camera(6,"sent") is None;save("stopped-final")
        for row in rows():
            if row["phase"]=="sent":
                assert row["method"] not in ("campaign.save","map.update","map.fog.paint","knowledge.set","token.move","presentation.stage","presentation.resume")
        native.terminate();native.wait(timeout=10);wait(lambda:not window("Campaign Manager"),"GM exit")
        time.sleep(.5)
        with HELPERS.Host(host) as cli:
            cli.edit("campaign.open",path=str(path));current=cli.call("campaign.inspect")["campaign"]
            assert current==original,"Camera checkpoint changed campaign authoring."
            ws=cli.call("workspace.status");tree=ws["state"]["working"]["tree"]
            tab=next(t for t in tree["tabs"] if t["id"]==tree["activeTab"])
            assert tab["destination"]["recordId"]==ids["map"] and tab["position"]["camera"]==a5["camera"]
            status=cli.call("presentation.status")
            assert status["status"]=="stopped" and status["live"]==public_frame and cli.call("presentation.live") is None
            assert cli.call("history.status")["history"]==original_history
        native=None
        report={"nativeSha256":HELPERS.digest(binary),"hostSha256":HELPERS.digest(host),"firstCamera":a1["camera"],
                "latestCamera":a2["camera"],"finalCamera":a5["camera"],"midPanPixelEqual":True,
                "logicalWheelGesturesBeforePan":4,"cameraRequestsBeforePanRelease":1,"acceptedCheckpointsAfterPan":2,
                "knownRejectedRollback":True,"stopToLocalCloseMs":(closed-before_stop)*1000,
                "closedBeforeCameraAckMs":(a4["monotonic"]-closed)*1000,"stopBeforeLatestCheckpoint":True,
                "independentReadbackExact":True,"stoppedPlayerEndpointNull":True}
        (out/"report.json").write_text(json.dumps(report,indent=2)+"\n")
        print(f"Native actual camera coalescing and sticky Stop verified: {out}")
    finally:
        if native is not None:
            HELPERS.terminate_group(native)
        server.terminate();server.wait(timeout=10)


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Assertions must be enabled.")
    if sys.argv[1:] == ["serve"] and os.environ.get("CAMPAIGN_CAMERA_PROXY") == "1":
        proxy()
    else:
        main()
