#!/usr/bin/python3
"""Actual automatic recovery of one literal Thread private note leaf.

Pass exact sibling campaign-native path and new evidence directory.
Works with default-off optimized release and normal development binary.
"""
from importlib.util import spec_from_file_location, module_from_spec
from pathlib import Path
import os, sys
import argparse, hashlib, json, select, subprocess, tempfile, time
import signal

# When started by the native application as CAMPAIGN_HOST, transparently
# forward every JSON-RPC request once while retaining independent wire proof.
if os.environ.get("CAMPAIGN_THREAD_NOTE_PROXY") == "1":
    with subprocess.Popen([os.environ["CAMPAIGN_REAL_HOST"], "serve"],
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True) as child, open(
                          os.environ["CAMPAIGN_THREAD_NOTE_WIRE"], "w", buffering=1) as log:
        try:
            for line in sys.stdin:
                request = json.loads(line)
                log.write(json.dumps(dict(id=request.get("id"),phase="sent", method=request["method"], params=request["params"]))+"\n")
                child.stdin.write(line);child.stdin.flush()
                response = child.stdout.readline()
                if not response:break
                reply=json.loads(response)
                if "id" not in request or "id" not in reply or reply["id"] != request["id"]:
                    raise RuntimeError(f"JSON-RPC id mismatch for {request['method']}: sent {request.get('id')!r}, received {reply.get('id')!r}")
                if "error" in reply or "result" not in reply:
                    log.write(json.dumps(dict(id=reply.get("id"),phase="ack", method=request["method"], ok=False,
                                              error=reply.get("error")))+"\n")
                    sys.stdout.write(response);sys.stdout.flush()
                    raise RuntimeError(f"Unexpected JSON-RPC error for {request['method']}: {reply.get('error')!r}")
                log.write(json.dumps(dict(id=reply.get("id"),phase="ack", method=request["method"], ok=True,
                                          result=reply["result"]))+"\n")
                sys.stdout.write(response);sys.stdout.flush()
        finally:
            child.stdin.close()
    sys.exit(0)

helper_dir = Path(os.environ.get("CAMPAIGN_NATIVE_SCRIPTS", Path(__file__).parent)).resolve()
assert (helper_dir / "verify-optimized-candidate-x11.py").is_file(), "Missing verifier helper"
sys.path.insert(0, str(helper_dir))
spec = spec_from_file_location("sibling_proof", helper_dir / "verify-optimized-candidate-x11.py")
common = module_from_spec(spec)
spec.loader.exec_module(common)
from gi.repository import Gio, GLib


A, ACTION, COMPONENT, TEXT = common.A, common.ACTION, common.COMPONENT, common.TEXT
PROPERTIES, DBUS, REGISTRY = common.PROPERTIES, common.DBUS, common.REGISTRY
EDITABLE, ENABLED, FOCUSED = common.EDITABLE, common.ENABLED, common.FOCUSED
digest, connect, call, props = common.digest, common.connect, common.call, common.props
children, states, tree, wait, rpc = common.children, common.states, common.tree, common.wait, common.rpc
FIRST_CAMPAIGN = "Synthetic Thread private note leaf recovery"
THREAD_TITLE = "Accepted Thread title sentinel"
BASELINE_REMINDER = "Accepted private reminder baseline"
DRAFT_NOTE = "Recovered literal PRIVATE_THREAD_NOTE_CANARY"
ENVELOPE_LABEL = "Native Thread private note leaf draft recovery v1"
PUBLIC_CARD = {"title":"Separate public card title","description":"Public card is independent of the GM reminder.","revealed":True}
CURRENT_NOTES = [{"type":"p","children":[{"text":"PRIVATE_CURRENT_NOTE_SENTINEL"}]},
                 {"type":"futureWidget","children":[{"text":"PRIVATE_CURRENT_OPAQUE_SENTINEL"}],"future":{"keep":[1,True,None]}}]
POSSIBILITY_NOTES = [{"type":"p","children":[{"text":"PRIVATE_GM_POSSIBILITY_SENTINEL"}]},
                     {"type":"futurePossibility","children":[{"text":"PRIVATE_GM_OPAQUE_SENTINEL"}],"opaque":{"preserve":"exactly"}}]
