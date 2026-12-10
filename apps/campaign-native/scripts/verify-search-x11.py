#!/usr/bin/python3
"""Actual X11/AT-SPI native search, exact dirty-draft disposition, identities and privacy.

Pass the exact sibling campaign-native and campaign files plus an empty evidence directory.
A narrow pass-through host proxy records query, navigation and auto-recovery receipts.
"""
import json, os, subprocess, sys, time

def proxy():
    child=subprocess.Popen([os.environ["CAMPAIGN_SEARCH_REAL_HOST"],"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
    try:
        with open(os.environ["CAMPAIGN_SEARCH_WIRE"],"w",buffering=1) as wire:
            for line in sys.stdin:
                req=json.loads(line);method=req["method"]
                sent=dict(method=method,phase="sent",requestId=req.get("id"),jsonrpc=req.get("jsonrpc"))
                if method in ("record.search","workspace.apply","recovery.autoCheckpoint"):
                    sent["params"]=req["params"]
                wire.write(json.dumps(sent)+"\n")
                child.stdin.write(line);child.stdin.flush();raw=child.stdout.readline()
                if not raw:break
                ackrow=json.loads(raw)
                ack=dict(method=method,phase="ack",requestId=ackrow.get("id"),jsonrpc=ackrow.get("jsonrpc"),
                         ok="result" in ackrow,error=ackrow.get("error"))
                if method in ("record.search","recovery.autoCheckpoint","presentation.heartbeat") and ack["ok"]:
                    ack["result"]=ackrow["result"]
                wire.write(json.dumps(ack)+"\n")
                sys.stdout.write(raw);sys.stdout.flush()
    finally:
        child.stdin.close()
        if child.wait(timeout=15)!=0:raise RuntimeError("proxied host did not exit cleanly")

if os.environ.get("CAMPAIGN_SEARCH_PROXY")=="1":
    proxy();sys.exit(0)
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
FIRST_CAMPAIGN = "PRIVATE_SEARCH_CAMPAIGN"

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
    report = dict(candidate=hashes, script=digest(Path(__file__)), helper=digest(Path(common.__file__)), launches=[], scope="actual private X11/AT-SPI, narrow JSON-RPC pass-through proxy; not physical projector certification")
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
                   GSETTINGS_BACKEND="memory", NO_AT_BRIDGE="0",
                   CAMPAIGN_HOST=str(Path(__file__).resolve()), CAMPAIGN_SEARCH_REAL_HOST=str(host),
                   CAMPAIGN_SEARCH_PROXY="1", CAMPAIGN_SEARCH_WIRE=str(out/"wire.jsonl"))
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

            def start_ticks(pid):
                # /proc stat fields 3 onward follow the final parenthesis.
                return int(Path(f"/proc/{pid}/stat").read_text().rsplit(")",1)[1].split()[19])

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
                            argv = Path(f"/proc/{pid}/cmdline").read_bytes().rstrip(b"\0").split(b"\0")
                            if len(argv)>=3 and argv[-2:]==[os.fsencode(Path(__file__).resolve()),b"serve"]:
                                status = Path(f"/proc/{pid}/status").read_text().splitlines()
                                assert f"PPid:\t{p.pid}" in status,status
                                # The native child is the transparent relay;
                                # prove its *actual* direct host child too.
                                grandchild_pids=run("ps","-o","pid=","--ppid",pid,required=False).split()
                                for child_pid in grandchild_pids:
                                    try:
                                        if not os.path.samefile(f"/proc/{child_pid}/exe",host):continue
                                        host_argv=Path(f"/proc/{child_pid}/cmdline").read_bytes().rstrip(b"\0").split(b"\0")
                                        status=Path(f"/proc/{child_pid}/status").read_text().splitlines()
                                        assert host_argv==[os.fsencode(host),b"serve"],host_argv
                                        assert f"PPid:\t{pid}" in status,status
                                        return dict(pid=int(pid),argv=[os.fsdecode(x) for x in argv],
                                                    relay=str(Path(__file__).resolve()),host=str(host),
                                                    hostPid=int(child_pid),hostArgv=[os.fsdecode(x) for x in host_argv],
                                                    relayStartTicks=start_ticks(pid),hostStartTicks=start_ticks(child_pid))
                                    except FileNotFoundError:pass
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
                return any(text in r["name"] for r in rows())
            def shown_count(expected):
                return wait(lambda: expected in (value("record-search-count") or ""),f"visible {expected} search results")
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
                ref = wait(lambda:keyed(key) if enabled(key) else None,key+" enabled")
                x,y,w,h=call(access,ref,COMPONENT,"GetExtents",GLib.Variant("(u)",(1,)))[0]
                assert w>0 and h>0,(key,x,y,w,h)
                report.setdefault("physical",[]).append(dict(key=key, extents=[x,y,w,h]))
                xdo("mousemove","--window",gm_wid,x+w//2,y+h//2,"click","1")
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
                with subprocess.Popen([host,"serve"],env={k:v for k,v in env.items() if not k.startswith("CAMPAIGN_")},stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True) as proc:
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
                    def location(name,parent=None,note=""):
                        record=edit("location.create",name=name,parentId=parent)["location"] if parent else edit("location.create",name=name)["location"]
                        if note:
                            record["gmNotes"]=note
                            record=edit("location.update",location=record)["location"]
                        return record
                    campaign=edit("campaign.new",name=FIRST_CAMPAIGN)["campaign"]
                    north=location("North Pass")
                    south=location("South Pass")
                    grove=location("Archive Grove")
                    first=location("Twin lantern",north["id"],"PRIVATE_SEARCH_NORTH")
                    second=location("Twin lantern",south["id"],"PRIVATE_SEARCH_SOUTH")
                    archived=location("Twin lantern",grove["id"],"PRIVATE_SEARCH_ARCHIVED")
                    npc=edit("npc.create",name="Twin lantern")["npc"]
                    presentation=npc["presentation"].copy();presentation["playerDescription"]="Only the public guide."
                    npc=edit("npc.update",npcId=npc["id"],presentation=presentation,
                             notes=[{"type":"p","children":[{"text":"PRIVATE_SEARCH_NOTE"}]}])["npc"]
                    edit("record.archive",target=dict(kind="location",id=archived["id"]))
                    edit("record.archive",target=dict(kind="location",id=grove["id"]))
                    edit("campaign.save",path=str(package))
                    def presenter(method,**params):
                        status=call_host("presentation.status",{})
                        return call_host(method,dict(campaignId=campaign["id"],expectedPresentationRevision=status["presentationRevision"],**params))
                    presenter("presentation.stage",selection=dict(kind="npc",npcId=npc["id"]))
                    presenter("presentation.play")
                    presenter("presentation.pause")
                    presenter("presentation.stage",selection=dict(kind="location",locationId=first["id"]))
                    baseline=call_host("campaign.inspect",{})["campaign"]
                    checkpoint=call_host("presentation.status",{})
                    live=call_host("presentation.live",{})
                    proc.stdin.close();assert proc.wait(timeout=8)==0
                    return dict(north=first["id"],south=second["id"],archived=archived["id"],npc=npc["id"],campaign=campaign["id"]),baseline,checkpoint,live
            def close(p,wid):
                xdo("windowactivate","--sync",wid)
                xdo("key","alt+F4")
                assert p.wait(timeout=30)==0,"normal native exit"
                wait(lambda:not window("Campaign Manager"),"GM window closed")
                sibling=report["launches"][-1]["sibling"]
                # A completed child can be unreaped by the cloud container's
                # PID 1. An exact zombie has exited and cannot execute or hold
                # a writer; never accept a still-running process.
                def exited(pid,expected_start):
                    root=Path(f"/proc/{pid}")
                    if not root.exists():return dict(pid=pid,state="absent")
                    try:
                        status=(root/"status").read_text().splitlines()
                        state=next(row.split(":",1)[1].strip() for row in status if row.startswith("State:"))
                        if state.startswith("Z ") and start_ticks(pid)==expected_start and (root/"cmdline").read_bytes()==b"":
                            try:os.readlink(root/"exe")
                            except FileNotFoundError:
                                return dict(pid=pid,state=state,startTicks=expected_start,emptyCmdline=True,executableAbsent=True)
                    except FileNotFoundError:
                        if not root.exists():return dict(pid=pid,state="absent")
                    return None
                relay_exit=wait(lambda:exited(sibling["pid"],sibling["relayStartTicks"]),"search relay child exited")
                host_exit=wait(lambda:exited(sibling["hostPid"],sibling["hostStartTicks"]),"exact real host grandchild exited")
                report["launches"][-1]["exits"]=dict(nativeExit=0,gmClosed=True,relay=relay_exit,host=host_exit)

            IDS,baseline,seed_checkpoint,seed_live=seed()
            QUERY={"query":"Twin lantern","kind":"location","scope":"active","offset":0,"limit":100}
            before,initial_search,held,previous_live=rpc(host,env,[
                ("campaign.open",dict(path=str(package),expectedRevision=0)),
                ("record.search",QUERY),
                ("presentation.status",{}),
                ("presentation.live",{}),
            ])
            assert before["campaign"]==baseline
            active_ids=[row["target"]["id"] for row in initial_search["records"]]
            assert set(active_ids)=={IDS["north"],IDS["south"]}
            south_index=active_ids.index(IDS["south"])
            assert held["checkpointPaused"] and held["live"]["kind"]=="npc"
            assert held["next"]["kind"]=="location" and previous_live is None
            p,gm_wid,gm,native_ref=start("open",True)
            click("open-campaign")
            wait(lambda:value("campaign-title")==FIRST_CAMPAIGN,"exact synthetic campaign open")
            wait(lambda:enabled("workspace-search"),"Search directory control")
            def wire_rows(strict=False):
                path=out/"wire.jsonl"
                if not path.exists():
                    assert not strict,"missing final wire"
                    return []
                raw=path.read_text()
                if raw and not raw.endswith("\n"):
                    assert not strict,"wire ended with an incomplete row"
                    # A sole in-progress last line is not an admitted receipt.
                    raw=raw.rsplit("\n",1)[0]+"\n" if "\n" in raw else ""
                return [json.loads(line) for line in raw.splitlines()]
            def method_rows(method,phase):
                return [r for r in wire_rows() if r.get("method")==method and r.get("phase")==phase]
            def workspace_apply_count():
                return len(method_rows("workspace.apply","sent"))
            def field_text(key):
                ref=keyed(key)
                return call(access,ref,TEXT,"GetText",GLib.Variant("(ii)",(0,-1)))[0] if ref else None
            def last_open_destination():
                for row in reversed(method_rows("workspace.apply","sent")):
                    action=row.get("params",{}).get("action",{})
                    if action.get("kind")=="open":return action.get("destination")
                return None
            def wait_workspace_open(destination,previous_count):
                def exact_ack():
                    records=wire_rows()
                    if len(records)%2:return None
                    for i in range(0,len(records),2):
                        request,ack=records[i],records[i+1]
                        action=request.get("params",{}).get("action",{})
                        if (request.get("method")=="workspace.apply" and action.get("kind")=="open"
                                and action.get("destination")==destination and request.get("requestId")==ack.get("requestId")
                                and ack.get("ok")):
                            prior=sum(1 for x in records[:i] if x.get("method")=="workspace.apply" and x.get("phase")=="sent")
                            if prior==previous_count:return ack
                    return None
                return wait(exact_ack,"one exact workspace destination acknowledgement")
            opens_before=workspace_apply_count()
            first_search_before=workspace_apply_count()
            click("workspace-search")
            wait_workspace_open(dict(kind="directory",directory="search"),first_search_before)
            wait(lambda:enabled("record-search-query"),"Search panel exact query field")
            def wait_search(query,kind,scope,previous):
                def matched():
                    records=wire_rows()
                    for i,row in enumerate(records[:-1]):
                        if row.get("method")!="record.search" or row.get("phase")!="sent":continue
                        ack=records[i+1]
                        params=row.get("params",{})
                        if params.get("query")==query and params.get("kind")==kind and params.get("scope")==scope and row.get("requestId")==ack.get("requestId") and ack.get("ok") and ack.get("requestId") not in previous:
                            return ack
                    return None
                ack=wait(matched,f"one exact acknowledged search: {query}/{kind}/{scope}")
                return ack["result"]
            def submit(query,kind,scope):
                old_ids={r.get("requestId") for r in method_rows("record.search","ack")}
                replace("record-search-query",query)
                click("record-search-submit")
                result=wait_search(query,kind,scope,old_ids)
                return result
            first=submit("Twin lantern",None,"active")
            shown_count("3 result(s)")
            assert {r["target"]["id"] for r in first["records"]}=={IDS["npc"],IDS["north"],IDS["south"]}
            assert text_present("North Pass") and text_present("South Pass") and text_present("NPC · Active") and text_present("Location · Active")
            assert "PRIVATE_SEARCH_NOTE" not in json.dumps(rows()) and "PRIVATE_SEARCH_SOUTH" not in json.dumps(rows())
            store("all-kinds-active-tree",rows(True))
            capture(gm_wid,"search-all-kinds-active")
            click("record-search-kind-1")
            active=submit("Twin lantern","location","active")
            shown_count("2 result(s)")
            assert [r["target"]["id"] for r in active["records"]]==[IDS["north"],IDS["south"]]
            assert not text_present("PRIVATE_SEARCH_SOUTH") and not text_present("NPC · Active")
            store("location-active-tree",rows(True))
            south_open_before=workspace_apply_count()
            click(f"record-search-result-{south_index}")
            wait_workspace_open(dict(kind="record",recordKind="location",recordId=IDS["south"]),south_open_before)
            wait(lambda:enabled("dossier-edit"),"exact South Pass Twin lantern dossier")
            assert value("dossier-name-read")=="Twin lantern" and not keyed("dossier-name") and text_present("PRIVATE_SEARCH_SOUTH")
            click("dossier-edit")
            wait(lambda:enabled("dossier-name"),"South dossier editable name")
            assert field_text("dossier-name")=="Twin lantern"
            replace("dossier-name","UNSUBMITTED_SEARCH_DRAFT")
            assert value("dirty-indicator")=="UNSAVED CHANGES"
            original_workspace_count=workspace_apply_count()
            click("workspace-search")
            wait(lambda:enabled("draft-nav-cancel"),"first dirty navigation prompt")
            assert enabled("draft-nav-discard") and enabled("draft-nav-save")
            capture(gm_wid,"dirty-navigation-prompt")

            def exact_recovery():
                records=wire_rows()
                for i,row in enumerate(records[:-1]):
                    if row.get("method")!="recovery.autoCheckpoint" or row.get("phase")!="sent":continue
                    ack=records[i+1]
                    params=row.get("params",{})
                    fields=params.get("draftFields",[])
                    if len(fields)!=2 or fields[0]!=[f'Dossier {{ kind: Location, id: "{IDS["south"]}" }}: Name',"UNSUBMITTED_SEARCH_DRAFT"]:
                        continue
                    if fields[1][0]!="Native dossier text draft recovery v1":continue
                    envelope=json.loads(fields[1][1])
                    if envelope!={"version":1,"kind":"location","id":IDS["south"],"fields":[{"field":"name","baseline":"Twin lantern","input":"UNSUBMITTED_SEARCH_DRAFT"}],"parent":None}:continue
                    field_hash=__import__("hashlib").sha256(json.dumps(fields,separators=(",",":"),ensure_ascii=False).encode()).hexdigest()
                    result=ack.get("result",{})
                    if (row.get("requestId")!=ack.get("requestId") or not ack.get("ok")
                            or params!={"expectedRevision":1,"draftFields":fields}
                            or result.get("campaignId")!=IDS["campaign"] or result.get("capturedRevision")!=1
                            or result.get("draftFieldCount")!=2 or result.get("draftFieldsSha256")!=field_hash):continue
                    return dict(request=row,ack=ack)
                return None
            click("draft-nav-cancel")
            wait(lambda:not keyed("draft-navigation-confirmation") and not keyed("draft-nav-cancel")
                 and value("status")=="Navigation canceled; working draft retained."
                 and value("dirty-indicator")=="UNSAVED CHANGES","Cancel closes its prompt and retains exact unsaved draft")
            assert field_text("dossier-name")=="UNSUBMITTED_SEARCH_DRAFT" and not keyed("record-search-query")
            assert workspace_apply_count()==original_workspace_count
            capture(gm_wid,"cancel-retained-draft")
            # The transition modal is closed now, allowing recovery to capture
            # the exact still-dirty local buffer. No Play/heartbeat is required
            # or dispatched; the opened campaign remains stopped at its paused checkpoint.
            recovery=wait(exact_recovery,"exact GM-only local draft automatic recovery receipt after Cancel")
            def closed_wire():
                path=out/"wire.jsonl"
                if not path.exists():return None
                raw=path.read_text()
                if not raw or not raw.endswith("\n"):return None
                records=[json.loads(line) for line in raw.splitlines()]
                if len(records)%2:return None
                ids=set()
                for request,ack in zip(records[::2],records[1::2],strict=True):
                    rid=request.get("requestId")
                    if (request.get("phase")!="sent" or ack.get("phase")!="ack"
                            or request.get("method")!=ack.get("method")
                            or rid is None or rid in ids or ack.get("requestId")!=rid
                            or request.get("jsonrpc")!="2.0" or ack.get("jsonrpc")!="2.0"
                            or ack.get("ok") is not True or ack.get("error") is not None):return None
                    ids.add(rid)
                return records
            wait(closed_wire,"all host requests acknowledged; no pending checkpoint")
            def admitted_search():
                admitted_wire=closed_wire()
                if admitted_wire is None:return None
                ref=keyed("workspace-search")
                if not ref or ENABLED not in states(access,ref):return None
                node=props(access,ref)
                actions=[call(access,ref,ACTION,"GetName",GLib.Variant("(i)",(i,)))[0]
                         for i in range(props(access,ref,ACTION)["NActions"])]
                extents=call(access,ref,COMPONENT,"GetExtents",GLib.Variant("(u)",(1,)))[0]
                if node.get("Name")!="Search" or "click" not in actions or extents[2]<=0 or extents[3]<=0:return None
                if value("dirty-indicator")!="UNSAVED CHANGES" or field_text("dossier-name")!="UNSUBMITTED_SEARCH_DRAFT":return None
                if last_open_destination()!=dict(kind="record",recordKind="location",recordId=IDS["south"]):return None
                if workspace_apply_count()!=original_workspace_count or closed_wire()!=admitted_wire:return None
                return dict(ref=ref,name=node["Name"],actions=actions,extents=extents,
                            wireRowsBefore=len(admitted_wire),lastRequestId=admitted_wire[-1]["requestId"],
                            recoveryRequestId=recovery["ack"]["requestId"])
            first_admission=wait(admitted_search,"exact current stable Search action after recovery")
            time.sleep(.22)
            second_admission=admitted_search()
            assert second_admission==first_admission,(first_admission,second_admission)
            # Exact recovery acknowledgement is closed and still precedes
            # this one selected Search dispatch; the stopped paused checkpoint
            # remains untouched throughout.
            admission_wire=closed_wire()
            assert admission_wire and len(admission_wire)==second_admission["wireRowsBefore"] and admission_wire[-1]["requestId"]==second_admission["lastRequestId"]
            store("second-search-admission",dict(admission=second_admission,recovery=recovery))
            search_ref=second_admission["ref"]
            search_actions=second_admission["actions"]
            assert call(access,search_ref,ACTION,"DoAction",GLib.Variant("(i)",(search_actions.index("click"),)))[0]
            wait(lambda:enabled("draft-nav-discard"),"second exact dirty navigation prompt")
            assert enabled("draft-nav-cancel") and enabled("draft-nav-save")
            assert field_text("dossier-name")=="UNSUBMITTED_SEARCH_DRAFT" and workspace_apply_count()==original_workspace_count
            capture(gm_wid,"discard-navigation-prompt")
            click("draft-nav-discard")
            wait_workspace_open(dict(kind="directory",directory="search"),original_workspace_count)
            wait(lambda:enabled("record-search-query") and not enabled("dossier-name"),"discard-and-continue settles in Search")
            assert "UNSUBMITTED_SEARCH_DRAFT" not in json.dumps(rows())
            search_open_count=workspace_apply_count()
            assert search_open_count==original_workspace_count+1
            capture(gm_wid,"search-after-explicit-discard")

            exact_result=submit("North Pass Twin lantern","location","active")
            shown_count("1 result(s)")
            assert [r["target"]["id"] for r in exact_result["records"]]==[IDS["north"]]
            assert text_present("North Pass") and not text_present("South Pass")
            store("north-only-search-tree",rows(True))
            north_open_before=workspace_apply_count()
            click("record-search-result-0")
            wait_workspace_open(dict(kind="record",recordKind="location",recordId=IDS["north"]),north_open_before)
            wait(lambda:enabled("dossier-edit"),"exact North Pass Twin lantern dossier")
            assert value("dossier-name-read")=="Twin lantern" and not keyed("dossier-name") and text_present("PRIVATE_SEARCH_NORTH")
            next_search_before=workspace_apply_count()
            click("workspace-search")
            wait_workspace_open(dict(kind="directory",directory="search"),next_search_before)
            wait(lambda:enabled("record-search-query"),"Search after returning from North dossier")
            private_result=submit("PRIVATE_SEARCH_NORTH","location","active")
            assert private_result["records"]==[]
            wait(lambda:keyed("record-search-empty") is not None and text_present("0 result(s)"),"private note is not searchable")
            click("record-search-scope-all")
            all_result=submit("Twin lantern","location","all")
            shown_count("3 result(s)")
            assert len(all_result["records"])==3
            assert text_present("Location · Archived") and text_present("Archive Grove")
            store("all-scope-search-tree",rows(True))
            click("record-search-scope-archived")
            archived_result=submit("Twin lantern","location","archived")
            shown_count("1 result(s)")
            assert [r["target"]["id"] for r in archived_result["records"]]==[IDS["archived"]]
            assert text_present("Location · Archived") and text_present("Open read-only")
            store("archived-scope-search-tree",rows(True))
            archived_open_before=workspace_apply_count()
            click("record-search-result-0")
            wait_workspace_open(dict(kind="record",recordKind="location",recordId=IDS["archived"]),archived_open_before)
            wait(lambda:enabled("record-restore"),"archived record dossier remains read-only")
            assert text_present("PRIVATE_SEARCH_ARCHIVED") and not enabled("dossier-edit")
            stage=keyed("stage-archived-disabled")
            assert stage is not None and ENABLED not in states(access,stage)
            capture(gm_wid,"archived-read-only")
            wait(lambda:closed_wire() and enabled("record-restore"),"idle exact archived read-only owner before close")
            assert not window("Player preview") and not window("Player projector")
            close(p,gm_wid)
            opened,after,workspace,public,checkpoint,live=rpc(host,env,[
                ("campaign.open",dict(path=str(package),expectedRevision=0)),
                ("campaign.inspect",{}),
                ("workspace.status",{}),
                ("presentation.npc",dict(npcId=IDS["npc"])),
                ("presentation.status",{}),
                ("presentation.live",{}),
            ])
            assert opened["campaign"]==after["campaign"]==before["campaign"]==baseline
            assert live is None and checkpoint["status"]=="stopped" and checkpoint["checkpointPaused"]
            assert checkpoint["liveSelection"]==dict(kind="npc",npcId=IDS["npc"])
            assert checkpoint["nextSelection"]==dict(kind="location",locationId=IDS["north"])
            assert checkpoint==held
            assert "PRIVATE_SEARCH_" not in json.dumps([checkpoint["live"],checkpoint["next"]])
            working=workspace["state"]["working"]
            def focused_destination(node):
                if node["kind"]=="pane":
                    return next((t["destination"] for t in node["tabs"] if t["id"]==node["activeTab"]),None) if node["id"]==working["focusedPane"] else None
                return focused_destination(node["first"]) or focused_destination(node["second"])
            assert workspace["campaignId"]==IDS["campaign"]
            assert focused_destination(working["tree"])==dict(kind="record",recordKind="location",recordId=IDS["archived"])
            assert public==dict(kind="npc",name="Twin lantern",description="Only the public guide.",portraitUrl=None)
            wire=wire_rows(strict=True)
            assert closed_wire()==wire,"wire did not close as exact successful JSON-RPC pairs"
            sent=[r for r in wire if r["phase"]=="sent"]
            acks=[r for r in wire if r["phase"]=="ack"]
            assert all(r["ok"] for r in acks)
            queries=[r["params"] for r in sent if r["method"]=="record.search"]
            assert all(q["offset"]==0 and q["limit"]==100 for q in queries)
            assert [(q["query"],q.get("kind"),q["scope"]) for q in queries]==[
                ("Twin lantern",None,"active"),("Twin lantern","location","active"),
                ("North Pass Twin lantern","location","active"),("PRIVATE_SEARCH_NORTH","location","active"),
                ("Twin lantern","location","all"),("Twin lantern","location","archived"),
            ],queries
            pages=[r["result"]["records"] for r in acks if r["method"]=="record.search"]
            assert {r["target"]["id"] for r in pages[0]}=={IDS["npc"],IDS["north"],IDS["south"]}
            assert [r["target"]["id"] for r in pages[2]]==[IDS["north"]] and pages[3]==[]
            assert [r["target"]["id"] for r in pages[-1]]==[IDS["archived"]]
            def identity_path(row):
                target=row["target"]
                return (target["kind"],target["id"]),(row["status"],row["locationPath"],row["locationPathTruncated"])
            assert dict(map(identity_path,pages[0]))=={
                ("npc",IDS["npc"]):("active",None,False),
                ("location",IDS["north"]):("active","North Pass",False),
                ("location",IDS["south"]):("active","South Pass",False),
            }
            assert dict(map(identity_path,pages[4]))=={
                ("location",IDS["north"]):("active","North Pass",False),
                ("location",IDS["south"]):("active","South Pass",False),
                ("location",IDS["archived"]):("archived","Archive Grove",False),
            }
            assert dict(map(identity_path,pages[5]))=={
                ("location",IDS["archived"]):("archived","Archive Grove",False),
            }
            opens=[r["params"]["action"]["destination"] for r in sent if r["method"]=="workspace.apply" and r["params"]["action"]["kind"]=="open"]
            assert opens==[
                dict(kind="directory",directory="search"),
                dict(kind="record",recordKind="location",recordId=IDS["south"]),
                dict(kind="directory",directory="search"),
                dict(kind="record",recordKind="location",recordId=IDS["north"]),
                dict(kind="directory",directory="search"),
                dict(kind="record",recordKind="location",recordId=IDS["archived"]),
            ],opens
            assert sum(r["method"]=="workspace.apply" for r in sent)==len(opens)
            assert all(r["method"] in {
                "state.subscribe","campaign.inspect","campaign.open","presentation.status","presentation.live",
                "map.list","workspace.status","workspace.apply","record.search",
                "location.get","record.lifecycle.get","record.references","record.backlinks","recovery.autoCheckpoint",
            } for r in sent),sent
            # The actual native startup uses the same exact before/after
            # empty-host baseline bracket as the original scripted renderer.
            assert [r["method"] for r in sent[:4]]==["state.subscribe","campaign.inspect","presentation.live","state.subscribe"]
            assert sum(r["method"]=="state.subscribe" for r in sent)==2
            assert sum(r["method"]=="campaign.open" for r in sent)==1
            assert not any(r["method"] in ("campaign.save","location.update","npc.update","record.archive","record.deletePermanent","presentation.heartbeat") for r in sent)
            assert not any("PRIVATE_SEARCH_" in json.dumps(r) for page in pages for r in page)
            assert all("PRIVATE_SEARCH_" not in json.dumps(ack.get("result",{})) for ack in acks if ack["method"]=="record.search")
            assert "PRIVATE_SEARCH_NOTE" not in json.dumps(public)
            store("search-readback",dict(campaign=opened["campaign"],workspace=workspace,public=public,presenter=checkpoint,live=live))
            report["searchWire"]={"queries":queries,"workspaceOpens":opens,"exactAutoRecoveryRequestId":recovery["ack"]["requestId"],"cancelledLocalDraft":True,"discardedLocalDraftOnce":True,"noPendingHostRequestBeforeSecondSearch":True}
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
    print("PASS: actual X11 exact search, draft Cancel/Discard, identity, privacy and paused checkpoint")


if __name__ == "__main__":
    main()
