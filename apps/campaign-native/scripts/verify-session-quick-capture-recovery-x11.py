#!/usr/bin/python3
"""Actual automatic recovery of one literal Session Quick Capture draft.

Pass exact sibling campaign-native path and new evidence directory.
Works with default-off optimized release and normal development binary.
"""
from importlib.util import spec_from_file_location, module_from_spec
from pathlib import Path
spec = spec_from_file_location("sibling_proof", Path(__file__).with_name("verify-optimized-candidate-x11.py"))
common = module_from_spec(spec)
spec.loader.exec_module(common)
from gi.repository import Gio, GLib
import argparse, hashlib, json, os, select, subprocess, sys, tempfile, time
import signal

# When started by the native application as CAMPAIGN_HOST, transparently
# forward every JSON-RPC request once while retaining independent wire proof.
if os.environ.get("CAMPAIGN_SESSION_CAPTURE_PROXY") == "1":
    with subprocess.Popen([os.environ["CAMPAIGN_REAL_HOST"], "serve"],
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True) as child, open(
                          os.environ["CAMPAIGN_SESSION_CAPTURE_WIRE"], "w", buffering=1) as log:
        try:
            for line in sys.stdin:
                request = json.loads(line)
                log.write(json.dumps(dict(phase="sent", method=request["method"], params=request["params"]))+"\n")
                child.stdin.write(line);child.stdin.flush()
                response = child.stdout.readline()
                if not response:break
                reply=json.loads(response)
                log.write(json.dumps(dict(phase="ack", method=request["method"], ok="result" in reply,
                                          result=reply.get("result")))+"\n")
                sys.stdout.write(response);sys.stdout.flush()
        finally:
            child.stdin.close()
    sys.exit(0)

