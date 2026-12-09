#!/usr/bin/python3
"""Actual native mixed paragraph/quote continuous editing against exact sibling files.

Usage: verify-note-mixed-body-x11.py /path/to/campaign-native /new/evidence-dir
The sibling campaign executable is used both by the GUI and independent CLI reads.
The caller supplies any display/Vulkan runtime dependencies; no app test flags.
"""
import argparse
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
CAMPAIGN = "Synthetic continuous mixed private note body"
FIRST_TEXT = "PRIVATE body"
SECOND_TEXT = "PRIVATE quote"
HEADING = "PRIVATE untouched heading"
FALSE_BARRIER = "PRIVATE false mark barrier"
OPAQUE_BARRIER = "PRIVATE opaque barrier"
RIGHT_TEXT = "PRIVATE other column"
ROOT_OPAQUE = "PRIVATE root opaque sentinel"
NOTE = [
    {"type":"column_group","future":{"keep":[None,1,True]},"children":[
        {"type":"column","width":"39%","children":[
            {"type":"p","children":[{"text":FIRST_TEXT,"bold":True}]},
            {"type":"blockquote","children":[{"text":SECOND_TEXT}]},
            {"type":"h1","children":[{"text":HEADING,"bold":True}]},
            {"type":"blockquote","children":[{"text":FALSE_BARRIER,"italic":False}]},
            {"type":"futureWidget","children":[{"text":OPAQUE_BARRIER}],"metadata":{"keep":[1,None]}}
        ]},
        {"type":"column","width":"61%","extra":True,"children":[
            {"type":"p","children":[{"text":RIGHT_TEXT,"underline":True}]}
        ]}
    ]},
    {"type":"futureRoot","children":[{"text":ROOT_OPAQUE}],"metadata":[2,False,None]}
]
RUN_TEXT=FIRST_TEXT+"\n"+SECOND_TEXT
EXPECTED_NOTE=copy.deepcopy(NOTE)
EXPECTED_NOTE[0]["children"][0]["children"][0]["children"][0]["italic"]=True
EXPECTED_NOTE[0]["children"][0]["children"][1]["children"][0]["italic"]=True
FIRST_LEAF="npc-notes-leaf-0-c0-c0-c0"
SECOND_LEAF="npc-notes-leaf-0-c0-c1-c0"
HEADING_LEAF="npc-notes-leaf-0-c0-c2-c0"
FALSE_LEAF="npc-notes-leaf-0-c0-c3-c0"
RIGHT_LEAF="npc-notes-leaf-0-c1-c0-c0"
BODY_CHOICE="npc-notes-continuous-run-column-0-0-start-0-body"
HEADING_CHOICE="npc-notes-continuous-run-column-0-0-start-2-h1"
RIGHT_CHOICE="npc-notes-continuous-run-column-0-1-start-0"
FALSE_CHOICE="npc-notes-continuous-run-column-0-0-start-3-body"
EXPECTED_CHOICES={BODY_CHOICE,HEADING_CHOICE,RIGHT_CHOICE}

