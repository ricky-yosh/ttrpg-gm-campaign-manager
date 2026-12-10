#!/usr/bin/python3
"""Actual exact recent GM tab selection; private X11, real sibling host, no proxy.

Usage: verify-recent-gm-tabs-x11.py /path/to/campaign-native /new/evidence-dir
Only disposable synthetic packages. Tests a nonlatest same-name tab, one-draft
Cancel/Discard, held player pixels, and exact independent fresh readback.
"""
from importlib.util import spec_from_file_location, module_from_spec
from pathlib import Path
spec = spec_from_file_location("sibling_proof", Path(__file__).with_name("verify-optimized-candidate-x11.py"))
common = module_from_spec(spec)
spec.loader.exec_module(common)
from gi.repository import Gio, GLib
from presenter_mode_proof import return_gm_after_play
import argparse, hashlib, json, os, select, subprocess, tempfile, time

A, ACTION, COMPONENT, TEXT = common.A, common.ACTION, common.COMPONENT, common.TEXT
PROPERTIES, DBUS, REGISTRY = common.PROPERTIES, common.DBUS, common.REGISTRY
EDITABLE, ENABLED, FOCUSED = common.EDITABLE, common.ENABLED, common.FOCUSED
digest, connect, call, props = common.digest, common.connect, common.call, common.props
children, states, tree, wait, rpc = common.children, common.states, common.tree, common.wait, common.rpc
same_pixels = common.same_pixels
NAME = "Duplicate synthetic guide"
NOTES = ("PRIVATE exact first note", "PRIVATE exact second note", "PRIVATE current note")
PUBLIC = "A reviewed public greeting"
DRAFT = "Synthetic unaccepted draft"


