#!/usr/bin/python3
"""Actual private NPC descriptive trait rows, explicit Cancel and exact owner Save.

Usage: verify-npc-traits-x11.py /path/to/campaign-native /new/evidence-dir
The sibling campaign executable is used both by the GUI and independent CLI reads.
The caller supplies any display/Vulkan runtime dependencies; no app test flags.
"""
import argparse
import re
import copy
from datetime import datetime
import json
import hashlib
import os
from pathlib import Path
from importlib.util import spec_from_file_location, module_from_spec
import select
import subprocess
import tempfile
import sys
import time

# Diagnostic pass-through host proxy. The verifier process is also invoked as
# CAMPAIGN_HOST by the native app; the seed step still uses the real host.
if os.environ.get("CAMPAIGN_NOTE_PROXY"):
    real_host = os.environ["CAMPAIGN_NOTE_REAL_HOST"]
    child = subprocess.Popen([real_host, "serve"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
    wire_file = Path(os.environ["CAMPAIGN_NOTE_WIRE"])
    (wire_file.parent/"proxy-child.json").write_text(json.dumps({
        "pid":child.pid,"argv":[real_host,"serve"],"realHost":str(Path(real_host).resolve()),
        "realHostSha256":hashlib.sha256(Path(real_host).read_bytes()).hexdigest()
    },indent=2)+"\n")
    try:
        with open(os.environ["CAMPAIGN_NOTE_WIRE"], "w", buffering=1) as wire:
            for line in sys.stdin:
                request = json.loads(line)
                wire.write(json.dumps({"phase":"sent", "request":request}, ensure_ascii=False)+"\n")
                child.stdin.write(line); child.stdin.flush()
                response = child.stdout.readline()
                if not response:
                    break
                envelope = json.loads(response)
                assert envelope.get("id")==request.get("id"),(request,envelope)
                wire.write(json.dumps({"phase":"ack", "id":envelope.get("id"),
                                      "method":request.get("method"),
                                      "ok":"result" in envelope,
                                      "response":envelope}, ensure_ascii=False)+"\n")
                sys.stdout.write(response); sys.stdout.flush()
    finally:
        child.stdin.close()
        child.wait(timeout=10)
    sys.exit(0)

SOURCE_SCRIPTS=Path(os.environ.get("CAMPAIGN_NATIVE_SCRIPTS",Path(__file__).resolve().parent)).resolve()
assert (SOURCE_SCRIPTS/"verify-optimized-candidate-x11.py").is_file()
sys.path.insert(0,str(SOURCE_SCRIPTS))
from gi.repository import Gio, GLib
from presenter_mode_proof import return_gm_after_play
spec = spec_from_file_location("sibling_proof", SOURCE_SCRIPTS/"verify-optimized-candidate-x11.py")
common = module_from_spec(spec)
spec.loader.exec_module(common)
A, ACTION, COMPONENT, TEXT = common.A, common.ACTION, common.COMPONENT, common.TEXT
PROPERTIES, DBUS, REGISTRY = common.PROPERTIES, common.DBUS, common.REGISTRY
EDITABLE, ENABLED, FOCUSED = common.EDITABLE, common.ENABLED, common.FOCUSED
digest, connect, call, props = common.digest, common.connect, common.call, common.props
children, states, tree, wait, rpc = common.children, common.states, common.tree, common.wait, common.rpc
same_pixels = common.same_pixels
PUBLIC = "Original public greeting"
NAME = "Synthetic guide"
CAMPAIGN = "Synthetic private NPC descriptive traits"
BASE_TRAITS = [
    {"name":"PRIVATE duplicate trait","description":"PRIVATE original journal","future":{"exact":[0,False,None]}},
    {"name":"PRIVATE duplicate trait","description":"PRIVATE pressed leaves"},
    {"name":"PRIVATE malformed trait","description":{"unsupported":[1,2,3]}},
    None,
    {"name":"PRIVATE legacy\nmultiline","description":"PRIVATE retained multiline"}
]
BASE_DATA = {
    "name":"PRIVATE tagged reference name",
    "languages":"PRIVATE fictional dialect",
    "features":{
        "traits":BASE_TRAITS,
        "futureGroup":{"untouched":["PRIVATE retained group",False,0]},
        "actions":[{"name":"PRIVATE untouched feature","description":"PRIVATE literal note"}]
    },
    "futureData":{"keep":[0,False,None],"opaque":{"private":"PRIVATE unknown field"}}
}
NOTE=[
    {"type":"p","children":[{"text":"PRIVATE accepted owner note","bold":True,"futureMark":{"keep":True}}]},
    {"type":"futureWidget","children":[{"text":"PRIVATE opaque note"}],"metadata":{"keep":[None,7]}}
]
CANCEL_DESC="PRIVATE cancelled diary"
CANCEL_ADDED={"name":"PRIVATE transient trait","description":"PRIVATE transient detail"}
FINAL_DESC="PRIVATE revised journal\nLiteral detail"
FINAL_ADDED={"name":"PRIVATE new trait","description":"PRIVATE new description\nRetained literal"}
EXPECTED_TRAITS=[dict(BASE_TRAITS[0],description=FINAL_DESC),*BASE_TRAITS[2:],FINAL_ADDED]
PREFIX="npc-reference-trait-"
ROW_PATTERN=re.compile(r"^npc-reference-trait-(\d+)-row$")

def supported(raw):
    return (isinstance(raw,dict) and isinstance(raw.get("name"),str)
            and isinstance(raw.get("description"),str)
            and not any(ch in raw["name"] for ch in "\r\n\u2028\u2029"))

def removable(raw):
    return supported(raw) and len(raw)==2

def row_key(identity,field):
    return f"{PREFIX}{identity}-{field}"


def seed(host, env, package, note):
    with subprocess.Popen([host,"serve"], env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True) as p:
        rev = serial = 0
        def req(method, **params):
            nonlocal rev, serial
            serial += 1
            p.stdin.write(json.dumps(dict(jsonrpc="2.0",id=serial,method=method,params=params))+"\n")
            p.stdin.flush()
            assert select.select([p.stdout],[],[],30)[0], method
            reply = json.loads(p.stdout.readline())
            assert reply["id"] == serial and "result" in reply, reply
            result = reply["result"]
            if isinstance(result, dict):
                rev = result.get("revision", rev)
            return result
        def edit(method, **params):
            return req(method, expectedRevision=rev, **params)
        cid = edit("campaign.new", name=CAMPAIGN)["campaign"]["id"]
        npc = edit("npc.create", name=NAME)["npc"]
        npc["presentation"]["playerDescription"] = PUBLIC
        npc["presentation"]["gmReference"]["secrets"] = "PRIVATE retained secret"
        npc["presentation"]["gmReference"]["background"] = "PRIVATE unchanged narrative"
        assert npc["presentation"]["statblock"]["fieldSetId"]=="dnd-5.5e"
        assert npc["presentation"]["statblock"]["fieldSetVersion"]==1
        npc["presentation"]["statblock"]["data"]=copy.deepcopy(BASE_DATA)
        npc = edit("npc.update", npcId=npc["id"], presentation=npc["presentation"],
                   notes=note)["npc"]
        untouched = edit("npc.create", name="Untouched synthetic record")["npc"]
        edit("campaign.save", path=str(package))
        ws = req("workspace.status")
        for action in (dict(kind="open",destination=dict(kind="record",recordKind="npc",recordId=npc["id"])),dict(kind="saveLayout")):
            ws = req("workspace.apply", campaignId=cid, expectedWorkspaceRevision=ws["workspaceRevision"], action=action)
        baseline = req("campaign.inspect")["campaign"]
        p.stdin.close()
        assert p.wait(timeout=10) == 0
        return baseline, npc, untouched, ws["state"]["working"]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("native", type=Path)
    parser.add_argument("evidence", type=Path)
    args = parser.parse_args()
    note = copy.deepcopy(NOTE)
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
    wire_path = out/"wire.jsonl"
    report = dict(candidate=hashes, script=digest(Path(__file__)), helper=digest(Path(common.__file__)),
                  modeHelper=digest(SOURCE_SCRIPTS/"presenter_mode_proof.py"),
                  variant="npc-private-descriptive-traits", launches=[], dispatches=[], traitWitnesses=[],
                  hostProxy=dict(path=str(Path(__file__).resolve()), realHost=str(host), wire=str(wire_path)),
                  scope="private X11 with pass-through synthetic host wire capture; not physical display certification")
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
        env.update(CAMPAIGN_HOST=str(Path(__file__).resolve()), CAMPAIGN_NOTE_PROXY="1",
                   CAMPAIGN_NOTE_REAL_HOST=str(host), CAMPAIGN_NOTE_WIRE=str(wire_path))
        try:
            baseline, npc, untouched, layout = seed(host,env,package,note)
            assert npc["notes"]==NOTE
            assert npc["presentation"]["statblock"]["data"]==BASE_DATA
            store("baseline",baseline)
            store("expected-traits",EXPECTED_TRAITS)
            expected = copy.deepcopy(baseline)
            target = next(n for n in expected["npcs"] if n["id"]==npc["id"])
            target["presentation"]["statblock"]["data"]["features"]["traits"]=copy.deepcopy(EXPECTED_TRAITS)
            def readback(label):
                opened, campaign, owner, other, card, status, live, ws = rpc(host,env,[
                    ("campaign.open",dict(path=str(package),expectedRevision=0)),
                    ("campaign.inspect",{}),("npc.get",dict(npcId=npc["id"])),("npc.get",dict(npcId=untouched["id"])),
                    ("presentation.npc",dict(npcId=npc["id"])),("presentation.status",{}),
                    ("presentation.live",{}),("workspace.status",{})])
                whole = campaign["campaign"]
                assert opened == campaign and not campaign["dirty"] and campaign["path"]==str(package)
                assert datetime.fromisoformat(whole["updatedAt"]) > datetime.fromisoformat(baseline["updatedAt"])
                assert whole == dict(expected,updatedAt=whole["updatedAt"])
                assert owner["npc"] == target and other["npc"] == untouched
                exact_public=dict(kind="npc",name=NAME,description=PUBLIC,portraitUrl=None)
                assert card==exact_public,card
                assert status["status"]=="stopped" and live is None,(status,live)
                assert status["live"]==status["next"]==exact_public
                assert next(l["saved"] for l in ws["state"]["layouts"] if l["id"]==ws["state"]["activeLayout"]) == layout,ws
                root = ws["state"]["working"]["tree"]
                assert root["kind"] == "pane"
                assert next(t["destination"] for t in root["tabs"] if t["id"]==root["activeTab"]) == dict(kind="record",recordKind="npc",recordId=npc["id"])
                store(label,dict(campaign=whole,owner=owner,untouched=other,public=card,status=status,live=live,workspace=ws))
                return whole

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

            def start(label):
                argv = [str(native),str(package)]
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
                    child_pids = run("ps","-o","pid=","--ppid",p.pid,required=False).split()
                    proxy = Path(__file__).resolve()
                    for pid in child_pids:
                        try:
                            argv = Path(f"/proc/{pid}/cmdline").read_bytes().rstrip(b"\0").split(b"\0")
                            status = Path(f"/proc/{pid}/status").read_text().splitlines()
                            if label == "initial":
                                if len(argv)<3 or argv[-2:] != [os.fsencode(proxy),b"serve"]:
                                    continue
                                assert f"PPid:\t{p.pid}" in status,status
                                meta=json.loads((out/"proxy-child.json").read_text())
                                host_pid=int(meta["pid"])
                                host_argv=Path(f"/proc/{host_pid}/cmdline").read_bytes().rstrip(b"\0").split(b"\0")
                                host_status=Path(f"/proc/{host_pid}/status").read_text().splitlines()
                                assert os.path.samefile(f"/proc/{host_pid}/exe",host),(host_pid,host_argv)
                                assert host_argv==[os.fsencode(host),b"serve"],host_argv
                                assert f"PPid:\t{int(pid)}" in host_status,host_status
                                return dict(pid=int(pid),argv=[os.fsdecode(x) for x in argv],
                                            role="diagnostic pass-through proxy",
                                            realHostChild=dict(pid=host_pid,argv=[os.fsdecode(x) for x in host_argv],
                                                               executable=str(host),sha256=meta["realHostSha256"]))
                            if os.path.samefile(f"/proc/{pid}/exe",host):
                                assert argv==[os.fsencode(host),b"serve"],argv
                                assert f"PPid:\t{p.pid}" in status,status
                                return dict(pid=int(pid),argv=[os.fsdecode(x) for x in argv],
                                            role="exact real sibling host")
                        except FileNotFoundError:pass
                    return None
                report["launches"][-1]["sibling"] = wait(sibling,"exact expected host child")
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
            def click(key, ready=None):
                previous=[None]
                def admitted():
                    last=previous[0];previous[0]=None
                    if ready is not None and not ready():return None
                    ref=keyed(key)
                    if not ref or ENABLED not in states(access,ref):return None
                    if ACTION not in call(access,ref,A,"GetInterfaces")[0]:return None
                    name=props(access,ref)["Name"]
                    actions=[call(access,ref,ACTION,"GetName",GLib.Variant("(i)",(i,)))[0]
                             for i in range(props(access,ref,ACTION)["NActions"])]
                    if actions.count("click")!=1:return None
                    token=(ref,name,actions.index("click"));previous[0]=token
                    return token if token==last else None
                ref,name,index=wait(admitted,key+" stable enabled exact click")
                assert ENABLED in states(access,ref) and props(access,ref)["Name"]==name
                assert call(access,ref,ACTION,"GetName",GLib.Variant("(i)",(index,)))[0]=="click"
                assert call(access,ref,ACTION,"DoAction",GLib.Variant("(i)",(index,)))[0],key
                report["dispatches"].append(dict(kind="atspi-click",key=key,name=name,ref=list(ref),index=index))
            def key_once(chord):
                xdo("key","--clearmodifiers",chord)
                report["dispatches"].append(dict(kind="native-key",chord=chord))
            def wire_rows():
                raw=wire_path.read_text()
                lines=raw.splitlines()
                if not raw.endswith("\n"):lines=lines[:-1]
                return [json.loads(line) for line in lines if line]
            def sent(method):
                return [row["request"] for row in wire_rows() if row["phase"]=="sent" and row["request"].get("method")==method]
            def acknowledgements(method):
                return [row for row in wire_rows() if row["phase"]=="ack" and row.get("method")==method]
            def acked(method):
                return [row for row in acknowledgements(method) if row.get("ok")]
            def closed_wire(rows):
                if len(rows)%2:return False
                ids=[r["request"].get("id") for r in rows[::2] if r.get("phase")=="sent"]
                if len(ids)!=len(rows)//2 or None in ids or len(ids)!=len(set(ids)):return False
                return all(s.get("phase")=="sent" and a.get("phase")=="ack"
                    and s["request"]["jsonrpc"]==a["response"]["jsonrpc"]=="2.0"
                    and s["request"]["id"]==a["id"]==a["response"]["id"]
                    and s["request"]["method"]==a["method"] and a["ok"]
                    and "result" in a["response"] and "error" not in a["response"]
                    for s,a in zip(rows[::2],rows[1::2],strict=True))
            def assert_wire_pairs():
                def settled():
                    raw=wire_path.read_text()
                    rows_=wire_rows()
                    return rows_ if raw.endswith("\n") and closed_wire(rows_) else None
                return wait(settled,"complete ordered unique successful host wire")
            def field_text(key):
                ref = keyed(key)
                if not ref:return None
                return call(access,ref,TEXT,"GetText",GLib.Variant("(ii)",(0,-1)))[0]
            def focus_field(key):
                def admitted():
                    ref = keyed(key)
                    if not ref or not {EDITABLE, ENABLED}.issubset(states(access,ref)):
                        return None
                    return ref if COMPONENT in call(access,ref,A,"GetInterfaces")[0] else None
                ref = wait(admitted,key+" exact enabled editable component")
                assert call(access,ref,COMPONENT,"GrabFocus")[0]
                wait(lambda:FOCUSED in states(access,keyed(key)),key+" focused")
            def read_mode():
                return enabled("npc-edit") and not keyed("description-field")
            def public_content():
                data = tree(access,player_ref,True)
                assert all(EDITABLE not in r["states"] for r in data),data
                content = json.dumps(data,ensure_ascii=False)
                assert "PRIVATE" not in content,content
                return content
            def player_shot(label):
                snapshot=tree(access,player_ref,True)
                assert all(EDITABLE not in row["states"] for row in snapshot)
                content=json.dumps(snapshot,ensure_ascii=False)
                assert "PRIVATE" not in content and PUBLIC in content and NAME in content
                assert not any(row["id"].startswith("npc-notes-") for row in snapshot)
                store(label+"-tree",snapshot)
                return capture(player,label)
            def open_campaign():
                click("open-campaign")
                wait(lambda:read_mode() and text_present(NAME),"saved NPC read view")
            def close(p,wid):
                xdo("windowactivate","--sync",wid)
                xdo("key","alt+F4")
                assert p.wait(timeout=30)==0,"normal native exit"
                wait(lambda:not window("Campaign Manager"),"GM window closed")
                sibling_record=report["launches"][-1]["sibling"]
                real_child=sibling_record.get("realHostChild",{}).get("pid",sibling_record["pid"])
                def child_gone(pid):
                    return not os.path.exists(f"/proc/{pid}/exe")
                wait(lambda:child_gone(real_child) and child_gone(sibling_record["pid"]),
                     "native relay and exact host exited")

            p,gm_wid,gm,native_ref = start("initial")
            open_campaign()
            opened_native=wait(lambda:r[0] if (r:=acked("campaign.open")) else None,
                               "exact native accepted campaign open")
            opened_payload=opened_native["response"]["result"]
            assert opened_payload["campaign"]["id"]==baseline["id"] and not opened_payload["dirty"]
            assert opened_payload["path"]==str(package)
            assert opened_payload["campaign"]["npcs"]==baseline["npcs"]
            store("native-open-receipt",opened_native)
            def trait_view(expected,editing,snapshot=None):
                """Read ordered exact row identities; never identify a row by duplicate name."""
                snap=rows() if snapshot is None else snapshot
                matches=[]
                for row in snap:
                    match=ROW_PATTERN.fullmatch(row["id"])
                    if match:matches.append((match.group(1),row))
                if len(matches)!=len(expected) or len({i for i,_ in matches})!=len(expected):
                    return None
                ids=[];proof=[]
                for index,((identity,container),raw) in enumerate(zip(matches,expected,strict=True),1):
                    ids.append(identity)
                    sub=tree(access,tuple(container["ref"]),True)
                    by_id={row["id"]:row for row in sub if row["id"]}
                    def contains(value):
                        return any(row["name"]==value or row.get("text")==value for row in sub)
                    name_key=row_key(identity,"name");description_key=row_key(identity,"description")
                    remove_key=row_key(identity,"remove")
                    if not supported(raw):
                        label=f"Trait {index} · unsupported, multiline-name or oversized stored entry; retained unchanged."
                        if (not contains(label) or name_key in by_id or description_key in by_id or remove_key in by_id):
                            return None
                    elif editing:
                        # Empty Rune text inputs may lack Text interface, but
                        # exact keyed editable control and label must be present.
                        for field,key_ in (("name",name_key),("description",description_key)):
                            value=by_id.get(key_)
                            if value is None or value["name"]!=f"Trait {index} {field}" or EDITABLE not in value["states"]:
                                return None
                            if value.get("text","")!=raw[field]:return None
                        button=by_id.get(remove_key)
                        if (button is None or button["name"]!=f"Remove trait {index}"
                                or (ENABLED in button["states"])!=removable(raw)):
                            return None
                        if not removable(raw) and not contains("Additional stored properties retained; this row cannot be removed here."):
                            return None
                    else:
                        if (not contains(f"Trait {index} name") or not contains(f"Trait {index} description")
                                or not contains(raw["name"]) or not contains(raw["description"])
                                or any(key_ in by_id for key_ in (name_key,description_key,remove_key))):
                            return None
                        if any(EDITABLE in row["states"] for row in sub):return None
                    proof.append(dict(id=identity,ordinal=index,expected=raw,tree=sub))
                add=[row for row in snap if row["id"]==PREFIX+"add"]
                if editing:
                    if len(add)!=1 or add[0]["name"]!="Add descriptive trait":return None
                elif add:return None
                return dict(ids=ids,rows=proof)
            def exact_read(expected):
                return trait_view(expected,False)
            def exact_edit(expected):
                return trait_view(expected,True)
            def witness(label,expected,editing):
                result=wait(lambda:trait_view(expected,editing),label+" exact ordered private trait rows")
                report["traitWitnesses"].append(dict(label=label,editing=editing,ids=result["ids"]))
                store(label+"-traits",result)
                capture(gm_wid,label)
                return result
            baseline_view=witness("initial-read",BASE_TRAITS,False)
            assert text_present(PUBLIC) and text_present("PRIVATE accepted owner note")
            assert value("dirty-indicator")=="NATIVE RUNE"
            capture(gm_wid,"initial-gm")
            click("stage-npc")
            click("play")
            player = wait(lambda:window("Player preview"),"actual player window")
            player_ref = wait(lambda:native_ref("Player preview"),"player AT-SPI window")
            xdo("windowmove",player,2000,30)
            xdo("windowactivate","--sync",gm_wid)
            return_gm_after_play(access,gm)
            wait(lambda:PUBLIC in public_content() and NAME in public_content(),"initial public card")
            # Window existence alone can precede verified startup. Require
            # exact acknowledged Live state before the one Pause dispatch.
            click("pause", ready=lambda:value("presenter-status")=="Live"
                  and value("status")=="GM workspace mode changed locally; Presenter output unchanged.")
            wait(lambda:enabled("resume") and not enabled("pause"),"paused control state")
            xdo("mousemove",20,20)
            time.sleep(.3)
            held = player_shot("held-before")

            def replace_trait(identity,field,old,new):
                key=row_key(identity,field)
                ref=wait(lambda:r if (r:=keyed(key)) and {EDITABLE,ENABLED}.issubset(states(access,r)) else None,
                         key+" exact editable field")
                assert call(access,ref,COMPONENT,"GrabFocus")[0]
                wait(lambda:(r:=keyed(key)) and FOCUSED in states(access,r),key+" focused")
                current=keyed(key)
                interfaces=call(access,current,A,"GetInterfaces")[0]
                existing=call(access,current,TEXT,"GetText",GLib.Variant("(ii)",(0,-1)))[0] if TEXT in interfaces else ""
                assert existing==old,(key,existing,old)
                key_once("ctrl+a")
                if not new:key_once("BackSpace")
                else:
                    for index,line in enumerate(new.split("\n")):
                        if index:key_once("Return")
                        if line:
                            xdo("type","--clearmodifiers","--delay","35",line)
                            report["dispatches"].append(dict(kind="native-text",key=key,text=line))
                wait(lambda:(r:=keyed(key)) and FOCUSED in states(access,r)
                     and TEXT in call(access,r,A,"GetInterfaces")[0]
                     and call(access,r,TEXT,"GetText",GLib.Variant("(ii)",(0,-1)))[0]==new,
                     key+" exact literal input")
            def edit_draft(label,new_description,new_trait):
                assert not sent("npc.update") and not sent("campaign.save")
                click("npc-edit",ready=lambda:bool(exact_read(BASE_TRAITS)))
                current=copy.deepcopy(BASE_TRAITS)
                initial=witness(label+"-edit-original",current,True)
                ids=initial["ids"]
                assert len(ids)==5
                assert current[0]["name"]==current[1]["name"]
                # First duplicate has unknown metadata: editable but its
                # removal is disabled. Second duplicate is independently removable.
                assert not enabled(row_key(ids[0],"remove")) and enabled(row_key(ids[1],"remove"))
                for identity in ids[2:]:
                    assert not keyed(row_key(identity,"name"))
                    assert not keyed(row_key(identity,"description"))
                    assert not keyed(row_key(identity,"remove"))
                replace_trait(ids[0],"description",current[0]["description"],new_description)
                current[0]["description"]=new_description
                after_edit=witness(label+"-first-row-edited",current,True)
                assert after_edit["ids"]==ids
                click(row_key(ids[1],"remove"),ready=lambda:(
                    (v:=exact_edit(current)) is not None and v["ids"]==ids))
                removed=current.pop(1)
                assert removed==BASE_TRAITS[1]
                after_remove=witness(label+"-second-row-removed",current,True)
                retained_ids=[ids[0],*ids[2:]]
                assert after_remove["ids"]==retained_ids
                assert ids[1] not in after_remove["ids"]
                click(PREFIX+"add",ready=lambda:(
                    (v:=exact_edit(current)) is not None and v["ids"]==retained_ids))
                current.append({"name":"","description":""})
                added=witness(label+"-blank-row-added",current,True)
                assert added["ids"][:-1]==retained_ids and added["ids"][-1] not in ids
                new_id=added["ids"][-1]
                replace_trait(new_id,"name","",new_trait["name"])
                current[-1]["name"]=new_trait["name"]
                replace_trait(new_id,"description","",new_trait["description"])
                current[-1]["description"]=new_trait["description"]
                final=witness(label+"-local-draft",current,True)
                assert final["ids"]==[*retained_ids,new_id]
                assert current[1:4]==BASE_TRAITS[2:]
                assert not sent("npc.update") and not sent("campaign.save")
                return current,final["ids"]

            cancelled,cancel_ids=edit_draft("cancelled",CANCEL_DESC,CANCEL_ADDED)
            assert cancelled==[dict(BASE_TRAITS[0],description=CANCEL_DESC),*BASE_TRAITS[2:],CANCEL_ADDED]
            click("discard",ready=lambda:bool(exact_edit(cancelled)))
            wait(lambda:read_mode() and value("dirty-indicator")=="NATIVE RUNE" and exact_read(BASE_TRAITS),
                 "explicit page Cancel restores exact accepted trait rows")
            witness("after-cancel",BASE_TRAITS,False)
            assert not sent("npc.update") and not sent("campaign.save")
            assert same_pixels(held,player_shot("held-after-cancel"))

            final_draft,final_ids=edit_draft("committed",FINAL_DESC,FINAL_ADDED)
            assert final_draft==EXPECTED_TRAITS
            assert same_pixels(held,player_shot("held-after-local-traits"))
            def owner_dispatch(action):
                method="npc.update" if action=="apply" else "campaign.save"
                heartbeat_count=len(acked("presentation.heartbeat"))
                previous=[None]
                def latest_heartbeat(trace):
                    if not trace or not closed_wire(trace):return None
                    beats=[r for r in trace[1::2] if r["method"]=="presentation.heartbeat"]
                    if len(beats)<=heartbeat_count:return None
                    current=beats[-1]
                    payload=current["response"]["result"]
                    return current if payload.get("checkpointed") and "elapsedMs" in payload else None
                def admitted():
                    last=previous[0];previous[0]=None
                    trace=wire_rows();hb=latest_heartbeat(trace)
                    if hb is None or sent(method):return None
                    snapshot=rows()
                    expected_view=trait_view(EXPECTED_TRAITS,action=="apply",snapshot)
                    if expected_view is None:return None
                    if action=="apply" and expected_view["ids"]!=final_ids:return None
                    by_id={}
                    for row in snapshot:
                        if row["id"]:by_id.setdefault(row["id"],[]).append(row)
                    def unique(key):
                        items=by_id.get(key,[])
                        assert len(items)<=1,(key,items)
                        return items[0] if items else None
                    def name(key):
                        row=unique(key)
                        return row["name"] if row else None
                    elapsed=hb["response"]["result"]["elapsedMs"]
                    if (name("presenter-elapsed")!=f"Checkpoint elapsed: {elapsed//1000} s"
                            or name("presenter-status")!="Paused • Live held"
                            or name("dirty-indicator")!="UNSAVED CHANGES"):

                        return None
                    if action=="apply":
                        if (not unique("description-field") or unique("npc-edit")
                                or name("draft-status")!="Uncommitted draft — does not change the player window"):
                            return None
                    elif not unique("npc-edit") or unique("description-field"):
                        return None
                    button=unique(action)
                    expected_name="Apply to campaign" if action=="apply" else "Save"
                    if button is None or button["name"]!=expected_name:return None
                    ref=tuple(button["ref"])
                    if ENABLED not in states(access,ref) or ACTION not in call(access,ref,A,"GetInterfaces")[0]:
                        return None
                    actions=[call(access,ref,ACTION,"GetName",GLib.Variant("(i)",(i,)))[0]
                             for i in range(props(access,ref,ACTION)["NActions"])]
                    if actions.count("click")!=1:return None
                    final=latest_heartbeat(wire_rows())
                    if final is None or final["id"]!=hb["id"]:return None
                    index=actions.index("click")
                    token=(ref,index,elapsed)
                    previous[0]=token
                    if last is None or token[:2]!=last[:2] or elapsed<last[2]:return None
                    return dict(ref=list(ref),actionIndex=index,elapsedMs=elapsed,heartbeat=hb,
                                priorHeartbeatCount=heartbeat_count,tree=snapshot,traits=expected_view)
                admission=wait(admitted,action+" stable exact semantic action and fresh closed heartbeat")
                ref=tuple(admission["ref"]);index=admission["actionIndex"]
                assert ENABLED in states(access,ref)
                final=latest_heartbeat(wire_rows())
                assert final and final["id"]==admission["heartbeat"]["id"]
                assert call(access,ref,ACTION,"GetName",GLib.Variant("(i)",(index,)))[0]=="click"
                assert call(access,ref,ACTION,"DoAction",GLib.Variant("(i)",(index,)))[0],action
                report["dispatches"].append(dict(kind="atspi-click",key=action,ref=list(ref),index=index))
                store(action+"-admission",admission)
            owner_dispatch("apply")
            wait(lambda:len(sent("npc.update"))==1 and len(acknowledgements("npc.update"))==1,
                 "single exact owner update response")
            assert len(sent("npc.update"))==len(acknowledgements("npc.update"))==1
            update=sent("npc.update")[0];owner_ack=acknowledgements("npc.update")[0]
            assert update["params"]["npcId"]==npc["id"]
            assert update["params"].get("name") in (None,npc["name"])
            assert update["params"]["notes"]==npc["notes"]
            assert update["params"]["presentation"]==target["presentation"]
            assert owner_ack["ok"] and owner_ack["id"]==update["id"]
            accepted=owner_ack["response"]["result"]["npc"]
            assert accepted==target,(accepted,target)
            store("owner-update-wire",dict(request=update,ack=owner_ack))
            wait(lambda:read_mode() and value("dirty-indicator")=="UNSAVED CHANGES" and exact_read(EXPECTED_TRAITS),
                 "one applied owner edit, exact final private traits in read mode")
            witness("applied-read",EXPECTED_TRAITS,False)
            assert not sent("campaign.save")
            assert same_pixels(held,player_shot("held-after-apply"))
            owner_dispatch("save-campaign")
            wait(lambda:value("dirty-indicator")=="NATIVE RUNE" and len(acked("campaign.save"))==1,
                 "single explicit clean Save")
            assert len(sent("campaign.save"))==len(acknowledgements("campaign.save"))==1
            assert acknowledgements("campaign.save")[0]["id"]==sent("campaign.save")[0]["id"]
            store("save-wire",dict(request=sent("campaign.save")[0],ack=acknowledgements("campaign.save")[0]))
            assert PUBLIC in public_content()
            assert same_pixels(held,player_shot("held-after-save"))
            assert len(sent("npc.update"))==1 and len(acknowledgements("npc.update"))==1
            assert_wire_pairs()
            click("stop")
            wait(lambda:not window("Player preview") and enabled("play"),"stopped player")
            assert_wire_pairs()
            close(p,gm_wid)
            final_rows=assert_wire_pairs()
            mutations=set(rpc(host,env,[("system.describe",{})])[0]["mutations"])
            passive={"presentation.heartbeat","recovery.autoCheckpoint"}
            actual=[r["request"]["method"] for r in final_rows[::2] if r["request"]["method"] in mutations
                    and r["request"]["method"] not in passive]
            assert actual==["campaign.open","presentation.stage","presentation.play","presentation.pause",
                            "npc.update","campaign.save","presentation.stop"],actual
            assert sum(d.get("key")=="apply" for d in report["dispatches"])==1
            assert sum(d.get("key")=="save-campaign" for d in report["dispatches"])==1
            exact_public=dict(kind="npc",name=NAME,description=PUBLIC,portraitUrl=None)
            paused=[r["response"]["result"] for r in final_rows[1::2]
                    if r["method"] in ("presentation.pause","presentation.status")
                    and r["response"]["result"]["status"]=="paused"]
            assert paused and all(r["live"]==r["next"]==exact_public for r in paused)
            store("public-paused-checkpoints",paused)
            report["wireProof"]=dict(pairs=len(final_rows)//2,mutations=actual,sha256=digest(wire_path))
            first = readback("readback-after-stop")
            env["CAMPAIGN_HOST"]=str(host)
            for key in ("CAMPAIGN_NOTE_PROXY","CAMPAIGN_NOTE_REAL_HOST","CAMPAIGN_NOTE_WIRE"):
                env.pop(key,None)
            p,gm_wid,gm,native_ref = start("reopen")
            open_campaign()
            wait(lambda:exact_read(EXPECTED_TRAITS),"fresh saved exact private traits and retained malformed rows")
            witness("reopened-read",EXPECTED_TRAITS,False)
            assert not window("Player preview") and value("dirty-indicator")=="NATIVE RUNE"
            store("reopened-tree",rows(True))
            capture(gm_wid,"reopened")
            close(p,gm_wid)
            assert readback("readback-after-reopen")==first
            report["passed"] = True
        except Exception as error:
            report["passed"] = False
            report["error"] = repr(error)
            try:
                if wid := window("Campaign Manager"):capture(wid,"failed-gm")
                if wid := window("Player preview"):capture(wid,"failed-player")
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
    print("PASS: actual private NPC trait edit/add/remove, exact Cancel, whole-NPC Apply and Save, held privacy and raw readback")


if __name__ == "__main__":
    main()
