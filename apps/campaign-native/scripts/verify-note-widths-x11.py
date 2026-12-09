#!/usr/bin/python3
"""Actual native private note image/column widths against an exact sibling host.

Usage: verify-note-widths-x11.py /path/to/campaign-native /new/evidence-dir
The sibling campaign executable is used both by the GUI and independent CLI reads.
The caller supplies any display/Vulkan runtime dependencies; no app test flags.
"""
import argparse
import base64
import io
import hashlib
from PIL import Image, ImageChops
import copy
from datetime import datetime
import json
import os
from pathlib import Path
from importlib.util import spec_from_file_location, module_from_spec
import select
import shutil
import sqlite3
import subprocess
import tempfile
import sys
import time

from gi.repository import Gio, GLib
from presenter_mode_proof import return_gm_after_play
spec = spec_from_file_location("sibling_proof", Path(__file__).with_name("verify-optimized-candidate-x11.py"))
common = module_from_spec(spec)
spec.loader.exec_module(common)
A, ACTION, COMPONENT, TEXT = common.A, common.ACTION, common.COMPONENT, common.TEXT
PROPERTIES, DBUS, REGISTRY = common.PROPERTIES, common.DBUS, common.REGISTRY
EDITABLE, ENABLED, FOCUSED = common.EDITABLE, common.ENABLED, common.FOCUSED
digest, connect, call, props = common.digest, common.connect, common.call, common.props
children, states, tree, wait, rpc = common.children, common.states, common.tree, common.wait, common.rpc
same_pixels = common.same_pixels
PUBLIC = "Original public greeting"
NAME = "Synthetic guide"
CAMPAIGN = "Synthetic private exact sizing"
picture = io.BytesIO()
Image.new("RGB",(160,100),(241,7,173)).save(picture,format="PNG")
NOTE = [
    {"type":"p","children":[{"text":"PRIVATE root untouched"}]},
    {"type":"column_group","future":{"keep":[None,1]},"children":[
        {"type":"column","width":"40%","extra":"left","children":[
            {"type":"img","url":"data:image/png;base64,"+base64.b64encode(picture.getvalue()).decode(),
             "width":"25%","caption":[{"text":"PRIVATE exact caption","italic":True}],
             "children":[{"text":""}],"future":{"keep":[None,7]}},
            {"type":"p","children":[{"text":"PRIVATE left untouched"}]}]},
        {"type":"column","width":"60%","extra":"right","children":[
            {"type":"p","children":[{"text":"PRIVATE right untouched","bold":True}]}]}
    ]},
    {"type":"futureWidget","children":[{"text":"PRIVATE OPAQUE"}],"metadata":{"keep":[None,7]}},
]