def seed(host, env, package):
    with subprocess.Popen([host, "serve"], env=env, stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE, text=True) as process:
        revision = serial = 0
        def req(method, **params):
            nonlocal revision, serial
            serial += 1
            process.stdin.write(json.dumps(dict(jsonrpc="2.0", id=serial, method=method, params=params))+"\n")
            process.stdin.flush()
            assert select.select([process.stdout], [], [], 30)[0], method
            reply = json.loads(process.stdout.readline())
            assert reply["id"] == serial and "result" in reply, reply
            result = reply["result"]
            if isinstance(result, dict):
                revision = result.get("revision", revision)
            return result
        def edit(method, **params):
            return req(method, expectedRevision=revision, **params)
        cid = edit("campaign.new", name="Synthetic recent GM tabs")["campaign"]["id"]
        records = []
        for index, note in enumerate(NOTES):
            npc = edit("npc.create", name=NAME if index < 2 else "Current synthetic guide")["npc"]
            npc["presentation"]["playerDescription"] = PUBLIC if index == 0 else f"Public greeting {index}"
            npc = edit("npc.update", npcId=npc["id"], presentation=npc["presentation"],
                       notes=[{"type":"p", "children":[{"text":note}]}])["npc"]
            records.append(npc)
        edit("campaign.save", path=str(package))
        ws = req("workspace.status")
        def apply(action):
            nonlocal ws
            ws = req("workspace.apply", campaignId=cid, expectedWorkspaceRevision=ws["workspaceRevision"], action=action)
            return ws["state"]["working"]["tree"]
        tabs = []
        for npc in records:
            pane = apply(dict(kind="open", destination=dict(kind="record", recordKind="npc", recordId=npc["id"])))
            tabs.append(pane["activeTab"])
        apply(dict(kind="setPosition", tabId=tabs[0], position=dict(filter="remembered-first")))
        pane = apply(dict(kind="focus", tabId=tabs[0]))
        first = next(t for t in pane["tabs"] if t["id"] == tabs[0])
        apply(dict(kind="saveLayout"))
        baseline = req("campaign.inspect")["campaign"]
        process.stdin.close()
        assert process.wait(timeout=10) == 0
        return baseline, records, tabs, first, ws["state"]["activeLayout"]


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
    report = dict(candidate=hashes, script=digest(Path(__file__)), helper=digest(Path(common.__file__)), launches=[], scope="private X11, no host proxy; not physical display certification")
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
            baseline, records, tabs, first, layout_id = seed(host, env, package)
            store("baseline", baseline)

            def readback(label):
                opened, inspection, ws, status, live = rpc(host, env, [
                    ("campaign.open", dict(path=str(package), expectedRevision=0)),
                    ("campaign.inspect", {}), ("workspace.status", {}),
                    ("presentation.status", {}), ("presentation.live", {})])
                assert opened["campaign"] == baseline == inspection["campaign"]
                assert status["status"] == "stopped" and live is None
                root = ws["state"]["working"]["tree"]
                assert root["kind"] == "pane" and root["activeTab"] == tabs[0]
                assert next(t for t in root["tabs"] if t["id"] == tabs[0]) == first
                assert [(v["layoutId"],v["tab"]["id"]) for v in ws["state"]["recentlyClosed"]] == [(layout_id,tabs[1])]
                store(label, dict(campaign=inspection["campaign"], workspace=ws, status=status, live=live))
                return ws["state"]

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
            recent_admissions=[]
            def elapsed_seconds():
                name=value("presenter-elapsed")
                prefix="Checkpoint elapsed: "
                if name and name.startswith(prefix) and name.endswith(" s"):
                    number=name[len(prefix):-2]
                    if number.isdigit():return int(number)
                return None
            def exact_draft_snapshot():
                # Automatic recovery may briefly disable the recent controls
                # after typing. Observe actual publication of the complete
                # private draft before its first menu admission. No host proxy
                # or mutation is introduced: the exact sibling still runs
                # directly, and this is an app-owned synthetic snapshot read.
                state_dir=private/"state"/"ttrpg-gm-campaign-manager-recovery-v1"
                for path in state_dir.glob("auto-*.campaign-recovery.json"):
                    try:
                        raw=path.read_bytes();document=json.loads(raw)
                    except (OSError,ValueError):continue
                    body=document.get("data",{})
                    fields=body.get("draftFields",[])
                    label=f'Npc {{ id: "{records[2]["id"]}" }}: NPC player description'
                    if [label,DRAFT] not in fields:continue
                    if body.get("campaign",{}).get("id")!=baseline["id"]:continue
                    assert body["campaign"]==baseline
                    assert body["capturedRevision"]>0 and document["integritySha256"]
                    ws=body["workspace"];working=ws["working"];pane=working["tree"]
                    assert ws["activeLayout"]==layout_id and working["focusedPane"]==2
                    assert pane["kind"]=="pane" and pane["id"]==2 and pane["activeTab"]==tabs[2]
                    assert len(pane["tabs"])==1 and pane["tabs"][0]["destination"]==dict(kind="record",recordKind="npc",recordId=records[2]["id"])
                    recent=ws["recentlyClosed"]
                    assert len(recent)==2 and {(v["layoutId"],v["tab"]["id"],v["tab"]["destination"]["recordId"]) for v in recent}=={(layout_id,tabs[i],records[i]["id"]) for i in (0,1)}
                    return dict(path=str(path),sha256=hashlib.sha256(raw).hexdigest(),
                                capturedRevision=body["capturedRevision"],integritySha256=document["integritySha256"],
                                draftFields=fields,workspace=ws)
                return None
            def click_recent_control(key,label):
                # Original no-proxy scope retained. An elapsed-only checkpoint
                # is autonomously adopted by the native state; its changed
                # exact rendered elapsed label is a positive witness. Wait
                # for a *new* label and use only the short post-adoption
                # cadence window, not a fixed sleep or a replayed click.
                def geometry(ref):
                    return tuple(call(access,ref,COMPONENT,"GetExtents",GLib.Variant("(u)",(0,)))[0])
                def contains(bounds,window_bounds):
                    x,y,w,h=bounds;gx,gy,gw,gh=window_bounds
                    return w>8 and h>8 and gx<=x and gy<=y and x+w<=gx+gw and y+h<=gy+gh
                def exact_hit(point,ref):
                    hit=call(access,gm,COMPONENT,"GetAccessibleAtPoint",GLib.Variant("(iiu)",(*point,0)))[0]
                    if not isinstance(hit,(tuple,list)) or len(hit)!=2 or not all(hit):return None
                    current=tuple(hit)
                    for _ in range(40):
                        if current==ref:return tuple(hit)
                        parent=props(access,current).get("Parent")
                        if not isinstance(parent,(tuple,list)) or len(parent)!=2 or not all(parent):return None
                        current=tuple(parent)
                    return None
                dirty=key in (first_key,second_key) or label=="Recently closed (2)"
                # This journey only selects the older first row; after its
                # successful discard/reopen, the sole remaining list is clean.
                focused=tabs[2] if dirty else tabs[0]
                expected_name="Current synthetic guide" if dirty else NAME
                expected_revision=3 if dirty else 4
                expected_menu=label if key=="workspace-recent-menu" else "Hide recently closed"
                expected_count=2 if dirty else 1
                assert key=="workspace-recent-menu" or key==first_key
                if key!= "workspace-recent-menu":
                    assert label==f"Reopen {NAME} · NPC · Default · tab {tabs[0]}"
                if dirty:
                    draft_snapshot=wait(exact_draft_snapshot,"complete automatic draft snapshot before recent menu",45)
                else:draft_snapshot=None
                xdo("windowactivate","--sync",gm_wid)
                floor=wait(lambda:(v if (v:=elapsed_seconds()) is not None else None),"current accepted elapsed label")
                deadline=time.monotonic()+50
                witness=dict(key=key,label=label,scope=dict(campaignId=baseline["id"],layoutId=layout_id,
                    paneId=2,tabId=focused,expectedWorkspaceRevision=expected_revision,
                    recentCount=expected_count,localDraft=DRAFT if dirty else None),
                    draftSnapshot=draft_snapshot,attempts=[],dispatched=False)
                recent_admissions.append(witness)
                def persist():store("recent-admission",recent_admissions)
                persist()
                for _ in range(4):
                    remaining=deadline-time.monotonic()
                    if remaining<=0:break
                    fresh=wait(lambda:(v if (v:=elapsed_seconds()) is not None and v>floor else None),
                               "fresh adopted elapsed checkpoint before "+key,min(12,remaining))
                    observed=time.monotonic();floor=fresh
                    caption=f"Checkpoint elapsed: {fresh} s"
                    attempt=dict(elapsed=fresh,observedAtMonotonic=observed,readyObservations=[],
                                 admitted=False)
                    witness["attempts"].append(attempt);persist()
                    limit=min(deadline,observed+2.5)
                    previous=None;moved=None
                    while time.monotonic()<limit:
                        try:
                            current=rows(True); by={}
                            for row in current:
                                if row["id"]:
                                    assert row["id"] not in by,row["id"]
                                    by[row["id"]]=row
                            required={key,"workspace-recent-menu","workspace-status","presenter-elapsed","presenter-status",
                                      "shell-mode-gm","dirty-indicator","draft-status",f"t-tab-{focused}","pane-2-focus-state"}
                            if not required<=by.keys():
                                previous=None;continue
                            if by["presenter-elapsed"]["name"]!=caption:break
                            if (by["presenter-status"]["name"]!="Paused • Live held"
                                or 20 not in by["shell-mode-gm"]["states"]
                                or by["pane-2-focus-state"]["name"]!="Focused pane"
                                or by[f"t-tab-{focused}"]["name"]!=expected_name
                                or 23 not in by[f"t-tab-{focused}"]["states"]
                                or sum(r["id"].startswith("t-tab-") and 23 in r["states"] for r in current)!=1
                                or by["workspace-status"]["name"]!=f"Workspace checkpointed · unsaved named layout · revision {expected_revision}"
                                or by["workspace-recent-menu"]["name"]!=expected_menu
                                or by["dirty-indicator"]["name"]!=("UNSAVED CHANGES" if dirty else "NATIVE RUNE")
                                or "draft-navigation-confirmation" in by
                                or "workspace-confirmation" in by):
                                previous=None;continue
                            if dirty:
                                d=by.get("description-field")
                                if (not d or d.get("text")!=DRAFT or EDITABLE not in d["states"]
                                    or by["draft-status"]["name"]!="Uncommitted draft — does not change the player window"):
                                    previous=None;continue
                            else:
                                if ("description-field" in by or "npc-edit" not in by
                                    or by["draft-status"]["name"]!="Read-only NPC dossier"
                                    or not any(r["name"]==NOTES[0] for r in current)
                                    or any(r["name"]==NOTES[1] for r in current)):
                                    previous=None;continue
                            expected_keys={second_key} if not dirty else {first_key,second_key}
                            observed_keys={k for k in by if k.startswith("workspace-recent-") and k not in
                                           ("workspace-recent-menu","workspace-recent-list")}
                            if (expected_menu=="Hide recently closed" and observed_keys!=expected_keys
                                or expected_menu!="Hide recently closed" and observed_keys):
                                previous=None;continue
                            r=by[key];ref=tuple(r["ref"])
                            if (r["name"]!=label or ENABLED not in r["states"]
                                or ACTION not in r["interfaces"] or call(access,ref,A,"GetRole")[0]!=43
                                or int(xdo("getwindowfocus"),0)!=int(gm_wid,0)):
                                previous=None;continue
                            actions=[call(access,ref,ACTION,"GetName",GLib.Variant("(i)",(i,)))[0]
                                for i in range(props(access,ref,ACTION)["NActions"])]
                            if actions!=["click"]:
                                previous=None;continue
                            bounds=geometry(ref);gm_bounds=geometry(gm)
                            if not contains(bounds,gm_bounds):
                                previous=None;continue
                            x,y,w,h=bounds;point=(x+w//2,y+h//2)
                            if not (x+4<=point[0]<x+w-4 and y+4<=point[1]<y+h-4):
                                previous=None;continue
                            hit=exact_hit(point,ref)
                            if hit is None:
                                previous=None;continue
                            if moved!=point:
                                xdo("mousemove","--sync",*point);moved=point;previous=None;continue
                            # Re-read the same fresh target and actual elapsed
                            # label after traversal and hit test. Residual races
                            # are not recovered by replaying a semantic action.
                            st=states(access,ref)
                            if (props(access,ref).get("Name")!=label or st!=r["states"]
                                or geometry(ref)!=bounds or elapsed_seconds()!=fresh
                                or int(xdo("getwindowfocus"),0)!=int(gm_wid,0)
                                or time.monotonic()>=limit):
                                previous=None;continue
                            signature=(ref,tuple(st),bounds,gm_bounds,point,hit,
                                tuple(by[f"t-tab-{focused}"]["ref"]),by["workspace-status"]["name"],caption)
                            observation=dict(ref=list(ref),states=st,bounds=bounds,windowBounds=gm_bounds,
                                point=point,hit=list(hit),workspace=by["workspace-status"],selectedTab=by[f"t-tab-{focused}"],
                                elapsedRow=by["presenter-elapsed"],menu=by["workspace-recent-menu"],ageSeconds=time.monotonic()-observed)
                            attempt["readyObservations"].append(observation)
                            if signature!=previous:
                                previous=signature;time.sleep(.08);continue
                            if time.monotonic()>=limit:break
                            attempt["admitted"]=True
                            witness["dispatched"]=True;persist()
                            xdo("click",1)
                            return
                        except (GLib.Error,IndexError,KeyError,OSError):
                            previous=None
                        time.sleep(.05)
                    persist()
                raise AssertionError(("no sufficiently fresh exact recent action window; no dispatch",key,label))
            def click_recent_menu(label):
                click_recent_control("workspace-recent-menu",label)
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

            def open_first():
                click("open-campaign")
                wait(lambda:read_mode() and text_present(NOTES[0]), "exact first duplicate NPC")
                assert not text_present(NOTES[1])

            p,gm_wid,gm,native_ref = start("initial")
            open_first()
            click("stage-npc")
            click("play")
            player = wait(lambda:window("Player preview"),"actual player window")
            player_ref = wait(lambda:native_ref("Player preview"),"player AT-SPI window")
            xdo("windowmove",player,2000,30)
            xdo("windowactivate","--sync",gm_wid)
            return_gm_after_play(access,gm)
            wait(lambda:PUBLIC in public_content() and NAME in public_content(),"initial public card")
            click("pause")
            wait(lambda:enabled("resume") and not enabled("pause"),"paused control state")
            xdo("mousemove",20,20)
            time.sleep(.3)
            held = player_shot("held-before")

            click(f"close-tab-{tabs[0]}")
            wait(lambda:read_mode() and text_present(NOTES[1]) and not text_present(NOTES[0]), "exact second duplicate NPC")
            click(f"close-tab-{tabs[1]}")
            wait(lambda:read_mode() and text_present(NOTES[2]), "exact remaining NPC")
            click("npc-edit")
            replace("description-field",DRAFT)
            first_key = f"workspace-recent-{layout_id}-{tabs[0]}"
            second_key = f"workspace-recent-{layout_id}-{tabs[1]}"

            def open_recent():
                click_recent_menu("Recently closed (2)")
                wait(lambda:value("workspace-recent-menu")=="Hide recently closed" and enabled(first_key) and enabled(second_key), "both exact recent tabs")
                for key,tab in ((first_key,tabs[0]),(second_key,tabs[1])):
                    assert value(key)==f"Reopen {NAME} · NPC · Default · tab {tab}", value(key)
                assert value(first_key) != value(second_key)

            open_recent()
            store("recent-tree",rows(True))
            capture(gm_wid,"recent-list")
            click_recent_control(first_key,value(first_key))
            wait(lambda:enabled("draft-nav-cancel"),"one-draft navigation prompt")
            click("draft-nav-cancel")
            wait(lambda:enabled("description-field") and call(access,keyed("description-field"),TEXT,"GetText",GLib.Variant("(ii)",(0,-1)))[0]==DRAFT, "cancel retains unapplied input")
            wait(lambda:not keyed("draft-navigation-confirmation")
                 and value("status")=="Navigation canceled; working draft retained."
                 and value("workspace-recent-menu")=="Recently closed (2)",
                 "completed Cancel and restored closed-menu control")
            assert not text_present(NOTES[0])

            open_recent()
            click_recent_control(first_key,value(first_key))
            wait(lambda:enabled("draft-nav-discard"),"same exact recent navigation prompt")
            click("draft-nav-discard")
            wait(lambda:read_mode() and text_present(NOTES[0]) and not text_present(NOTES[1]), "selected older exact NPC after discard")
            assert value("dirty-indicator")=="NATIVE RUNE"
            capture(gm_wid,"older-exact-reopened")
            click_recent_menu("Recently closed (1)")
            wait(lambda:enabled(second_key),"newest exact target remains closed")
            assert not keyed(first_key)
            click_recent_menu("Hide recently closed")
            wait(lambda:not keyed("workspace-recent-list"),"closed recent list")
            assert PUBLIC in public_content()
            assert same_pixels(held,player_shot("held-after-reopen"))
            click("stop")
            wait(lambda:not window("Player preview") and enabled("play"),"stopped player")
            close(p,gm_wid)
            first_state = readback("readback-after-stop")
            p,gm_wid,gm,native_ref = start("reopen")
            open_first()
            assert not window("Player preview")
            capture(gm_wid,"fresh-reopened")
            close(p,gm_wid)
            assert readback("readback-after-reopen")==first_state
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
    print("PASS: actual exact nonlatest recent GM tab, one-draft Cancel/Discard, held pixels, exact fresh readback")


if __name__ == "__main__":
    main()
