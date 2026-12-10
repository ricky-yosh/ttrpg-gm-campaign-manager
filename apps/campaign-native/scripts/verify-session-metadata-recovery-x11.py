#!/usr/bin/python3
"""Actual Session metadata draft recovery, independent Cancel and corrected Apply/Save."""
from importlib.util import spec_from_file_location, module_from_spec
from pathlib import Path
import os, sys
import argparse, hashlib, json, select, subprocess, tempfile, time
import signal, copy

# When started by the native application as CAMPAIGN_HOST, transparently
# forward every JSON-RPC request once while retaining independent wire proof.
if os.environ.get("CAMPAIGN_SESSION_METADATA_PROXY") == "1":
    with subprocess.Popen([os.environ["CAMPAIGN_REAL_HOST"], "serve"],
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True) as child, open(
                          os.environ["CAMPAIGN_SESSION_METADATA_WIRE"], "w", buffering=1) as log:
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
SESSION_TITLE="Synthetic Session metadata recovery"
FIRST_CAMPAIGN="Synthetic Session metadata recovery"
BEAT_ID="synthetic-beat-target"
BASELINE_TITLE="Accepted synthetic beat"
BASELINE_DATE="2026-12-09"
ACCEPTED_DATE="2026-12-11"
DRAFT_TITLE="  PRIVATE_SESSION_TITLE_CANARY  "
INVALID_NUMBER="not a number"
VALID_NUMBER="12"
DRAFT_DATE="  local date  "
ENVELOPE_LABEL="Native Session metadata draft recovery v1"
BASELINES={key:"Private exact "+key+" baseline" for key in ("whereLeftOff","prep","happened","summary")}

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("native",type=Path)
    parser.add_argument("evidence",type=Path)
    args=parser.parse_args()
    def canonical_sha(value):
        return hashlib.sha256(json.dumps(value,sort_keys=True,separators=(",",":"),ensure_ascii=False).encode()).hexdigest()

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

            current_wire = None
            def start(label, reopen=False):
                nonlocal current_wire
                current_wire = out/(label+"-wire.jsonl")
                argv = [str(native)] + ([str(package)] if reopen else [])
                native_env=dict(env,CAMPAIGN_HOST=str(Path(__file__).resolve()),
                                CAMPAIGN_REAL_HOST=str(host),CAMPAIGN_SESSION_METADATA_PROXY="1",
                                CAMPAIGN_SESSION_METADATA_WIRE=str(out/(label+"-wire.jsonl")))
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
                    if ACTION not in call(access,ref,A,"GetInterfaces")[0] or call(access,ref,A,"GetRole")[0]!=43:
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
            def readback(label,expected):
                opened, inspected = rpc(host,env,[
                    ("campaign.open",dict(path=str(package),expectedRevision=0)),
                    ("campaign.inspect",{})])
                assert opened["path"] == str(package) and inspected["path"] == str(package)
                assert not inspected["dirty"] and opened == inspected
                whole=inspected["campaign"]
                assert whole["name"]==FIRST_CAMPAIGN
                assert whole==expected,whole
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

            def replace_exact(key,label,expected,replacement):
                previous=None
                def admitted(require_focus=False):
                    ref=keyed(key)
                    if not ref or props(access,ref).get("Name")!=label:return None
                    status=states(access,ref)
                    if ENABLED not in status or EDITABLE not in status or require_focus and FOCUSED not in status:return None
                    if TEXT in call(access,ref,A,"GetInterfaces")[0]:
                        text=call(access,ref,TEXT,"GetText",GLib.Variant("(ii)",(0,-1)))[0]
                    else:text=""
                    return ref if text==expected else None
                def stable():
                    nonlocal previous
                    before=closed_prefix()
                    ref=admitted()
                    if not before or not ref or closed_prefix()!=before or int(xdo("getwindowfocus"),0)!=int(gm_wid,0):
                        previous=None;return None
                    signature=(ref,tuple(states(access,ref)),len(before))
                    if signature!=previous:previous=signature;return None
                    return ref
                ref=wait(stable,key+" exact settled editable field",45)
                assert call(access,ref,COMPONENT,"GrabFocus")[0]
                wait(lambda:admitted(True),key+" exact focused field",45)
                assert int(xdo("getwindowfocus"),0)==int(gm_wid,0)
                xdo("key","--clearmodifiers","ctrl+a")
                if replacement:xdo("type","--clearmodifiers","--delay","35",replacement)
                else:xdo("key","BackSpace")
                def typed():
                    ref=keyed(key)
                    if not ref or FOCUSED not in states(access,ref):return False
                    return TEXT in call(access,ref,A,"GetInterfaces")[0] and call(access,ref,TEXT,"GetText",GLib.Variant("(ii)",(0,-1)))[0]==replacement
                wait(typed,key+" exact literal replacement",45)
                actions_log.append(dict(launch=current_wire.name,key=key,action="type",before=expected,after=replacement))
                store("actions",actions_log)

            def receipt(method,prior):
                def found():
                    current=closed_prefix()
                    if not current:return None
                    assert current[:len(prior)]==prior
                    matches=[(q,r) for q,r in zip(current[len(prior)::2],current[len(prior)+1::2]) if q["method"]==method]
                    assert len(matches)<=1,(method,matches)
                    return matches[0] if matches else None
                return wait(found,method+" exact unique ACK",45)

            def read_ready(session,require_enabled=True):
                date=session["date"] or "No date"
                group="Previous" if session["previous"] else "Upcoming/current"
                return bool(value("campaign-title")==FIRST_CAMPAIGN and keyed("session-edit") and (not require_enabled or enabled("session-edit"))
                    and value("session-edit")=="Edit session" and not keyed("session-title")
                    and text_present("Game session · "+session["title"])
                    and text_present(f'Session {session["number"]} · {date} · {group}')
                    and not window("Player preview")
                    and value("presenter-status")=="Stopped • saved checkpoint")

            def editing_ready(title,number,date,previous):
                current=rows(True);keys={r["id"]:r for r in current}
                relevant=("session-title","session-number","session-date","session-previous",*(f"session-{section}-leaf-0-c0" for section in BASELINES))
                if any(sum(r["id"]==k for r in current)!=1 for k in relevant):return None
                vals={"session-title":title,"session-number":number,"session-date":date}
                if any(k not in keys or keys[k].get("text","")!=v or EDITABLE not in keys[k]["states"] for k,v in vals.items()):return None
                if keys.get("session-previous",{}).get("name")!=("Previous session ✓" if previous else "Upcoming/current session"):return None
                # The local restore must not modify any other existing literal
                # note section, including the four accepted independent owners.
                for section,literal in BASELINES.items():
                    key=f"session-{section}-leaf-0-c0"
                    if key not in keys or keys[key].get("text")!=literal:return None
                if value("presenter-status")!="Stopped • saved checkpoint" or window("Player preview"):return None
                return current

            def accepted_read_mode(session,revision,campaign_id):
                # The ordinary mode transition rejects an in-flight app
                # checkpoint even though Read may still be visibly enabled.
                # Require the exact post-Apply empty checkpoint receipt before
                # admitting a single physical Read press. No semantic replay.
                def accepted_surface():
                    if read_ready(session):return "read"
                    if editing_ready(session["title"],str(session["number"]),session["date"],session["previous"]) and enabled("session-read"):
                        return "edit"
                mode=wait(accepted_surface,"exact acknowledged Session surface",60)
                if mode=="edit":
                    def checkpoint_after_apply():
                        trace=closed_prefix()
                        if not trace:return None
                        update=[(i,r) for i,r in enumerate(trace) if r["phase"]=="ack" and r["method"]=="session.update"
                            and r["result"]["revision"]==revision and r["result"]["session"]==session]
                        assert len(update)==1,update
                        for q,r in zip(trace[update[0][0]+1::2],trace[update[0][0]+2::2]):
                            if exact_request(q,dict(phase="sent",method="recovery.autoCheckpoint",
                                    params=dict(expectedRevision=revision,draftFields=[]))):
                                result=r["result"]
                                assert result["campaignId"]==campaign_id and result["capturedRevision"]==revision
                                assert result.get("draftFieldCount",0)==0 and not result.get("draftFieldsSha256")
                                return r
                        return None
                    checkpoint=wait(checkpoint_after_apply,"settled empty checkpoint after exact Session Apply",60)
                    previous=None
                    moved=None
                    def parent_chain(hit,ref):
                        for _ in range(40):
                            if tuple(hit)==ref:return True
                            parent=props(access,tuple(hit)).get("Parent")
                            if not isinstance(parent,(tuple,list)) or len(parent)!=2 or not all(parent):return False
                            hit=parent
                        return False
                    def rect(ref):
                        return tuple(call(access,ref,COMPONENT,"GetExtents",GLib.Variant("(u)",(0,)))[0])
                    def inside(inner,outer):
                        x,y,w,h=inner;X,Y,W,H=outer
                        return w>0 and h>0 and x>=X and y>=Y and x+w<=X+W and y+h<=Y+H
                    def admit_physical():
                        nonlocal previous,moved
                        before=closed_prefix()
                        current=editing_ready(session["title"],str(session["number"]),session["date"],session["previous"]) if before else None
                        if not current:
                            previous=None;return None
                        ref=keyed("session-read");viewport=keyed("pane-2-viewport");tab=keyed("t-tab-3")
                        if not ref or not viewport or not tab:
                            previous=None;return None
                        status=states(access,ref)
                        if (ENABLED not in status or props(access,ref).get("Name")!="Read / Quick Capture"
                            or call(access,ref,A,"GetRole")[0]!=43 or ACTION not in call(access,ref,A,"GetInterfaces")[0]
                            or 23 not in states(access,tab) or props(access,tab).get("Name")!=session["title"]
                            or int(xdo("getwindowfocus"),0)!=int(gm_wid,0)):
                            previous=None;return None
                        actions=[call(access,ref,ACTION,"GetName",GLib.Variant("(i)",(i,)))[0]
                            for i in range(props(access,ref,ACTION)["NActions"])]
                        if actions!=["click"]:
                            previous=None;return None
                        bounds=rect(ref);view_bounds=rect(viewport);window_bounds=rect(gm)
                        if not inside(bounds,view_bounds) or not inside(bounds,window_bounds):
                            previous=None;return None
                        x,y,w,h=bounds;point=(round(x+w/2),round(y+h/2))
                        if not (x+4<=point[0]<x+w-4 and y+4<=point[1]<y+h-4):
                            previous=None;return None
                        hit=call(access,gm,COMPONENT,"GetAccessibleAtPoint",GLib.Variant("(iiu)",(*point,0)))[0]
                        if not isinstance(hit,(tuple,list)) or len(hit)!=2 or not all(hit) or not parent_chain(hit,ref):
                            previous=None;return None
                        if closed_prefix()!=before:
                            previous=None;return None
                        if moved!=point:
                            xdo("mousemove","--sync",str(point[0]),str(point[1]))
                            moved=point;previous=None;return None
                        signature=(ref,tab,viewport,tuple(status),tuple(actions),bounds,view_bounds,window_bounds,point,len(before))
                        if signature!=previous:
                            previous=signature;return None
                        return dict(ref=list(ref),key="session-read",name="Read / Quick Capture",
                            launch=current_wire.name,action="physical-click",point=point,bounds=bounds,
                            viewportBounds=view_bounds,windowBounds=window_bounds,hit=list(hit),states=status,
                            wirePairs=len(before)//2,settledCheckpointId=checkpoint["id"],checkpointRevision=revision)
                    witness=wait(admit_physical,"two settled exact physical Read observations",60)
                    actions_log.append(witness);store("actions",actions_log)
                    xdo("click","1")
                wait(lambda:read_ready(session),"exact acknowledged Session Read surface",60)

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
                    session_record=request("session.create",title=SESSION_TITLE,date=BASELINE_DATE,
                        beats=[dict(id=BEAT_ID,title=BASELINE_TITLE,status="planned",notes=[dict(type="p",children=[dict(text="Private accepted beat note")])])],
                        expectedRevision=revision)["session"]
                    for key,literal in BASELINES.items():
                        # Accepted opaque Plate node metadata and marks are
                        # intentionally outside the metadata editor's scope.
                        session_record[key]=[dict(type="p",children=[dict(text=literal,bold=True)]),
                            dict(type="future",children=[dict(text="PRIVATE_OPAQUE_"+key)],extra=dict(raw=[False,0,None]))]
                    session_record=request("session.update",session=session_record,expectedRevision=revision)["session"]
                    for key,literal in BASELINES.items():
                        assert session_record[key][0]["children"][0]["text"]==literal
                        assert session_record[key][1]["type"]=="future" and session_record[key][1]["extra"]==dict(raw=[False,0,None])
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
            assert package.is_dir() and session_record["number"]==1 and session_record["previous"] is False
            session_id=session_record["id"]
            source_before=readback("source-before",baseline)
            assert source_before==baseline
            p,gm_wid,gm,native_ref=start("session-metadata-source",True)
            click("open-campaign","Open")
            wait(lambda:read_ready(session_record),"saved source exact Session")
            click("session-edit","Edit session")
            wait(lambda:editing_ready(SESSION_TITLE,"1",BASELINE_DATE,False),"source accepted editable A")
            # A distinct accepted-unsaved B revision before capturing local C.
            replace_exact("session-date","Date",BASELINE_DATE,ACCEPTED_DATE)
            before=wait(closed_prefix,"closed before explicit B Apply")
            click("session-apply","Apply changes")
            q,b=receipt("session.update",before)
            expected_b=dict(session_record,date=ACCEPTED_DATE)
            accepted=b["result"];assert accepted["session"]==expected_b
            assert q["params"]["session"]==expected_b
            assert accepted["revision"]==q["params"]["expectedRevision"]+1
            source_revision=accepted["revision"]
            accepted_read_mode(expected_b,source_revision,baseline["id"])
            assert value("dirty-indicator")=="UNSAVED CHANGES"
            store("source-accepted-B",dict(request=q,ack=b,actualRows=rows(True)))
            click("session-edit","Edit session")
            wait(lambda:editing_ready(SESSION_TITLE,"1",ACCEPTED_DATE,False),"source B exact editor")
            replace_exact("session-title","Session title",SESSION_TITLE,DRAFT_TITLE)
            replace_exact("session-number","Number","1",INVALID_NUMBER)
            replace_exact("session-date","Date",ACCEPTED_DATE,DRAFT_DATE)
            click("session-previous","Upcoming/current session")
            wait(lambda:editing_ready(DRAFT_TITLE,INVALID_NUMBER,DRAFT_DATE,True),"complete literal invalid metadata C")
            capture(gm_wid,"unsubmitted-session-metadata")
            store("unsubmitted-session-metadata-tree",rows(True))
            state_dir=private/"state"/"ttrpg-gm-campaign-manager-recovery-v1"
            baseline_sha=canonical_sha(expected_b)
            changes=[dict(field="title",baseline=SESSION_TITLE,text=DRAFT_TITLE),
                dict(field="number",baseline="1",text=INVALID_NUMBER),
                dict(field="date",baseline=ACCEPTED_DATE,text=DRAFT_DATE),
                dict(field="previous",baseline=False,value=True)]
            review_label=f'Session {{ id: "{session_id}" }}: '
            def fields_for(campaign_id,revision,metadata=changes):
                fields=[]
                labels=dict(title="Session title",number="Session number",date="Session date",previous="Session previous")
                for c in metadata:
                    fields.append([review_label+labels[c["field"]],
                        str(c["value"]).lower() if c["field"]=="previous" else c["text"]])
                envelope=dict(version=1,sourceCampaignId=campaign_id,sessionId=session_id,
                    capturedRevision=revision,baselineRecordSha256=baseline_sha,changes=metadata)
                fields.append([ENVELOPE_LABEL,json.dumps(envelope,separators=(",",":"),ensure_ascii=False)])
                return fields
            source_fields=fields_for(baseline["id"],source_revision)
            def exact_capture_snapshot():
                for candidate in state_dir.glob("auto-*.campaign-recovery.json"):
                    try:raw=candidate.read_bytes();data=json.loads(raw)
                    except (OSError,ValueError):continue
                    body=data.get("data",{})
                    campaign=body.get("campaign",{})
                    if campaign.get("id")!=baseline["id"] or body.get("capturedRevision")!=source_revision:continue
                    if body.get("draftFields")!=source_fields:continue
                    expected=copy.deepcopy(baseline);expected["sessions"]=[expected_b];expected["updatedAt"]=campaign["updatedAt"]
                    assert campaign==expected,"source recovery contains other unintended accepted data"
                    return candidate,hashlib.sha256(raw).hexdigest(),data,campaign
                return None
            snapshot,snapshot_digest,snapshot_document,accepted_campaign=wait(exact_capture_snapshot,"exact automatic metadata snapshot",60)
            def checkpoint_receipt(expected_fields,campaign_id,revision,prior=()):
                current=closed_prefix()
                if not current:return None
                assert current[:len(prior)]==list(prior)
                for q,r in zip(current[len(prior)::2],current[len(prior)+1::2]):
                    if exact_request(q,dict(phase="sent",method="recovery.autoCheckpoint",
                            params=dict(expectedRevision=revision,draftFields=expected_fields))):
                        result=r["result"]
                        assert result["campaignId"]==campaign_id and result["capturedRevision"]==revision
                        if expected_fields:
                            assert result.get("draftFieldCount")==len(expected_fields) and result.get("draftFieldsSha256")==canonical_sha(expected_fields)
                        else:
                            assert result.get("draftFieldCount",0)==0 and not result.get("draftFieldsSha256")
                        return r
                return None
            source_ack=wait(lambda:checkpoint_receipt(source_fields,baseline["id"],source_revision),"exact acknowledged C snapshot",60)
            assert source_ack["result"]["path"]==str(snapshot)
            assert source_ack["result"]["integritySha256"]==snapshot_document["integritySha256"]
            assert digest(snapshot)==snapshot_digest
            source_wire=current_wire
            store("source-captured-envelope",dict(fields=source_fields,snapshotFileSha256=snapshot_digest,
                sourceCampaignId=baseline["id"],capturedRevision=source_revision,receipt=source_ack))
            source_child=report["launches"][-1]["sibling"]["pid"]
            relay=report["launches"][-1]["sibling"]["relayPid"]
            os.kill(source_child,signal.SIGKILL)
            p.kill();p.wait(timeout=10)
            wait(lambda:not window("Campaign Manager"),"abrupt native termination")
            wait(lambda:not os.path.exists(f"/proc/{source_child}/exe") and not os.path.exists(f"/proc/{relay}/exe"),"exact host and relay termination")
            assert readback("source-after-crash",baseline)==source_before
            assert digest(snapshot)==snapshot_digest

            mutations=set(rpc(host,env,[("system.describe",{})])[0]["mutations"])
            def exact_closed_mutations(path,expected):
                trace=[json.loads(line) for line in path.read_text().splitlines()]
                assert len(trace)%2==0
                seen=set()
                for q,r in zip(trace[::2],trace[1::2]):
                    assert q["phase"]=="sent" and r["phase"]=="ack" and q["method"]==r["method"] and q["id"]==r["id"] and q["id"] not in seen and r["ok"]
                    seen.add(q["id"])
                selected=[q["method"] for q in trace[::2] if q["method"] in mutations and q["method"]!="recovery.autoCheckpoint"]
                assert selected==expected,(path,selected)
                assert all(q["method"] not in ("presentation.stage","presentation.play","presentation.resume") for q in trace[::2])
                return trace
            exact_closed_mutations(source_wire,["campaign.open","session.update"])

            def local_interval(prior,expected_fields,campaign_id,revision,label):
                ack=wait(lambda:checkpoint_receipt(expected_fields,campaign_id,revision,prior),label+" exact local checkpoint",60)
                after=wait(closed_prefix,label+" closed wire")
                assert after[:len(prior)]==prior
                allowed={"recovery.autoCheckpoint"}
                assert all(q["method"] not in mutations or q["method"] in allowed for q in after[len(prior)::2])
                store(label,dict(delta=after[len(prior):],receipt=ack))
                return after
            def discover(label,use_list):
                nonlocal p,gm_wid,gm,native_ref
                p,gm_wid,gm,native_ref=start(label)
                wait(lambda:enabled("toggle-recovery"),"empty recovery controls")
                click("toggle-recovery","Recovery…")
                if use_list:
                    click("recovery-auto-list","Find automatic snapshots")
                    wait(lambda:enabled("recovery-auto-0"),"discovered automatic source snapshot")
                    capture(gm_wid,label+"-automatic-discovery")
                    click("recovery-auto-0")
                else:
                    replace_exact("recovery-inspect-path","Existing .campaign-recovery.json filename","",str(snapshot))
                prior=wait(closed_prefix,"before exact snapshot inspect")
                click("recovery-inspect","Inspect verified file")
                q,r=receipt("recovery.inspect",prior)
                assert q["params"]["path"]==str(snapshot)
                assert r["result"]["integritySha256"]==snapshot_document["integritySha256"]
                wait(lambda:enabled("recovery-arm"),"verified recovery inspection")
                click("recovery-arm","Restore as detached draft…")
                capture(gm_wid,label+"-restore-confirmation")
                prior=wait(closed_prefix,"before explicit detached restore")
                click("recovery-confirm","Confirm restore detached draft")
                q,r=receipt("recovery.restore",prior)
                detached=r["result"];cid=detached["campaign"]["id"];revision=detached["revision"]
                assert cid!=baseline["id"] and revision>0 and detached["dirty"] and detached["path"] is None
                expected=dict(accepted_campaign,id=cid,createdAt=detached["campaign"]["createdAt"],updatedAt=detached["campaign"]["updatedAt"])
                assert detached["campaign"]==expected
                assert q["params"]["path"]==str(snapshot) and q["params"]["expectedRevision"]==0
                assert q["params"]["expectedIntegritySha256"]==snapshot_document["integritySha256"]
                assert q["params"]["discardChanges"] is False
                wait(lambda:read_ready(expected_b,require_enabled=False) and enabled("restore-session-metadata-draft")
                    and value("restore-session-metadata-draft")=="Restore Session metadata","exact detached metadata offer",60)
                capture(gm_wid,label+"-review")
                store(label+"-review-tree",rows(True))
                # Settle automatic retention of the still-reviewed source
                # envelope. This is not an implicit restoration or authoring.
                wait(lambda:checkpoint_receipt(source_fields,cid,revision),"detached review snapshot",60)
                before=wait(closed_prefix,"closed before local metadata Restore")
                click("restore-session-metadata-draft","Restore Session metadata")
                repaired=wait(lambda:editing_ready(DRAFT_TITLE,INVALID_NUMBER,DRAFT_DATE,True),"exact locally restored C",60)
                assert not keyed("restore-session-metadata-draft")
                capture(gm_wid,label+"-local")
                store(label+"-local-tree",repaired)
                after=local_interval(before,fields_for(cid,revision),cid,revision,label+"-restore-wire")
                return cid,revision,expected,after

            cancel_cid,cancel_rev,cancel_raw,before_cancel=discover("cancel-discovery",True)
            click("session-discard","Discard draft")
            wait(lambda:read_ready(expected_b),"exact accepted B after explicit Cancel")
            store("cancelled-tree",rows(True));capture(gm_wid,"cancelled")
            after_cancel=local_interval(before_cancel,[],cancel_cid,cancel_rev,"cancel-wire")
            cancelled_package=out/"cancelled.campaign"
            replace_exact("save-path","New package folder path","",str(cancelled_package))
            before=wait(closed_prefix,"before explicit B Save")
            click("save-campaign","Save")
            q,r=receipt("campaign.save",before)
            assert q["params"]["path"]==str(cancelled_package) and q["params"]["expectedRevision"]==cancel_rev
            assert not r["result"]["dirty"] and r["result"]["revision"]==cancel_rev+1
            wait(lambda:cancelled_package.is_dir() and value("dirty-indicator")=="NATIVE RUNE","clean detached B Save")
            cancel_wire=current_wire
            close(p,gm_wid)
            exact_closed_mutations(cancel_wire,["recovery.restore","campaign.save"])

            def durable(path,expected,label):
                opened,raw,status,live=rpc(host,env,[("campaign.open",dict(path=str(path),expectedRevision=0)),
                    ("campaign.inspect",{}),("presentation.status",{}),("presentation.live",{})])
                assert opened==raw and not raw["dirty"] and raw["path"]==str(path)
                whole=raw["campaign"]
                assert whole==dict(expected,updatedAt=whole["updatedAt"])
                assert status["status"]=="stopped" and not status["checkpointPaused"] and live is None
                assert status["liveSelection"]==status["nextSelection"]=={"kind":"blank"}
                assert status["live"]==status["next"]=={"kind":"blank"} and "PRIVATE_" not in json.dumps(status)
                store(label,dict(campaign=raw,status=status,liveEndpoint=live))
                return whole
            assert durable(cancelled_package,cancel_raw,"cancelled-durable-readback")["sessions"]==[expected_b]
            assert digest(snapshot)==snapshot_digest

            apply_cid,apply_rev,apply_raw,before_correct=discover("apply-discovery",False)
            assert apply_cid!=cancel_cid
            replace_exact("session-number","Number",INVALID_NUMBER,VALID_NUMBER)
            wait(lambda:editing_ready(DRAFT_TITLE,VALID_NUMBER,DRAFT_DATE,True),"exact corrected local metadata C")
            corrected=copy.deepcopy(changes);corrected[1]["text"]=VALID_NUMBER
            before_apply=local_interval(before_correct,fields_for(apply_cid,apply_rev,corrected),apply_cid,apply_rev,"corrected-wire")
            click("session-apply","Apply changes")
            q,r=receipt("session.update",before_apply)
            expected_c=dict(expected_b,title=DRAFT_TITLE.strip(),number=int(VALID_NUMBER),date=DRAFT_DATE.strip(),previous=True)
            assert q["params"]["session"]==expected_c and q["params"]["expectedRevision"]==apply_rev
            assert r["result"]["session"]==expected_c and r["result"]["revision"]==apply_rev+1
            accepted_read_mode(expected_c,apply_rev+1,apply_cid)
            assert value("dirty-indicator")=="UNSAVED CHANGES"
            capture(gm_wid,"applied-c");store("applied-c-tree",rows(True))
            applied_package=out/"applied.campaign"
            replace_exact("save-path","New package folder path","",str(applied_package))
            before=wait(closed_prefix,"before separate explicit C Save")
            click("save-campaign","Save")
            q,r=receipt("campaign.save",before)
            assert q["params"]["path"]==str(applied_package) and q["params"]["expectedRevision"]==apply_rev+1
            assert not r["result"]["dirty"] and r["result"]["revision"]==apply_rev+2
            wait(lambda:applied_package.is_dir() and read_ready(expected_c) and value("dirty-indicator")=="NATIVE RUNE","clean explicit C Save")
            apply_wire=current_wire
            close(p,gm_wid)
            exact_closed_mutations(apply_wire,["recovery.restore","session.update","campaign.save"])
            apply_raw["sessions"]=[expected_c]
            assert durable(applied_package,apply_raw,"applied-durable-readback")["sessions"]==[expected_c]
            # The automatic store retains the most recent five receipts.
            # Source immutability was checked before both restores; the
            # original can legitimately be evicted by subsequent snapshots.
            published=[]
            for trace_path in (out/"session-metadata-source-wire.jsonl",cancel_wire,apply_wire):
                trace=[json.loads(line) for line in trace_path.read_text().splitlines()]
                for q,r in zip(trace[::2],trace[1::2],strict=True):
                    assert q["id"]==r["id"] and r["ok"]
                    if q["method"]=="recovery.autoCheckpoint":
                        published.append(r["result"])
            paths=[Path(item["path"]) for item in published]
            assert len(set(paths))==len(paths) and snapshot in paths
            retained=published[-5:]
            assert set(snapshot.parent.glob("auto-*.campaign-recovery.json"))=={Path(item["path"]) for item in retained}
            for item in retained:
                document=json.loads(Path(item["path"]).read_text())
                assert document["integritySha256"]==item["integritySha256"]
            if snapshot in {Path(item["path"]) for item in retained}:
                assert digest(snapshot)==snapshot_digest
            else:
                assert not snapshot.exists()
            store("automatic-retention",dict(published=published,retained=retained))
            assert readback("source-final",baseline)==source_before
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
    print("PASS: actual literal Session metadata recovery, independent Cancel and corrected Apply/Save, complete raw and stopped blank")


if __name__ == "__main__":
    main()
