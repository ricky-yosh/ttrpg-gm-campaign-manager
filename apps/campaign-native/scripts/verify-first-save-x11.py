#!/usr/bin/python3
"""Actual ordinary pathless first Save with combined NPC draft; no host proxy.

Pass exact sibling campaign-native path and new evidence directory.
Works with default-off optimized release and normal development binary.
"""
from importlib.util import spec_from_file_location, module_from_spec
from pathlib import Path
spec = spec_from_file_location("sibling_proof", Path(__file__).with_name("verify-optimized-candidate-x11.py"))
common = module_from_spec(spec)
spec.loader.exec_module(common)
from gi.repository import Gio, GLib
import argparse, copy, hashlib, json, os, select, subprocess, tempfile, time
from datetime import datetime

A, ACTION, COMPONENT, TEXT = common.A, common.ACTION, common.COMPONENT, common.TEXT
PROPERTIES, DBUS, REGISTRY = common.PROPERTIES, common.DBUS, common.REGISTRY
EDITABLE, ENABLED, FOCUSED = common.EDITABLE, common.ENABLED, common.FOCUSED
digest, connect, call, props = common.digest, common.connect, common.call, common.props
children, states, tree, wait, rpc = common.children, common.states, common.tree, common.wait, common.rpc
FIRST_CAMPAIGN = "Synthetic combined first save"
FIRST_NPC = "Synthetic Rook"
FIRST_PUBLIC = "A trusted guide."
FIRST_NOTE = "PRIVATE first saved clue"
RETAINED_PUBLIC = "A retained draft."
RETAINED_NOTE = "PRIVATE retained clue"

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
                # Admit the exact current accessible only after its Action
                # interface is present and it remains enabled. Rune can expose
                # the control before AT-SPI publishes Action; querying Action
                # properties in that interval raises UnknownInterface.
                def actionable():
                    ref = keyed(key)
                    if not ref or ENABLED not in states(access,ref):
                        return None
                    interfaces = call(access,ref,A,"GetInterfaces")[0]
                    return ref if ACTION in interfaces else None
                ref = wait(actionable,key+" enabled action")
                time.sleep(.18)
                admitted = wait(actionable,key+" admitted action")
                assert admitted == ref, (key,ref,admitted)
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
            def readback(label, public, note):
                opened, inspected = rpc(host,env,[
                    ("campaign.open",dict(path=str(package),expectedRevision=0)),
                    ("campaign.inspect",{})])
                assert opened["path"] == str(package) and inspected["path"] == str(package)
                assert not inspected["dirty"] and opened == inspected
                whole = inspected["campaign"]
                assert whole["name"] == FIRST_CAMPAIGN and len(whole["npcs"]) == 1, whole
                npc = whole["npcs"][0]
                assert npc["name"] == FIRST_NPC, npc
                assert npc["presentation"]["playerDescription"] == public, npc
                assert npc["notes"] == [{"type":"p","children":[{"text":note}]}], npc
                owner, card, live = rpc(host,env,[
                    ("campaign.open",dict(path=str(package),expectedRevision=0)),
                    ("npc.get",dict(npcId=npc["id"])),
                    ("presentation.npc",dict(npcId=npc["id"]))])
                assert card["npc"] == npc and card["revision"] == inspected["revision"]
                assert live == dict(kind="npc",name=FIRST_NPC,description=public,portraitUrl=None),live
                store(label,dict(campaign=inspected,owner=card,public=live))
                return whole
            def clean_read(public,note):
                return (read_mode() and text_present(FIRST_NPC)
                        and text_present(public) and text_present(note)
                        and value("dirty-indicator")=="NATIVE RUNE")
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

            p,gm_wid,gm,native_ref = start("blank")
            wait(lambda:enabled("new-campaign"),"empty ordinary app")
            assert not package.exists()
            replace("campaign-name",FIRST_CAMPAIGN)
            click("new-campaign")
            wait(lambda:value("campaign-title")==FIRST_CAMPAIGN and enabled("create-npc"),"new pathless campaign")
            replace("npc-name",FIRST_NPC)
            click("create-npc")
            wait(read_mode,"new NPC read")
            click("npc-edit")
            replace("description-field",FIRST_PUBLIC)
            replace("npc-notes-leaf-0-c0",FIRST_NOTE)
            replace("save-path",str(package))
            assert not package.exists()
            assert value("dirty-indicator")=="UNSAVED CHANGES"
            store("before-first-save-tree",rows(True))
            capture(gm_wid,"before-first-save")
            click("save-campaign") # No separate Apply.
            wait(lambda:clean_read(FIRST_PUBLIC,FIRST_NOTE),"combined first Save exact clean read")
            assert package.is_dir()
            store("first-save-tree",rows(True))
            capture(gm_wid,"first-save")
            # Packages are exclusively locked by their live native host.
            # Close normally before each independent CLI read, then reopen.
            close(p,gm_wid)
            baseline = readback("first-readback",FIRST_PUBLIC,FIRST_NOTE)
            p,gm_wid,gm,native_ref = start("after-first-save",True)
            click("open-campaign")
            wait(lambda:clean_read(FIRST_PUBLIC,FIRST_NOTE),"first package fresh exact owner")

            click("npc-edit")
            replace("description-field",RETAINED_PUBLIC)
            replace("npc-notes-leaf-0-c0",RETAINED_NOTE)
            # Open the active package would lose the local draft unless the
            # user Cancels. Then one Save must persist the exact retained draft.
            replace("open-path",str(package))
            click("open-campaign")
            wait(lambda:enabled("pending-cancel"),"unsaved draft confirmation")
            store("pending-cancel-tree",rows(True))
            capture(gm_wid,"pending-cancel")
            click("pending-cancel")
            wait(lambda:enabled("save-campaign") and keyed("description-field"),"retained editable draft")
            assert any(r.get("text")==RETAINED_PUBLIC for r in rows(True))
            assert any(r.get("text")==RETAINED_NOTE for r in rows(True))
            click("save-campaign") # Same active path; no separate Apply.
            wait(lambda:clean_read(RETAINED_PUBLIC,RETAINED_NOTE),"combined retained Save exact clean read")
            store("retained-save-tree",rows(True))
            capture(gm_wid,"retained-save")
            close(p,gm_wid)
            final = readback("retained-readback",RETAINED_PUBLIC,RETAINED_NOTE)
            expected=copy.deepcopy(baseline)
            expected["npcs"][0]["presentation"]["playerDescription"]=RETAINED_PUBLIC
            expected["npcs"][0]["notes"][0]["children"][0]["text"]=RETAINED_NOTE
            assert datetime.fromisoformat(final["updatedAt"]) > datetime.fromisoformat(baseline["updatedAt"])
            assert final == dict(expected,updatedAt=final["updatedAt"]),final

            p,gm_wid,gm,native_ref = start("reopen",True)
            click("open-campaign")
            wait(lambda:clean_read(RETAINED_PUBLIC,RETAINED_NOTE),"fresh package retained owner")
            store("reopened-tree",rows(True))
            capture(gm_wid,"reopened")
            close(p,gm_wid)
            assert readback("fresh-readback",RETAINED_PUBLIC,RETAINED_NOTE)==final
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
    print("PASS: actual pathless combined first Save, retained Save, exact sibling fresh CLI and GUI")


if __name__ == "__main__":
    main()
