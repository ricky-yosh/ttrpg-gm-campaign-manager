#!/usr/bin/python3
"""Actual draft navigation Save/Discard/Cancel; no host proxy.

Pass exact sibling campaign-native path and new evidence directory.
Works with default-off optimized release and normal development binary.
"""
from importlib.util import spec_from_file_location, module_from_spec
from pathlib import Path
spec = spec_from_file_location("sibling_proof", Path(__file__).with_name("verify-optimized-candidate-x11.py"))
common = module_from_spec(spec)
spec.loader.exec_module(common)
from gi.repository import Gio, GLib
import argparse, json, os, select, subprocess, tempfile, time

A, ACTION, COMPONENT, TEXT = common.A, common.ACTION, common.COMPONENT, common.TEXT
PROPERTIES, DBUS, REGISTRY = common.PROPERTIES, common.DBUS, common.REGISTRY
EDITABLE, ENABLED, FOCUSED = common.EDITABLE, common.ENABLED, common.FOCUSED
digest, connect, call, props = common.digest, common.connect, common.call, common.props
children, states, tree, wait, rpc = common.children, common.states, common.tree, common.wait, common.rpc
FIRST_CAMPAIGN = "Synthetic draft navigation"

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
                def walk(ref):
                    if props(access,ref).get("AccessibleId")==key:return ref
                    for c in children(access,ref):
                        if found:=walk(c):return found
                return walk(gm)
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
            def physical_click(key):
                # AT-SPI screen coordinates and xdotool global pointer coordinates
                # share an origin; do not combine Window coordinates with --window.
                ref = wait(lambda:keyed(key) if enabled(key) else None,key+" enabled")
                x,y,w,h=call(access,ref,COMPONENT,"GetExtents",GLib.Variant("(u)",(0,)))[0]
                assert w>0 and h>0,(key,x,y,w,h)
                assert keyed(key)==ref and ENABLED in states(access,ref),(key,"action admission changed")
                point=[x+w//2,y+h//2]
                report.setdefault("physical",[]).append(dict(key=key, coordinateType="screen", extents=[x,y,w,h], point=point))
                # Exactly one physical click; caller gates on the observed selected mode.
                xdo("mousemove","--sync",str(point[0]),str(point[1]),"click","1")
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
                    npc=edit("npc.create",name="Synthetic first owner")["npc"]
                    other=edit("npc.create",name="Synthetic second owner")["npc"]
                    edit("campaign.save",path=str(package))
                    ws=call_host("workspace.status",{})
                    tabs=[]
                    for item in (npc,other):
                        ws=call_host("workspace.apply",dict(campaignId=c["id"],expectedWorkspaceRevision=ws["workspaceRevision"],action=dict(kind="open",destination=dict(kind="record",recordKind="npc",recordId=item["id"]))))
                        tabs.append(ws["state"]["working"]["tree"]["activeTab"])
                    ws=call_host("workspace.apply",dict(campaignId=c["id"],expectedWorkspaceRevision=ws["workspaceRevision"],action=dict(kind="focus",tabId=tabs[0])))
                    proc.stdin.close();assert proc.wait(timeout=8)==0
                    return npc,other,tabs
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

            npc,other,tabs=seed()
            first,second=("t-tab-"+str(t) for t in tabs)
            p,gm_wid,gm,native_ref=start("open",True)
            click("open-campaign")
            wait(read_mode,"first read mode")
            click("npc-edit")
            replace("description-field","Synthetic discarded draft")
            click(second)
            wait(lambda:enabled("draft-nav-cancel"),"draft prompt")
            capture(gm_wid,"cancel-prompt")
            click("draft-nav-cancel")
            # The text is already present before Cancel, so observing it alone
            # does not establish a completed transition out of the modal.
            def after_cancel():
                current=rows(True)
                by_id={r["id"]:r for r in current if r["id"]}
                draft=by_id.get("description-field",{})
                source,target=by_id.get(first,{}),by_id.get(second,{})
                cancel_gone=all(not k.startswith("draft-nav-") for k in by_id)
                if not (cancel_gone and by_id.get("status",{}).get("name")=="Navigation canceled; working draft retained."
                        and draft.get("text")=="Synthetic discarded draft" and 23 in source.get("states",[])
                        and 23 not in target.get("states",[]) and ENABLED in target.get("states",[])):
                    return None
                ref=tuple(target["ref"])
                actions=[call(access,ref,ACTION,"GetName",GLib.Variant("(i)",(i,)))[0]
                         for i in range(props(access,ref,ACTION)["NActions"])]
                if actions.count("click")!=1 or keyed(second)!=ref or ENABLED not in states(access,ref):
                    return None
                return ref,actions.index("click")
            ref,index=wait(after_cancel,"completed Cancel, retained draft and exact second tab admission")
            assert call(access,ref,ACTION,"DoAction",GLib.Variant("(i)",(index,)))[0],second
            store("cancel-transition-admission",dict(source=first,target=second,ref=list(ref),actionIndex=index,
                  status="Navigation canceled; working draft retained.",text="Synthetic discarded draft",singleDispatch=True))
            click("draft-nav-discard")
            wait(read_mode,"second read mode")
            click("npc-edit")
            replace("description-field","Synthetic saved second draft")
            click(first)
            click("draft-nav-save")
            wait(read_mode,"first read mode after Save")
            wait(lambda:value("dirty-indicator")=="NATIVE RUNE","verified clean package")
            capture(gm_wid,"after-save-navigation")
            click("npc-edit")
            replace("description-field","Synthetic saved first draft")
            click("shell-mode-presenter")
            click("draft-nav-cancel")
            wait(lambda:keyed("description-field"),"still GM editor")
            click("shell-mode-presenter")
            capture(gm_wid,"mode-prompt")
            click("draft-nav-save")
            wait(lambda:(ref:=keyed("shell-mode-presenter")) and 20 in states(access,ref),"Presenter selected")
            physical_click("shell-mode-gm")
            wait(read_mode,"GM read mode")
            click("npc-edit")
            replace("description-field","Synthetic close saved draft")
            click("close-campaign")
            click("pending-save")
            wait(lambda:enabled("open-campaign") and not keyed("description-field") and not keyed("npc-edit"),"campaign closed")
            capture(gm_wid,"closed-after-save")
            close(p,gm_wid)
            opened,=rpc(host,env,[("campaign.open",dict(path=str(package),expectedRevision=0))])
            saved={n["id"]:n for n in opened["campaign"]["npcs"]}
            assert "Synthetic close saved draft" in json.dumps(saved[npc["id"]]),saved
            assert "Synthetic saved second draft" in json.dumps(saved[other["id"]]),saved
            assert "Synthetic discarded draft" not in json.dumps(saved),saved
            store("fresh-readback",opened)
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
    print("PASS: draft Cancel, Discard and Save navigation, mode and campaign close")


if __name__ == "__main__":
    main()
