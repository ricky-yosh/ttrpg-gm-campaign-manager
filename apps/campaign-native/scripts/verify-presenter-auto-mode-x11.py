#!/usr/bin/python3
"""Actual acknowledged automatic Presenter entry/return, private X11, no proxy.

Usage: verify-presenter-auto-mode-x11.py /path/to/campaign-native /new/evidence-dir
Only disposable synthetic data. Exercises guarded dirty Play Cancel/Discard/Save,
active re-raise, paused held output, explicit Stop and actual player OS-close.
"""
from importlib.util import spec_from_file_location, module_from_spec
from pathlib import Path
spec = spec_from_file_location("sibling_proof", Path(__file__).with_name("verify-optimized-candidate-x11.py"))
common = module_from_spec(spec)
spec.loader.exec_module(common)
from gi.repository import Gio, GLib
import argparse, copy, json, os, select, subprocess, tempfile, time
from datetime import datetime

A, ACTION, COMPONENT, TEXT = common.A, common.ACTION, common.COMPONENT, common.TEXT
PROPERTIES, DBUS, REGISTRY = common.PROPERTIES, common.DBUS, common.REGISTRY
EDITABLE, ENABLED, FOCUSED = common.EDITABLE, common.ENABLED, common.FOCUSED
digest, connect, call, props = common.digest, common.connect, common.call, common.props
children, states, tree, wait, rpc = common.children, common.states, common.tree, common.wait, common.rpc
same_pixels = common.same_pixels
OLD_PUBLIC, OLD_NOTE, NAME = common.OLD_PUBLIC, common.OLD_NOTE, common.NAME
DISCARDED_PUBLIC = "Unaccepted public draft must not be published"
SAVED_NOTE = "PRIVATE explicit Save before automatic Play"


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
            baseline, npc, untouched, layout = common.seed(host,env,package)
            store("baseline",baseline)
            expected = copy.deepcopy(baseline)
            target = next(n for n in expected["npcs"] if n["id"]==npc["id"])
            target["notes"][0]["children"][0]["text"] = SAVED_NOTE

            def readback(label):
                opened, campaign, owner, other, status, live, ws = rpc(host,env,[
                    ("campaign.open",dict(path=str(package),expectedRevision=0)),
                    ("campaign.inspect",{}),("npc.get",dict(npcId=npc["id"])),
                    ("npc.get",dict(npcId=untouched["id"])),("presentation.status",{}),
                    ("presentation.live",{}),("workspace.status",{})])
                whole = campaign["campaign"]
                assert opened["campaign"] == whole
                assert datetime.fromisoformat(whole["updatedAt"]) > datetime.fromisoformat(baseline["updatedAt"])
                assert whole == dict(expected,updatedAt=whole["updatedAt"])
                assert owner["npc"] == target and other["npc"] == untouched
                assert status["status"]=="stopped" and status["checkpointPaused"] and live is None
                assert status["liveSelection"]==dict(kind="npc",npcId=npc["id"])
                assert status["nextSelection"]==dict(kind="blank")
                assert OLD_PUBLIC in json.dumps(status["live"]) and SAVED_NOTE not in json.dumps(status)
                assert ws["state"]["working"]==layout
                store(label,dict(campaign=whole,owner=owner,other=other,status=status,live=live,workspace=ws))
                return ws["state"],whole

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

            def start(label):
                argv = [str(native),str(package)]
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
            def field_text(key):
                ref = keyed(key)
                if not ref or ENABLED not in states(access,ref):
                    return None
                if TEXT not in call(access,ref,A,"GetInterfaces")[0]:
                    return None
                return call(access,ref,TEXT,"GetText",GLib.Variant("(ii)",(0,-1)))[0]
            def text_present(text):
                return any(r["name"]==text for r in rows())
            def click(key):
                # The accessibility object may remount after an elapsed-only
                # host acknowledgement. Observe the complete enabled action
                # interface before dispatch, never retry a dispatched action.
                wait(lambda:keyed(key) if enabled(key) else None,key+" enabled")
                time.sleep(.18)
                def admitted():
                    ref = keyed(key)
                    if not ref or ENABLED not in states(access,ref):
                        return None
                    actions = [call(access,ref,ACTION,"GetName",GLib.Variant("(i)",(i,)))[0]
                               for i in range(props(access,ref,ACTION)["NActions"])]
                    return (ref,actions.index("click")) if "click" in actions else None
                ref,index = wait(admitted,key+" enabled click interface")
                assert call(access,ref,ACTION,"DoAction",GLib.Variant("(i)",(index,)))[0],key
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
            def public_content():
                data = tree(access,player_ref,True)
                assert all(EDITABLE not in r["states"] for r in data),data
                content = json.dumps(data,ensure_ascii=False)
                assert "PRIVATE" not in content,content
                return content
            def player_shot(label):
                store(label+"-tree",tree(access,player_ref,True))
                return capture(player,label)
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

            def pressed(key):
                ref = keyed(key)
                return ref is not None and 20 in states(access,ref)
            def wait_mode(mode):
                current = "shell-mode-" + mode
                other = "shell-mode-" + ("gm" if mode=="presenter" else "presenter")
                wait(lambda:pressed(current) and not pressed(other),"exact pressed "+mode+" workspace")
            def open_campaign(note):
                click("open-campaign")
                wait(lambda:read_mode() and text_present(note),"saved exact GM record")
                wait_mode("gm")
            def open_player():
                player = wait(lambda:window("Player preview"),"actual player window")
                ref = wait(lambda:native_ref("Player preview"),"actual player accessibility")
                xdo("windowmove",player,2000,30)
                xdo("windowactivate","--sync",gm_wid)
                return player,ref

            p,gm_wid,gm,native_ref = start("initial")
            open_campaign(OLD_NOTE)
            click("stage-npc")
            click("npc-edit")
            replace("description-field",DISCARDED_PUBLIC)
            click("play")
            wait(lambda:enabled("draft-nav-cancel"),"dirty Play guard before output")
            assert not window("Player preview")
            wait_mode("gm")
            capture(gm_wid,"dirty-play-prompt")
            click("draft-nav-cancel")
            wait(lambda:field_text("description-field")==DISCARDED_PUBLIC,"Cancel retained exact dirty Play draft")
            wait(lambda:not keyed("draft-navigation-confirmation") and value("status")=="Navigation canceled; working draft retained.","Cancel completed")
            assert not window("Player preview")
            wait_mode("gm")

            click("play")
            wait(lambda:enabled("draft-nav-discard"),"dirty Play awaiting user decision")
            click("stop")
            wait(lambda:not keyed("draft-navigation-confirmation") and enabled("play")
                 and value("status")=="Pending Play canceled. Player output stopped; already accepted changes retained.",
                 "Stop superseded pending Play")
            assert not window("Player preview")
            wait_mode("gm")
            assert field_text("description-field")==DISCARDED_PUBLIC
            capture(gm_wid,"stop-canceled-pending-play")

            click("play")
            wait(lambda:enabled("draft-nav-discard"),"dirty Play guard again")
            click("draft-nav-discard")
            player,player_ref = open_player()
            wait_mode("presenter")
            wait(lambda:OLD_PUBLIC in public_content() and DISCARDED_PUBLIC not in public_content(),"only saved authorized card")
            capture(gm_wid,"automatic-presenter-after-discard")
            click("pause")
            wait(lambda:enabled("resume") and not enabled("pause"),"paused output")
            xdo("mousemove",20,20)
            time.sleep(.3)
            held = player_shot("held-before")

            click("shell-mode-gm")
            wait_mode("gm")
            wait(lambda:read_mode() and text_present(OLD_NOTE) and text_present(OLD_PUBLIC),"exact GM workspace restored manually")
            assert value("dirty-indicator")=="NATIVE RUNE"
            # Already active Play only re-raises its player; after deliberate
            # GM return it must not force a second automatic mode transition.
            click("play")
            wait(lambda:value("status")=="Player window showing the restored Live frame.","active Play re-raise accepted")
            wait_mode("gm")
            xdo("windowactivate","--sync",gm_wid)
            assert same_pixels(held,player_shot("held-after-active-play"))
            click("stage-blank")
            click("shell-mode-presenter")
            wait_mode("presenter")
            wait(lambda:enabled("preview-next"),"private Next inspection available")
            click("preview-next")
            capture(gm_wid,"manual-presenter-next")
            assert same_pixels(held,player_shot("held-after-next"))

            click("stop")
            wait(lambda:not window("Player preview") and enabled("play"),"authoritative explicit Stop")
            wait_mode("gm")
            wait(lambda:read_mode() and text_present(OLD_NOTE),"exact GM workspace restored by Stop")
            capture(gm_wid,"automatic-gm-after-stop")

            # Save from the dirty Play decision must complete the private
            # owner update and authoritative Save before starting output.
            click("npc-edit")
            replace("npc-notes-leaf-0-c0",SAVED_NOTE)
            click("play")
            wait(lambda:enabled("draft-nav-save"),"dirty Play Save guard")
            assert not window("Player preview")
            click("draft-nav-save")
            player,player_ref = open_player()
            wait_mode("presenter")
            assert value("dirty-indicator")=="NATIVE RUNE"
            wait(lambda:OLD_PUBLIC in public_content() and SAVED_NOTE not in public_content(),"restored saved paused card")
            assert same_pixels(held,player_shot("held-after-save-play"))
            capture(gm_wid,"automatic-presenter-after-save")

            # Real OS window-close is the same Stop operation and returns
            # cleanly to the previous GM workspace, not a hidden player tab.
            xdo("windowactivate","--sync",player)
            xdo("key","alt+F4")
            wait(lambda:not window("Player preview") and enabled("play"),"player OS-close Stop acknowledged")
            wait_mode("gm")
            wait(lambda:value("status")=="Player window closed. Presentation stopped; checkpoint retained.","exact OS-close outcome")
            wait(lambda:read_mode() and text_present(SAVED_NOTE),"saved private note in restored GM workspace")
            capture(gm_wid,"automatic-gm-after-os-close")
            close(p,gm_wid)
            accepted=readback("readback-after-os-close")
            p,gm_wid,gm,native_ref = start("reopen")
            open_campaign(SAVED_NOTE)
            assert not window("Player preview")
            capture(gm_wid,"fresh-stopped-gm")
            close(p,gm_wid)
            assert readback("readback-after-reopen")==accepted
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
    print("PASS: actual guarded Play Cancel/Discard/Save, automatic Presenter entry, explicit Stop/OS-close GM return, held pixels and fresh readback")


if __name__ == "__main__":
    main()
