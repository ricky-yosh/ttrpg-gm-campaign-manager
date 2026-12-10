#!/usr/bin/python3
"""Actual automatic recovery of one existing Session Places private visit note.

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
if os.environ.get("CAMPAIGN_SESSION_PLACES_PROXY") == "1":
    with subprocess.Popen([os.environ["CAMPAIGN_REAL_HOST"], "serve"],
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True) as child, open(
                          os.environ["CAMPAIGN_SESSION_PLACES_WIRE"], "w", buffering=1) as log:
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


def exact_request(row, expected):
    return row.get("id") is not None and {k: v for k, v in row.items() if k != "id"} == expected


A, ACTION, COMPONENT, TEXT = common.A, common.ACTION, common.COMPONENT, common.TEXT
PROPERTIES, DBUS, REGISTRY = common.PROPERTIES, common.DBUS, common.REGISTRY
EDITABLE, ENABLED, FOCUSED = common.EDITABLE, common.ENABLED, common.FOCUSED
digest, connect, call, props = common.digest, common.connect, common.call, common.props
children, states, tree, wait, rpc = common.children, common.states, common.tree, common.wait, common.rpc
FIRST_CAMPAIGN = "Synthetic Session Places private note recovery"
SESSION_TITLE = "Synthetic historical visit recovery"
LOCATION_NAME = "Synthetic quiet quay"
BASELINE_NOTE = "Accepted GM visit note"
DRAFT_NOTE = "Recovered private visit note PRIVATE_SESSION_PLACES_CANARY"
OPAQUE_NOTE = "PRIVATE_OPAQUE_HISTORY_SIBLING"
ENVELOPE_LABEL = "Native Session Places existing visit note draft recovery v1"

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
                                CAMPAIGN_REAL_HOST=str(host),CAMPAIGN_SESSION_PLACES_PROXY="1",
                                CAMPAIGN_SESSION_PLACES_WIRE=str(out/(label+"-wire.jsonl")))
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
                opened, inspected, status, live = rpc(host,env,[
                    ("campaign.open",dict(path=str(package),expectedRevision=0)),
                    ("campaign.inspect",{}),("presentation.status",{}),("presentation.live",{})])
                assert opened["path"] == str(package) and inspected["path"] == str(package)
                assert not inspected["dirty"] and opened == inspected
                whole=inspected["campaign"]
                assert whole["name"]==FIRST_CAMPAIGN
                assert whole==expected,whole
                assert status["status"]=="stopped" and status["checkpointPaused"] is False
                assert status["liveSelection"]==status["nextSelection"]=={"kind":"blank"} and live is None
                assert "PRIVATE" not in json.dumps(status)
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
                    location=request("location.create",name=LOCATION_NAME,expectedRevision=revision)["location"]
                    session=request("session.create",title=SESSION_TITLE,date="2026-12-09",
                        happened=[
                            dict(type="p",children=[dict(text="Accepted visit context")]),
                            dict(type="futureWidget",opaque=dict(keep=[False,0,OPAQUE_NOTE]),
                                 children=[dict(text=OPAQUE_NOTE)]),
                        ],expectedRevision=revision)["session"]
                    visit_result=request("session.visit.record",sessionId=session["id"],
                        place=dict(kind="location",locationId=location["id"]),
                        note=BASELINE_NOTE,expectedRevision=revision)
                    session=visit_result["session"]
                    workspace=request("workspace.status")
                    request("workspace.apply",campaignId=campaign["id"],
                        expectedWorkspaceRevision=workspace["workspaceRevision"],
                        action=dict(kind="open",destination=dict(kind="record",
                            recordKind="session",recordId=session["id"])))
                    workspace=request("workspace.status")
                    request("workspace.apply",campaignId=campaign["id"],
                        expectedWorkspaceRevision=workspace["workspaceRevision"],
                        action=dict(kind="saveLayout"))
                    request("campaign.save",path=str(package),expectedRevision=revision)
                    baseline=request("campaign.inspect")["campaign"]
                    session=next(row for row in baseline["sessions"] if row["id"]==session["id"])
                    child.stdin.close();assert child.wait(timeout=10)==0
                    return baseline,session,session["visits"][0]

            baseline,session_record,visit=seed()
            assert package.is_dir()
            source_before=readback("source-before",baseline)
            p,gm_wid,gm,native_ref=start("session-places-note-source",True)
            click("open-campaign")
            wait(lambda:value("campaign-title")==FIRST_CAMPAIGN
                 and text_present(SESSION_TITLE) and enabled("session-places-open"),
                 "exact saved Session owner with Places entry")
            click("session-places-open")
            session_id=session_record["id"]
            visit_id=visit["id"]
            def field_text(key):
                ref=keyed(key)
                if not ref or TEXT not in call(access,ref,A,"GetInterfaces")[0]:return None
                return call(access,ref,TEXT,"GetText",GLib.Variant("(ii)",(0,-1)))[0]
            wait(lambda:keyed("session-places-visit-0-edit")
                 and text_present(f"Historical visit ID [{visit_id}]")
                 and value("session-places-visit-note-0")==BASELINE_NOTE,
                 "exact existing visit ID and accepted private note")
            assert not window("Player preview")
            click("session-places-visit-0-edit")
            wait(lambda:field_text("session-places-note")==BASELINE_NOTE,
                 "exact edit form baseline for selected visit")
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
            replace_exact("session-places-note",BASELINE_NOTE,DRAFT_NOTE)
            assert field_text("session-places-note")==DRAFT_NOTE
            assert not window("Player preview")
            capture(gm_wid,"unsubmitted-session-place-note")
            state_dir=private/"state"/"ttrpg-gm-campaign-manager-recovery-v1"
            visit_id=visit["id"]
            expected_label=f'Session {{ id: "{session_id}" }}: Existing visit note'
            # Match the source's serde_json::to_vec(SessionRecord) digest:
            # preserve the accepted record's serialized field order.
            baseline_sha=hashlib.sha256(json.dumps(session_record,separators=(",",":"),ensure_ascii=False).encode()).hexdigest()
            def source_envelope(captured_revision,text=DRAFT_NOTE):
                return dict(version=1,campaignId=baseline["id"],sessionId=session_id,
                    visitId=visit_id,capturedRevision=captured_revision,
                    baselineRecordSha256=baseline_sha,baseline=BASELINE_NOTE,text=text)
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
                    if parsed!=source_envelope(body.get("capturedRevision")):continue
                    canonical=[[expected_label,DRAFT_NOTE],
                        [ENVELOPE_LABEL,json.dumps(source_envelope(body["capturedRevision"]),
                            separators=(",",":"),ensure_ascii=False)]]
                    if fields!=canonical:continue
                    return (candidate,hashlib.sha256(raw).hexdigest(),body["capturedRevision"])
                return None
            snapshot,snapshot_digest,source_revision=wait(exact_capture_snapshot,"exact automatic Session Places visit-note snapshot")
            assert source_revision>0
            source_raw=snapshot.read_bytes()
            (out/"source-snapshot.json").write_bytes(source_raw)
            report["sourceSnapshotSha256"]=snapshot_digest
            source_fields=json.loads(source_raw)["data"]["draftFields"]
            def field_digest(fields):
                return hashlib.sha256(json.dumps(fields,separators=(",",":"),ensure_ascii=False).encode()).hexdigest()
            source_wire=out/"session-places-note-source-wire.jsonl"
            def source_checkpoint_closed():
                trace=[json.loads(line) for line in source_wire.read_text().splitlines() if line]
                if len(trace)%2:return False
                pairs=list(zip(trace[::2],trace[1::2]))
                open_acks=[ack for sent,ack in pairs if sent.get("method")=="campaign.open"
                           and ack.get("phase")=="ack" and ack.get("method")=="campaign.open" and ack.get("ok")]
                if len(open_acks)!=1 or open_acks[0]["result"]["revision"]!=source_revision:
                    return False
                checkpoint_pairs=[]
                mutation_methods=[]
                previous_length=0
                for sent,ack in pairs:
                    if sent.get("phase")!="sent" or ack.get("phase")!="ack" or sent.get("id") is None or ack.get("id")!=sent["id"] or sent.get("method")!=ack.get("method"):
                        return False
                    if sent["method"] in ("campaign.open","recovery.autoCheckpoint"):
                        mutation_methods.append(sent["method"])
                    if sent["method"]!="recovery.autoCheckpoint":
                        continue
                    params=sent.get("params",{})
                    fields=params.get("draftFields")
                    if params.get("expectedRevision")!=source_revision or not isinstance(fields,list) or len(fields)!=2:
                        return False
                    if any(not isinstance(field,list) or len(field)!=2 for field in fields):
                        return False
                    local=[value for label,value in fields if label==expected_label]
                    envelopes=[value for label,value in fields if label==ENVELOPE_LABEL]
                    if (len(local)!=1 or len(envelopes)!=1 or fields[0][0]!=expected_label
                            or fields[1][0]!=ENVELOPE_LABEL or not isinstance(local[0],str)
                            or not local[0] or not DRAFT_NOTE.startswith(local[0])):
                        return False
                    length=len(local[0])
                    if length<=previous_length or len(checkpoint_pairs)>=len(DRAFT_NOTE):
                        return False
                    previous_length=length
                    try:parsed=json.loads(envelopes[0])
                    except (TypeError,ValueError):return False
                    canonical_envelope=source_envelope(source_revision,text=local[0])
                    canonical_fields=[[expected_label,local[0]],
                        [ENVELOPE_LABEL,json.dumps(canonical_envelope,separators=(",",":"),ensure_ascii=False)]]
                    if parsed!=canonical_envelope or fields!=canonical_fields:return False
                    if not ack.get("ok") or ack.get("error") is not None:return False
                    result=ack.get("result",{})
                    if (result.get("campaignId")!=baseline["id"]
                            or result.get("capturedRevision")!=source_revision
                            or result.get("draftFieldCount")!=2
                            or result.get("draftFieldsSha256")!=field_digest(fields)):
                        return False
                    checkpoint_pairs.append((sent,ack,local[0]))
                # Source typing may produce bounded, strictly increasing
                # nonempty prefixes, but the complete exact snapshot must be
                # the final acknowledged checkpoint before the crash.
                return (bool(checkpoint_pairs) and checkpoint_pairs[-1][2]==DRAFT_NOTE
                        and mutation_methods==["campaign.open"]+
                            ["recovery.autoCheckpoint"]*len(checkpoint_pairs))
            wait(source_checkpoint_closed,"exact source Session Places snapshot acknowledged before crash")
            source_child=report["launches"][-1]["sibling"]["pid"]
            os.kill(source_child,signal.SIGKILL)
            p.kill();p.wait(timeout=10)
            wait(lambda:not window("Campaign Manager"),"abrupt termination")
            wait(lambda:not os.path.exists(f"/proc/{source_child}/exe"),"exact sibling host termination")
            # Revalidate the now-frozen source wire after termination. The
            # pre-crash gate may have observed the completed checkpoint just
            # before another timer tick; this second pass proves no duplicate,
            # partial, or out-of-order checkpoint followed it before the kill.
            assert source_checkpoint_closed(),"frozen source wire ends with exact complete acknowledged checkpoint sequence"
            frozen_source_trace=[json.loads(line) for line in source_wire.read_text().splitlines() if line]
            frozen_source_checkpoint_count=sum(1 for sent in frozen_source_trace[::2]
                                               if sent.get("method")=="recovery.autoCheckpoint")
            assert frozen_source_checkpoint_count>0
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
                 and text_present(SESSION_TITLE)
                 and text_present(expected_label)
                 and keyed("session-places-open")
                 and enabled("restore-session-place-note-draft"),
                 "exact scoped Session Places visit-note offer on focused clean Session")
            capture(gm_wid,"session-place-note-review-before-restore")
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
                    if exact_request(sent_,dict(phase="sent",method="recovery.autoCheckpoint",params=dict(expectedRevision=detached_revision,draftFields=expected_fields))):
                        if ack_.get("id")==sent_["id"] and ack_.get("phase")=="ack" and ack_.get("method")=="recovery.autoCheckpoint" and ack_.get("ok"):
                            result=ack_["result"]
                            assert result["campaignId"]==detached_campaign and result["capturedRevision"]==detached_revision
                            if expected_fields:
                                assert result.get("draftFieldCount")==len(expected_fields) and result.get("draftFieldsSha256")==field_digest(expected_fields)
                            else:
                                assert result.get("draftFieldCount",0)==0 and not result.get("draftFieldsSha256")
                            return i,ack_
                return None
            wait(lambda:checkpoint_receipt(original_fields),"settled exact detached retained-review checkpoint")
            before_restore=sent_rows();before_restore_hash=sent_digest(before_restore);before_wire=wire_rows()
            forbidden_authoring={"session.update","session.beat.update","session.visit.record",
                "session.visit.update","session.visit.remove","session.visit.reorder","session.beat.setPlace","campaign.save"}
            assert not any(row["method"] in forbidden_authoring for row in before_restore)
            click("restore-session-place-note-draft")
            wait(lambda:field_text("session-places-note")==DRAFT_NOTE
                 and text_present(f"Historical visit ID [{visit_id}]")
                 and keyed("session-places-cancel"),
                 "exact local restored note on the same existing visit")
            wait(lambda:not keyed("restore-session-place-note-draft"),"one restore offer consumed exactly once")
            assert not window("Player preview"),"private local Session Places note must never open a Player preview"
            capture(gm_wid,"session-place-note-restored-local")
            # Restore re-enters one canonical local form. Its exact typed C
            # checkpoint is allowed; no Session or visit authoring is submitted.
            current_envelope=dict(version=1,campaignId=detached_campaign,sessionId=session_id,
                visitId=visit_id,capturedRevision=detached_revision,
                baselineRecordSha256=baseline_sha,baseline=BASELINE_NOTE,text=DRAFT_NOTE)
            expected_fields=[[expected_label,DRAFT_NOTE],
                [ENVELOPE_LABEL,json.dumps(current_envelope,separators=(",",":"),ensure_ascii=False)]]
            expected_restore=dict(phase="sent",method="recovery.autoCheckpoint",
                params=dict(expectedRevision=detached_revision,draftFields=expected_fields))
            assert expected_fields!=original_fields
            wait(lambda:checkpoint_receipt(expected_fields),"exact detached local Session Places note checkpoint")
            after_restore=sent_rows();after_restore_hash=sent_digest(after_restore)
            assert after_restore[:len(before_restore)]==before_restore
            assert len(after_restore)==len(before_restore)+1 and exact_request(after_restore[-1],expected_restore),(before_restore,after_restore)
            restore_delta=wire_rows()[len(before_wire):]
            assert len(restore_delta)==2 and exact_request(restore_delta[0],expected_restore) and restore_delta[0]["id"]==restore_delta[1]["id"]
            assert restore_delta[1]["phase"]=="ack" and restore_delta[1]["method"]=="recovery.autoCheckpoint" and restore_delta[1]["ok"]
            assert not any(row["method"] in forbidden_authoring for row in after_restore)
            (out/"restore-wire-window.json").write_text(json.dumps({"beforeSha256":before_restore_hash,
                "afterSha256":after_restore_hash,"sourceCapturedRevision":source_revision,
                "detachedRevision":detached_revision,"fieldsEqual":expected_fields==original_fields,
                "delta":restore_delta},indent=2)+"\n")
            # Cancel the explicit local visit-note form. Only its empty C
            # checkpoint may follow; accepted visit data remains untouched.
            before_discard_wire=wire_rows()
            click("session-places-cancel")
            wait(lambda:not keyed("session-places-note")
                 and value("session-places-visit-note-0")==BASELINE_NOTE
                 and keyed("session-places-visit-0-edit"),
                 "accepted visit baseline after explicit local Cancel")
            assert not window("Player preview")
            wait(lambda:checkpoint_receipt([]),"exact detached empty checkpoint after cancel")
            after_discard=sent_rows();after_discard_hash=sent_digest(after_discard)
            expected_discard=dict(phase="sent",method="recovery.autoCheckpoint",
                params=dict(expectedRevision=detached_revision,draftFields=[]))
            assert after_discard[:len(after_restore)]==after_restore
            assert len(after_discard)==len(after_restore)+1 and exact_request(after_discard[-1],expected_discard),(after_restore,after_discard)
            discard_delta=wire_rows()[len(before_discard_wire):]
            assert len(discard_delta)==2 and exact_request(discard_delta[0],expected_discard) and discard_delta[0]["id"]==discard_delta[1]["id"]
            assert discard_delta[1]["phase"]=="ack" and discard_delta[1]["method"]=="recovery.autoCheckpoint" and discard_delta[1]["ok"]
            assert not any(row["method"] in forbidden_authoring for row in after_discard)
            (out/"discard-wire-window.json").write_text(json.dumps({"beforeSha256":after_restore_hash,
                "afterSha256":after_discard_hash,"delta":discard_delta},indent=2)+"\n")
            # Save occurs after explicit editor cancel; detached package remains the accepted baseline.
            replace_empty("save-path",str(detached),"New package folder path")
            click("save-campaign")
            wait(lambda:detached.is_dir() and value("dirty-indicator")=="NATIVE RUNE",
                 "detached B save after C discard")
            close(p,gm_wid)
            restored, held_status, live=rpc(host,env,[
                ("campaign.open",dict(path=str(detached),expectedRevision=0)),
                ("campaign.inspect",{}),("presentation.status",{}),("presentation.live",{})])[1:]
            assert held_status["status"]=="stopped" and held_status["checkpointPaused"] is False
            assert held_status["liveSelection"]==held_status["nextSelection"]=={"kind":"blank"}
            assert live is None and "PRIVATE" not in json.dumps(held_status)
            whole=restored["campaign"]
            assert whole["id"]!=baseline["id"]
            assert whole["sessions"]==baseline["sessions"],whole["sessions"]
            assert {k:v for k,v in whole.items() if k not in {"id","createdAt","updatedAt"}}=={k:v for k,v in baseline.items() if k not in {"id","createdAt","updatedAt"}}
            assert DRAFT_NOTE not in json.dumps(whole) and not window("Player preview")
            assert hashlib.sha256(snapshot.read_bytes()).hexdigest()==snapshot_digest
            assert readback("source-final",baseline)==source_before
            assert (out/"source-before.json").read_bytes()==(out/"source-after-crash.json").read_bytes()==(out/"source-final.json").read_bytes()
            report["sourceRawInspectionSha256"]=digest(out/"source-before.json")
            store("detached-readback",dict(campaign=restored))
            mutations=set(rpc(host,env,[("system.describe",{})])[0]["mutations"])
            def exact_closed_mutations(path, expected):
                trace=[json.loads(line) for line in path.read_text().splitlines() if line]
                assert len(trace)%2==0
                ids=[r.get("id") for r in trace[::2]]
                assert None not in ids and len(ids)==len(set(ids))
                for sent,ack in zip(trace[::2],trace[1::2]):
                    assert sent["phase"]=="sent" and ack["phase"]=="ack" and sent["method"]==ack["method"] and sent.get("id") is not None and sent["id"]==ack.get("id") and ack["ok"] and ack.get("error") is None,(sent,ack)
                assert [r["method"] for r in trace[::2] if r["method"] in mutations]==expected
                report.setdefault("closedWires",{})[path.name]=dict(pairs=len(ids),mutations=expected,sha256=digest(path))
            exact_closed_mutations(source_wire,["campaign.open"]+
                ["recovery.autoCheckpoint"]*frozen_source_checkpoint_count)
            exact_closed_mutations(wire_path,["recovery.restore","recovery.autoCheckpoint",
                "recovery.autoCheckpoint","recovery.autoCheckpoint","campaign.save"])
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
    print("PASS: actual detached recovery, exact local Session Places visit-note restore and Cancel, unchanged source")


if __name__ == "__main__":
    main()
