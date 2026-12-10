#!/usr/bin/python3
"""Actual automatic recovery of one typed v2 literal Session note section.

Pass exact sibling campaign-native path, new evidence directory, and --section
prep, happened or summary. The established v1 Where-left-off verifier is unchanged.
Works with default-off optimized release and normal development binary.
"""
from importlib.util import spec_from_file_location, module_from_spec
from pathlib import Path
import os, sys
import argparse, hashlib, json, select, subprocess, tempfile, time
import signal

# When started by the native application as CAMPAIGN_HOST, transparently
# forward every JSON-RPC request once while retaining independent wire proof.
if os.environ.get("CAMPAIGN_SESSION_NOTE_PROXY") == "1":
    with subprocess.Popen([os.environ["CAMPAIGN_REAL_HOST"], "serve"],
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True) as child, open(
                          os.environ["CAMPAIGN_SESSION_NOTE_WIRE"], "w", buffering=1) as log:
        try:
            for line in sys.stdin:
                request = json.loads(line)
                log.write(json.dumps(dict(id=request.get("id"),phase="sent", method=request["method"], params=request["params"]))+"\n")
                child.stdin.write(line);child.stdin.flush()
                response = child.stdout.readline()
                if not response:break
                reply=json.loads(response)
                if request.get("jsonrpc") != "2.0" or reply.get("jsonrpc") != "2.0" or "id" not in request or "id" not in reply or reply["id"] != request["id"]:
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
SESSION_TITLE = "Synthetic session note recovery"
BEAT_ID = "synthetic-beat-target"
BASELINE_TITLE = "Accepted synthetic beat"
DRAFT_NOTE = "recovered literal PRIVATE_SESSION_NOTE_CANARY"
ENVELOPE_LABEL = "Native Session note leaf draft recovery v2"
SECTIONS = {
    "whereLeftOff": "Where we left off",
    "prep": "Preparation",
    "happened": "What happened",
    "summary": "Player summary (GM draft)",
}
BASELINES = {key: "Accepted exact " + key + " private baseline" for key in SECTIONS}

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("native", type=Path)
    parser.add_argument("evidence", type=Path)
    parser.add_argument("--section", required=True, choices=("prep", "happened", "summary"))
    args = parser.parse_args()
    section = args.section
    section_label = SECTIONS[section]
    leaf_key = f"session-{section}-leaf-0-c0"
    BASELINE_NOTE = BASELINES[section]
    FIRST_CAMPAIGN = f"Synthetic Session {section} recovery"

    def canonical_sha(value):
        return hashlib.sha256(json.dumps(value,sort_keys=True,separators=(",",":"),ensure_ascii=False).encode()).hexdigest()

    def make_envelope(source_campaign, session_id, revision, sha):
        # Canonical Rust struct order; equality compares the actual UTF-8
        # bytes after serialization, not just an unordered JSON object.
        return dict(version=2,campaignId=source_campaign,sessionId=session_id,
                    section=section,capturedRevision=revision,
                    baselineRecordSha256=sha,root=0,children=[0],
                    baseline=BASELINE_NOTE,text=DRAFT_NOTE)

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
    report = dict(section=section, sectionLabel=section_label, candidate=hashes, script=digest(Path(__file__)), helper=digest(Path(common.__file__)), launches=[], scope="private synthetic X11, exact one-to-one host relay for mutation observation; not physical display certification")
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

            current_wire = None
            def start(label, reopen=False):
                nonlocal current_wire
                current_wire = out/(label+"-wire.jsonl")
                argv = [str(native)] + ([str(package)] if reopen else [])
                native_env=dict(env,CAMPAIGN_HOST=str(Path(__file__).resolve()),
                                CAMPAIGN_REAL_HOST=str(host),CAMPAIGN_SESSION_NOTE_PROXY="1",
                                CAMPAIGN_SESSION_NOTE_WIRE=str(out/(label+"-wire.jsonl")))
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
            def closed_prefix():
                if not current_wire or not current_wire.exists():return None
                raw=current_wire.read_text()
                if not raw or not raw.endswith("\n"):return None
                trace=[json.loads(l) for l in raw.splitlines()]
                if len(trace)%2:return None
                ids=set()
                for q,r in zip(trace[::2],trace[1::2],strict=True):
                    assert q["phase"]=="sent" and r["phase"]=="ack" and q["method"]==r["method"]
                    assert q["id"]==r["id"] and q["id"] not in ids and r["ok"]
                    ids.add(q["id"])
                return trace
            actions_log=[]
            def click(key,expected_name=None):
                # Two identical settled enabled observations with a closed
                # wire prefix, then exactly one admitted action. No replay.
                previous=None
                def admitted():
                    nonlocal previous
                    before=closed_prefix()
                    ref=keyed(key)
                    if not before or not ref:
                        previous=None;return None
                    status=states(access,ref)
                    name=props(access,ref).get("Name")
                    if ENABLED not in status or (expected_name and name!=expected_name):
                        previous=None;return None
                    if ACTION not in call(access,ref,A,"GetInterfaces")[0]:
                        previous=None;return None
                    actions=[call(access,ref,ACTION,"GetName",GLib.Variant("(i)",(i,)))[0]
                             for i in range(props(access,ref,ACTION)["NActions"])]
                    if actions!=["click"] or closed_prefix()!=before or int(xdo("getwindowfocus"),0)!=int(gm_wid,0):
                        previous=None;return None
                    signature=(ref,tuple(status),name,len(before))
                    if signature!=previous:
                        previous=signature;return None
                    return ref,before,name
                ref,before,name=wait(admitted,key+" exact settled enabled control",45)
                actions_log.append(dict(launch=current_wire.name,key=key,name=name,ref=list(ref),wirePairs=len(before)//2))
                store("actions",actions_log)
                assert call(access,ref,ACTION,"DoAction",GLib.Variant("(i)",(0,)))[0],key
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
                        beats=[dict(id=BEAT_ID,title=BASELINE_TITLE,status="planned",notes=[dict(type="p",children=[dict(text="Private accepted beat note")])])],
                        expectedRevision=revision)["session"]
                    # Distinct same-path literals detect accidental wrong-section
                    # routing. Preserve every untouched section and beat exactly.
                    for key, literal in BASELINES.items():
                        session_record[key]=[dict(type="p",children=[dict(text=literal)])]
                    session_record=request("session.update",session=session_record,expectedRevision=revision)["session"]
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
            p,gm_wid,gm,native_ref=start("session-note-source",True)
            click("open-campaign")
            click("session-edit","Edit session")
            wait(lambda:keyed(leaf_key),"exact editable "+section_label+" leaf")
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
            replace_exact(leaf_key,BASELINE_NOTE,DRAFT_NOTE)
            capture(gm_wid,"unsubmitted-session-note")
            store("unsubmitted-session-note-tree",rows(True))
            state_dir=private/"state"/"ttrpg-gm-campaign-manager-recovery-v1"
            session_id=session_record["id"]
            expected_label=f'Session {{ id: "{session_id}" }}: {section_label} note leaf'
            baseline_sha=hashlib.sha256(json.dumps(session_record,sort_keys=True,separators=(",",":"),ensure_ascii=False).encode()).hexdigest()
            def exact_capture_snapshot():
                for candidate in state_dir.glob("auto-*.campaign-recovery.json"):
                    try:raw=candidate.read_bytes();data=json.loads(raw)
                    except (OSError,ValueError):continue
                    body=data.get("data",{})
                    if body.get("campaign",{}).get("id")!=baseline["id"]:continue
                    fields=body.get("draftFields",[])
                    envelope=[value for label,value in fields if label==ENVELOPE_LABEL]
                    local=[value for label,value in fields if label==expected_label]
                    if len(envelope)!=1 or local!=[DRAFT_NOTE] or len(fields)!=2:continue
                    try:parsed=json.loads(envelope[0])
                    except (TypeError,ValueError):continue
                    expected=make_envelope(baseline["id"],session_id,body.get("capturedRevision"),baseline_sha)
                    if parsed!=expected or envelope[0]!=json.dumps(expected,separators=(",",":"),ensure_ascii=False):continue
                    assert body["campaign"]==baseline, "source recovery contains an applied or changed campaign"
                    return (candidate,hashlib.sha256(raw).hexdigest(),body["capturedRevision"])
                return None
            snapshot,snapshot_digest,source_revision=wait(exact_capture_snapshot,"exact automatic Session session-note snapshot")
            assert source_revision>0
            snapshot_document=json.loads(snapshot.read_bytes())
            source_fields=snapshot_document["data"]["draftFields"]
            assert source_fields==[[expected_label,DRAFT_NOTE],[ENVELOPE_LABEL,json.dumps(
                make_envelope(baseline["id"],session_id,source_revision,baseline_sha),separators=(",",":"),ensure_ascii=False)]]
            store("source-captured-envelope",dict(fields=source_fields,snapshotFileSha256=snapshot_digest,
                sourceCampaignId=baseline["id"],capturedRevision=source_revision))
            source_wire=out/"session-note-source-wire.jsonl"
            def source_checkpoint_closed():
                trace=[json.loads(line) for line in source_wire.read_text().splitlines() if line]
                if len(trace)%2:return False
                for sent,ack in zip(trace[::2],trace[1::2]):
                    if exact_request(sent,dict(phase="sent",method="recovery.autoCheckpoint",params=dict(expectedRevision=source_revision,draftFields=source_fields))) and ack.get("id")==sent["id"] and ack.get("phase")=="ack" and ack.get("method")=="recovery.autoCheckpoint" and ack.get("ok"):
                        result=ack["result"]
                        return (result["campaignId"]==baseline["id"] and result["capturedRevision"]==source_revision
                            and result.get("draftFieldCount")==2 and result.get("draftFieldsSha256")==canonical_sha(source_fields)
                            and result["path"]==str(snapshot) and result["integritySha256"]==snapshot_document["integritySha256"])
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
                 and keyed("session-edit") and value("session-edit")=="Edit session"
                 and not keyed(leaf_key) and enabled("restore-session-note-leaf-draft")
                 and value("restore-session-note-leaf-draft")==f"Restore Session {section_label} note",
                 "exact scoped Session session-note offer on clean Read surface")
            capture(gm_wid,"session-note-review-before-restore")
            store("session-note-review-before-restore-tree",rows(True))
            wire_path=out/"recovery-discovery-wire.jsonl"
            def wire_rows():return [json.loads(line) for line in wire_path.read_text().splitlines() if line]
            def sent_rows():return [row for row in wire_rows() if row.get("phase")=="sent"]
            def sent_digest(rows_):return hashlib.sha256(json.dumps(rows_,sort_keys=True,separators=(",",":"),ensure_ascii=False).encode()).hexdigest()
            restored_ack=next(r for r in wire_rows() if r["phase"]=="ack" and r["method"]=="recovery.restore" and r["ok"])
            detached_revision=restored_ack["result"]["revision"]
            detached_campaign=restored_ack["result"]["campaign"]["id"]
            assert detached_campaign!=baseline["id"] and detached_revision>0
            assert restored_ack["result"]["dirty"] and restored_ack["result"]["path"] is None
            assert restored_ack["result"]["campaign"]["sessions"]==baseline["sessions"]
            receipt=[q for q in sent_rows() if q["method"]=="recovery.restore"]
            assert len(receipt)==1 and receipt[0]["id"]==restored_ack["id"]
            assert receipt[0]["params"]["path"]==str(snapshot)
            assert receipt[0]["params"]["expectedRevision"]==0
            assert receipt[0]["params"]["expectedIntegritySha256"]==snapshot_document["integritySha256"]
            assert receipt[0]["params"]["discardChanges"] is False
            provenance=dict(section=section,sourceCampaignId=baseline["id"],detachedCampaignId=detached_campaign,sourceCapturedRevision=source_revision,detachedRevision=detached_revision,baselineRecordSha256=baseline_sha)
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
                                assert result.get("draftFieldCount")==len(expected_fields) and result.get("draftFieldsSha256")==canonical_sha(expected_fields)
                            else:
                                assert result.get("draftFieldCount",0)==0 and not result.get("draftFieldsSha256")
                            return i,ack_
                return None
            wait(lambda:checkpoint_receipt(original_fields),"settled exact detached retained-review checkpoint")
            before_restore=sent_rows();before_restore_hash=sent_digest(before_restore);before_wire=wire_rows()
            assert not any(row["method"] in {"session.update","campaign.save","session.beat.update"} for row in before_restore)
            click("restore-session-note-leaf-draft",f"Restore Session {section_label} note")
            def exact_sections(edited):
                current=rows(True)
                for key,literal in BASELINES.items():
                    matches=[r for r in current if r["id"]==f"session-{key}-leaf-0-c0"]
                    if len(matches)!=1:return None
                    row=matches[0]
                    expected=DRAFT_NOTE if edited and key==section else literal
                    if row.get("text")!=expected or EDITABLE not in row["states"]:return None
                return current
            def restored_note():
                return exact_sections(True)
            restored_rows=wait(restored_note,"exact literal "+section_label+" note leaf and unchanged other three sections")
            store("session-note-restored-local-tree",restored_rows)
            wait(lambda:not keyed("restore-session-note-leaf-draft"),"one restore offer consumed exactly once")
            assert not window("Player preview"),"private local Session note must never open a Player preview"
            assert value("presenter-status")=="Stopped • saved checkpoint"
            capture(gm_wid,"session-note-restored-local")
            assert value("dirty-indicator")=="UNSAVED CHANGES"
            # Restore re-enters a canonical local draft at detached revision. Its
            # one exact automatic checkpoint is allowed; authoring/save RPCs are not.
            current_envelope=make_envelope(detached_campaign,session_id,detached_revision,baseline_sha)
            expected_fields=[[expected_label,DRAFT_NOTE],
                [ENVELOPE_LABEL,json.dumps(current_envelope,separators=(",",":"),ensure_ascii=False)]]
            expected_restore=dict(phase="sent",method="recovery.autoCheckpoint",
                params=dict(expectedRevision=detached_revision,draftFields=expected_fields))
            # Even if numerical revisions happen to match, V2 provenance
            # changes from the original campaign to the detached campaign.
            assert expected_fields!=original_fields
            wait(lambda:checkpoint_receipt(expected_fields),"exact detached local session-note checkpoint")
            after_restore=sent_rows();after_restore_hash=sent_digest(after_restore)
            assert after_restore[:len(before_restore)]==before_restore
            assert len(after_restore)==len(before_restore)+1 and exact_request(after_restore[-1],expected_restore),(before_restore,after_restore)
            restore_delta=wire_rows()[len(before_wire):]
            assert len(restore_delta)==2 and exact_request(restore_delta[0],expected_restore) and restore_delta[0]["id"]==restore_delta[1]["id"]
            assert restore_delta[1]["phase"]=="ack" and restore_delta[1]["method"]=="recovery.autoCheckpoint" and restore_delta[1]["ok"]
            assert not any(row["method"] in {"session.update","campaign.save","session.beat.update"} for row in after_restore)
            (out/"restore-wire-window.json").write_text(json.dumps({"beforeSha256":before_restore_hash,
                "afterSha256":after_restore_hash,"sourceCapturedRevision":source_revision,
                "detachedRevision":detached_revision,"fieldsEqual":expected_fields==original_fields,
                "delta":restore_delta},indent=2)+"\n")
            # Explicitly cancel the local editor; only the empty app-owned
            # checkpoint may follow, and no authoring/save call is admitted.
            before_discard_wire=wire_rows()
            click("session-discard")
            wait(lambda:enabled("session-edit") and not keyed(leaf_key),"exact baseline editor after explicit cancel")
            store("session-note-cancelled-tree",rows(True))
            capture(gm_wid,"session-note-cancelled")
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
            assert not any(row["method"] in {"session.update","campaign.save","session.beat.update"} for row in after_discard)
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
            assert live is None and "PRIVATE_SESSION_NOTE_CANARY" not in json.dumps(held_status)
            whole=restored["campaign"]
            assert whole["id"]==detached_campaign!=baseline["id"]
            assert whole==dict(baseline,id=whole["id"],createdAt=whole["createdAt"],updatedAt=whole["updatedAt"])
            assert whole["sessions"]==baseline["sessions"],whole["sessions"]
            for key,literal in BASELINES.items():
                assert whole["sessions"][0][key]==[dict(type="p",children=[dict(text=literal)])]
            assert not restored["dirty"]
            assert DRAFT_NOTE not in json.dumps(whole) and not window("Player preview")
            assert hashlib.sha256(snapshot.read_bytes()).hexdigest()==snapshot_digest
            assert readback("source-final",baseline)==source_before
            store("detached-readback",dict(campaign=restored,status=held_status,liveEndpoint=live))
            mutations=set(rpc(host,env,[("system.describe",{})])[0]["mutations"])
            def exact_closed_mutations(path, expected):
                trace=[json.loads(line) for line in path.read_text().splitlines() if line]
                assert len(trace)%2==0
                ids=[r.get("id") for r in trace[::2]]
                assert None not in ids and len(ids)==len(set(ids))
                for sent,ack in zip(trace[::2],trace[1::2]):
                    assert sent["phase"]=="sent" and ack["phase"]=="ack" and sent["method"]==ack["method"] and sent.get("id") is not None and sent["id"]==ack.get("id") and ack["ok"] and ack.get("error") is None,(sent,ack)
                assert [r["method"] for r in trace[::2] if r["method"] in mutations]==expected
            exact_closed_mutations(source_wire,["campaign.open","recovery.autoCheckpoint"])
            exact_closed_mutations(wire_path,["recovery.restore","recovery.autoCheckpoint",
                "recovery.autoCheckpoint","recovery.autoCheckpoint","campaign.save"])
            saves=[r for r in wire_rows() if r["phase"]=="sent" and r["method"]=="campaign.save"]
            assert len(saves)==1 and saves[0]["params"]["path"]==str(detached)
            assert saves[0]["params"]["expectedRevision"]==detached_revision
            assert all(r["method"] not in ("presentation.stage","presentation.play","presentation.resume") for r in wire_rows())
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
    print(f"PASS: actual typed v2 Session {section} detached note-leaf restore and explicit cancel, unchanged source and other sections")


if __name__ == "__main__":
    main()
