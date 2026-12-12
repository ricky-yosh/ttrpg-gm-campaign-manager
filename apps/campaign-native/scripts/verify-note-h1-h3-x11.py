#!/usr/bin/python3
"""Actual native canonical root H1 and column H3 editing against exact siblings.

Usage: verify-note-h1-h3-x11.py /path/to/campaign-native /new/evidence-dir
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

# This verifier doubles as a private-display X11 selection owner. Tk
# exposes exact target-specific callbacks in Python; GTK's set_with_data is
# not introspectable in the system PyGObject. Keep the owner alive until the
# native field has requested the exact selection.
if (os.environ.get("CAMPAIGN_NOTE_CLIPBOARD_OWNER") == "1"
        and len(sys.argv)==4 and sys.argv[1] in {"plain","html"}):
    import tkinter as tk
    mode, plain, html = sys.argv[1:]
    root = tk.Tk()
    root.withdraw()
    log_path = Path(os.environ["CAMPAIGN_NOTE_CLIPBOARD_LOG"])
    log = log_path.open("w", buffering=1)
    def install(target, payload):
        def serve(offset, maximum):
            log.write(json.dumps(dict(ownerMode=mode,target=target,
                                      offset=int(offset),maximum=int(maximum),
                                      monotonicNs=time.monotonic_ns()))+"\n")
            return payload[int(offset):int(offset)+int(maximum)]
        root.selection_handle(serve, selection="CLIPBOARD", type=target, format="STRING")
    install("UTF8_STRING", plain)
    install("text/plain", plain)
    if mode == "html":
        install("text/html", html)
    root.selection_own(selection="CLIPBOARD")
    print("ready", flush=True)
    root.mainloop()
    log.close()
    sys.exit(0)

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

SOURCE_SCRIPTS = Path(os.environ.get(
    "CAMPAIGN_NATIVE_SCRIPTS",
    Path(__file__).resolve().parent,
)).resolve()
sys.path.insert(0, str(SOURCE_SCRIPTS))
APP = SOURCE_SCRIPTS.parent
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
CAMPAIGN = "Synthetic continuous rich note"
ROOT_BEFORE = "Session prep end"
ROOT_AFTER = ROOT_BEFORE + " edited"
LEFT_BEFORE = "PRIVATE left heading"
LEFT_AFTER = LEFT_BEFORE + " pasted edited"
ROOT_MARKED_LEAF = "npc-notes-leaf-0-c0"
ROOT_PLAIN_LEAF = "npc-notes-leaf-0-c1"
LEFT_LEAF = "npc-notes-leaf-3-c0-c0-c0"
ROOT_CHOICE = "npc-notes-continuous-run-h1-0"
LEFT_CHOICE = "npc-notes-continuous-run-column-3-0-start-0-h3"
RIGHT_CHOICE = "npc-notes-continuous-run-column-3-1-start-0-h2"
FALSE_H2_BARRIER = "npc-notes-continuous-run-column-3-0-start-2-h2"
EXPECTED_CHOICES = {ROOT_CHOICE, LEFT_CHOICE, RIGHT_CHOICE, "npc-notes-continuous-run-1"}
NOTE = [
    {"type":"h1","children":[{"text":"Session prep","bold":True},{"text":" end"}]},
    {"type":"p","children":[{"text":"PRIVATE untouched root paragraph","italic":True}]},
    {"type":"futureWidget","children":[{"text":"PRIVATE OPAQUE"}],"metadata":{"keep":[None,7]}},
    {"type":"column_group","metadata":{"group":"preserve"},"future":{"keep":[None,1]},"children":[
        {"type":"column","width":"42%","extra":{"column":"left"},"children":[
            {"type":"h3","children":[{"text":"PRIVATE left heading"}]},
            {"type":"futureWidget","children":[{"text":"PRIVATE column opaque"}],"metadata":{"keep":True}},
            {"type":"h2","children":[{"text":"PRIVATE false heading barrier","bold":False}]}
        ]},
        {"type":"column","width":"58%","extra":{"column":"right"},"children":[
            {"type":"h2","children":[{"text":"PRIVATE right heading","italic":True}]}
        ]}
    ]}
]
EXPECTED_NOTE = copy.deepcopy(NOTE)
EXPECTED_NOTE[0]["children"][1]["text"] = ROOT_AFTER[len("Session prep"):]
EXPECTED_NOTE[3]["children"][0]["children"][0]["children"][0]["text"] = LEFT_AFTER
EXPECTED_NOTE[3]["children"][0]["children"][0]["children"][0]["italic"] = True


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
                  variant="single-h1-root-and-h3-column", launches=[],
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
    def launch(argv, child_env=None, **kw):
        p = subprocess.Popen(argv, env=child_env or env, **kw)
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
    def clipboard_owner(mode,plain,html="",label="clipboard"):
        log_path=out/(label+"-clipboard-served.jsonl")
        child_env=dict(env,CAMPAIGN_NOTE_CLIPBOARD_OWNER="1",CAMPAIGN_NOTE_CLIPBOARD_LOG=str(log_path))
        owner=launch([sys.executable,str(Path(__file__).resolve()),mode,plain,html],child_env,
                     stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
        ready=select.select([owner.stdout],[],[],10)[0]
        if not ready or owner.stdout.readline().strip()!="ready":
            if owner.poll() is None: owner.terminate();owner.wait(timeout=8)
            (out/(label+"-clipboard-owner-error.log")).write_text(owner.stderr.read())
            raise AssertionError("private X11 clipboard owner failed")
        return owner,log_path
    def served_targets(path):
        return [json.loads(line) for line in path.read_text().splitlines() if line]
    def target_names(rows):
        return [row["target"] for row in rows]
    def release_clipboard(owner):
        owner.terminate()
        owner.wait(timeout=8)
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
            store("baseline",baseline)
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
                    return (ref,actions.index("click")) if "click" in actions else None
                ref,index = wait(admitted,key+" enabled click interface")
                assert call(access,ref,ACTION,"DoAction",GLib.Variant("(i)",(index,)))[0],key
            def wire_rows():
                return [json.loads(line) for line in wire_path.read_text().splitlines() if line]
            def sent(method):
                return [row["request"] for row in wire_rows() if row["phase"]=="sent" and row["request"].get("method")==method]
            def acknowledgements(method):
                return [row for row in wire_rows() if row["phase"]=="ack" and row.get("method")==method]
            def acked(method):
                return [row for row in acknowledgements(method) if row.get("ok")]
            def current_heartbeat_settled():
                rows=wire_rows()
                heartbeat_sent=[r for r in rows if r["phase"]=="sent" and r["request"].get("method")=="presentation.heartbeat"]
                heartbeat_acks=[r for r in rows if r["phase"]=="ack" and r.get("method")=="presentation.heartbeat" and r.get("ok")]
                all_sent=[r for r in rows if r["phase"]=="sent"]
                all_acks=[r for r in rows if r["phase"]=="ack"]
                return (len(heartbeat_sent)>0 and len(heartbeat_sent)==len(heartbeat_acks)
                        and len(all_sent)==len(all_acks))
            def assert_wire_pairs():
                rows=wire_rows()
                request_ids=[r["request"].get("id") for r in rows if r["phase"]=="sent"]
                ack_ids=[r.get("id") for r in rows if r["phase"]=="ack"]
                assert None not in request_ids and len(set(request_ids))==len(request_ids),request_ids
                assert len(set(ack_ids))==len(ack_ids) and request_ids==ack_ids,(request_ids,ack_ids)
            def field_text(key):
                ref = keyed(key)
                if not ref:return None
                return call(access,ref,TEXT,"GetText",GLib.Variant("(ii)",(0,-1)))[0]
            def empty_continuous_field(key):
                # Rune removes the TEXT interface on an empty input while
                # keeping the exact focused/editable field mounted. Observe
                # the full identity and states; never infer emptiness from
                # a missing or remounting object. Subsequent native Undo
                # must restore the exact original multiline text.
                ref = keyed(key)
                if not ref or not {EDITABLE, ENABLED, FOCUSED}.issubset(states(access,ref)):
                    return False
                if props(access,ref).get("Name")!="Continuous private note paragraphs":
                    return False
                interfaces = call(access,ref,A,"GetInterfaces")[0]
                if TEXT in interfaces:
                    return call(access,ref,TEXT,"GetText",GLib.Variant("(ii)",(0,-1)))[0]==""
                return ref == keyed(key)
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
                store(label+"-tree",tree(access,player_ref,True))
                return capture(player,label)
            def open_campaign():
                click("open-campaign")
                wait(lambda:read_mode() and text_present(NAME),"saved NPC read view")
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

            p,gm_wid,gm,native_ref = start("initial")
            open_campaign()
            assert field_text(ROOT_MARKED_LEAF)=="Session prep" and field_text(ROOT_PLAIN_LEAF)==ROOT_BEFORE[len("Session prep"):]
            assert all(text_present(value) for value in (PUBLIC, LEFT_BEFORE, "PRIVATE right heading", "PRIVATE false heading barrier"))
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

            key = "npc-notes-continuous-input"
            def choices_ready():
                available={r["id"] for r in rows(True)
                           if r["id"].startswith("npc-notes-continuous-run-")
                           and ENABLED in r["states"]}
                return available==EXPECTED_CHOICES
            def edit_heading(choice, before, after, label, heading):
                def exact_root_leaves(combined):
                    return (field_text(ROOT_MARKED_LEAF)=="Session prep"
                            and field_text(ROOT_PLAIN_LEAF)==combined[len("Session prep"):])
                click("npc-notes-continuous-open")
                wait(lambda:choices_ready() and not keyed(key),label+" exact root/column heading choices before input")
                assert not keyed(FALSE_H2_BARRIER),"explicit-false H2 remains an excluded barrier"
                click(choice)
                wait(lambda:field_text(key)==before,label+" exact single "+heading+" text")
                assert "\n" not in field_text(key)
                assert props(access,keyed(key)).get("Name")==f"Continuous private {heading} heading"
                focus_field(key)
                xdo("key","Return")
                time.sleep(.2)
                assert field_text(key)==before,label+" Enter did not create a block"
                # Plain multi-line clipboard input must be rejected before
                # Rune's single-line field can normalize it to spaces.
                owner,owner_log=clipboard_owner("plain","First\nSecond",label="h1-rejected-plain-multiline")
                clip=read_clipboard()
                assert clip==dict(text="First\nSecond",html=None),clip
                verifier_names=target_names(served_targets(owner_log))
                assert any(t in verifier_names for t in ("UTF8_STRING","text/plain")),verifier_names
                focus_field(key);xdo("key","End")
                native_start=time.monotonic_ns();xdo("key","ctrl+v")
                expected_error="Heading editing is single-line; undo the block change or newline."
                def plain_rejected():
                    errors=[r for r in rows() if r["id"]=="npc-notes-structure-error"]
                    return field_text(key)==before and len(errors)==1 and errors[0]["name"]==expected_error
                wait(plain_rejected,"exact H1 plain multiline rejection without normalization")
                native_rows=[r for r in served_targets(owner_log) if r["monotonicNs"]>=native_start]
                native_names=target_names(native_rows)
                assert any(t in native_names for t in ("UTF8_STRING","text/plain")) and "text/html" not in native_names,native_rows
                probe=dict(kind="rejected-plain-multiline",clipboard=clip,verifierReadbackTargets=verifier_names,
                           nativePasteTargets=native_names,nativePasteStartNs=native_start,fieldBefore=before,
                           fieldAfter=field_text(key),structureError=expected_error,servedRows=native_rows)
                report.setdefault("clipboardProbes",[]).append(probe)
                store("rejected-plain-multiline-clipboard",probe)
                release_clipboard(owner)
                focus_field(key)
                xdo("key","End")
                xdo("type","--clearmodifiers","--delay","35"," edited")
                wait(lambda:field_text(key)==after,label+" exact one-line "+heading+" edit")
                assert "\n" not in field_text(key)
                capture(gm_wid,label+"-continuous-edit")
                click("npc-notes-continuous-keep")
                wait(lambda:enabled("npc-notes-structure-undo") and exact_root_leaves(after),label+" kept only in owner draft")
                assert not sent("npc.update"),sent("npc.update")
                click("npc-notes-structure-undo")
                wait(lambda:exact_root_leaves(before),label+" exact local Undo")
                assert not sent("npc.update"),sent("npc.update")
                click("npc-notes-structure-redo")
                wait(lambda:exact_root_leaves(after),label+" exact local Redo")
                assert not sent("npc.update"),sent("npc.update")
                assert same_pixels(held,player_shot(label+"-held-after-redo"))
            click("npc-edit")
            edit_heading(ROOT_CHOICE,ROOT_BEFORE,ROOT_AFTER,"root-h1","H1")
            # A real clipboard offering both text/plain and text/html exercises
            # the bounded rich-paste rejection before any H3 edit is kept.
            click("npc-notes-continuous-open")
            wait(lambda:choices_ready() and not keyed(key),"H3 paste-guard choices before input")
            assert not keyed(FALSE_H2_BARRIER)
            click(LEFT_CHOICE)
            wait(lambda:field_text(key)==LEFT_BEFORE,"exact H3 text before multiline paste")
            assert props(access,keyed(key)).get("Name")=="Continuous private H3 heading"
            focus_field(key);xdo("key","End")
            owner,owner_log=clipboard_owner("html","First\nSecond","<p>First</p><p>Second</p>","h3-rejected-rich-multiline")
            clip=read_clipboard()
            assert clip==dict(text="First\nSecond",html="<p>First</p><p>Second</p>"),clip
            verifier_rows=served_targets(owner_log)
            verifier_names=target_names(verifier_rows)
            assert "text/html" in verifier_names and any(t in verifier_names for t in ("UTF8_STRING","text/plain")),verifier_rows
            native_start=time.monotonic_ns()
            xdo("key","ctrl+v")
            expected_error="Heading editing is single-line; undo the block change or newline."
            def rejected_multiline_observed():
                errors=[r for r in rows() if r["id"]=="npc-notes-structure-error"]
                return field_text(key)==LEFT_BEFORE and len(errors)==1 and errors[0]["name"]==expected_error
            wait(rejected_multiline_observed,"exact H3 multiline rich paste rejection")
            native_rows=[r for r in served_targets(owner_log) if r["monotonicNs"]>=native_start]
            native_names=target_names(native_rows)
            assert "text/html" in native_names,native_rows
            probe=dict(kind="rejected-rich-multiline",clipboard=clip,verifierReadbackTargets=verifier_names,
                       nativePasteTargets=native_names,nativePasteStartNs=native_start,fieldBefore=LEFT_BEFORE,
                       fieldAfter=field_text(key),structureError=expected_error,servedRows=native_rows)
            report.setdefault("clipboardProbes",[]).append(probe)
            store("rejected-multiline-clipboard",probe)
            release_clipboard(owner)
            # Continue the same exact H3 session with one-line plain input and
            # a native mark toggle; only its final candidate may be kept.
            def edit_h3_after_paste():
                owner,owner_log=clipboard_owner("plain"," pasted",label="h3-accepted-plain")
                clip=read_clipboard()
                assert clip==dict(text=" pasted",html=None),clip
                verifier_rows=served_targets(owner_log)
                verifier_names=target_names(verifier_rows)
                assert any(t in verifier_names for t in ("UTF8_STRING","text/plain")),verifier_rows
                focus_field(key);xdo("key","End")
                native_start=time.monotonic_ns()
                xdo("key","ctrl+v")
                wait(lambda:field_text(key)==LEFT_BEFORE+" pasted","real OS plain-text H3 paste")
                native_rows=[r for r in served_targets(owner_log) if r["monotonicNs"]>=native_start]
                native_names=target_names(native_rows)
                assert any(t in native_names for t in ("UTF8_STRING","text/plain")),native_rows
                assert "text/html" not in native_names,native_rows
                probe=dict(kind="accepted-plain",clipboard=clip,verifierReadbackTargets=verifier_names,
                           nativePasteTargets=native_names,nativePasteStartNs=native_start,
                           fieldBefore=LEFT_BEFORE,fieldAfter=field_text(key),servedRows=native_rows)
                report.setdefault("clipboardProbes",[]).append(probe)
                store("plain-clipboard-paste",probe)
                release_clipboard(owner)
                focus_field(key);xdo("key","End")
                xdo("type","--clearmodifiers","--delay","35"," edited")
                wait(lambda:field_text(key)==LEFT_AFTER,"exact one-line H3 edit")
                assert "\n" not in field_text(key)
                focus_field(key);xdo("key","ctrl+a")
                click("npc-notes-continuous-italic")
                assert field_text(key)==LEFT_AFTER,"H3 italic mark preserves exact text"
                capture(gm_wid,"left-column-h3-continuous-edit")
                click("npc-notes-continuous-keep")
                wait(lambda:enabled("npc-notes-structure-undo") and field_text(LEFT_LEAF)==LEFT_AFTER,"H3 kept only in owner draft")
                assert not sent("npc.update"),sent("npc.update")
                click("npc-notes-structure-undo")
                wait(lambda:field_text(LEFT_LEAF)==LEFT_BEFORE,"exact local H3 Undo")
                assert not sent("npc.update"),sent("npc.update")
                click("npc-notes-structure-redo")
                wait(lambda:field_text(LEFT_LEAF)==LEFT_AFTER,"exact local H3 Redo")
                assert not sent("npc.update"),sent("npc.update")
                assert same_pixels(held,player_shot("left-column-h3-held-after-redo"))
            edit_h3_after_paste()
            assert not sent("npc.update"), sent("npc.update")
            apply_hb_before=len(sent("presentation.heartbeat"))
            click("apply", ready=lambda:len(sent("presentation.heartbeat"))>apply_hb_before
                  and current_heartbeat_settled())
            wait(lambda:len(sent("npc.update"))==1 and len(acknowledgements("npc.update"))==1,
                 "one exact owner update response")
            assert len(sent("npc.update"))==1 and len(acknowledgements("npc.update"))==1,wire_rows()
            updates=sent("npc.update")
            assert updates[0]["params"].get("npcId")==npc["id"],updates[0]
            assert updates[0]["params"].get("notes")==expected_note,updates[0]
            owner_ack=acknowledgements("npc.update")[0]
            assert owner_ack["ok"],owner_ack
            accepted=owner_ack["response"].get("result",{}).get("npc")
            assert accepted and accepted.get("id")==npc["id"] and accepted.get("notes")==expected_note,owner_ack
            store("owner-update-wire",dict(request=updates[0],ack=owner_ack))
            wait(lambda:read_mode() and value("dirty-indicator")=="UNSAVED CHANGES","applied owner edit")
            assert same_pixels(held,player_shot("held-after-apply"))
            click("save-campaign")
            wait(lambda:value("dirty-indicator")=="NATIVE RUNE","explicit save clean")
            assert len(sent("campaign.save"))==1 and len(acknowledgements("campaign.save"))==1
            assert acknowledgements("campaign.save")[0]["ok"]
            assert PUBLIC in public_content()
            assert same_pixels(held,player_shot("held-after-save"))
            assert len(sent("npc.update"))==1 and len(acknowledgements("npc.update"))==1
            assert len(sent("campaign.save"))==1 and len(acknowledgements("campaign.save"))==1
            assert_wire_pairs()
            click("stop")
            wait(lambda:not window("Player preview") and enabled("play"),"stopped player")
            assert_wire_pairs()
            close(p,gm_wid)
            first = readback("readback-after-stop")
            env["CAMPAIGN_HOST"]=str(host)
            for key in ("CAMPAIGN_NOTE_PROXY","CAMPAIGN_NOTE_REAL_HOST","CAMPAIGN_NOTE_WIRE"):
                env.pop(key,None)
            p,gm_wid,gm,native_ref = start("reopen")
            open_campaign()
            wait(lambda:field_text(ROOT_MARKED_LEAF)=="Session prep"
                 and field_text(ROOT_PLAIN_LEAF)==ROOT_AFTER[len("Session prep"):]
                 and all(text_present(value) for value in (LEFT_AFTER,"PRIVATE right heading","PRIVATE false heading barrier")),
                 "fresh saved exact marked H1 leaves and H3 note")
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
    print("PASS: actual native canonical root H1 and column H3 continuous edits, Enter and multiline paste guards, plain paste/marks, local Undo/Redo, one Apply/Save, held player privacy and exact readback")


if __name__ == "__main__":
    main()
