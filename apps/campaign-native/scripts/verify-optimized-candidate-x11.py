#!/usr/bin/python3
"""Private X11 acceptance for an exact sibling candidate, without host instrumentation.

Usage: verify-optimized-candidate-x11.py /path/to/campaign-native /new/evidence-dir
The sibling campaign executable is used both by the GUI and independent CLI reads.
The caller supplies any display/Vulkan runtime dependencies; no app test flags.
"""
import argparse
import copy
from datetime import datetime
import hashlib
import json
import os
from pathlib import Path
import select
import subprocess
import tempfile
import time

from gi.repository import Gio, GLib
from presenter_mode_proof import return_gm_after_play
from PIL import Image, ImageChops

A = "org.a11y.atspi.Accessible"
ACTION = "org.a11y.atspi.Action"
COMPONENT = "org.a11y.atspi.Component"
TEXT = "org.a11y.atspi.Text"
PROPERTIES = "org.freedesktop.DBus.Properties"
DBUS = "org.freedesktop.DBus"
REGISTRY = ("org.a11y.atspi.Registry", "/org/a11y/atspi/accessible/root")
EDITABLE, ENABLED, FOCUSED = 7, 8, 12
OLD_PUBLIC = "Original public greeting"
NEW_PUBLIC = "Updated public greeting"
OLD_NOTE = "PRIVATE original clue"
NEW_NOTE = "PRIVATE revised clue"
CANCEL_NOTE = "PRIVATE discarded clue"
NAME = "Synthetic guide"
CAMPAIGN = "Synthetic sibling acceptance"


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def connect(address):
    flags = Gio.DBusConnectionFlags.AUTHENTICATION_CLIENT | Gio.DBusConnectionFlags.MESSAGE_BUS_CONNECTION
    return Gio.DBusConnection.new_for_address_sync(address, flags, None, None)


def call(conn, ref, interface, method, args=None):
    return conn.call_sync(*ref, interface, method, args, None, Gio.DBusCallFlags.NONE, 3000, None).unpack()


def props(conn, ref, interface=A):
    return call(conn, ref, PROPERTIES, "GetAll", GLib.Variant("(s)", (interface,)))[0]


def children(conn, ref):
    return [tuple(c) for c in call(conn, ref, A, "GetChildren")[0]]


def states(conn, ref):
    words = call(conn, ref, A, "GetState")[0]
    return [32*i+j for i,w in enumerate(words) for j in range(32) if w & (1 << j)]


def tree(conn, ref, full=False):
    rows, seen = [], set()
    def walk(node, depth):
        assert node not in seen and len(seen) < 2500 and depth < 80
        seen.add(node)
        p = props(conn, node)
        row = dict(ref=list(node), name=p.get("Name", ""), id=p.get("AccessibleId", ""))
        if full:
            row.update(states=states(conn, node), interfaces=call(conn, node, A, "GetInterfaces")[0])
            if TEXT in row["interfaces"]:
                row["text"] = call(conn, node, TEXT, "GetText", GLib.Variant("(ii)", (0,-1)))[0]
        rows.append(row)
        for child in children(conn, node):
            walk(child, depth+1)
    walk(ref, 0)
    return rows


def wait(fn, description, seconds=30):
    deadline = time.monotonic()+seconds
    while time.monotonic() < deadline:
        try:
            if result := fn():
                return result
        except (GLib.Error, OSError, IndexError, KeyError):
            pass
        time.sleep(.12)
    raise AssertionError("Timed out: " + description)


def rpc(host, env, requests):
    raw = "".join(json.dumps(dict(method=m, params=p))+"\n" for m,p in requests)
    result = subprocess.run([host, "run"], input=raw, text=True, capture_output=True, env=env, timeout=60, check=True)
    lines = [json.loads(x) for x in result.stdout.splitlines()]
    assert len(lines) == len(requests) and all("result" in x for x in lines), lines
    return [x["result"] for x in lines]