def clipboard_html(types,marked):
    first=FIRST_TEXT if not marked else "<em>"+FIRST_TEXT+"</em>"
    first="<strong>"+first+"</strong>"
    second=SECOND_TEXT if not marked else "<em>"+SECOND_TEXT+"</em>"
    return f"<{types[0]}>{first}</{types[0]}><{types[1]}>{second}</{types[1]}>"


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
    expected_note = copy.deepcopy(EXPECTED_NOTE)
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
                  variant="canonical-mixed-body-direct-column", launches=[], dispatches=[], clipboardWitnesses=[],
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
            store("baseline",baseline)
            store("expected-notes",expected_note)
            expected = copy.deepcopy(baseline)
            target = next(n for n in expected["npcs"] if n["id"]==npc["id"])
            target["notes"] = expected_note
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
                assert card == dict(kind="npc",name=NAME,description=PUBLIC,portraitUrl=None),card
                assert status["status"] == "stopped" and live is None,(status,live)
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
                # The accessibility object may remount after an elapsed-only
                # host acknowledgement. Observe the complete enabled action
                # interface and optional semantic readiness in one bounded
                # observation before dispatch. No read-only sleep after
                # admission and never retry a dispatched click.
                def admitted():
                    if ready is not None and not ready():
                        return None
                    ref = keyed(key)
                    if not ref or ENABLED not in states(access,ref):
                        return None
                    if ACTION not in call(access,ref,A,"GetInterfaces")[0]:
                        return None
                    actions = [call(access,ref,ACTION,"GetName",GLib.Variant("(i)",(i,)))[0]
                               for i in range(props(access,ref,ACTION)["NActions"])]
                    return (ref,actions.index("click")) if actions.count("click")==1 else None
                ref,index = wait(admitted,key+" enabled click interface")
                assert call(access,ref,ACTION,"DoAction",GLib.Variant("(i)",(index,)))[0],key
                report["dispatches"].append(dict(kind="atspi-click",key=key,ref=list(ref),index=index))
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
            def read_clipboard():
                # Read the actual OS CLIPBOARD selection from a separate GTK
                # process on this test's private display, not a Rune hook.
                script = """import gi,json
gi.require_version('Gtk','3.0')
from gi.repository import Gtk,Gdk
board=Gtk.Clipboard.get(Gdk.SELECTION_CLIPBOARD)
html=board.wait_for_contents(Gdk.Atom.intern('text/html',False))
print(json.dumps({'text':board.wait_for_text(),'html':bytes(html.get_data()).decode('utf-8').rstrip('\\0') if html is not None and html.get_length()>0 else None},ensure_ascii=False))
"""
                result = subprocess.run([sys.executable,"-c",script],env=env,text=True,
                                        capture_output=True,timeout=10,check=True)
                content = json.loads(result.stdout)
                if content["text"] is not None:
                    content["text"] = content["text"].replace("\r\n","\n")
                return content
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
            def owner_values(snapshot):
                by_id={}
                for row in snapshot:
                    if row["id"]:by_id.setdefault(row["id"],[]).append(row)
                def unique(key):
                    found=by_id.get(key,[])
                    assert len(found)<=1,(key,found)
                    return found[0] if found else None
                pairs=((FIRST_LEAF,FIRST_TEXT),(SECOND_LEAF,SECOND_TEXT),(HEADING_LEAF,HEADING),
                       (FALSE_LEAF,FALSE_BARRIER),(RIGHT_LEAF,RIGHT_TEXT))
                for leaf,text_value in pairs:
                    row=unique(leaf)
                    if not row:return None
                    ref=tuple(row["ref"])
                    if TEXT not in call(access,ref,A,"GetInterfaces")[0]:return None
                    if call(access,ref,TEXT,"GetText",GLib.Variant("(ii)",(0,-1)))[0]!=text_value:return None
                return unique
            def exact_owner_leaves():
                return owner_values(rows()) is not None
            wait(lambda:exact_owner_leaves() and text_present(PUBLIC),
                 "exact accepted mixed body, heading/false barrier and untouched right notes")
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

            key="npc-notes-continuous-input"
            def available_choices():
                return {r["id"] for r in rows(True) if r["id"].startswith("npc-notes-continuous-run-")
                        and ENABLED in r["states"]}
            def open_body_run(capture_choice=False):
                click("npc-notes-continuous-open")
                wait(lambda:available_choices()==EXPECTED_CHOICES and not keyed(key),
                     "exact independent body, H1 and right paragraph choices")
                assert not keyed(FALSE_CHOICE)
                if capture_choice:
                    store("run-choices",rows(True));capture(gm_wid,"run-choices")
                click(BODY_CHOICE)
                wait(lambda:field_text(key)==RUN_TEXT,"one exact p+blockquote run in left direct column")
                assert value(key)=="Continuous private note paragraphs and quotes"
                assert value("npc-notes-continuous-paragraph")=="Paragraph"
                assert value("npc-notes-continuous-quote")=="Quote"
                assert enabled("npc-notes-continuous-paragraph") and enabled("npc-notes-continuous-quote")
                assert not keyed(FIRST_LEAF) and not keyed(SECOND_LEAF)
            click("npc-edit")
            open_body_run(True)
            store("mixed-input",rows(True));capture(gm_wid,"mixed-input")

            def copy_witness(label,types,marked,select_again=True):
                # This is the actual native selection copied into the isolated
                # display CLIPBOARD and independently read from GTK. Expected
                # HTML changes on every style/Undo step, so stale clipboard
                # contents cannot prove the next state.
                if select_again:
                    focus_field(key);key_once("ctrl+a")
                assert field_text(key)==RUN_TEXT
                key_once("ctrl+c")
                expected_clip=dict(text=RUN_TEXT,html=clipboard_html(types,marked))
                copied=wait(lambda:c if (c:=read_clipboard())==expected_clip else None,
                            label+" exact native clipboard text/HTML")
                assert all(barrier not in copied["html"] for barrier in (HEADING,FALSE_BARRIER,
                           OPAQUE_BARRIER,RIGHT_TEXT,ROOT_OPAQUE))
                store(label+"-clipboard",copied)
                report["clipboardWitnesses"].append(dict(label=label,blocks=list(types),italic=marked,**copied))
                capture(gm_wid,label)
                assert not sent("npc.update") and not sent("campaign.save"),"local selection/style mutated host"
                return copied
            copy_witness("01-mixed-selection",("p","blockquote"),False)
            # Cross-block selection remains after Copy; the one native mark
            # gesture must affect both original blocks without flattening them.
            focus_field(key);key_once("ctrl+a");key_once("ctrl+i")
            copy_witness("02-mixed-italic",("p","blockquote"),True,False)

            # The actual visible Quote and Paragraph controls each act on
            # the entire focused cross-block selection. Re-focus/reselect
            # only to inspect the resulting native rich clipboard.
            click("npc-notes-continuous-quote")
            copy_witness("03-both-quotes",("blockquote","blockquote"),True)
            click("npc-notes-continuous-paragraph")
            copy_witness("04-both-paragraphs",("p","p"),True)
            focus_field(key);key_once("ctrl+z")
            copy_witness("05-undo-paragraph",("blockquote","blockquote"),True)
            focus_field(key);key_once("ctrl+z")
            copy_witness("06-undo-quote",("p","blockquote"),True)
            # Undo the second style transition and then the first; original
            # block boundaries are restored but the literal italic formatting
            # on both selected original blocks remains for the explicit Save.
            assert not keyed("npc-notes-structure-error")
            assert same_pixels(held,player_shot("held-after-local-style-undo"))

            click("npc-notes-continuous-keep")
            wait(lambda:enabled("npc-notes-structure-undo") and exact_owner_leaves(),
                 "mixed body kept only as one local owner-history entry")
            capture(gm_wid,"kept-owner-draft")
            assert same_pixels(held,player_shot("held-after-keep"))
            click("npc-notes-structure-undo")
            wait(lambda:enabled("npc-notes-structure-redo") and exact_owner_leaves(),"one owner-local Undo")
            assert not sent("npc.update") and not sent("campaign.save")
            open_body_run()
            copy_witness("07-owner-undo-original",("p","blockquote"),False)
            click("npc-notes-continuous-discard")
            # Opening continuous mode deliberately closes the separate
            # Structure & format controls; Discard returns to ordinary
            # editor without reopening them. Verify the unchanged leaves,
            # then explicitly reopen Structure once to inspect owner history.
            wait(lambda:exact_owner_leaves() and not keyed(key)
                 and value("npc-notes-structure-toggle")=="Structure & format",
                 "unchanged probe discarded: ordinary editor restored")
            click("npc-notes-structure-toggle")
            wait(lambda:enabled("npc-notes-structure-redo") and exact_owner_leaves(),"unchanged probe discarded")
            click("npc-notes-structure-redo")
            wait(lambda:enabled("npc-notes-structure-undo") and exact_owner_leaves(),"one owner-local Redo")
            open_body_run()
            copy_witness("08-owner-redo-marked",("p","blockquote"),True)
            click("npc-notes-continuous-discard")
            # Opening continuous mode deliberately closes the separate
            # Structure & format controls; Discard returns to ordinary
            # editor without reopening them. Verify the unchanged leaves,
            # then explicitly reopen Structure once to inspect owner history.
            wait(lambda:exact_owner_leaves() and not keyed(key)
                 and value("npc-notes-structure-toggle")=="Structure & format",
                 "exact owner Redo remains: ordinary editor restored")
            click("npc-notes-structure-toggle")
            wait(lambda:enabled("npc-notes-structure-undo") and exact_owner_leaves(),"exact owner Redo remains")
            assert same_pixels(held,player_shot("held-after-owner-redo"))
            assert not sent("npc.update") and not sent("campaign.save"),"owner-local Keep/Undo/Redo mutated host"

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
                    snapshot=rows();unique=owner_values(snapshot)
                    if unique is None:return None
                    def name(key):
                        row=unique(key)
                        return row["name"] if row else None
                    elapsed=hb["response"]["result"]["elapsedMs"]
                    if (name("presenter-elapsed")!=f"Checkpoint elapsed: {elapsed//1000} s"
                            or name("presenter-status")!="Paused • Live held"
                            or name("dirty-indicator")!="UNSAVED CHANGES"
                            or unique(key)):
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
                                priorHeartbeatCount=heartbeat_count,tree=snapshot)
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
            assert update["params"]["npcId"]==npc["id"] and update["params"]["notes"]==expected_note
            assert owner_ack["ok"] and owner_ack["id"]==update["id"]
            accepted=owner_ack["response"]["result"]["npc"]
            assert accepted==dict(npc,notes=expected_note),(accepted,npc,expected_note)
            store("owner-update-wire",dict(request=update,ack=owner_ack))
            wait(lambda:read_mode() and value("dirty-indicator")=="UNSAVED CHANGES" and exact_owner_leaves(),
                 "one applied owner edit, exact read leaves and barriers retained")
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
            report["wireProof"]=dict(pairs=len(final_rows)//2,mutations=actual,sha256=digest(wire_path))
            first = readback("readback-after-stop")
            env["CAMPAIGN_HOST"]=str(host)
            for key in ("CAMPAIGN_NOTE_PROXY","CAMPAIGN_NOTE_REAL_HOST","CAMPAIGN_NOTE_WIRE"):
                env.pop(key,None)
            p,gm_wid,gm,native_ref = start("reopen")
            open_campaign()
            wait(exact_owner_leaves,"fresh saved exact mixed body, untouched heading/false/right leaves")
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
    print("PASS: actual native mixed body selection, Quote/Paragraph styles and native Undo, exact Keep/Apply/Save, held privacy and raw readback")


if __name__ == "__main__":
    main()
