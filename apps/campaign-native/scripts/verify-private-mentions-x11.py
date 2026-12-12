#!/usr/bin/python3
"""Actual v29 exact private rich-note mention and computed backlink navigation; no host proxy.

Pass exact sibling campaign-native path and new evidence directory.
Works with default-off optimized release and normal development binary.
"""
from importlib.util import spec_from_file_location, module_from_spec
from pathlib import Path
spec = spec_from_file_location("sibling_proof", Path(__file__).with_name("verify-optimized-candidate-x11.py"))
common = module_from_spec(spec)
spec.loader.exec_module(common)
from gi.repository import Gio, GLib
import argparse, hashlib, json, os, select, subprocess, tempfile, time

A, ACTION, COMPONENT, TEXT = common.A, common.ACTION, common.COMPONENT, common.TEXT
PROPERTIES, DBUS, REGISTRY = common.PROPERTIES, common.DBUS, common.REGISTRY
EDITABLE, ENABLED, FOCUSED = common.EDITABLE, common.ENABLED, common.FOCUSED
digest, connect, call, props = common.digest, common.connect, common.call, common.props
children, states, tree, wait, rpc = common.children, common.states, common.tree, common.wait, common.rpc
FIRST_CAMPAIGN = "Synthetic private mentions"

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
            def current_action(key, expected_name=None):
                ref=keyed(key)
                if not ref:return None
                name=props(access,ref).get("Name","")
                if expected_name is not None and name!=expected_name:return None
                if ENABLED not in states(access,ref):return None
                if ACTION not in call(access,ref,A,"GetInterfaces")[0]:return None
                actions=[call(access,ref,ACTION,"GetName",GLib.Variant("(i)",(i,)))[0]
                         for i in range(props(access,ref,ACTION)["NActions"])]
                if "click" not in actions:return None
                return ref,name,actions
            def enabled(key):
                return (ref:=keyed(key)) and ENABLED in states(access,ref)
            def value(key):
                ref = keyed(key)
                return props(access,ref).get("Name") if ref else None
            def text_present(text):
                return any(r["name"]==text for r in rows())
            def click(key):
                # Two observations of the same live Action, then an immediate
                # exact enabled/name/click recheck before one dispatch.
                first = wait(lambda:current_action(key),key+" enabled Action/click")
                time.sleep(.18)
                second = wait(lambda:current_action(key),key+" admitted Action/click")
                assert first[0]==second[0] and first[1:]==second[1:],(key,first,second)
                current=current_action(key,second[1])
                assert current is not None and current==second,(key,second,current)
                assert call(access,current[0],ACTION,"DoAction",GLib.Variant("(i)",(current[2].index("click"),)))[0],key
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
                    npc=edit("npc.create",name="Synthetic note owner")["npc"]
                    notes=[{"type":"p","children":[{"text":"PRIVATE source text"},{"type":"a","url":"https://example.invalid/not-a-record","children":[{"text":"Generic URL"}]}]},
                           {"type":"futureWidget","children":[{"text":"Opaque private content"}],"unknown":{"keep":[1,None]}}]
                    npc=edit("npc.update",npcId=npc["id"],notes=notes)["npc"]
                    faction=edit("faction.create",name="Duplicate guild")["faction"]
                    other=edit("faction.create",name="Duplicate guild")["faction"]
                    edit("campaign.save",path=str(package))
                    ws=call_host("workspace.status",{})
                    ws=call_host("workspace.apply",dict(campaignId=c["id"],expectedWorkspaceRevision=ws["workspaceRevision"],action=dict(kind="open",destination=dict(kind="record",recordKind="npc",recordId=npc["id"]))))
                    proc.stdin.close();assert proc.wait(timeout=8)==0
                    return npc,faction,other,c["id"]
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

            npc,faction,other,c_id=seed()
            p,gm_wid,gm,native_ref=start("open",True)
            click("open-campaign")
            wait(read_mode,"NPC read-only dossier")
            click("npc-edit")
            click("note-mentions-toggle")
            replace("mention-search",faction["id"])
            wait(lambda:enabled("mention-add-0"),"exact matching faction")
            assert faction["id"] in value("mention-add-0") and other["id"] not in value("mention-add-0")
            capture(gm_wid,"exact-target-picker")
            click("mention-add-0")
            wait(lambda:value("dirty-indicator")=="UNSAVED CHANGES","local mention draft")
            capture(gm_wid,"local-private-mention")
            state_dir=private/"state"/"ttrpg-gm-campaign-manager-recovery-v1"
            expected_document=[*npc["notes"],{"type":"p","children":[{
                "type":"campaign-record-mention-v1","target":{"kind":"faction","id":faction["id"]},
                "children":[{"text":faction["name"]}]}]}]
            expected_label=f'Npc {{ id: "{npc["id"]}" }}: NPC private note (local document JSON)'
            def exact_local_mention_snapshot():
                for candidate in state_dir.glob("auto-*.campaign-recovery.json"):
                    try:
                        raw=candidate.read_bytes()
                        data=json.loads(raw.decode("utf-8"))
                    except (OSError,ValueError):continue
                    body=data.get("data",{})
                    if body.get("campaign",{}).get("id")!=c_id:continue
                    accepted=next((n for n in body["campaign"].get("npcs",[]) if n.get("id")==npc["id"]),None)
                    if accepted is None or accepted.get("notes")!=npc["notes"]:continue
                    fields=body.get("draftFields",[])
                    local=[value for label,value in fields if label==expected_label]
                    if len(local)!=1:continue
                    try:document=json.loads(local[0])
                    except (TypeError,ValueError):continue
                    if document!=expected_document:continue
                    return dict(path=str(candidate),sha256=hashlib.sha256(raw).hexdigest(),ownerId=npc["id"],
                                noteLabel=expected_label,raw=raw)
                return None
            snapshot=wait(exact_local_mention_snapshot,"exact private automatic snapshot")
            # Preserve the exact parsed bytes of this disposable synthetic
            # snapshot so its evidence digest cannot refer to a newer file.
            artifact=out/"automatic-draft-snapshot.json"
            artifact.write_bytes(snapshot["raw"])
            assert digest(artifact)==snapshot["sha256"]
            report["automaticDraftSnapshot"]={k:v for k,v in snapshot.items() if k!="raw"}
            report["automaticDraftSnapshot"]["artifact"]=artifact.name
            first=wait(lambda:current_action("apply","Apply to campaign"),"Apply enabled after snapshot")
            time.sleep(.18)
            second=wait(lambda:current_action("apply","Apply to campaign"),"Apply stable after snapshot")
            assert first==second,(first,second)
            current=current_action("apply","Apply to campaign")
            assert current==second,(second,current)
            assert digest(Path(snapshot["path"]))==snapshot["sha256"]
            assert call(access,current[0],ACTION,"DoAction",GLib.Variant("(i)",(current[2].index("click"),)))[0],"apply"
            report["applyDispatch"]={"ref":list(current[0]),"name":current[1],"action":"click",
                                     "snapshotSha256":snapshot["sha256"],"dispatchedOnce":True}
            wait(read_mode,"accepted note")
            click("save-campaign")
            wait(lambda:value("dirty-indicator")=="NATIVE RUNE","owner Save")
            marker_key="npc-notes-mention-2-c0"
            wait(lambda:enabled(marker_key),"inline clickable exact mention")
            capture(gm_wid,"inline-mention")
            click(marker_key)
            wait(lambda:enabled("dossier-edit"),"exact linked faction dossier")
            click("note-backlinks-load")
            wait(lambda:enabled("note-backlink-0"),"private computed backlink")
            assert "Synthetic note owner" in value("note-backlink-0")
            capture(gm_wid,"computed-backlink")
            click("note-backlink-0")
            wait(read_mode,"backlink opens exact source")
            close(p,gm_wid)
            opened,public,backlinks,none=rpc(host,env,[
                ("campaign.open",dict(path=str(package),expectedRevision=0)),
                ("presentation.npc",dict(npcId=npc["id"])),
                ("record.backlinks",dict(kind="faction",targetId=faction["id"],noteMentionsOnly=True)),
                ("record.backlinks",dict(kind="faction",targetId=other["id"],noteMentionsOnly=True))])
            saved=opened["campaign"]["npcs"][0]["notes"]
            assert saved==expected_document
            assert backlinks["total"]==1 and backlinks["edges"][0]["source"]["id"]==npc["id"]
            assert none["total"]==0 and "PRIVATE" not in json.dumps(public) and faction["id"] not in json.dumps(public)
            store("fresh-readback",dict(campaign=opened,public=public,backlinks=backlinks,namesake=none))
            p,gm_wid,gm,native_ref=start("reopen",True)
            click("open-campaign");wait(read_mode,"fresh note read")
            wait(lambda:enabled(marker_key),"fresh inline clickable mention")
            capture(gm_wid,"fresh-inline-mention")

            # Stage this already-saved public NPC once and pause it before any
            # private-note edit. The current-action helper admits exactly one
            # click per action and rechecks the same live AT-SPI ref/name.
            click("stage-npc")
            click("play")
            player_wid=wait(lambda:window("Player preview"),"staged Player window")
            player_ref=wait(lambda:native_ref("Player preview"),"exact Player accessibility window")
            xdo("windowsize",player_wid,1450,1050)
            xdo("windowmove",player_wid,1730,80)
            xdo("windowactivate","--sync",gm_wid)
            click("pause")
            wait(lambda:value("presenter-status")=="Paused • Live held","Player output paused and held")
            capture(player_wid,"held-before-private-note-edit")
            held_before=(out/"held-before-private-note-edit.png").read_bytes()
            held_tree=tree(access,player_ref,True)
            held_json=json.dumps(held_tree,ensure_ascii=False)
            assert "PRIVATE" not in held_json and npc["id"] not in held_json and faction["id"] not in held_json
            assert any(r["name"]==npc["name"] for r in held_tree),"held Player shows staged public NPC"
            def assert_player_held(label):
                capture(player_wid,label)
                assert (out/(label+".png")).read_bytes()==held_before,(label,"held Player pixels changed")
                current=tree(access,player_ref,True)
                assert current==held_tree,(label,"held Player accessibility tree changed")
                raw=json.dumps(current,ensure_ascii=False)
                assert "PRIVATE" not in raw and npc["id"] not in raw and faction["id"] not in raw
                report.setdefault("heldPlayerChecks",[]).append(dict(label=label,pixelsSha256=hashlib.sha256((out/(label+".png")).read_bytes()).hexdigest(),treeSha256=hashlib.sha256(json.dumps(current,sort_keys=True,ensure_ascii=False).encode()).hexdigest(),sameAsPausedBaseline=True))

            # Reopen restores the saved Presenter workspace. Return to the GM
            # workspace explicitly while the paused Player remains held; do
            # not retry an unavailable edit control from Presenter mode.
            click("shell-mode-gm")
            wait(lambda:enabled("npc-edit"),"GM workspace exposes NPC dossier edit")
            assert_player_held("held-after-return-to-gm")

            # Existing accepted canonical mention is the only editable shape
            # admitted here. Verify explicit confirmation, cancellation,
            # session-only Undo, then a second explicit removal through the
            # normal owner Apply and campaign Save boundaries.
            click("npc-edit")
            click("npc-notes-structure-toggle")
            mention_block_key="npc-notes-select-block-2"
            wait(lambda:enabled(mention_block_key),"exact accepted mention block control")
            click(mention_block_key)
            click("npc-notes-arm-remove-2")
            wait(lambda:enabled("npc-notes-confirm-remove-2"),"explicit accepted-block confirmation")
            reselect=wait(lambda:current_action(mention_block_key,"Reselect block"),"current exact reselect action")
            capture(gm_wid,"mention-removal-confirmation")
            click(mention_block_key)
            wait(lambda:enabled("npc-notes-arm-remove-2") and not enabled("npc-notes-confirm-remove-2"),"reselection cancels armed removal")
            assert value("dirty-indicator")=="NATIVE RUNE","Reselect must not mutate owner draft"
            assert enabled(mention_block_key),"Reselect must retain exact mention block"
            report["mentionRemovalCancel"]={"confirmedActionOffered":True,"cancelledByReselect":True,"reselectAction":reselect[1],"mentionBlockRetained":True}

            click("npc-notes-arm-remove-2")
            click("npc-notes-confirm-remove-2")
            wait(lambda:value("dirty-indicator")=="UNSAVED CHANGES","confirmed removal staged locally")
            wait(lambda:not enabled(mention_block_key),"confirmed mention block removal")
            assert_player_held("held-after-local-removal")
            click("npc-notes-structure-undo")
            wait(lambda:enabled(mention_block_key),"session Undo restores exact mention block")
            report["mentionRemovalUndo"]={"removedOnce":True,"undoRestoredExactBlock":True,"scope":"session-only"}

            click(mention_block_key)
            click("npc-notes-arm-remove-2")
            click("npc-notes-confirm-remove-2")
            wait(lambda:value("dirty-indicator")=="UNSAVED CHANGES","final removal staged locally")
            wait(lambda:not enabled(mention_block_key),"final exact mention block removal")
            capture(gm_wid,"mention-removed-local")
            applied=wait(lambda:current_action("apply","Apply to campaign"),"Apply after mention removal")
            time.sleep(.18)
            assert current_action("apply","Apply to campaign")==applied,"Apply action remains current"
            assert call(access,applied[0],ACTION,"DoAction",GLib.Variant("(i)",(applied[2].index("click"),)))[0],"apply removal"
            wait(read_mode,"owner Apply after mention removal")
            assert_player_held("held-after-owner-apply")
            click("save-campaign")
            wait(lambda:value("dirty-indicator")=="NATIVE RUNE","explicit campaign Save after mention removal")
            assert_player_held("held-after-campaign-save")
            xdo("windowactivate","--sync",gm_wid)
            click("stop")
            wait(lambda:not window("Player preview"),"explicit Stop closes held Player")
            report["heldPlayerStop"]={"oneStopDispatch":True,"windowClosed":True,"previouslyPaused":True}
            close(p,gm_wid)
            final,public,removed_backlinks,_=rpc(host,env,[
                ("campaign.open",dict(path=str(package),expectedRevision=0)),
                ("presentation.npc",dict(npcId=npc["id"])),
                ("record.backlinks",dict(kind="faction",targetId=faction["id"],noteMentionsOnly=True)),
                ("record.backlinks",dict(kind="faction",targetId=other["id"],noteMentionsOnly=True))])
            final_notes=final["campaign"]["npcs"][0]["notes"]
            assert final_notes==npc["notes"],"Save persists exact base note and opaque/private generic-link siblings"
            assert removed_backlinks["total"]==0,"computed private backlink disappears after explicit removal and Save"
            assert "PRIVATE" not in json.dumps(public) and faction["id"] not in json.dumps(public),"private mention remains absent from player projection"
            store("post-removal-readback",dict(campaign=final,public=public,backlinks=removed_backlinks))
            report["mentionRemovalSaved"]={"notesEqualOriginalIncludingOpaqueSibling":True,"backlinksTotal":0,"playerProjectionPrivate":True}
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
    print("PASS: exact private mention authored, inline navigation, computed backlink, fresh reopen and player privacy")


if __name__ == "__main__":
    main()