def seed(host, env, package):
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
        npc["presentation"]["playerDescription"] = OLD_PUBLIC
        npc["presentation"]["gmReference"]["secrets"] = "PRIVATE retained secret"
        npc = edit("npc.update", npcId=npc["id"], presentation=npc["presentation"],
                   notes=[{"type":"p","children":[{"text":OLD_NOTE}]}])["npc"]
        untouched = edit("npc.create", name="Untouched synthetic record")["npc"]
        edit("campaign.save", path=str(package))
        ws = req("workspace.status")
        for action in (dict(kind="open",destination=dict(kind="record",recordKind="npc",recordId=npc["id"])),dict(kind="saveLayout")):
            ws = req("workspace.apply", campaignId=cid, expectedWorkspaceRevision=ws["workspaceRevision"], action=action)
        baseline = req("campaign.inspect")["campaign"]
        p.stdin.close()
        assert p.wait(timeout=10) == 0
        return baseline, npc, untouched, ws["state"]["working"]


def same_pixels(first, second):
    with Image.open(first) as a, Image.open(second) as b:
        return a.size == b.size and ImageChops.difference(a.convert("RGB"), b.convert("RGB")).getbbox() is None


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
    report = dict(candidate=hashes, script=digest(Path(__file__)), launches=[], scope="private X11, no host proxy; not physical display certification")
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
            baseline, npc, untouched, layout = seed(host,env,package)
            store("baseline",baseline)
            expected = copy.deepcopy(baseline)
            target = next(n for n in expected["npcs"] if n["id"]==npc["id"])
            target["presentation"]["playerDescription"] = NEW_PUBLIC
            target["notes"][0]["children"][0]["text"] = NEW_NOTE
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
                assert card == dict(kind="npc",name=NAME,description=NEW_PUBLIC,portraitUrl=None),card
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
                # The accessibility object may remount after an elapsed-only
                # host acknowledgement. Observe the complete enabled action
                # interface before dispatch, never retry a dispatched action.
                wait(lambda:keyed(key) if enabled(key) else None,key+" enabled")
                time.sleep(.18)
                def admitted():
                    ref = keyed(key)
                    if not ref or ENABLED not in states(access,ref):
                        return None
                    actions = [call(access,ref,ACTION,"GetName",GLib.Variant("(i)",(i,)))[0]
                               for i in range(props(access,ref,ACTION)["NActions"])]
                    return (ref,actions.index("click")) if "click" in actions else None
                ref,index = wait(admitted,key+" enabled click interface")
                assert call(access,ref,ACTION,"DoAction",GLib.Variant("(i)",(index,)))[0],key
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
            def public_content():
                data = tree(access,player_ref,True)
                assert all(EDITABLE not in r["states"] for r in data),data
                content = json.dumps(data,ensure_ascii=False)
                assert "PRIVATE" not in content,content
                return content
            def player_shot(label):
                store(label+"-tree",tree(access,player_ref,True))
                return capture(player,label)
            def next_view(description,label):
                click("shell-mode-presenter")
                wait(lambda:enabled("preview-next"),"presenter preview")
                click("preview-next")
                wait(lambda:text_present(description),"Next text "+description)
                store(label+"-tree",rows(True))
                capture(gm_wid,label)
                click("shell-mode-gm")
                wait(read_mode,"GM read view restored")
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
            assert text_present(OLD_PUBLIC) and text_present(OLD_NOTE)
            assert value("dirty-indicator")=="NATIVE RUNE"
            capture(gm_wid,"initial-gm")
            click("stage-npc")
            click("play")
            player = wait(lambda:window("Player preview"),"actual player window")
            player_ref = wait(lambda:native_ref("Player preview"),"player AT-SPI window")
            xdo("windowmove",player,2000,30)
            xdo("windowactivate","--sync",gm_wid)
            return_gm_after_play(access,gm)
            wait(lambda:OLD_PUBLIC in public_content() and NAME in public_content(),"initial public card")
            click("pause")
            wait(lambda:enabled("resume") and not enabled("pause"),"paused control state")
            xdo("mousemove",20,20)
            time.sleep(.3)
            held = player_shot("held-before")

            click("npc-edit")
            replace("description-field","Discarded public greeting")
            replace("npc-notes-leaf-0-c0",CANCEL_NOTE)
            capture(gm_wid,"discarded-draft")
            click("discard")
            wait(lambda:read_mode() and text_present(OLD_NOTE) and text_present(OLD_PUBLIC),"discard restored record")
            assert value("dirty-indicator")=="NATIVE RUNE"
            def elapsed_seconds(label):
                prefix,suffix="Checkpoint elapsed: "," s"
                if not isinstance(label,str) or not label.startswith(prefix) or not label.endswith(suffix):
                    return None
                raw=label[len(prefix):-len(suffix)]
                return int(raw) if raw.isdigit() else None
            prior_elapsed=value("presenter-elapsed")
            prior_seconds=elapsed_seconds(prior_elapsed)
            assert prior_seconds is not None,prior_elapsed
            click("npc-edit")
            replace("description-field",NEW_PUBLIC)
            replace("npc-notes-leaf-0-c0",NEW_NOTE)
            capture(gm_wid,"edited-draft")
            def apply_admission():
                def exact_text(row):
                    return call(access,tuple(row["ref"]),TEXT,"GetText",GLib.Variant("(ii)",(0,-1)))[0]
                # Require the exact current draft values and a newer paused
                # checkpoint before resolving the unique enabled Apply action.
                snapshot=rows()
                by_id={}
                for row in snapshot:
                    if row["id"]:by_id.setdefault(row["id"],[]).append(row)
                def one(key):
                    matches=by_id.get(key,[])
                    assert len(matches)<=1,(key,matches)
                    return matches[0] if matches else None
                note=one("npc-notes-leaf-0-c0");description=one("description-field")
                button=one("apply");elapsed=one("presenter-elapsed");status=one("presenter-status")
                dirty=one("dirty-indicator");draft=one("draft-status")
                if (not note or exact_text(note)!=NEW_NOTE or not description
                        or exact_text(description)!=NEW_PUBLIC or not button or not elapsed or not status
                        or not dirty or not draft):
                    return None
                seconds=elapsed_seconds(elapsed["name"])
                if (seconds is None or seconds<=prior_seconds or status["name"]!="Paused • Live held"
                        or dirty["name"]!="UNSAVED CHANGES"
                        or draft["name"]!="Uncommitted draft — does not change the player window"):
                    return None
                ref=tuple(button["ref"])
                if ENABLED not in states(access,ref) or ACTION not in call(access,ref,A,"GetInterfaces")[0]:
                    return None
                actions=[call(access,ref,ACTION,"GetName",GLib.Variant("(i)",(i,)))[0]
                         for i in range(props(access,ref,ACTION)["NActions"])]
                if actions.count("click")!=1:return None
                # Second exact snapshot immediately before dispatch: same unique
                # action object, exact text, fresh stable paused state, same action.
                time.sleep(.15)
                latest=rows();latest_by_id={}
                for row in latest:
                    if row["id"]:latest_by_id.setdefault(row["id"],[]).append(row)
                def latest_one(key):
                    matches=latest_by_id.get(key,[])
                    assert len(matches)<=1,(key,matches)
                    return matches[0] if matches else None
                current_button=latest_one("apply");current_note=latest_one("npc-notes-leaf-0-c0")
                current_description=latest_one("description-field");current_elapsed=latest_one("presenter-elapsed")
                current_status=latest_one("presenter-status");current_dirty=latest_one("dirty-indicator")
                current_draft=latest_one("draft-status")
                current_seconds=elapsed_seconds(current_elapsed["name"]) if current_elapsed else None
                if (not current_button or tuple(current_button["ref"])!=ref or ENABLED not in states(access,ref)
                        or not current_note or exact_text(current_note)!=NEW_NOTE
                        or not current_description or exact_text(current_description)!=NEW_PUBLIC
                        or current_seconds is None or current_seconds<=prior_seconds or current_seconds<seconds
                        or not current_status or current_status["name"]!="Paused • Live held"
                        or not current_dirty or current_dirty["name"]!="UNSAVED CHANGES"
                        or not current_draft or current_draft["name"]!="Uncommitted draft — does not change the player window"):
                    return None
                current_actions=[call(access,ref,ACTION,"GetName",GLib.Variant("(i)",(i,)))[0]
                                 for i in range(props(access,ref,ACTION)["NActions"])]
                if current_actions!=actions or current_actions.count("click")!=1:return None
                return ref,current_actions.index("click"),elapsed["name"],current_elapsed["name"],latest
            apply_ref,apply_index,apply_prior_elapsed,apply_admitted_elapsed,apply_snapshot=wait(
                apply_admission,"fresh paused elapsed and exact current Apply admission")
            assert call(access,apply_ref,ACTION,"DoAction",GLib.Variant("(i)",(apply_index,)))[0],"apply"
            store("apply-admission",dict(priorElapsed=apply_prior_elapsed,admittedElapsed=apply_admitted_elapsed,
                 ref=list(apply_ref),actionIndex=apply_index,singleDispatch=True,tree=apply_snapshot))
            wait(lambda:read_mode() and text_present(NEW_NOTE) and text_present(NEW_PUBLIC),"applied owner edit")
            assert value("dirty-indicator")=="UNSAVED CHANGES"
            assert OLD_PUBLIC in public_content() and NEW_PUBLIC not in public_content()
            assert same_pixels(held,player_shot("held-after-apply"))
            next_view(OLD_PUBLIC,"next-before-save")
            # Observe a fresh elapsed checkpoint after returning to GM
            # read mode. The exact enabled Save Action may remount while a
            # passive heartbeat/recovery operation completes. Never retry
            # a dispatched Save.
            prior_elapsed=value("presenter-elapsed")
            prior_seconds=elapsed_seconds(prior_elapsed)
            assert prior_seconds is not None,prior_elapsed
            def observe_save_ui():
                # One accessibility tree walk per observation; resolve all
                # keys and exact names from that single consistent snapshot.
                snapshot=rows()
                keyed_rows={}
                for row in snapshot:
                    if row["id"]:
                        keyed_rows.setdefault(row["id"],[]).append(row)
                names={row["name"] for row in snapshot}
                def one(key):
                    matches=keyed_rows.get(key,[])
                    assert len(matches)<=1,(key,matches)
                    return tuple(matches[0]["ref"]) if matches else None
                def name(key):
                    ref=one(key)
                    return props(access,ref).get("Name") if ref else None
                npc=one("npc-edit")
                save=one("save-campaign")
                elapsed=name("presenter-elapsed")
                seconds=elapsed_seconds(elapsed)
                if (seconds is None or seconds<=prior_seconds or NEW_PUBLIC not in names
                        or NEW_NOTE not in names or name("dirty-indicator")!="UNSAVED CHANGES"
                        or name("status")!="GM workspace mode changed locally; Presenter output unchanged."
                        or name("presenter-status")!="Paused • Live held"
                        or not npc or ENABLED not in states(access,npc)
                        or any(row["id"]=="description-field" for row in snapshot) or not save
                        or name("save-campaign")!="Save"
                        or ENABLED not in states(access,save)
                        or ACTION not in call(access,save,A,"GetInterfaces")[0]):
                    return None
                actions=[call(access,save,ACTION,"GetName",GLib.Variant("(i)",(i,)))[0]
                         for i in range(props(access,save,ACTION)["NActions"])]
                if actions.count("click")!=1:
                    return None
                index=actions.index("click")

                # Re-observe once immediately before dispatch. The elapsed
                # label may advance, but it must remain a fresh, nondecreasing
                # exact observed value. The Save object and action identity,
                # enabled state, and semantic edit state must remain current.
                latest_snapshot=rows()
                latest_keyed={}
                for row in latest_snapshot:
                    if row["id"]:
                        latest_keyed.setdefault(row["id"],[]).append(row)
                latest_names={row["name"] for row in latest_snapshot}
                def latest_one(key):
                    matches=latest_keyed.get(key,[])
                    assert len(matches)<=1,(key,matches)
                    return tuple(matches[0]["ref"]) if matches else None
                latest_label=props(access,latest_one("presenter-elapsed")).get("Name") if latest_one("presenter-elapsed") else None
                latest_seconds=elapsed_seconds(latest_label)
                current_save=latest_one("save-campaign")
                current_npc=latest_one("npc-edit")
                dirty_ref=latest_one("dirty-indicator")
                status_ref=latest_one("status")
                presenter_status_ref=latest_one("presenter-status")
                if (latest_seconds is None or latest_seconds<=prior_seconds or latest_seconds<seconds
                        or NEW_PUBLIC not in latest_names or NEW_NOTE not in latest_names
                        or current_save!=save or ENABLED not in states(access,current_save)
                        or not current_npc or ENABLED not in states(access,current_npc)
                        or any(row["id"]=="description-field" for row in latest_snapshot)
                        or not dirty_ref or not status_ref or not presenter_status_ref
                        or props(access,current_save).get("Name")!="Save"
                        or props(access,dirty_ref).get("Name")!="UNSAVED CHANGES"
                        or props(access,status_ref).get("Name")!="GM workspace mode changed locally; Presenter output unchanged."
                        or props(access,presenter_status_ref).get("Name")!="Paused • Live held"
                        or ACTION not in call(access,current_save,A,"GetInterfaces")[0]):
                    return None
                final_actions=[call(access,current_save,ACTION,"GetName",GLib.Variant("(i)",(i,)))[0]
                               for i in range(props(access,current_save,ACTION)["NActions"])]
                if final_actions.count("click")!=1 or final_actions.index("click")!=index:
                    return None
                return current_save,index,latest_label
            def admitted_save():
                return observe_save_ui()
            save_ref,save_index,admitted_elapsed=wait(admitted_save,"fresh elapsed and exact current Save admission")
            assert call(access,save_ref,ACTION,"DoAction",GLib.Variant("(i)",(save_index,)))[0],"save-campaign"
            store("save-admission",dict(priorElapsed=prior_elapsed,admittedElapsed=admitted_elapsed,
                                        ref=list(save_ref),actionIndex=save_index,singleDispatch=True))
            wait(lambda:value("dirty-indicator")=="NATIVE RUNE","explicit save clean")
            next_view(NEW_PUBLIC,"next-after-save")
            assert OLD_PUBLIC in public_content() and NEW_PUBLIC not in public_content()
            assert same_pixels(held,player_shot("held-after-save"))

            click("resume")
            wait(lambda:NEW_PUBLIC in public_content() and OLD_PUBLIC not in public_content(),"resumed public card")
            assert not same_pixels(held,player_shot("resumed"))
            click("stop")
            wait(lambda:not window("Player preview") and enabled("play"),"stopped player")
            capture(gm_wid,"stopped")
            close(p,gm_wid)
            first = readback("readback-after-stop")
            p,gm_wid,gm,native_ref = start("reopen")
            open_campaign()
            wait(lambda:text_present(NEW_PUBLIC) and text_present(NEW_NOTE),"fresh saved NPC values")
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
    print("PASS: actual sibling GUI, held pixels, saved-only Next, resumed player, exact fresh CLI and GUI readback")


if __name__ == "__main__":
    main()
