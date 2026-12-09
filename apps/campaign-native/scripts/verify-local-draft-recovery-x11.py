#!/usr/bin/python3
"""Actual automatic crash recovery after killing the native app and sibling host; no host proxy.

Pass exact sibling campaign-native path and new evidence directory.
Works with default-off optimized release and normal development binary.
Use --npc-text-rehydrate to verify explicit local NPC text rehydration;
use --dossier-rehydrate location or faction for exact dossier text/parent recovery;
use --item-rehydrate for typed existing Item property and metadata recovery;
the default path keeps the existing mixed/private-note review/discard proof.
"""
from importlib.util import spec_from_file_location, module_from_spec
from pathlib import Path
spec = spec_from_file_location("sibling_proof", Path(__file__).with_name("verify-optimized-candidate-x11.py"))
common = module_from_spec(spec)
spec.loader.exec_module(common)
from gi.repository import Gio, GLib
import argparse, copy, json, os, select, subprocess, tempfile, time
import signal

A, ACTION, COMPONENT, TEXT = common.A, common.ACTION, common.COMPONENT, common.TEXT
PROPERTIES, DBUS, REGISTRY = common.PROPERTIES, common.DBUS, common.REGISTRY
EDITABLE, ENABLED, FOCUSED = common.EDITABLE, common.ENABLED, common.FOCUSED
digest, connect, call, props = common.digest, common.connect, common.call, common.props
children, states, tree, wait, rpc = common.children, common.states, common.tree, common.wait, common.rpc
FIRST_CAMPAIGN = "Synthetic combined first save"
FIRST_NPC = "Synthetic Rook"
FIRST_PUBLIC = "A trusted guide."
FIRST_NOTE = "PRIVATE first saved clue"

