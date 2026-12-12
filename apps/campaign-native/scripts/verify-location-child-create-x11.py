#!/usr/bin/python3
"""Actual explicit child Location creation and exact single-draft guards; no host proxy.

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
from PIL import Image, ImageChops
from presenter_mode_proof import return_gm_after_play

A, ACTION, COMPONENT, TEXT = common.A, common.ACTION, common.COMPONENT, common.TEXT
PROPERTIES, DBUS, REGISTRY = common.PROPERTIES, common.DBUS, common.REGISTRY
EDITABLE, ENABLED, FOCUSED = common.EDITABLE, common.ENABLED, common.FOCUSED
digest, connect, call, props = common.digest, common.connect, common.call, common.props
children, states, tree, wait, rpc = common.children, common.states, common.tree, common.wait, common.rpc
FIRST_CAMPAIGN = "Synthetic exact child location"
PUBLIC = "Public held guide"
CHILD = "Created exact child"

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
                # Observe a complete exact action reference before a single
                # dispatch. Never retry after sending the click.
                wait(lambda:keyed(key) if enabled(key) else None,key+" enabled")
                time.sleep(.18)
                def admitted():
                    ref=keyed(key)
                    if not ref or ENABLED not in states(access,ref):return None
                    actions=[call(access,ref,ACTION,"GetName",GLib.Variant("(i)",(i,)))[0]
                             for i in range(props(access,ref,ACTION)["NActions"])]
                    return (ref,actions.index("click")) if "click" in actions else None
                ref,index=wait(admitted,key+" enabled click interface")
                assert call(access,ref,ACTION,"DoAction",GLib.Variant("(i)",(index,)))[0],key
            def close(p,wid):
                xdo("windowactivate","--sync",wid)
                xdo("key","alt+F4")
                assert p.wait(timeout=30)==0,"normal native exit"
                wait(lambda:not window("Campaign Manager"),"GM window closed")
                child=report["launches"][-1]["sibling"]["pid"]
                def child_gone():
                    try:return not os.path.samefile(f"/proc/{child}/exe",host)
                    except FileNotFoundError:return True
                wait(child_gone,"sibling host exited")
            def seed():
                with subprocess.Popen([host,"serve"],env=env,stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True) as proc:
                    rev=serial=0
                    def call_host(method,params):
                        nonlocal rev,serial
                        serial+=1
                        proc.stdin.write(json.dumps(dict(jsonrpc="2.0",id=serial,method=method,params=params))+"\n");proc.stdin.flush()
                        result=json.loads(proc.stdout.readline());assert result["id"]==serial and "result" in result,result
                        value=result["result"]
                        if isinstance(value,dict):rev=value.get("revision",rev)
                        return value
                    def edit(method,**params):return call_host(method,dict(expectedRevision=rev,**params))
                    c=edit("campaign.new",name=FIRST_CAMPAIGN)["campaign"]
                    npc=edit("npc.create",name="Synthetic held guide")["npc"]
                    npc["presentation"]["playerDescription"]=PUBLIC
                    npc=edit("npc.update",npcId=npc["id"],presentation=npc["presentation"])["npc"]
                    parent=edit("location.create",name="Duplicate harbor")["location"]
                    parent["publicDescription"]="Exact parent marker"
                    parent=edit("location.update",location=parent)["location"]
                    other=edit("location.create",name="Duplicate harbor")["location"]
                    other["publicDescription"]="Other parent marker"
                    other=edit("location.update",location=other)["location"]
                    existing=edit("location.create",name="Other parent's retained child",parentId=other["id"])["location"]
                    edit("campaign.save",path=str(package))
                    ws=call_host("workspace.status",{})
                    def act(action):
                        nonlocal ws
                        ws=call_host("workspace.apply",dict(campaignId=c["id"],expectedWorkspaceRevision=ws["workspaceRevision"],action=action))
                        return ws["state"]["working"]["tree"]["activeTab"]
                    npc_tab=act(dict(kind="open",destination=dict(kind="record",recordKind="npc",recordId=npc["id"])))
                    parent_tab=act(dict(kind="open",destination=dict(kind="record",recordKind="location",recordId=parent["id"])))
                    other_tab=act(dict(kind="open",destination=dict(kind="record",recordKind="location",recordId=other["id"])))
                    act(dict(kind="focus",tabId=npc_tab))
                    act(dict(kind="saveLayout"))
                    baseline=call_host("campaign.inspect",{})["campaign"]
                    proc.stdin.close();assert proc.wait(timeout=8)==0
                    store("fixture-baseline",baseline)
                    return npc,parent,other,existing,parent_tab,other_tab,baseline
            def public_content():
                ref=native_ref("Player preview")
                return json.dumps(tree(access,ref,True)) if ref else ""
            def replace(key,text):
                def admitted():
                    ref=keyed(key)
                    if not ref or not {EDITABLE,ENABLED}.issubset(states(access,ref)):return None
                    if COMPONENT not in call(access,ref,A,"GetInterfaces")[0]:return None
                    return ref
                ref=wait(admitted,key+" exact editable input")
                assert call(access,ref,COMPONENT,"GrabFocus")[0]
                wait(lambda:(ref:=keyed(key)) and FOCUSED in states(access,ref),key+" focus")
                xdo("key","ctrl+a");time.sleep(.15)
                xdo("type","--clearmodifiers",text)
                wait(lambda:(ref:=keyed(key)) and call(access,ref,TEXT,"GetText",GLib.Variant("(ii)",(0,-1)))[0]==text,key+" exact text")
            def current_parent():
                return text_present("Exact parent marker") and not text_present("Other parent marker")
            def current_other():
                return text_present("Other parent marker") and not text_present("Exact parent marker")
            def open_child(name):
                wait(lambda:enabled("location-child-add"),"exact accepted parent add action")
                click("location-child-add")
                wait(lambda:enabled("location-child-name"),"local child draft")
                assert any(parent["id"] in row["name"] and "New child under" in row["name"] for row in rows())
                assert not enabled("location-child-confirm"),"empty name may not create"
                assert not enabled("dossier-edit"),"single active draft blocks second edit"
                replace("location-child-name",name)
                wait(lambda:enabled("location-child-confirm"),"valid exact child input")
            npc,parent,other,existing,parent_tab,other_tab,baseline=seed()
            p,gm_wid,gm,native_ref=start("open",True)
            click("open-campaign")
            wait(lambda:enabled("stage-npc"),"accepted held guide")
            click("stage-npc")
            click("play")
            player=wait(lambda:window("Player preview"),"actual player window")
            xdo("windowmove",player,2000,30)
            xdo("windowactivate","--sync",gm_wid)
            return_gm_after_play(access,gm)
            wait(lambda:PUBLIC in public_content(),"held NPC")
            click("pause")
            wait(lambda:enabled("resume") and not enabled("pause"),"paused output")
            xdo("mousemove",20,20);time.sleep(.3)
            held=capture(player,"held-before")
            click(f"t-tab-{parent_tab}")
            wait(lambda:current_parent() and enabled("location-child-add"),"exact duplicate parent")
            assert not keyed("location-link-children-0")
            open_child("Do not create on Save navigation")
            capture(gm_wid,"guarded-create-form")
            click(f"t-tab-{other_tab}")
            wait(lambda:enabled("draft-nav-cancel"),"one local draft navigation choice")
            capture(gm_wid,"navigation-prompt")
            click("draft-nav-save")
            wait(lambda:"Create or discard the new child Location explicitly" in (value("status") or "") and enabled("draft-nav-cancel"),"Save cannot infer child creation")
            click("draft-nav-cancel")
            wait(lambda:current_parent() and enabled("location-child-name"),"Cancel retains exact local form")
            assert call(access,keyed("location-child-name"),TEXT,"GetText",GLib.Variant("(ii)",(0,-1)))[0]=="Do not create on Save navigation"
            click("location-child-cancel")
            wait(lambda:enabled("location-child-add") and not keyed("location-child-name"),"explicit form Cancel")
            assert value("dirty-indicator")=="NATIVE RUNE" and not keyed("location-link-children-0")
            open_child("Discard via navigation")
            click(f"t-tab-{other_tab}")
            wait(lambda:enabled("draft-nav-discard"),"same one-draft prompt")
            click("draft-nav-discard")
            wait(lambda:current_other() and enabled("location-link-children-0"),"Discard navigates exact other parent")
            assert "Other parent's retained child" in value("location-link-children-0")
            click(f"t-tab-{parent_tab}")
            wait(lambda:current_parent() and enabled("location-child-add"),"exact original parent after discard")
            assert not keyed("location-link-children-0")
            open_child("  "+CHILD+"  ")
            click("location-child-confirm")
            wait(lambda:current_parent() and enabled("location-link-children-0") and not keyed("location-child-name")
                 and value("dirty-indicator")=="UNSAVED CHANGES","explicit one accepted child, still unsaved")
            assert CHILD in value("location-link-children-0")
            child_label=value("location-link-children-0")
            capture(gm_wid,"accepted-child-unsaved")
            click("dossier-undo")
            wait(lambda:current_parent() and not keyed("location-link-children-0"),"Undo the single child create")
            click("dossier-redo")
            wait(lambda:current_parent() and enabled("location-link-children-0"),"Redo exact child identity")
            assert value("location-link-children-0")==child_label
            click("location-link-children-0")
            wait(lambda:enabled("dossier-edit") and not current_parent() and text_present("Places within"),"read exact new child dossier")
            capture(gm_wid,"new-child-dossier")
            click("workspace-back")
            wait(lambda:current_parent() and enabled("location-link-children-0"),"Back to exact parent")
            click("save-campaign")
            wait(lambda:value("dirty-indicator")=="NATIVE RUNE","separate explicit Save")
            assert PUBLIC in public_content() and CHILD not in public_content()
            after=capture(player,"held-after")
            with Image.open(held) as a, Image.open(after) as b:
                assert ImageChops.difference(a.convert("RGB"),b.convert("RGB")).getbbox() is None
            click("stop");wait(lambda:not window("Player preview") and enabled("play"),"stopped output")
            close(p,gm_wid)
            opened,inspected,live,public,status=rpc(host,env,[
                ("campaign.open",dict(path=str(package),expectedRevision=0)),
                ("campaign.inspect",{}),
                ("presentation.live",{}),
                ("presentation.npc",dict(npcId=npc["id"])),
                ("presentation.status",{})])
            fresh=inspected["campaign"];assert fresh==opened["campaign"]
            assert fresh["locations"][:-1]==baseline["locations"] and len(fresh["locations"])==len(baseline["locations"])+1
            child=fresh["locations"][-1]
            assert child["name"]==CHILD and child["parentId"]==parent["id"] and child["partyKnowledge"]=="unknown",child
            assert child["id"] not in [r["id"] for r in baseline["locations"]] and child["id"] in child_label
            assert not any(r["name"] in ("Do not create on Save navigation","Discard via navigation") for r in fresh["locations"])
            expected=dict(baseline,locations=[*baseline["locations"],child],updatedAt=fresh["updatedAt"])
            assert fresh==expected
            assert public==dict(kind="npc",name=npc["name"],description=PUBLIC,portraitUrl=None)
            assert status["status"]=="stopped" and live is None
            store("fresh-readback",dict(campaign=inspected,child=child,live=live,public=public,status=status))
            report["passed"]=True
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
    print("PASS: exact child Location creation, one-draft navigation, Undo/Redo, separate Save and held privacy")


if __name__ == "__main__":
    main()