def seed(host, env, package, note):
    with subprocess.Popen([host,"serve"], env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True) as p:
        rev = serial = 0
        def req(method, **params):
            nonlocal rev, serial
            serial += 1
            p.stdin.write(json.dumps(dict(jsonrpc="2.0",id=serial,method=method,params=params))+"\n")
            p.stdin.flush()
            assert select.select([p.stdout],[],[],30)[0], method
            reply = json.loads(p.stdout.readline())
            assert reply["id"] == serial and "result" in reply, reply
            result = reply["result"]
            if isinstance(result, dict):
                rev = result.get("revision", rev)
            return result
        def edit(method, **params):
            return req(method, expectedRevision=rev, **params)
        cid = edit("campaign.new", name=CAMPAIGN)["campaign"]["id"]
        npc = edit("npc.create", name=NAME)["npc"]
        npc["presentation"]["playerDescription"] = PUBLIC
        npc["presentation"]["gmReference"]["secrets"] = "PRIVATE retained secret"
        npc = edit("npc.update", npcId=npc["id"], presentation=npc["presentation"],
                   notes=note)["npc"]
        untouched = edit("npc.create", name="Untouched synthetic record")["npc"]
        edit("campaign.save", path=str(package))
        # The compatibility saver keeps embedded note URLs but also writes
        # the asset; adopt that exact existing asset as the managed URL.
        asset_name = hashlib.sha256(picture.getvalue()).hexdigest()+".png"
        assert (package/"assets"/asset_name).read_bytes()==picture.getvalue()
        managed = copy.deepcopy(note)
        managed[1]["children"][0]["children"][0]["url"]="assets/"+asset_name
        npc = edit("npc.update", npcId=npc["id"], notes=managed)["npc"]
        edit("campaign.save", path=str(package))
        ws = req("workspace.status")
        for action in (dict(kind="open",destination=dict(kind="record",recordKind="npc",recordId=npc["id"])),dict(kind="saveLayout")):
            ws = req("workspace.apply", campaignId=cid, expectedWorkspaceRevision=ws["workspaceRevision"], action=action)
        baseline = req("campaign.inspect")["campaign"]
        p.stdin.close()
        assert p.wait(timeout=10) == 0
        return baseline, npc, untouched, ws["state"]["working"]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("native", type=Path)
    parser.add_argument("evidence", type=Path)
    args = parser.parse_args()
    note = copy.deepcopy(NOTE)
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
    report = dict(candidate=hashes, script=digest(Path(__file__)), helper=digest(Path(common.__file__)),
                  modeHelper=digest(Path(__file__).with_name("presenter_mode_proof.py")),
                  variant="nested image width and exact two-column ratio", launches=[],
                  scope="private X11, no host proxy; not physical display certification")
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
            baseline, npc, untouched, layout = seed(host,env,package,note)
            store("baseline",baseline)
            expected = copy.deepcopy(baseline)
            target = next(n for n in expected["npcs"] if n["id"]==npc["id"])
            target["notes"][1]["children"][0]["children"][0]["width"] = "67%"
            target["notes"][1]["children"][0]["width"] = "65%"
            target["notes"][1]["children"][1]["width"] = "35%"
            asset = target["notes"][1]["children"][0]["children"][0]["url"]
            assert asset.startswith("assets/"),asset
            report["asset"] = dict(url=asset,sha256=digest(package/asset))
            # The working host can contain managed URLs before close, but a
            # fresh package open hydrates them. Verify both representations.
            asset_bytes = (package/asset).read_bytes()
            stored_target = copy.deepcopy(target)
            target["notes"][1]["children"][0]["children"][0]["url"] = (
                "data:image/png;base64," + base64.b64encode(asset_bytes).decode()
            )
            def assert_managed_storage(label):
                # Inspect only a disposable copy of the closed synthetic package.
                with tempfile.TemporaryDirectory(prefix="campaign-note-width-storage-") as copy_root:
                    copied = Path(copy_root)/"synthetic.campaign"
                    shutil.copytree(package,copied)
                    with sqlite3.connect((copied/"campaign.sqlite").as_uri()+"?mode=ro",uri=True) as db:
                        row = db.execute("SELECT document_json FROM npc_notes WHERE npc_id=?",(npc["id"],)).fetchone()
                        assert row is not None and json.loads(row[0]) == stored_target["notes"],row
                    assert (copied/asset).read_bytes() == asset_bytes
                store(label+"-managed-storage",dict(notes=stored_target["notes"],asset=report["asset"]))
            def readback(label):
                assert_managed_storage(label)
                opened, campaign, owner, other, card, status, live, ws = rpc(host,env,[
                    ("campaign.open",dict(path=str(package),expectedRevision=0)),
                    ("campaign.inspect",{}),("npc.get",dict(npcId=npc["id"])),("npc.get",dict(npcId=untouched["id"])),
                    ("presentation.npc",dict(npcId=npc["id"])),("presentation.status",{}),
                    ("presentation.live",{}),("workspace.status",{})])
                whole = campaign["campaign"]
                assert datetime.fromisoformat(whole["updatedAt"]) > datetime.fromisoformat(baseline["updatedAt"])
                assert whole == dict(expected,updatedAt=whole["updatedAt"])
                assert owner["npc"] == target and other["npc"] == untouched
                assert card == dict(kind="npc",name=NAME,description=PUBLIC,portraitUrl=None),card
                assert status["status"] == "stopped" and live is None,(status,live)
                assert next(l["saved"] for l in ws["state"]["layouts"] if l["id"]==ws["state"]["activeLayout"]) == layout,ws
                root = ws["state"]["working"]["tree"]
                assert root["kind"] == "pane"
                assert next(t["destination"] for t in root["tabs"] if t["id"]==root["activeTab"]) == dict(kind="record",recordKind="npc",recordId=npc["id"])
                store(label,dict(campaign=whole,owner=owner,untouched=other,public=card,status=status,live=live,workspace=ws))
                return whole

            display = launch([xvfb,"-displayfd","1","-screen","0","3200x2850x24","-nolisten","tcp","-ac"],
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

            def start(label):
                argv = [str(native),str(package)]
                p = launch(argv,cwd=private/"caller",stdout=log(label+".log"),stderr=subprocess.STDOUT)
                assert os.path.samefile(f"/proc/{p.pid}/exe",native)
                report["launches"].append(dict(label=label,argv=argv,pid=p.pid,cwd=str(private/"caller")))
                wid = wait(lambda:window("Campaign Manager"),"GM window")
                xdo("windowsize",wid,1900,2650)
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
            def click(key, ready=None):
                # The accessibility object may remount after an elapsed-only
                # host acknowledgement. Observe the complete enabled action
                # interface and optional semantic readiness in one bounded
                # observation before dispatch. No read-only sleep after
                # admission and never retry a dispatched click.
                def admitted():
                    if ready is not None and not ready():
                        return None
                    ref = keyed(key)
                    if not ref or ENABLED not in states(access,ref):
                        return None
                    if ACTION not in call(access,ref,A,"GetInterfaces")[0]:
                        return None
                    actions = [call(access,ref,ACTION,"GetName",GLib.Variant("(i)",(i,)))[0]
                               for i in range(props(access,ref,ACTION)["NActions"])]
                    return (ref,actions.index("click")) if "click" in actions else None
                ref,index = wait(admitted,key+" enabled click interface")
                assert call(access,ref,ACTION,"DoAction",GLib.Variant("(i)",(index,)))[0],key
            def field_text(key):
                ref = keyed(key)
                if not ref:return None
                return call(access,ref,TEXT,"GetText",GLib.Variant("(ii)",(0,-1)))[0]
            def focus_field(key):
                def admitted():
                    ref = keyed(key)
                    if not ref or not {EDITABLE, ENABLED}.issubset(states(access,ref)):
                        return None
                    return ref if COMPONENT in call(access,ref,A,"GetInterfaces")[0] else None
                ref = wait(admitted,key+" exact enabled editable component")
                assert call(access,ref,COMPONENT,"GrabFocus")[0]
                wait(lambda:FOCUSED in states(access,keyed(key)),key+" focused")
            def read_mode():
                return enabled("npc-edit") and not keyed("description-field")
            def public_content():
                data = tree(access,player_ref,True)
                assert all(EDITABLE not in r["states"] for r in data),data
                content = json.dumps(data,ensure_ascii=False)
                assert "PRIVATE" not in content,content
                return content
            def player_shot(label):
                store(label+"-tree",tree(access,player_ref,True))
                return capture(player,label)
            def open_campaign():
                click("open-campaign")
                wait(lambda:read_mode() and text_present(NAME),"saved NPC read view")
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

            p,gm_wid,gm,native_ref = start("initial")
            open_campaign()
            assert text_present(PUBLIC) and text_present("PRIVATE root untouched")
            assert value("dirty-indicator")=="NATIVE RUNE"
            capture(gm_wid,"initial-gm")
            click("stage-npc")
            click("play")
            player = wait(lambda:window("Player preview"),"actual player window")
            player_ref = wait(lambda:native_ref("Player preview"),"player AT-SPI window")
            xdo("windowmove",player,2000,30)
            xdo("windowactivate","--sync",gm_wid)
            return_gm_after_play(access,gm)
            wait(lambda:PUBLIC in public_content() and NAME in public_content(),"initial public card")
            # Window existence alone can precede verified startup. Require
            # exact acknowledged Live state before the one Pause dispatch.
            click("pause", ready=lambda:value("presenter-status")=="Live"
                  and value("status")=="GM workspace mode changed locally; Presenter output unchanged.")
            wait(lambda:enabled("resume") and not enabled("pause"),"paused control state")
            xdo("mousemove",20,20)
            time.sleep(.3)
            held = player_shot("held-before")

            click("npc-edit")
            click("npc-notes-structure-toggle")
            image_suffix = "1-c0-c0"
            group_suffix = "1"
            def image_extent(label, predicate):
                # Sample only actual native pixels, no injected widget state.
                # The synthetic solid raster is unique in theme and fixture.
                tmp = private/"geometry.png"
                def observed():
                    run("import","-window",gm_wid,tmp)
                    with Image.open(tmp) as source:
                        r,g,b = source.convert("RGB").split()
                        mask = ImageChops.multiply(ImageChops.multiply(
                            r.point(lambda x:255 if x>=205 else 0),
                            g.point(lambda x:255 if x<=55 else 0)),
                            b.point(lambda x:255 if x>=135 else 0))
                        box = mask.getbbox()
                    if not box:return None
                    width,height = box[2]-box[0],box[3]-box[1]
                    if width<20 or height<12 or not 1.35<width/height<1.85 or not predicate(width):
                        return None
                    return box
                box = wait(observed,label+" actual raster extent")
                (out/(label+".png")).write_bytes(tmp.read_bytes())
                report.setdefault("rasterExtents",{})[label] = box
                return box[2]-box[0]
            def enter(suffix, value):
                key = "npc-notes-width-input-"+suffix
                focus_field(key)
                xdo("key","ctrl+a")
                xdo("type","--clearmodifiers",value)
                wait(lambda:field_text(key)==value,"exact typed private width")
            first_width = image_extent("original-width",lambda w:True)
            click("npc-notes-select-block-"+image_suffix)
            enter(image_suffix,"101%")
            click("npc-notes-width-apply-"+image_suffix)
            wait(lambda:"1–100%" in (value("npc-notes-structure-error") or ""),"invalid width explicitly rejected")
            assert field_text("npc-notes-width-input-"+image_suffix)=="101%"
            capture(gm_wid,"invalid-width")
            click("npc-notes-width-discard-"+image_suffix)
            enter(image_suffix,"67%")
            click("npc-notes-width-apply-"+image_suffix)
            wait(lambda:enabled("npc-notes-structure-undo") and not keyed("npc-notes-width-input-"+image_suffix),"width applied locally")
            changed = image_extent("changed-width",lambda w:w>first_width*1.4)
            click("npc-notes-structure-undo")
            wait(lambda:enabled("npc-notes-structure-redo"),"width Undo")
            image_extent("width-undo",lambda w:abs(w-first_width)<=2)
            click("npc-notes-structure-redo")
            image_extent("width-redo",lambda w:abs(w-changed)<=2)
            click("npc-notes-select-block-"+group_suffix)
            enter(group_suffix,"65%")
            click("npc-notes-width-apply-"+group_suffix)
            wait(lambda:enabled("npc-notes-structure-undo") and not keyed("npc-notes-width-input-"+group_suffix),"column ratio applied locally")
            expanded = image_extent("changed-column-ratio",lambda w:w>changed*1.15)
            click("npc-notes-structure-undo")
            image_extent("ratio-undo",lambda w:abs(w-changed)<=2)
            click("npc-notes-structure-redo")
            image_extent("ratio-redo",lambda w:abs(w-expanded)<=2)
            assert same_pixels(held,player_shot("held-after-widths"))
            click("apply")
            wait(lambda:read_mode() and value("dirty-indicator")=="UNSAVED CHANGES","applied owner edit")
            assert same_pixels(held,player_shot("held-after-apply"))
            # The presenter heartbeat temporarily blocks authoritative Save.
            # Require a fresh elapsed label (published by a completed heartbeat)
            # after Apply, then admit one click through the exact enabled Action
            # interface. Never retry a dispatched click.
            prior_elapsed = value("presenter-elapsed")
            def elapsed_seconds(label):
                prefix, suffix = "Checkpoint elapsed: ", " s"
                if not isinstance(label, str) or not label.startswith(prefix) or not label.endswith(suffix):
                    return None
                raw = label[len(prefix):-len(suffix)]
                return int(raw) if raw.isdigit() else None
            def fresh_elapsed():
                label = value("presenter-elapsed")
                return label if label != prior_elapsed and elapsed_seconds(label) is not None else None
            admitted_elapsed = wait(fresh_elapsed, "fresh presenter heartbeat after Apply")
            click("save-campaign", ready=lambda:value("presenter-elapsed")==admitted_elapsed
                  and elapsed_seconds(admitted_elapsed) is not None)
            store("save-admission",dict(priorElapsed=prior_elapsed,admittedElapsed=admitted_elapsed,
                                        seconds=elapsed_seconds(admitted_elapsed),singleDispatch=True))
            wait(lambda:value("dirty-indicator")=="NATIVE RUNE","explicit save clean")
            assert PUBLIC in public_content()
            assert same_pixels(held,player_shot("held-after-save"))
            click("stop")
            wait(lambda:not window("Player preview") and enabled("play"),"stopped player")
            close(p,gm_wid)
            first = readback("readback-after-stop")
            p,gm_wid,gm,native_ref = start("reopen")
            open_campaign()
            wait(lambda:text_present("PRIVATE root untouched") and text_present("PRIVATE right untouched"),"fresh saved exact note")
            assert not window("Player preview") and value("dirty-indicator")=="NATIVE RUNE"
            store("reopened-tree",rows(True))
            capture(gm_wid,"reopened")
            close(p,gm_wid)
            assert readback("readback-after-reopen")==first
            assert digest(package/asset)==report["asset"]["sha256"]
            report["passed"] = True
        except Exception as error:
            report["passed"] = False
            report["error"] = repr(error)
            try:
                if wid := window("Campaign Manager"):capture(wid,"failed-gm")
                if wid := window("Player preview"):capture(wid,"failed-player")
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
    print("PASS: actual native image and column sizing, pixel Undo/Redo, Apply/Save, held player privacy and exact asset/readback")


if __name__ == "__main__":
    main()