def seed_record(host, env, package, kind, cwd):
    """Create only a disposable package, with exact accepted owner and workspace."""
    with subprocess.Popen([host,"serve"],env=env,cwd=cwd,stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE,text=True) as p:
        revision=serial=0
        def call(method,**params):
            nonlocal revision,serial
            serial+=1
            p.stdin.write(json.dumps(dict(jsonrpc="2.0",id=serial,method=method,params=params))+"\n")
            p.stdin.flush()
            assert select.select([p.stdout],[],[],30)[0],method
            reply=json.loads(p.stdout.readline())
            assert reply["id"]==serial and "result" in reply,reply
            result=reply["result"]
            if isinstance(result,dict):revision=result.get("revision",revision)
            return result
        def edit(method,**params):return call(method,expectedRevision=revision,**params)
        cid=edit("campaign.new",name="Synthetic item recovery" if kind=="item" else "Synthetic dossier recovery")["campaign"]["id"]
        parent=None
        if kind=="location":
            old_parent=edit("location.create",name="Synthetic old parent")["location"]
            parent=edit("location.create",name="Synthetic new parent")["location"]
            record=edit("location.create",name="Synthetic dossier",parentId=old_parent["id"])["location"]
            record.update(publicDescription="Old public place",gmNotes="PRIVATE saved clue",tags=["old tag"])
        elif kind=="faction":
            record=edit("faction.create",name="Synthetic dossier")["faction"]
            record.update(description="Old public faction",gmNotes="PRIVATE saved clue")
        else:
            assert kind=="item"
            definitions=[
                dict(id="cost",label="Cost",kind="number",options=[]),
                dict(id="charged",label="Charged",kind="checkbox",options=[]),
                dict(id="quality",label="Quality",kind="choice",options=[dict(id="plain",label="Plain"),dict(id="fine",label="Fine")]),
                dict(id="inscription",label="Inscription",kind="text",options=[]),
                dict(id="optional",label="Optional",kind="text",options=[]),
                dict(id="null-value",label="Null value",kind="text",options=[]),
                dict(id="dormant",label="Dormant",kind="text",options=[]),
            ]
            record=edit("item.create",name="PRIVATE synthetic item")["item"]
            record.update(description="Old private item description",gmNotes="PRIVATE saved clue",
                          values={"cost":5,"charged":True,"quality":"plain","inscription":"Old inscription","null-value":None})
            record=edit("item.update",item=record,newFields=definitions)["item"]
            target=dict(kind="item",id=record["id"])
            edit("record.publicCard.set",target=target,card=dict(title="Public saved card",description="Public approved card text"))
            edit("record.publicCard.reveal",target=target,revealed=True)
            record=call("item.get",itemId=record["id"])["item"]
        if kind!="item":record=edit(kind+".update",**{kind:record})[kind]
        edit("campaign.save",path=str(package))
        ws=call("workspace.status")
        for action in (dict(kind="open",destination=dict(kind="record",recordKind=kind,recordId=record["id"])),
                       dict(kind="saveLayout")):
            ws=call("workspace.apply",campaignId=cid,expectedWorkspaceRevision=ws["workspaceRevision"],action=action)
        baseline=call("campaign.inspect")["campaign"]
        p.stdin.close()
        assert p.wait(timeout=15)==0
        return baseline,record,parent

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("native", type=Path)
    parser.add_argument("evidence", type=Path)
    modes=parser.add_mutually_exclusive_group()
    modes.add_argument("--npc-text-rehydrate", action="store_true")
    modes.add_argument("--dossier-rehydrate", choices=("location","faction"))
    modes.add_argument("--item-rehydrate", action="store_true")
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
    report = dict(candidate=hashes, script=digest(Path(__file__)), helper=digest(Path(common.__file__)), launches=[], scope="private X11, no host proxy; not physical display certification", npcTextRehydrate=args.npc_text_rehydrate, dossierRehydrate=args.dossier_rehydrate, itemRehydrate=args.item_rehydrate)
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
            screen="3200x2800x24" if args.item_rehydrate else "3200x2300x24"
            display = launch([xvfb,"-displayfd","1","-screen","0",screen,"-nolisten","tcp","-ac"],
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
                xdo("windowsize",wid,1900,2600 if args.item_rehydrate else 2100)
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
                # Observe the entire enabled click interface before dispatch.
                # Remount during observation is retryable; dispatch is not.
                wait(lambda:keyed(key) if enabled(key) else None,key+" enabled")
                time.sleep(.18)
                def admitted():
                    ref = keyed(key)
                    if not ref or ENABLED not in states(access,ref):
                        return None
                    actions = [call(access,ref,ACTION,"GetName",GLib.Variant("(i)",(i,)))[0]
                               for i in range(props(access,ref,ACTION)["NActions"])]
                    if key=="restore-dossier-text-draft":
                        if actions.count("click")!=1 or keyed(key)!=ref or ENABLED not in states(access,ref):
                            return None
                        current_actions=[call(access,ref,ACTION,"GetName",GLib.Variant("(i)",(i,)))[0]
                                         for i in range(props(access,ref,ACTION)["NActions"])]
                        if current_actions!=actions or keyed(key)!=ref or ENABLED not in states(access,ref):
                            return None
                    return (ref,actions.index("click")) if "click" in actions else None
                ref,index = wait(admitted,key+" enabled click interface")
                # Observation is retryable before this one dispatch; never
                # repeat an action even if its expected UI transition fails.
                assert call(access,ref,ACTION,"DoAction",GLib.Variant("(i)",(index,)))[0],key
                if key=="restore-dossier-text-draft":
                    store("dossier-restore-admission",dict(key=key,ref=list(ref),actionIndex=index,singleDispatch=True))
            def exact_input(key, text):
                ref = keyed(key)
                return ref and EDITABLE in states(access,ref) and call(access,ref,TEXT,"GetText",GLib.Variant("(ii)",(0,-1)))[0]==text
            def replace(key,text,expected_empty_accessible_name=None):
                def editable_component_ref():
                    candidate = keyed(key)
                    if (not candidate or ENABLED not in states(access,candidate)
                            or EDITABLE not in states(access,candidate)):
                        return None
                    if (expected_empty_accessible_name is not None
                            and props(access,candidate).get("Name") != expected_empty_accessible_name):
                        return None
                    return candidate
                ref = wait(editable_component_ref,key+" enabled editable component")
                assert EDITABLE in states(access,ref)
                assert call(access,ref,COMPONENT,"GrabFocus")[0]
                wait(lambda:FOCUSED in states(access,keyed(key)),key+" focused")
                def editable_text_ref():
                    focused_ref = keyed(key)
                    if (not focused_ref or FOCUSED not in states(access,focused_ref)
                            or EDITABLE not in states(access,focused_ref)):
                        return None
                    if TEXT not in call(access,focused_ref,A,"GetInterfaces")[0]:
                        return None
                    return focused_ref
                interfaces = call(access,keyed(key),A,"GetInterfaces")[0]
                if expected_empty_accessible_name is not None:
                    if TEXT in interfaces:
                        assert call(
                            access,keyed(key),TEXT,"GetText",GLib.Variant("(ii)",(0,-1))
                        )[0] == "", key+" expected empty before input"
                    # These synthetic setup steps prove an initially empty field.
                    # Some Rune fields expose Text before input; others publish it
                    # only after typing. In both cases require exact full text
                    # before the caller can dispatch the next action.
                    xdo("type","--clearmodifiers","--delay","50",text)
                    def exact_materialized_input():
                        current = keyed(key)
                        if (not current or FOCUSED not in states(access,current)
                                or TEXT not in call(access,current,A,"GetInterfaces")[0]):
                            return False
                        return call(
                            access,current,TEXT,"GetText",GLib.Variant("(ii)",(0,-1))
                        )[0] == text
                    wait(exact_materialized_input,key+" exact input after empty-field entry")
                    return
                wait(editable_text_ref,key+" focused editable text interface")
                previous = call(access,keyed(key),TEXT,"GetText",GLib.Variant("(ii)",(0,-1)))[0]
                xdo("key","ctrl+a")
                def selected_previous():
                    focused_ref = keyed(key)
                    if not focused_ref or FOCUSED not in states(access,focused_ref):
                        return False
                    if TEXT not in call(access,focused_ref,A,"GetInterfaces")[0]:
                        return False
                    value = call(access,focused_ref,TEXT,"GetText",GLib.Variant("(ii)",(0,-1)))[0]
                    count = call(access,focused_ref,TEXT,"GetNSelections")[0]
                    if previous == "":
                        return value == previous and count == 0
                    if count != 1:
                        return False
                    start, end = call(
                        access,focused_ref,TEXT,"GetSelection",GLib.Variant("(i)",(0,))
                    )
                    selected = call(
                        access,focused_ref,TEXT,"GetText",GLib.Variant("(ii)",(start,end))
                    )[0]
                    return selected == previous and start == 0 and end == len(previous)
                wait(selected_previous,key+" exact prior-text selection")
                xdo("type","--clearmodifiers","--delay","50",text)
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

            if args.item_rehydrate:
                baseline,record,_=seed_record(host,env,package,"item",private/"caller")
                store("baseline",baseline)
                accepted_description="Accepted B private item description"
                local_name="Recovered private item"
                local_note="PRIVATE unapplied item clue"
                reviewed_note=local_note+" (reviewed)"
                hidden="Retain hidden inscription"
                latent="Retain latent optional text"
                accepted_items=copy.deepcopy(baseline["items"])
                accepted_items[0]["description"]=accepted_description
                def item_read():
                    return enabled("item-edit") and not keyed("item-name") and keyed("item-read-field-0-value")
                def source_readback(label):
                    opened,inspected,status,live=rpc(host,env,[
                        ("campaign.open",dict(path=str(package),expectedRevision=0)),
                        ("campaign.inspect",{}),("presentation.status",{}),("presentation.live",{})])
                    assert opened==inspected and opened["campaign"]==baseline
                    assert status["status"]=="stopped" and live is None
                    store(label,dict(campaign=inspected,status=status,live=live))
                p,gm_wid,gm,native_ref=start("saved-item",True)
                click("open-campaign")
                wait(lambda:item_read() and text_present("PRIVATE synthetic item"),"exact seeded item page")
                click("item-edit")
                replace("item-description",accepted_description)
                click("item-apply")
                wait(lambda:item_read() and text_present(accepted_description),"B accepted but unsaved")
                assert value("dirty-indicator")=="UNSAVED CHANGES"
                click("item-edit")
                replace("item-name",local_name)
                replace("item-gm-notes",local_note)
                replace("item-field-0-value","1e")
                click("item-field-1-false")
                click("item-field-2-choice-1")
                replace("item-field-3-value",hidden);click("item-field-3-unset")
                click("item-field-4-set")
                click("item-field-5-set")
                click("item-field-6-set");replace("item-field-6-value",latent,"Value");click("item-field-6-unset")
                state_dir=private/"state"/"ttrpg-gm-campaign-manager-recovery-v1"
                def checkpoint(note,number,cid=None):
                    expected_buffers={
                        "cost":dict(kind="number",set=True,input=number),
                        "charged":dict(kind="checkbox",set=True,value=False),
                        "quality":dict(kind="choice",set=True,optionId="fine"),
                        "inscription":dict(kind="text",set=False,input=hidden),
                        "optional":dict(kind="text",set=True,input=""),
                        "null-value":dict(kind="text",set=True,input=""),
                        "dormant":dict(kind="text",set=False,input=latent),
                    }
                    for candidate in state_dir.glob("auto-*.campaign-recovery.json"):
                        try:payload=json.loads(candidate.read_text())["data"]
                        except (OSError,ValueError):continue
                        fields=payload.get("draftFields",[])
                        if not fields or fields[-1][0]!="Native item typed draft recovery v1":
                            continue
                        envelope=json.loads(fields[-1][1])
                        metadata={row["field"]:row["input"] for row in envelope["metadata"]}
                        props={row["id"]:row for row in envelope["properties"]}
                        if metadata!=dict(name=local_name,gmNotes=note) or {key:row["buffer"] for key,row in props.items()}!=expected_buffers:
                            continue
                        if cid is not None and payload["campaign"]["id"]==cid:
                            continue
                        assert envelope["id"]==record["id"] and props["optional"]["accepted"]==dict(presence="missing")
                        assert props["null-value"]["accepted"]==dict(presence="present",value=None)
                        assert list(props)==[row["id"] for row in baseline["itemFields"]]
                        assert payload["campaign"]["items"]==accepted_items and payload["campaign"]["itemFields"]==baseline["itemFields"]
                        assert local_name not in json.dumps(payload["campaign"]) and local_note not in json.dumps(payload["campaign"])
                        return candidate,payload
                    return None
                snapshot,payload=wait(lambda:checkpoint(local_note,"1e"),"complete typed Item C separate from B")
                snapshot_digest=digest(snapshot)
                snapshot_mtime=snapshot.stat().st_mtime_ns
                original_id=payload["campaign"]["id"]
                store("captured-checkpoint",payload);capture(gm_wid,"unapplied-item")
                child=report["launches"][-1]["sibling"]["pid"]
                os.kill(child,signal.SIGKILL);p.kill();p.wait(timeout=10)
                wait(lambda:not window("Campaign Manager"),"abrupt termination")
                source_readback("unchanged-source")
                assert digest(snapshot)==snapshot_digest
                p,gm_wid,gm,native_ref=start("item-recovery-discovery")
                wait(lambda:enabled("toggle-recovery"),"empty recovery controls")
                click("toggle-recovery");click("recovery-auto-list")
                wait(lambda:enabled("recovery-auto-0"),"discovered automatic Item snapshot")
                click("recovery-auto-0");click("recovery-inspect")
                wait(lambda:enabled("recovery-arm"),"verified recovery inspection")
                click("recovery-arm");click("recovery-confirm")
                wait(lambda:enabled("restore-item-typed-draft"),"exact item recovery offer")
                assert not enabled("save-campaign") and not keyed("restore-npc-text-draft") and not keyed("restore-dossier-text-draft")
                assert digest(snapshot)==snapshot_digest
                capture(gm_wid,"retained-item-review")
                click("restore-item-typed-draft")
                wait(lambda:not keyed("retired-host-texts") and exact_input("item-name",local_name)
                     and exact_input("item-gm-notes",local_note)
                     and exact_input("item-description",accepted_description)
                     and exact_input("item-field-0-value","1e"),"exact local Item recovery including invalid raw number")
                assert not keyed("item-field-3-value") and not keyed("item-field-6-value")
                # An empty Rune input may not expose the AT-SPI Text interface.
                # Require both exact mounted editable controls; their complete
                # raw empty values are checked by the separate post-restore C
                # checkpoint and final independent campaign readback below.
                for key in ("item-field-4-value","item-field-5-value"):
                    assert EDITABLE in states(access,keyed(key)),key
                click("item-field-3-set")
                wait(lambda:exact_input("item-field-3-value",hidden),"hidden inscription retained when reenabled")
                click("item-field-3-unset")
                click("item-field-6-set")
                wait(lambda:exact_input("item-field-6-value",latent),"latent unset text retained when reenabled")
                capture(gm_wid,"restored-latent-input")
                click("item-field-6-unset")
                detached=out/"restored.campaign"
                assert not detached.exists() and not window("Player preview")
                replace("item-field-0-value","0")
                replace("item-gm-notes",reviewed_note)
                _,detached_payload=wait(lambda:checkpoint(reviewed_note,"0",original_id),"reviewed typed C still separate from exact B")
                store("rehydrated-checkpoint",detached_payload)
                click("item-apply")
                wait(lambda:item_read() and text_present(local_name) and text_present(reviewed_note),"explicit item Apply")
                assert value("dirty-indicator")=="UNSAVED CHANGES" and not detached.exists() and not window("Player preview")
                capture(gm_wid,"applied-item-before-save")
                replace("save-path",str(detached),"New package folder path");click("save-campaign")
                wait(lambda:detached.is_dir() and value("dirty-indicator")=="NATIVE RUNE","explicit detached Save")
                close(p,gm_wid)
                expected=copy.deepcopy(accepted_items)
                expected[0].update(name=local_name,gmNotes=reviewed_note,
                                   values={"cost":0,"charged":False,"quality":"fine","optional":"","null-value":""})
                restored,status,live,card=rpc(host,env,[
                    ("campaign.open",dict(path=str(detached),expectedRevision=0)),
                    ("presentation.status",{}),("presentation.live",{}),
                    ("record.publicCard.get",dict(target=dict(kind="item",id=record["id"])))])
                assert restored["campaign"]["id"]!=original_id and restored["campaign"]["items"]==expected
                assert restored["campaign"]["itemFields"]==baseline["itemFields"]
                assert status["status"]=="stopped" and live is None
                assert card["publicCard"]==record["publicCard"]==dict(title="Public saved card",description="Public approved card text",revealed=True)
                assert local_name not in json.dumps(card) and local_note not in json.dumps(card)
                store("detached-readback",dict(campaign=restored,status=status,live=live,card=card))
                source_readback("source-final")
                # More typed edits may create enough newer automatic checkpoints
                # to legitimately evict the original from the bounded five-file
                # store. It was verified unchanged through explicit restore.
                # Require exact immutability if retained, otherwise prove the
                # expected retention policy rather than treating any loss as OK.
                auto,=rpc(host,env,[("recovery.autoList",{})])
                kept=[Path(row["path"]) for row in auto["snapshots"]]
                assert not auto["warnings"] and 0 < len(kept) <= 5
                assert set(kept)==set(state_dir.glob("auto-*.campaign-recovery.json"))
                if snapshot.exists():
                    assert snapshot in kept and digest(snapshot)==snapshot_digest
                else:
                    assert len(kept)==5 and all(path.stat().st_mtime_ns>=snapshot_mtime for path in kept)
                    assert any(row["campaignId"]==restored["campaign"]["id"] for row in auto["snapshots"])
                store("automatic-retention",dict(originalDigest=snapshot_digest,originalRetained=snapshot.exists(),verified=auto))
                report["passed"]=True
                print("PASS: exact detached typed Item metadata/property recovery, explicit Apply/Save, unchanged source and separate public card")
                return

            if args.dossier_rehydrate:
                kind=args.dossier_rehydrate
                # One independently seeded saved A, one explicit unsaved B
                # authoring edit, then exact still-local C dossier fields.
                baseline,record,parent=seed_record(host,env,package,kind,private/"caller")
                store("baseline",baseline)
                plural="locations" if kind=="location" else "factions"
                public_key="publicDescription" if kind=="location" else "description"
                accepted_public="Accepted B public description"
                local_name="Recovered synthetic dossier"
                local_note="PRIVATE unapplied dossier clue"
                reviewed_note=local_note+" (reviewed)"
                local_tags="draft tag"
                accepted_records=copy.deepcopy(baseline[plural])
                owner=next(r for r in accepted_records if r["id"]==record["id"])
                owner[public_key]=accepted_public
                def dossier_read():
                    return enabled("dossier-edit") and not keyed("dossier-name")
                def source_readback(label):
                    opened,inspected,status,live=rpc(host,env,[
                        ("campaign.open",dict(path=str(package),expectedRevision=0)),
                        ("campaign.inspect",{}),("presentation.status",{}),("presentation.live",{})])
                    assert opened==inspected and opened["campaign"]==baseline
                    assert status["status"]=="stopped" and live is None
                    store(label,dict(campaign=inspected,status=status,live=live))
                p,gm_wid,gm,native_ref=start("saved-dossier",True)
                click("open-campaign")
                wait(lambda:dossier_read() and text_present("Synthetic dossier"),"seeded exact dossier page")
                click("dossier-edit")
                replace("dossier-public-description",accepted_public)
                click("dossier-apply")
                wait(lambda:dossier_read() and text_present(accepted_public),"B accepted but unsaved")
                assert value("dirty-indicator")=="UNSAVED CHANGES"
                click("dossier-edit")
                replace("dossier-name",local_name)
                replace("dossier-gm-notes",local_note)
                if parent:
                    replace("dossier-tags",local_tags)
                    click("dossier-parent-option-"+parent["id"])
                    wait(lambda:value("dossier-parent-label")=="Draft parent: Synthetic new parent","exact new parent draft")
                state_dir=private/"state"/"ttrpg-gm-campaign-manager-recovery-v1"
                def checkpoint(note,cid=None):
                    for candidate in state_dir.glob("auto-*.campaign-recovery.json"):
                        try:payload=json.loads(candidate.read_text())["data"]
                        except (OSError,ValueError):continue
                        fields=payload.get("draftFields",[])
                        if not fields or fields[-1][0]!="Native dossier text draft recovery v1":
                            continue
                        envelope=json.loads(fields[-1][1])
                        values={row["field"]:row["input"] for row in envelope["fields"]}
                        if values.get("name")!=local_name or values.get("gmNotes")!=note:
                            continue
                        if cid is not None and payload["campaign"]["id"]==cid:
                            continue
                        assert envelope["kind"]==kind and envelope["id"]==record["id"]
                        if parent:
                            if values.get("tags")!=local_tags or envelope["parent"] is None:
                                continue
                            assert envelope["parent"]==dict(baseline=record["parentId"],input=parent["id"])
                        else:
                            assert envelope["parent"] is None
                        assert payload["campaign"][plural]==accepted_records
                        assert local_name not in json.dumps(payload["campaign"]) and local_note not in json.dumps(payload["campaign"])
                        return candidate,payload
                    return None
                snapshot,payload=wait(lambda:checkpoint(local_note),"complete separate B and C dossier checkpoint")
                snapshot_digest=digest(snapshot)
                original_id=payload["campaign"]["id"]
                store("captured-checkpoint",payload)
                capture(gm_wid,"unapplied-dossier")
                child=report["launches"][-1]["sibling"]["pid"]
                os.kill(child,signal.SIGKILL)
                p.kill();p.wait(timeout=10)
                wait(lambda:not window("Campaign Manager"),"abrupt termination")
                source_readback("unchanged-source")
                assert digest(snapshot)==snapshot_digest
                p,gm_wid,gm,native_ref=start("dossier-recovery-discovery")
                wait(lambda:enabled("toggle-recovery"),"empty recovery controls")
                click("toggle-recovery")
                click("recovery-auto-list")
                wait(lambda:enabled("recovery-auto-0"),"discovered automatic snapshot")
                click("recovery-auto-0")
                click("recovery-inspect")
                wait(lambda:enabled("recovery-arm"),"verified recovery inspection")
                click("recovery-arm");click("recovery-confirm")
                wait(lambda:enabled("restore-dossier-text-draft"),"exact dossier recovery offer")
                assert not enabled("save-campaign") and not keyed("restore-npc-text-draft")
                capture(gm_wid,"retained-dossier-review")
                click("restore-dossier-text-draft")
                wait(lambda:not keyed("retired-host-texts") and exact_input("dossier-name",local_name)
                     and exact_input("dossier-gm-notes",local_note)
                     and exact_input("dossier-public-description",accepted_public),"exact local dossier rehydration")
                if parent:
                    assert exact_input("dossier-tags",local_tags)
                    assert value("dossier-parent-label")=="Draft parent: Synthetic new parent"
                detached=out/"restored.campaign"
                assert not detached.exists() and not window("Player preview")
                capture(gm_wid,"rehydrated-dossier")
                replace("dossier-gm-notes",reviewed_note)
                _,detached_payload=wait(lambda:checkpoint(reviewed_note,original_id),"reviewed local C still separate from unchanged B")
                store("rehydrated-checkpoint",detached_payload)
                click("dossier-apply")
                wait(lambda:dossier_read() and text_present(local_name) and text_present(reviewed_note),"explicit dossier Apply")
                assert value("dirty-indicator")=="UNSAVED CHANGES" and not detached.exists() and not window("Player preview")
                capture(gm_wid,"applied-dossier-before-save")
                replace("save-path",str(detached),"New package folder path");click("save-campaign")
                wait(lambda:detached.is_dir() and value("dirty-indicator")=="NATIVE RUNE","explicit detached Save")
                close(p,gm_wid)
                expected=copy.deepcopy(accepted_records)
                owner=next(r for r in expected if r["id"]==record["id"])
                owner.update(name=local_name,gmNotes=reviewed_note)
                if parent:owner.update(parentId=parent["id"],tags=[local_tags])
                restored,status,live,public=rpc(host,env,[
                    ("campaign.open",dict(path=str(detached),expectedRevision=0)),
                    ("presentation.status",{}),("presentation.live",{}),
                    ("presentation."+kind,{kind+"Id":record["id"]})])
                assert restored["campaign"]["id"]!=original_id and restored["campaign"][plural]==expected
                assert status["status"]=="stopped" and live is None
                assert public==dict(kind=kind,name=local_name,description=accepted_public,imageUrl=None),public
                assert local_note not in json.dumps(public)
                store("detached-readback",dict(campaign=restored,status=status,live=live,public=public))
                source_readback("source-final")
                assert digest(snapshot)==snapshot_digest
                report["passed"]=True
                print("PASS: exact detached "+kind+" draft rehydration, explicit Apply/Save, unchanged source and private notes absent from public card")
                return

            p,gm_wid,gm,native_ref = start("blank")
            wait(lambda:enabled("new-campaign"),"empty ordinary app")
            assert not package.exists()
            replace("campaign-name",FIRST_CAMPAIGN)
            click("new-campaign")
            wait(lambda:value("campaign-title")==FIRST_CAMPAIGN and enabled("create-npc"),"new pathless campaign")
            replace("npc-name",FIRST_NPC,"New NPC name")
            click("create-npc")
            wait(read_mode,"new NPC read")
            click("npc-edit")
            replace("description-field",FIRST_PUBLIC,"Description for Players")
            replace("npc-notes-leaf-0-c0",FIRST_NOTE,"Note text leaf")
            replace("save-path",str(package),"New package folder path")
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

            # A second record is accepted by the host, but never explicitly saved.
            replace("npc-name","Synthetic unsaved recovery NPC","New NPC name")
            click("create-npc")
            wait(lambda:value("dirty-indicator")=="UNSAVED CHANGES" and read_mode(),"accepted dirty authoring")
            click("npc-edit")
            local_note="PRIVATE unapplied C after accepted B"
            local_name="Synthetic recovered NPC"
            reviewed_description=local_note+" (reviewed)"
            if args.npc_text_rehydrate:
                replace("npc-identity-name",local_name)
                replace("description-field",local_note,"Description for Players")
            else:
                replace("npc-notes-leaf-0-c0",local_note,"Note text leaf")
            state_dir = private/"state"/"ttrpg-gm-campaign-manager-recovery-v1"
            def candidates():
                return list(state_dir.glob("auto-*.campaign-recovery.json"))
            def recovered_npc_exists():
                for candidate in candidates():
                    try:
                        data=json.loads(candidate.read_text())
                    except (OSError,ValueError):continue
                    payload=data["data"]
                    if any(local_note in field[1] for field in payload.get("draftFields",[])):
                        assert "Synthetic unsaved recovery NPC" in json.dumps(payload["campaign"])
                        assert local_note not in json.dumps(payload["campaign"])
                        if args.npc_text_rehydrate:
                            fields=payload["draftFields"]
                            if len(fields)!=3 or fields[-1][0]!="Native NPC text draft recovery v1":
                                continue
                            envelope=json.loads(fields[-1][1])
                            if envelope["nameInput"]!=local_name or envelope["descriptionInput"]!=local_note:
                                continue
                            assert local_name not in json.dumps(payload["campaign"])
                        return candidate
                return None
            snapshot = wait(recovered_npc_exists,"immutable automatic snapshot")
            snapshot_digest=digest(snapshot)
            assert value("dirty-indicator")=="UNSAVED CHANGES"
            capture(gm_wid,"accepted-unsaved")
            child=report["launches"][-1]["sibling"]["pid"]
            os.kill(child,signal.SIGKILL)
            p.kill();p.wait(timeout=10)
            wait(lambda:not window("Campaign Manager"),"abrupt termination")
            assert readback("unchanged-source",FIRST_PUBLIC,FIRST_NOTE)==baseline
            assert digest(snapshot)==snapshot_digest

            p,gm_wid,gm,native_ref = start("recovery-discovery")
            wait(lambda:enabled("toggle-recovery"),"empty recovery controls")
            click("toggle-recovery")
            click("recovery-auto-list")
            wait(lambda:enabled("recovery-auto-0"),"discovered automatic snapshot")
            # Newest candidate is the accepted dirty record after baseline Save.
            capture(gm_wid,"automatic-discovery")
            click("recovery-auto-0")
            click("recovery-inspect")
            wait(lambda:enabled("recovery-arm"),"verified recovery inspection")
            click("recovery-arm")
            capture(gm_wid,"restore-confirmation")
            click("recovery-confirm")
            wait(lambda:value("campaign-title")==FIRST_CAMPAIGN and value("dirty-indicator")=="UNSAVED CHANGES" and text_present(local_note),"detached dirty recovery and exact private C review")
            capture(gm_wid,"retained-unapplied-C")
            assert not enabled("save-campaign"),"retained local input must block Save"
            original_id=json.loads(snapshot.read_text())["data"]["campaign"]["id"]
            def detached_candidate():
                for candidate in candidates():
                    try: payload=json.loads(candidate.read_text())["data"]
                    except (OSError,ValueError):continue
                    if payload["campaign"]["id"]!=original_id and any(local_note in value for _,value in payload.get("draftFields",[])):
                        assert local_note not in json.dumps(payload["campaign"])
                        return candidate
                return None
            recovered_again=wait(detached_candidate,"automatic detached review recheckpoint retains C")
            store("review-recheckpoint",json.loads(recovered_again.read_text()))
            detached=out/"restored.campaign"
            if args.npc_text_rehydrate:
                # Rehydrate only the verified, exact complete text draft.
                wait(lambda:enabled("restore-npc-text-draft"),"explicit NPC text draft offer")
                click("restore-npc-text-draft")
                wait(lambda:not keyed("retired-host-texts") and exact_input("npc-identity-name",local_name)
                     and exact_input("description-field",local_note),"exact local fields rehydrated")
                assert not window("Player preview") and not detached.exists()
                capture(gm_wid,"rehydrated-local-fields")
                # A further local edit must checkpoint C separately, without
                # implicitly accepting it into B or publishing a player frame.
                replace("description-field",reviewed_description)
                def rehydrated_checkpoint():
                    for candidate in candidates():
                        try: payload=json.loads(candidate.read_text())["data"]
                        except (OSError,ValueError):continue
                        fields=payload.get("draftFields",[])
                        if payload["campaign"]["id"]==original_id or not any(value==reviewed_description for _,value in fields):
                            continue
                        assert payload["campaign"]["npcs"]==json.loads(snapshot.read_text())["data"]["campaign"]["npcs"]
                        assert len(fields)==3 and fields[-1][0]=="Native NPC text draft recovery v1"
                        envelope=json.loads(fields[-1][1])
                        assert envelope["nameInput"]==local_name and envelope["descriptionInput"]==reviewed_description
                        assert local_name not in json.dumps(payload["campaign"]) and local_note not in json.dumps(payload["campaign"])
                        return payload
                    return None
                store("rehydrated-checkpoint",wait(rehydrated_checkpoint,"edited C remains separate from exact B"))
                click("apply")
                wait(lambda:read_mode() and text_present(local_name) and text_present(reviewed_description),"explicit Apply accepted recovered fields")
                assert value("dirty-indicator")=="UNSAVED CHANGES" and not detached.exists()
                assert not window("Player preview")
                capture(gm_wid,"applied-before-save")
            else:
                assert not keyed("restore-npc-text-draft"),"mixed/private-note C is not qualified for text-only rehydration"
                click("discard-retired-host-text")
                wait(lambda:not keyed("retired-host-texts"),"explicit discard of C review")
            replace("save-path",str(detached),"New package folder path")
            click("save-campaign")
            wait(lambda:detached.is_dir() and value("dirty-indicator")=="NATIVE RUNE","explicit detached save")
            capture(gm_wid,"restored")
            close(p,gm_wid)
            restored,history=rpc(host,env,[("campaign.open",dict(path=str(detached),expectedRevision=0)),("history.status",{})])
            whole=restored["campaign"]
            assert whole["id"] != baseline["id"]
            assert whole["npcs"][0]==baseline["npcs"][0]
            if args.npc_text_rehydrate:
                expected=json.loads(snapshot.read_text())["data"]["campaign"]["npcs"]
                expected[1]["name"]=local_name
                expected[1]["presentation"]["playerDescription"]=reviewed_description
                assert whole["npcs"]==expected
                opened,status,live,public=rpc(host,env,[("campaign.open",dict(path=str(detached),expectedRevision=0)),
                    ("presentation.status",{}),("presentation.live",{}),("presentation.npc",dict(npcId=expected[1]["id"]))])
                assert opened==restored and status["status"]=="stopped" and live is None
                assert public==dict(kind="npc",name=local_name,description=reviewed_description,portraitUrl=None)
                store("detached-public-readback",dict(status=status,live=live,public=public))
            else:
                assert [npc["name"] for npc in whole["npcs"]]==[FIRST_NPC,"Synthetic unsaved recovery NPC"],whole
                assert local_note not in json.dumps(whole)
            assert digest(snapshot)==snapshot_digest
            assert readback("source-final",FIRST_PUBLIC,FIRST_NOTE)==baseline
            store("detached-readback",dict(campaign=restored,history=history))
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
    print("PASS: actual automatic recovery after abrupt exit, explicit detached restoration, unchanged original source"
          + ("; exact local NPC text rehydration with separate Apply and Save" if args.npc_text_rehydrate else ""))


if __name__ == "__main__":
    main()