SECTIONS = {
    "currentSituation": ("current", "Where things stand note leaf", CURRENT_NOTES),
    "gmPossibilities": ("possibilities", "GM possibilities note leaf", POSSIBILITY_NOTES),
}

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("native", type=Path)
    parser.add_argument("evidence", type=Path)
    parser.add_argument("--section", choices=tuple(SECTIONS), required=True,
                        help="Select exactly one existing private literal note leaf")
    args = parser.parse_args()
    section = args.section
    section_key, section_label, selected_notes = SECTIONS[section]
    opposite_section = next(key for key in SECTIONS if key != section)
    opposite_key, _, opposite_notes = SECTIONS[opposite_section]
    leaf_key = f"thread-{section_key}-leaf-0-c0"
    opposite_leaf_key = f"thread-{opposite_key}-leaf-0-c0"
    read_leaf_key = f"thread-read-{section_key}-leaf-0-c0"
    opposite_read_key = f"thread-read-{opposite_key}-leaf-0-c0"
    baseline_note = selected_notes[0]["children"][0]["text"]
    opposite_note = opposite_notes[0]["children"][0]["text"]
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
    source_accepted_revision = None
    report = dict(candidate=hashes, script=digest(Path(__file__)), helper=digest(Path(common.__file__)), launches=[], section=section, scope="private synthetic X11, exact one-to-one host relay for mutation observation; not physical display certification")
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
                native_env=dict(env,CAMPAIGN_HOST=str(Path(__file__).resolve()),
                                CAMPAIGN_REAL_HOST=str(host),CAMPAIGN_THREAD_NOTE_PROXY="1",
                                CAMPAIGN_THREAD_NOTE_WIRE=str(out/(label+"-wire.jsonl")))
                p = subprocess.Popen(argv,env=native_env,cwd=private/"caller",
                                     stdout=log(label+".log"),stderr=subprocess.STDOUT)
                processes.append(p)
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
                    # The app's direct child is this exact verifier relay;
                    # verify its nested child is the exact campaign host.
                    child_pids = run("ps","-o","pid=","--ppid",p.pid,required=False).split()
                    for pid in child_pids:
                        try:
                            relay_argv = Path(f"/proc/{pid}/cmdline").read_bytes().rstrip(b"\0").split(b"\0")
                            verifier_path = os.fsencode(Path(__file__).resolve())
                            if relay_argv[1:] != [verifier_path, b"serve"]:continue
                            relay_exe = Path(f"/proc/{pid}/exe").resolve()
                            if "python" not in relay_exe.name.lower():continue
                            relay_sha256 = digest(relay_exe)
                            for child_pid in run("ps","-o","pid=","--ppid",pid,required=False).split():
                                if os.path.samefile(f"/proc/{child_pid}/exe",host):
                                    host_argv = Path(f"/proc/{child_pid}/cmdline").read_bytes().rstrip(b"\0").split(b"\0")
                                    assert host_argv == [os.fsencode(host),b"serve"],host_argv
                                    return dict(pid=int(child_pid),argv=[os.fsdecode(x) for x in host_argv],
                                                sha256=hashes[str(host)],relayPid=int(pid),
                                                relayArgv=[os.fsdecode(x) for x in relay_argv],
                                                relayExecutable=str(relay_exe),relaySha256=relay_sha256)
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
                # Two enabled observations, then exactly one action. Never retry the action.
                ref = wait(lambda:keyed(key) if enabled(key) else None,key+" enabled")
                time.sleep(.18)
                ref = wait(lambda:keyed(key) if enabled(key) else None,key+" admitted")
                current = keyed(key)
                assert current == ref and ENABLED in states(access,current),(key,"stale or disabled ref")
                actions = [call(access,current,ACTION,"GetName",GLib.Variant("(i)",(i,)))[0]
                           for i in range(props(access,current,ACTION)["NActions"])]
                assert actions.count("click") == 1,(key,actions)
                assert call(access,current,ACTION,"DoAction",GLib.Variant("(i)",(actions.index("click"),)))[0],key
            def replace_empty(key,text,label):
                def admitted():
                    ref=keyed(key)
                    if not ref or props(access,ref).get("Name")!=label:
                        return None
                    current=states(access,ref)
                    return ref if EDITABLE in current and ENABLED in current else None
                ref=wait(admitted,key+" exact enabled editable field")
                assert call(access,ref,COMPONENT,"GrabFocus")[0]
                wait(lambda:(r:=admitted()) and FOCUSED in states(access,r),key+" focused")
                ref=admitted()
                if TEXT in call(access,ref,A,"GetInterfaces")[0]:
                    assert call(access,ref,TEXT,"GetText",GLib.Variant("(ii)",(0,-1)))[0]==""
                # Empty Rune controls may expose Text only after literal input.
                xdo("type","--clearmodifiers","--delay","50",text)
                def exact_input():
                    ref=keyed(key)
                    if not ref or FOCUSED not in states(access,ref) or TEXT not in call(access,ref,A,"GetInterfaces")[0]:
                        return False
                    return call(access,ref,TEXT,"GetText",GLib.Variant("(ii)",(0,-1)))[0]==text
                wait(exact_input,key+" exact input")
            def readback(label,expected):
                opened, inspected, thread_result, card, held_status, live = rpc(host,env,[
                    ("campaign.open",dict(path=str(package),expectedRevision=0)),
                    ("campaign.inspect",{}),
                    ("thread.get",dict(threadId=thread_record["id"])),
                    ("record.publicCard.get",dict(target=dict(kind="thread",id=thread_record["id"]))),
                    ("presentation.status",{}),("presentation.live",{})])
                assert opened["path"] == str(package) and inspected["path"] == str(package)
                assert not inspected["dirty"] and opened == inspected
                assert inspected["revision"] == opened["revision"] == 1, inspected["revision"]
                whole=inspected["campaign"]
                assert whole["name"]==FIRST_CAMPAIGN
                assert whole["threads"]==expected["threads"],whole["threads"]
                thread=thread_result["thread"]
                assert thread==expected["threads"][0],thread
                assert card["publicCard"]==PUBLIC_CARD,card
                assert "PRIVATE" not in json.dumps(card),card
                assert held_status["status"]=="stopped" and held_status["checkpointPaused"] is False
                assert held_status["liveSelection"]==held_status["nextSelection"]=={"kind":"blank"}
                assert live is None and "PRIVATE" not in json.dumps(held_status)
                store(label,dict(campaign=inspected,thread=thread,publicCard=card,
                                 status=held_status,live=live))
                return whole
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

            def seed():
                with subprocess.Popen([host,"serve"],env=env,stdin=subprocess.PIPE,
                                      stdout=subprocess.PIPE,text=True) as child:
                    serial=revision=0
                    def request(method,**params):
                        nonlocal serial,revision
                        serial+=1
                        child.stdin.write(json.dumps(dict(jsonrpc="2.0",id=serial,method=method,params=params))+"\n")
                        child.stdin.flush()
                        assert select.select([child.stdout],[],[],30)[0],method
                        reply=json.loads(child.stdout.readline());assert reply["id"]==serial and "result" in reply,reply
                        result=reply["result"]
                        if isinstance(result,dict):revision=result.get("revision",revision)
                        return result
                    campaign=request("campaign.new",name=FIRST_CAMPAIGN,expectedRevision=0)["campaign"]
                    thread_record=request("thread.create",title=THREAD_TITLE,
                        expectedRevision=revision)["thread"]
                    thread_record.update(playerReminder=BASELINE_REMINDER,
                        currentSituation=CURRENT_NOTES,gmPossibilities=POSSIBILITY_NOTES)
                    thread_record=request("thread.update",thread=thread_record,
                        expectedRevision=revision)["thread"]
                    target=dict(kind="thread",id=thread_record["id"])
                    request("record.publicCard.set",target=target,
                        card={k:v for k,v in PUBLIC_CARD.items() if k!="revealed"},expectedRevision=revision)
                    request("record.publicCard.reveal",target=target,revealed=True,
                        expectedRevision=revision)
                    thread_record=request("thread.get",threadId=thread_record["id"])["thread"]
                    card_record=request("record.publicCard.get",target=target)
                    assert card_record["publicCard"]==PUBLIC_CARD,card_record
                    request("campaign.save",path=str(package),expectedRevision=revision)
                    workspace=request("workspace.status")
                    workspace=request("workspace.apply",campaignId=campaign["id"],
                        expectedWorkspaceRevision=workspace["workspaceRevision"],
                        action=dict(kind="open",destination=dict(kind="directory",directory="threads")))
                    workspace=request("workspace.apply",campaignId=campaign["id"],
                        expectedWorkspaceRevision=workspace["workspaceRevision"],
                        action=dict(kind="open",destination=dict(kind="record",recordKind="thread",recordId=thread_record["id"])))
                    request("workspace.apply",campaignId=campaign["id"],
                        expectedWorkspaceRevision=workspace["workspaceRevision"],action=dict(kind="saveLayout"))
                    accepted_result=request("campaign.inspect")
                    accepted=accepted_result["campaign"]
                    source_accepted_revision=accepted_result["revision"]
                    child.stdin.close();assert child.wait(timeout=10)==0
                    assert accepted["threads"]==[thread_record],accepted["threads"]
                    return accepted,thread_record,card_record,source_accepted_revision

            baseline,thread_record,card_record,seed_revision=seed()
            report["seedRevision"]=seed_revision
            assert package.is_dir()
            source_before=readback("source-before",baseline)
            p,gm_wid,gm,native_ref=start("thread-note-source",True)
            click("open-campaign")
            def exact_leaf(key, text, editable):
                ref=keyed(key)
                if not ref or (EDITABLE in states(access,ref)) != editable:
                    return False
                if TEXT not in call(access,ref,A,"GetInterfaces")[0]:
                    return False
                return call(access,ref,TEXT,"GetText",GLib.Variant("(ii)",(0,-1)))[0]==text
            def accepted_read(require_edit_enabled=True):
                return ((enabled("thread-edit") if require_edit_enabled else keyed("thread-edit"))
                        and exact_leaf(read_leaf_key,baseline_note,False)
                        and exact_leaf(opposite_read_key,opposite_note,False)
                        and not window("Player preview"))
            wait(accepted_read,"accepted Thread private note read surfaces and edit action")
            source_wire=out/"thread-note-source-wire.jsonl"
            def accepted_source():
                trace=[json.loads(line) for line in source_wire.read_text().splitlines() if line]
                for sent,ack in zip(trace[::2],trace[1::2]):
                    if (sent.get("phase")=="sent" and sent.get("method")=="campaign.open"
                            and sent.get("id")==ack.get("id") and ack.get("phase")=="ack"
                            and ack.get("method")=="campaign.open" and ack.get("ok")):
                        result=ack["result"]
                        assert result["campaign"]["id"]==baseline["id"]
                        assert result["path"]==str(package) and not result["dirty"]
                        return result["revision"]
                return None
            source_accepted_revision=wait(accepted_source,"exact native campaign.open acknowledgment")
            click("thread-edit")
            def replace_exact(key, expected, replacement):
                def admitted():
                    ref=keyed(key)
                    if not ref:return None
                    current=states(access,ref)
                    return ref if EDITABLE in current and ENABLED in current else None
                ref=wait(admitted,key+" editable field")
                assert call(access,ref,COMPONENT,"GrabFocus")[0]
                wait(lambda:(r:=admitted()) and FOCUSED in states(access,r),key+" focused")
                ref=admitted()
                assert TEXT in call(access,ref,A,"GetInterfaces")[0]
                assert call(access,ref,TEXT,"GetText",GLib.Variant("(ii)",(0,-1)))[0]==expected
                xdo("key","--clearmodifiers","ctrl+a")
                xdo("type","--clearmodifiers","--delay","40",replacement)
                wait(lambda:(r:=keyed(key)) and FOCUSED in states(access,r) and
                     call(access,r,TEXT,"GetText",GLib.Variant("(ii)",(0,-1)))[0]==replacement,
                     key+" exact literal replacement")
            wait(lambda:exact_leaf(opposite_leaf_key,opposite_note,True),
                 "unchanged opposite private Thread note leaf in Edit")
            replace_exact(leaf_key,baseline_note,DRAFT_NOTE)
            assert exact_leaf(opposite_leaf_key,opposite_note,True)
            assert not window("Player preview")
            capture(gm_wid,"unsubmitted-thread-note")
            store("source-draft-tree",rows(True))
            state_dir=private/"state"/"ttrpg-gm-campaign-manager-recovery-v1"
            thread_id=thread_record["id"]
            expected_label=f'Thread {{ id: "{thread_id}" }}: {section_label}'
            baseline_sha=hashlib.sha256(json.dumps(thread_record,sort_keys=True,separators=(",",":"),ensure_ascii=False).encode()).hexdigest()
            def exact_capture_snapshot():
                for candidate in state_dir.glob("auto-*.campaign-recovery.json"):
                    try:raw=candidate.read_bytes();data=json.loads(raw)
                    except (OSError,ValueError):continue
                    body=data.get("data",{})
                    if body.get("campaign")!=baseline:continue
                    fields=body.get("draftFields",[])
                    envelope=[value for label,value in fields if label==ENVELOPE_LABEL]
                    local=[value for label,value in fields if label==expected_label]
                    if len(envelope)!=1 or local!=[DRAFT_NOTE] or len(fields)!=2:continue
                    try:parsed=json.loads(envelope[0])
                    except (TypeError,ValueError):continue
                    expected_envelope={"version":1,"threadId":thread_id,
                                "capturedRevision":body.get("capturedRevision"),
                                "baselineRecordSha256":baseline_sha,
                                "section":section,"root":0,"children":[0],
                                "baseline":baseline_note,"text":DRAFT_NOTE}
                    if parsed!=expected_envelope:continue
                    if envelope[0]!=json.dumps(expected_envelope,separators=(",",":"),ensure_ascii=False):continue
                    return (candidate,hashlib.sha256(raw).hexdigest(),body["capturedRevision"])
                return None
            snapshot,snapshot_digest,source_revision=wait(exact_capture_snapshot,"exact automatic Thread private note leaf snapshot")
            assert source_revision>0
            assert source_revision==source_accepted_revision,(
                "captured source revision differs from accepted native campaign.open revision",
                source_revision,source_accepted_revision)
            report["sourceAcceptedRevision"]=source_accepted_revision
            source_snapshot_raw=snapshot.read_bytes()
            assert hashlib.sha256(source_snapshot_raw).hexdigest()==snapshot_digest
            source_fields=json.loads(source_snapshot_raw)["data"]["draftFields"]
            report["sourceSnapshotSha256"]=snapshot_digest
            (out/"source-snapshot.json").write_bytes(source_snapshot_raw)
            source_wire=out/"thread-note-source-wire.jsonl"
            def source_checkpoint_closed():
                trace=[json.loads(line) for line in source_wire.read_text().splitlines() if line]
                if len(trace)%2:return False
                for sent,ack in zip(trace[::2],trace[1::2]):
                    if (sent.get("phase")=="sent" and sent.get("method")=="recovery.autoCheckpoint"
                            and sent.get("params")==dict(expectedRevision=source_revision,draftFields=source_fields)
                            and sent.get("id") is not None and ack.get("id")==sent["id"]
                            and ack.get("phase")=="ack" and ack.get("method")=="recovery.autoCheckpoint" and ack.get("ok")):
                        result=ack["result"]
                        expected_sha=hashlib.sha256(json.dumps(source_fields,separators=(",",":"),ensure_ascii=False).encode()).hexdigest()
                        return (result["campaignId"]==baseline["id"] and result["capturedRevision"]==source_revision
                                and result.get("draftFieldCount")==2 and result.get("draftFieldsSha256")==expected_sha)
                return False
            wait(source_checkpoint_closed,"exact source snapshot acknowledged before crash")
            source_child=report["launches"][-1]["sibling"]["pid"]
            os.kill(source_child,signal.SIGKILL)
            p.kill();p.wait(timeout=10)
            wait(lambda:not window("Campaign Manager"),"abrupt termination")
            wait(lambda:not os.path.exists(f"/proc/{source_child}/exe"),"exact sibling host termination")
            assert readback("source-after-crash",baseline)==source_before
            assert digest(snapshot)==snapshot_digest

            p,gm_wid,gm,native_ref=start("recovery-discovery")
            wait(lambda:enabled("toggle-recovery"),"empty recovery controls")
            click("toggle-recovery")
            click("recovery-auto-list")
            wait(lambda:enabled("recovery-auto-0"),"discovered automatic snapshot")
            capture(gm_wid,"automatic-discovery")
            click("recovery-auto-0")
            click("recovery-inspect")
            wait(lambda:enabled("recovery-arm"),"verified recovery inspection")
            click("recovery-arm")
            capture(gm_wid,"restore-confirmation")
            click("recovery-confirm")
            detached=out/"restored.campaign"
            wait(lambda:value("campaign-title")==FIRST_CAMPAIGN
                 and keyed("thread-edit") and value("thread-edit")=="Edit thread"
                 and accepted_read(False) and enabled("restore-thread-note-leaf-draft"),
                 "exact scoped Thread private note leaf offer on clean read surface")
            capture(gm_wid,"thread-note-review-before-restore")
            store("review-before-restore-tree",rows(True))
            wire_path=out/"recovery-discovery-wire.jsonl"
            def wire_rows():return [json.loads(line) for line in wire_path.read_text().splitlines() if line]
            def sent_rows():return [row for row in wire_rows() if row.get("phase")=="sent"]
            def sent_digest(rows_):return hashlib.sha256(json.dumps(rows_,sort_keys=True,separators=(",",":"),ensure_ascii=False).encode()).hexdigest()
            restored_ack=next(r for r in wire_rows() if r["phase"]=="ack" and r["method"]=="recovery.restore" and r["ok"])
            detached_revision=restored_ack["result"]["revision"]
            detached_campaign=restored_ack["result"]["campaign"]["id"]
            assert detached_campaign!=baseline["id"] and detached_revision>0
            provenance=dict(sourceCapturedRevision=source_revision,detachedRevision=detached_revision)
            store("revision-provenance",provenance)
            original_fields=json.loads(snapshot.read_bytes())["data"]["draftFields"]
            def checkpoint_receipt(expected_fields):
                rows_=wire_rows()
                for i in range(len(rows_)-1):
                    sent_,ack_=rows_[i:i+2]
                    if (sent_.get("phase")=="sent" and sent_.get("id") is not None
                            and sent_.get("method")=="recovery.autoCheckpoint"
                            and sent_.get("params")==dict(expectedRevision=detached_revision,draftFields=expected_fields)
                            and ack_.get("id")==sent_["id"]):
                        if ack_.get("phase")=="ack" and ack_.get("method")=="recovery.autoCheckpoint" and ack_.get("ok"):
                            result=ack_["result"]
                            assert result["campaignId"]==detached_campaign and result["capturedRevision"]==detached_revision
                            if expected_fields:
                                expected_sha=hashlib.sha256(json.dumps(expected_fields,separators=(",",":"),ensure_ascii=False).encode()).hexdigest()
                                assert result.get("draftFieldCount")==len(expected_fields) and result.get("draftFieldsSha256")==expected_sha
                            else:
                                assert result.get("draftFieldCount",0)==0 and not result.get("draftFieldsSha256")
                            return i,ack_
                return None
            wait(lambda:checkpoint_receipt(original_fields),"settled exact detached retained-review checkpoint")
            before_restore=sent_rows();before_restore_hash=sent_digest(before_restore);before_wire=wire_rows()
            assert not any(row["method"] in {"thread.update","campaign.save","record.publicCard.set","record.publicCard.reveal"} for row in before_restore)
            click("restore-thread-note-leaf-draft")
            def restored_leaf():
                return (exact_leaf(leaf_key,DRAFT_NOTE,True)
                        and exact_leaf(opposite_leaf_key,opposite_note,True)
                        and not window("Player preview"))
            wait(restored_leaf,"exact literal private note leaf restored to detached local editor")
            wait(lambda:not keyed("restore-thread-note-leaf-draft"),
                 "one Restore offer consumed exactly once")
            store("restored-draft-tree",rows(True))
            capture(gm_wid,"thread-note-restored-local")
            assert value("dirty-indicator")=="UNSAVED CHANGES"
            # Restore re-enters a canonical local draft at detached revision. Its
            # one exact automatic checkpoint is allowed; authoring/save RPCs are not.
            current_envelope=dict(version=1,threadId=thread_id,
                capturedRevision=detached_revision,baselineRecordSha256=baseline_sha,
                section=section,root=0,children=[0],baseline=baseline_note,text=DRAFT_NOTE)
            expected_fields=[[expected_label,DRAFT_NOTE],
                [ENVELOPE_LABEL,json.dumps(current_envelope,separators=(",",":"),ensure_ascii=False)]]
            expected_restore=dict(phase="sent",method="recovery.autoCheckpoint",
                params=dict(expectedRevision=detached_revision,draftFields=expected_fields))
            if expected_fields==original_fields:
                # Equal numeric revisions produce identical canonical metadata;
                # existing retained-review checkpoint already covers this draft.
                time.sleep(3.5)
                after_restore=sent_rows();after_restore_hash=sent_digest(after_restore)
                assert after_restore==before_restore,(before_restore,after_restore)
                restore_delta=wire_rows()[len(before_wire):]
                assert restore_delta==[],restore_delta
            else:
                wait(lambda:checkpoint_receipt(expected_fields),"exact detached local thread-note checkpoint")
                after_restore=sent_rows();after_restore_hash=sent_digest(after_restore)
                assert after_restore[:len(before_restore)]==before_restore
                restore_sent=after_restore[len(before_restore):]
                assert len(restore_sent)==1 and restore_sent[0].get("phase")=="sent" and restore_sent[0].get("id") is not None
                assert restore_sent[0].get("method")==expected_restore["method"] and restore_sent[0].get("params")==expected_restore["params"]
                restore_delta=wire_rows()[len(before_wire):]
                assert len(restore_delta)==2 and restore_delta[0]==restore_sent[0]
                assert restore_delta[1]["phase"]=="ack" and restore_delta[1]["method"]=="recovery.autoCheckpoint" and restore_delta[1]["ok"]
            if restore_delta:
                assert restore_delta[1].get("id")==restore_delta[0].get("id")
            assert not any(row["method"] in {"thread.update","campaign.save","record.publicCard.set","record.publicCard.reveal"} for row in after_restore)
            (out/"restore-wire-window.json").write_text(json.dumps({"beforeSha256":before_restore_hash,
                "afterSha256":after_restore_hash,"sourceCapturedRevision":source_revision,
                "detachedRevision":detached_revision,"fieldsEqual":expected_fields==original_fields,
                "delta":restore_delta},indent=2)+"\n")
            # Explicitly cancel the local editor; only the empty app-owned
            # checkpoint may follow, and no authoring/save call is admitted.
            before_discard_wire=wire_rows()
            click("thread-discard")
            wait(accepted_read,"exact baseline editor after explicit cancel")
            store("cancelled-read-tree",rows(True))
            wait(lambda:checkpoint_receipt([]),"exact detached empty checkpoint after cancel")
            after_discard=sent_rows();after_discard_hash=sent_digest(after_discard)
            expected_discard=dict(phase="sent",method="recovery.autoCheckpoint",
                params=dict(expectedRevision=detached_revision,draftFields=[]))
            assert after_discard[:len(after_restore)]==after_restore
            discard_sent=after_discard[len(after_restore):]
            assert len(discard_sent)==1 and discard_sent[0].get("phase")=="sent" and discard_sent[0].get("id") is not None
            assert discard_sent[0].get("method")==expected_discard["method"] and discard_sent[0].get("params")==expected_discard["params"]
            discard_delta=wire_rows()[len(before_discard_wire):]
            assert len(discard_delta)==2 and discard_delta[0]==discard_sent[0]
            assert discard_delta[1]["phase"]=="ack" and discard_delta[1]["method"]=="recovery.autoCheckpoint" and discard_delta[1]["ok"]
            assert discard_delta[1].get("id")==discard_delta[0].get("id")
            assert not any(row["method"] in {"thread.update","campaign.save","record.publicCard.set","record.publicCard.reveal"} for row in after_discard)
            (out/"discard-wire-window.json").write_text(json.dumps({"beforeSha256":after_restore_hash,
                "afterSha256":after_discard_hash,"delta":discard_delta},indent=2)+"\n")
            # Save occurs after explicit editor cancel; detached package remains the accepted baseline.
            replace_empty("save-path",str(detached),"New package folder path")
            click("save-campaign")
            wait(lambda:detached.is_dir() and value("dirty-indicator")=="NATIVE RUNE",
                 "detached B save after C discard")
            close(p,gm_wid)
            restored, held_status, live, detached_thread_result, detached_card=rpc(host,env,[
                ("campaign.open",dict(path=str(detached),expectedRevision=0)),
                ("campaign.inspect",{}),("presentation.status",{}),("presentation.live",{}),
                ("thread.get",dict(threadId=thread_record["id"])),
                ("record.publicCard.get",dict(target=dict(kind="thread",id=thread_record["id"])))])[1:]
            assert held_status["status"]=="stopped" and held_status["checkpointPaused"] is False
            assert held_status["liveSelection"]==held_status["nextSelection"]=={"kind":"blank"}
            assert live is None and "PRIVATE" not in json.dumps(held_status)
            whole=restored["campaign"]
            assert whole["id"]!=baseline["id"]
            assert whole["threads"]==baseline["threads"],whole["threads"]
            for field,value in baseline.items():
                if field not in {"id","createdAt","updatedAt"}:
                    assert whole[field]==value,(field,whole[field],value)
            detached_thread=detached_thread_result["thread"]
            assert detached_thread==thread_record,detached_thread
            assert detached_card["publicCard"]==PUBLIC_CARD,detached_card
            assert "PRIVATE" not in json.dumps(detached_card),detached_card
            assert not restored["dirty"] and restored["path"]==str(detached)
            assert DRAFT_NOTE not in json.dumps(whole) and not window("Player preview")
            store("detached-presentation",dict(status=held_status,live=live))
            assert all(sentinel in json.dumps(detached_thread) for sentinel in
                       ("PRIVATE_CURRENT_NOTE_SENTINEL","PRIVATE_CURRENT_OPAQUE_SENTINEL","PRIVATE_GM_POSSIBILITY_SENTINEL","PRIVATE_GM_OPAQUE_SENTINEL"))
            assert hashlib.sha256(snapshot.read_bytes()).hexdigest()==snapshot_digest
            assert readback("source-final",baseline)==source_before
            assert (out/"source-before.json").read_bytes()==(out/"source-after-crash.json").read_bytes()==(out/"source-final.json").read_bytes()
            report["sourceRawInspectionSha256"]=digest(out/"source-before.json")
            store("detached-readback",dict(campaign=restored,thread=detached_thread,publicCard=detached_card))
            mutations=set(rpc(host,env,[("system.describe",{})])[0]["mutations"])
            def exact_closed_mutations(path, expected):
                trace=[json.loads(line) for line in path.read_text().splitlines() if line]
                assert len(trace)%2==0
                ids=[r.get("id") for r in trace[::2]]
                assert None not in ids and len(ids)==len(set(ids))
                for sent,ack in zip(trace[::2],trace[1::2]):
                    assert (sent["phase"]=="sent" and ack["phase"]=="ack"
                            and sent.get("id") is not None and ack.get("id")==sent["id"]
                            and sent["method"]==ack["method"] and ack["ok"] and ack.get("error") is None),(sent,ack)
                observed=[r["method"] for r in trace[::2] if r["method"] in mutations]
                assert observed==expected,(observed,expected)
                report.setdefault("wireProof",{})[path.name]=dict(pairs=len(ids),mutations=observed,
                    sha256=digest(path),uniqueOrderedSuccessful=True)
            exact_closed_mutations(source_wire,["campaign.open","recovery.autoCheckpoint"])
            restore_mutations=[expected_restore["method"]] if expected_fields!=original_fields else []
            exact_closed_mutations(wire_path,["recovery.restore","recovery.autoCheckpoint"]+
                restore_mutations+["recovery.autoCheckpoint","campaign.save"])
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
            report["relayAfter"] = {}
            for launch_record in report["launches"]:
                sibling_record = launch_record.get("sibling", {})
                relay_path = sibling_record.get("relayExecutable")
                if relay_path:
                    report["relayAfter"][str(launch_record["pid"])] = digest(Path(relay_path))
                    assert report["relayAfter"][str(launch_record["pid"])] == sibling_record["relaySha256"]
            report["images"] = {p.name:digest(p) for p in sorted(out.glob("*.png"))}
            store("report",report)
            assert report["candidateAfter"]==hashes
    print("PASS: actual detached recovery, exact local Thread private note leaf restore and explicit cancel, unchanged source: "+section)


if __name__ == "__main__":
    main()