A, ACTION, COMPONENT, TEXT = common.A, common.ACTION, common.COMPONENT, common.TEXT
PROPERTIES, DBUS, REGISTRY = common.PROPERTIES, common.DBUS, common.REGISTRY
EDITABLE, ENABLED, FOCUSED = common.EDITABLE, common.ENABLED, common.FOCUSED
digest, connect, call, props = common.digest, common.connect, common.call, common.props
children, states, tree, wait, rpc = common.children, common.states, common.tree, common.wait, common.rpc
FIRST_CAMPAIGN = "Synthetic session capture recovery"
SESSION_TITLE = "Synthetic evening session"
CAPTURE_TEXT = "  recovered literal PRIVATE_CAPTURE_CANARY  "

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
    report = dict(candidate=hashes, script=digest(Path(__file__)), helper=digest(Path(common.__file__)), launches=[], scope="private synthetic X11, exact one-to-one host relay for mutation observation; not physical display certification")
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
                                CAMPAIGN_REAL_HOST=str(host),CAMPAIGN_SESSION_CAPTURE_PROXY="1",
                                CAMPAIGN_SESSION_CAPTURE_WIRE=str(out/(label+"-wire.jsonl")))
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
                            if os.fsencode(Path(__file__).resolve()) not in relay_argv:continue
                            for child_pid in run("ps","-o","pid=","--ppid",pid,required=False).split():
                                if os.path.samefile(f"/proc/{child_pid}/exe",host):
                                    host_argv = Path(f"/proc/{child_pid}/cmdline").read_bytes().rstrip(b"\0").split(b"\0")
                                    assert host_argv == [os.fsencode(host),b"serve"],host_argv
                                    return dict(pid=int(child_pid),argv=[os.fsdecode(x) for x in host_argv],
                                                relayPid=int(pid),relayArgv=[os.fsdecode(x) for x in relay_argv])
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
                # These two fields are empty by synthetic setup. Empty Rune
                # controls may expose Text only after a literal input.
                xdo("type","--clearmodifiers","--delay","50",text)
                def exact_input():
                    ref=keyed(key)
                    if not ref or FOCUSED not in states(access,ref) or TEXT not in call(access,ref,A,"GetInterfaces")[0]:
                        return False
                    return call(access,ref,TEXT,"GetText",GLib.Variant("(ii)",(0,-1)))[0]==text
                wait(exact_input,key+" exact input")
            def readback(label,expected):
                opened, inspected = rpc(host,env,[
                    ("campaign.open",dict(path=str(package),expectedRevision=0)),
                    ("campaign.inspect",{})])
                assert opened["path"] == str(package) and inspected["path"] == str(package)
                assert not inspected["dirty"] and opened == inspected
                whole=inspected["campaign"]
                assert whole["name"]==FIRST_CAMPAIGN
                assert whole["sessions"]==expected["sessions"],whole["sessions"]
                store(label,dict(campaign=inspected))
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
                    session_record=request("session.create",title=SESSION_TITLE,date="2026-12-09",
                        expectedRevision=revision)["session"]
                    request("campaign.save",path=str(package),expectedRevision=revision)
                    workspace=request("workspace.status")
                    workspace=request("workspace.apply",campaignId=campaign["id"],
                        expectedWorkspaceRevision=workspace["workspaceRevision"],
                        action=dict(kind="open",destination=dict(kind="record",recordKind="session",recordId=session_record["id"])))
                    request("workspace.apply",campaignId=campaign["id"],
                        expectedWorkspaceRevision=workspace["workspaceRevision"],action=dict(kind="saveLayout"))
                    accepted=request("campaign.inspect")["campaign"]
                    child.stdin.close();assert child.wait(timeout=10)==0
                    return accepted,session_record

            baseline,session_record=seed()
            assert package.is_dir()
            source_before=readback("source-before",baseline)
            p,gm_wid,gm,native_ref=start("capture-source",True)
            click("open-campaign")
            wait(lambda:keyed("session-capture-text"),"exact Session Quick Capture input")
            replace_empty("session-capture-text",CAPTURE_TEXT,"Private quick capture text")
            assert call(access,keyed("session-capture-text"),TEXT,"GetText",GLib.Variant("(ii)",(0,-1)))[0]==CAPTURE_TEXT
            capture(gm_wid,"unsubmitted-session-capture")
            state_dir=private/"state"/"ttrpg-gm-campaign-manager-recovery-v1"
            session_id=session_record["id"]
            expected_label=f'Session {{ id: "{session_id}" }}: Session quick capture'
            baseline_sha=hashlib.sha256(json.dumps(session_record,sort_keys=True,separators=(",",":"),ensure_ascii=False).encode()).hexdigest()
            def exact_capture_snapshot():
                for candidate in state_dir.glob("auto-*.campaign-recovery.json"):
                    try:data=json.loads(candidate.read_text())
                    except (OSError,ValueError):continue
                    body=data.get("data",{})
                    if body.get("campaign",{}).get("id")!=baseline["id"]:continue
                    fields=body.get("draftFields",[])
                    envelope=[value for label,value in fields if label=="Native session Quick Capture draft recovery v1"]
                    local=[value for label,value in fields if label==expected_label]
                    if len(envelope)!=1 or local!=[CAPTURE_TEXT] or len(fields)!=2:continue
                    try:parsed=json.loads(envelope[0])
                    except (TypeError,ValueError):continue
                    if parsed!={"version":1,"sessionId":session_id,
                                "capturedRevision":body.get("capturedRevision"),
                                "baselineRecordSha256":baseline_sha,"text":CAPTURE_TEXT}:continue
                    return candidate
                return None
            snapshot=wait(exact_capture_snapshot,"exact automatic local Quick Capture snapshot")
            snapshot_digest=digest(snapshot)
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
                 and keyed("session-capture-text") and enabled("restore-session-capture-draft"),
                 "exact scoped Quick Capture restore offer")
            capture(gm_wid,"quick-capture-review-before-restore")
            wire_path=out/"recovery-discovery-wire.jsonl"
            def wire_rows():return [json.loads(line) for line in wire_path.read_text().splitlines() if line]
            def sent_rows():
                return [row for row in wire_rows() if row.get("phase") == "sent"]
            def sent_digest(rows_):
                return hashlib.sha256(json.dumps(rows_,sort_keys=True,separators=(",",":"),ensure_ascii=False).encode()).hexdigest()
            restored_ack=next(r for r in wire_rows() if r["phase"]=="ack" and r["method"]=="recovery.restore" and r["ok"])
            detached_revision=restored_ack["result"]["revision"]
            detached_campaign=restored_ack["result"]["campaign"]["id"]
            assert detached_campaign!=baseline["id"]
            original_fields=json.loads(snapshot.read_text())["data"]["draftFields"]
            # Automatic recovery is approved and separate from authoring Save.
            # Wait for the exact retained-review checkpoint before the local
            # action, then prove each action causes only its own app-owned
            # checkpoint (not a capture, Update, Save, or other host mutation).
            def checkpoint_receipt(expected_fields):
                rows_=wire_rows()
                for i in range(len(rows_)-1):
                    sent_,ack_=rows_[i:i+2]
                    if sent_==dict(phase="sent",method="recovery.autoCheckpoint",params=dict(expectedRevision=detached_revision,draftFields=expected_fields)):
                        if ack_.get("phase")=="ack" and ack_.get("method")=="recovery.autoCheckpoint" and ack_.get("ok"):
                            result=ack_["result"]
                            assert result["campaignId"]==detached_campaign and result["capturedRevision"]==detached_revision
                            if expected_fields:
                                assert result["draftFieldCount"]==len(expected_fields) and result.get("draftFieldsSha256")
                            else:
                                assert result.get("draftFieldCount",0)==0 and not result.get("draftFieldsSha256")
                            return i,ack_
                return None
            wait(lambda:checkpoint_receipt(original_fields),"settled exact detached retained-review checkpoint")
            before_restore=sent_rows()
            before_restore_hash=sent_digest(before_restore)
            before_wire=wire_rows()
            assert not any(row.get("method") in {"session.capture","session.update","campaign.save"}
                           for row in before_restore)
            click("restore-session-capture-draft")
            wait(lambda:call(access,keyed("session-capture-text"),TEXT,"GetText",GLib.Variant("(ii)",(0,-1)))[0]==CAPTURE_TEXT,
                 "exact local Quick Capture rehydration")
            capture(gm_wid,"quick-capture-restored-local")
            current_envelope=dict(version=1,sessionId=session_id,capturedRevision=detached_revision,baselineRecordSha256=baseline_sha,text=CAPTURE_TEXT)
            current_fields=[[expected_label,CAPTURE_TEXT],["Native session Quick Capture draft recovery v1",json.dumps(current_envelope,separators=(",",":"),ensure_ascii=False)]]
            # A fresh host may coincidentally use the same numeric revision
            # as the captured source. When the canonical fields are equal,
            # the existing detached checkpoint already covers this value;
            # the debounced recovery key must not issue a duplicate.
            if current_fields==original_fields:
                time.sleep(3.5)
                expected_restore=[]
            else:
                wait(lambda:checkpoint_receipt(current_fields),"exact new local-only recovery checkpoint")
                expected_restore=[dict(phase="sent",method="recovery.autoCheckpoint",params=dict(expectedRevision=detached_revision,draftFields=current_fields))]
            after_restore=sent_rows()
            after_restore_hash=sent_digest(after_restore)
            assert after_restore[:len(before_restore)]==before_restore
            assert after_restore[len(before_restore):]==expected_restore,(before_restore,after_restore)
            restore_delta=wire_rows()[len(before_wire):]
            assert len(restore_delta)==2*len(expected_restore)
            if expected_restore:
                assert restore_delta[0]==expected_restore[0] and restore_delta[1]["phase"]=="ack" and restore_delta[1]["method"]=="recovery.autoCheckpoint" and restore_delta[1]["ok"]
            (out/"restore-wire-window.json").write_text(json.dumps({"beforeSha256":before_restore_hash,
                "afterSha256":after_restore_hash,"delta":restore_delta},indent=2)+"\n")
            assert value("dirty-indicator")=="UNSAVED CHANGES"
            before_discard_wire=wire_rows()
            click("session-capture-discard")
            def empty_capture():
                ref=keyed("session-capture-text")
                if not ref or props(access,ref).get("Name")!="Private quick capture text":return False
                if TEXT in call(access,ref,A,"GetInterfaces")[0] and call(access,ref,TEXT,"GetText",GLib.Variant("(ii)",(0,-1)))[0]!="":return False
                return text_present("0 / 65536 UTF-8 bytes") and not enabled("session-capture-submit") and not enabled("session-capture-discard")
            wait(empty_capture,"exact empty disabled local capture after explicit discard")
            wait(lambda:checkpoint_receipt([]),"exact detached recovery checkpoint without C")
            after_discard=sent_rows()
            after_discard_hash=sent_digest(after_discard)
            assert after_discard[:len(after_restore)]==after_restore
            expected_discard=dict(phase="sent",method="recovery.autoCheckpoint",params=dict(expectedRevision=detached_revision,draftFields=[]))
            assert after_discard[len(after_restore):]==[expected_discard],(after_restore,after_discard)
            discard_delta=wire_rows()[len(before_discard_wire):]
            assert len(discard_delta)==2 and discard_delta[0]==expected_discard and discard_delta[1]["phase"]=="ack" and discard_delta[1]["method"]=="recovery.autoCheckpoint" and discard_delta[1]["ok"]
            (out/"discard-wire-window.json").write_text(json.dumps({"beforeSha256":after_restore_hash,
                "afterSha256":after_discard_hash,"delta":discard_delta},indent=2)+"\n")
            # Save happens only after explicit C discard; it cannot submit C.
            replace_empty("save-path",str(detached),"New package folder path")
            click("save-campaign")
            wait(lambda:detached.is_dir() and value("dirty-indicator")=="NATIVE RUNE",
                 "detached B save after C discard")
            close(p,gm_wid)
            restored=rpc(host,env,[("campaign.open",dict(path=str(detached),expectedRevision=0)),
                                   ("campaign.inspect",{})])[1]
            whole=restored["campaign"]
            assert whole["id"]!=baseline["id"]
            assert whole["sessions"]==baseline["sessions"],whole["sessions"]
            assert digest(snapshot)==snapshot_digest
            assert readback("source-final",baseline)==source_before
            store("detached-readback",dict(campaign=restored))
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
    print("PASS: actual detached recovery, exact local Session Quick Capture restore/discard with automatic snapshots only, unchanged source")


if __name__ == "__main__":
    main()
