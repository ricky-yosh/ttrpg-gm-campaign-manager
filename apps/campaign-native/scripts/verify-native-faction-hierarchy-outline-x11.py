#!/usr/bin/python3
"""Actual private-X11 acceptance for the GM-only read-only faction hierarchy outline.

Pass a new evidence directory; use the exact candidate host/native sibling pair.
"""
import hashlib, json, os, select, subprocess, sys, tempfile, time
from pathlib import Path

# CAMPAIGN_HOST points back to this file. The native host subprocess enters this
# pass-through proxy mode, preserving all request/ack IDs and exact destinations.
def proxy():
    real=Path(os.environ["CAMPAIGN_SUBFACTION_REAL_HOST"])
    wire=Path(os.environ["CAMPAIGN_SUBFACTION_WIRE"])
    p=subprocess.Popen([str(real),"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
    try:
        with wire.open("a",buffering=1) as log:
            for line in sys.stdin:
                q=json.loads(line); method=q.get("method","")
                log.write(json.dumps({"phase":"sent","request":q},sort_keys=True)+"\n")
                p.stdin.write(line);p.stdin.flush()
                assert select.select([p.stdout],[],[],20)[0],(method,q)
                reply=p.stdout.readline();assert reply,(method,q)
                r=json.loads(reply)
                assert r.get("jsonrpc")=="2.0" and r.get("id")==q.get("id"),(q,r)
                log.write(json.dumps({"phase":"ack","response":r},sort_keys=True)+"\n")
                sys.stdout.write(reply);sys.stdout.flush()
    finally:
        p.stdin.close()
        try:p.wait(timeout=4)
        except subprocess.TimeoutExpired:p.terminate();p.wait(timeout=4)

# The GUI's host subprocess re-enters this script in proxy mode with a sanitized
# environment and arbitrary working directory. Keep this dispatch before any
# GI, Pillow, helper-module or repository-relative imports.
if os.environ.get("CAMPAIGN_SUBFACTION_PROXY"):
    proxy()
    raise SystemExit(0)

from gi.repository import GLib
from PIL import Image
from importlib.util import spec_from_file_location, module_from_spec

REPO=Path(os.environ.get("CAMPAIGN_REPO",Path(__file__).resolve().parents[3])).resolve()
assert len(sys.argv) in (2,3),"Pass a fresh evidence directory, optionally preceded by exact sibling campaign-native"
if len(sys.argv)==3:
    NATIVE_INPUT=Path(sys.argv[1]).absolute()
    HOST_INPUT=NATIVE_INPUT.with_name("campaign")
    if os.environ.get("CAMPAIGN_HOST"):
        assert Path(os.environ["CAMPAIGN_HOST"]).resolve()==HOST_INPUT.resolve()
else:
    HOST_INPUT=Path(os.environ.get("CAMPAIGN_HOST_BIN",os.environ.get("CAMPAIGN_HOST",REPO/"target/debug/campaign"))).absolute()
    NATIVE_INPUT=Path(os.environ.get("CAMPAIGN_NATIVE_BIN",REPO/"apps/campaign-native/target/debug/campaign-native")).absolute()
assert not HOST_INPUT.is_symlink() and not NATIVE_INPUT.is_symlink(),"Pass exact candidate executable files, not symlinks"
HOST=HOST_INPUT.resolve()
NATIVE=NATIVE_INPUT.resolve()
assert HOST.is_file() and NATIVE.is_file() and NATIVE.name=="campaign-native" and HOST==NATIVE.with_name("campaign"),(HOST,NATIVE)
helper_env=os.environ.get("CAMPAIGN_X11_HELPER",str(Path(__file__).resolve().with_name("verify-optimized-candidate-x11.py")))
assert Path(helper_env).is_absolute(),"CAMPAIGN_X11_HELPER must be an absolute path in the verifier environment"
HELPER=Path(helper_env).resolve()
assert HELPER.is_file(),HELPER
sys.path.insert(0,str(HELPER.parent))
spec=spec_from_file_location("subfaction_x11_common",HELPER); common=module_from_spec(spec); spec.loader.exec_module(common)
A,ACTION,COMPONENT,TEXT=common.A,common.ACTION,common.COMPONENT,common.TEXT
EDITABLE_TEXT="org.a11y.atspi.EditableText"
TEXT_ROLE=79
PROPERTIES,DBUS,REGISTRY=common.PROPERTIES,common.DBUS,common.REGISTRY
EDITABLE,ENABLED,FOCUSED=common.EDITABLE,common.ENABLED,common.FOCUSED
SELECTED=23  # org.a11y.atspi.StateType.Selected
XDOTOOL=Path(os.environ.get("CAMPAIGN_XDOTOOL","/usr/bin/xdotool")).resolve()
assert XDOTOOL.is_absolute() and XDOTOOL.is_file(),XDOTOOL

def seed(package):
    p=subprocess.Popen([str(HOST),"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
    serial=rev=0
    def call(method,**params):
        nonlocal serial,rev
        serial+=1;p.stdin.write(json.dumps({"jsonrpc":"2.0","id":serial,"method":method,"params":params})+"\n");p.stdin.flush()
        assert select.select([p.stdout],[],[],20)[0],("seed host timeout",method,params)
        line=p.stdout.readline();assert line,("seed host closed stdout",method,params)
        reply=json.loads(line);assert reply.get("jsonrpc")=="2.0" and reply.get("id")==serial,(serial,reply)
        assert "result" in reply and "error" not in reply,reply
        result=reply["result"]
        if isinstance(result,dict):rev=result.get("revision",rev)
        return result
    def edit(method,**params):return call(method,expectedRevision=rev,**params)
    campaign=edit("campaign.new",name="Synthetic canonical faction hierarchy outline")["campaign"]
    guide=edit("npc.create",name="Held guide")["npc"]
    guide["presentation"]["playerDescription"]="A public description held during GM navigation."
    edit("npc.update",npcId=guide["id"],presentation=guide["presentation"])
    root=edit("faction.create",name="Root organization")["faction"]
    children=[]
    for i in range(27):
        name="PRIVATE_TWIN_UNIT" if i in (0,1) else f"PRIVATE_UNIT_{i:02d}"
        children.append(edit("faction.create",name=name)["faction"])
    grand=edit("faction.create",name="PRIVATE_GRANDCHILD_CANARY")["faction"]
    ally=edit("faction.create",name="PRIVATE_ALLY_ONLY_CANARY")["faction"]
    for i,child in enumerate(children):
        edit("faction.structure.set",factionId=child["id"],structure={"parentId":root["id"],"allies":[],"rivals":[]})
    edit("faction.structure.set",factionId=grand["id"],structure={"parentId":children[0]["id"],"allies":[],"rivals":[]})
    edit("faction.structure.set",factionId=root["id"],structure={"parentId":None,"allies":[{"targetId":ally["id"],"label":"PRIVATE_ALLY_EDGE_CANARY"}],"rivals":[]})
    edit("record.archive",target={"kind":"faction","id":children[26]["id"]})
    edit("campaign.save",path=str(package))
    baseline=call("campaign.inspect")["campaign"]
    p.stdin.close();assert p.wait()==0
    return {"campaign":str(package),"campaignId":campaign["id"],"npcId":guide["id"],"rootId":root["id"],"children":[c["id"] for c in children],"childNames":{c["id"]:c["name"] for c in children},"grandchildId":grand["id"],"grandchildName":grand["name"],"allyOnlyId":ally["id"],"archivedChildId":children[26]["id"],"sameNameIds":[children[0]["id"],children[1]["id"]],"baselineCampaign":baseline}


def prepare_root_focused(package,fixture,env):
    """Seed only local workspace focus and a public NPC Presenter stage."""
    p=subprocess.Popen([str(HOST),"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True,env=env)
    serial=0
    def call(method,**params):
        nonlocal serial
        serial+=1
        request={"jsonrpc":"2.0","id":serial,"method":method,"params":params}
        p.stdin.write(json.dumps(request)+"\n");p.stdin.flush()
        assert select.select([p.stdout],[],[],20)[0],("root seed host timeout",method)
        reply=json.loads(p.stdout.readline())
        assert reply.get("jsonrpc")=="2.0" and reply.get("id")==serial and "result" in reply and "error" not in reply,(request,reply)
        return {"request":request,"response":reply["result"]}
    try:
        opened=call("campaign.open",path=str(package),expectedRevision=0)
        assert opened["response"].get("path")==str(package)
        assert opened["response"].get("campaign",{}).get("id")==fixture["campaignId"]
        before=call("workspace.status")
        state=before["response"]
        assert state.get("campaignId")==fixture["campaignId"]
        action={"kind":"open","destination":{"kind":"record","recordKind":"faction","recordId":fixture["rootId"]},"paneId":None}
        workspace=call("workspace.apply",campaignId=fixture["campaignId"],expectedWorkspaceRevision=state["workspaceRevision"],action=action)
        result=workspace["response"]
        assert result.get("campaignId")==fixture["campaignId"]
        assert result.get("workspaceRevision")==state["workspaceRevision"]+1
        working=result["state"]["working"];focused=working["focusedPane"]
        def find_pane(node):
            if node["kind"]=="pane":return node if node["id"]==focused else None
            return find_pane(node["first"]) or find_pane(node["second"])
        pane=find_pane(working["tree"]);assert pane
        active=pane.get("activeTab");tabs=[t for t in pane["tabs"] if t["id"]==active]
        assert len(tabs)==1 and tabs[0]["destination"]=={"kind":"record","recordKind":"faction","recordId":fixture["rootId"]}
        presenter_before=call("presentation.status")["response"]
        assert presenter_before.get("campaignId")==fixture["campaignId"] and presenter_before.get("status")=="stopped"
        stage=call("presentation.stage",campaignId=fixture["campaignId"],
                   expectedPresentationRevision=presenter_before["presentationRevision"],
                   selection={"kind":"npc","npcId":fixture["npcId"]})
        staged=stage["response"]
        assert staged.get("status")=="stopped" and staged.get("nextSelection")=={"kind":"npc","npcId":fixture["npcId"]}
        assert staged.get("presentationRevision")==presenter_before["presentationRevision"]+1
        inspect=call("campaign.inspect")["response"]
        assert inspect.get("campaign")==fixture["baselineCampaign"] and inspect.get("dirty") is False
        return {"campaignOpen":opened,"workspaceStatusBefore":before,"workspaceRootOpen":workspace,
                "focusedWorkspace":{"focusedPane":focused,"activeTabId":active,"destination":tabs[0]["destination"]},
                "presentationStatusBefore":presenter_before,"publicNpcStage":stage,
                "campaignInspectAfterSetup":inspect}
    finally:
        p.stdin.close();assert p.wait(timeout=20)==0


def main():
    out=Path(sys.argv[-1]).resolve()
    if out.exists():assert out.is_dir() and not any(out.iterdir()),f"output directory must be fresh and empty: {out}"
    else:out.mkdir(parents=True)
    package=out/"synthetic.campaign"; fixture=seed(package);(out/"fixture.json").write_text(json.dumps(fixture,indent=2))
    report={"scope":"seeded-root private X11; exact sibling GUI and pass-through host wire; synthetic campaign; root hierarchy and direct-child pages only",
        "fixture":fixture,"initialSourcePatchSha256":"f70ee583381aedcee3cbe78574ad68b6f3a2c4564f7f629f82371539ce94b172",
        "verifierSha256":hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
        "helperSha256":hashlib.sha256(HELPER.read_bytes()).hexdigest(),
        "presenterHelperSha256":hashlib.sha256((HELPER.parent/"presenter_mode_proof.py").read_bytes()).hexdigest(),
        "candidate":{str(HOST):hashlib.sha256(HOST.read_bytes()).hexdigest(),str(NATIVE):hashlib.sha256(NATIVE.read_bytes()).hexdigest()},"passed":False}
    proc=[];logs=[];env=dict(os.environ)
    for key in ("DISPLAY","WAYLAND_DISPLAY","WAYLAND_SOCKET","XAUTHORITY","AT_SPI_BUS_ADDRESS","DBUS_SESSION_BUS_ADDRESS","DBUS_STARTER_ADDRESS","DBUS_STARTER_BUS_TYPE","CAMPAIGN_DEVELOPMENT_FIXTURE_PATH"):env.pop(key,None)
    with tempfile.TemporaryDirectory(prefix="native-subfaction-private-") as tmp:
        private=Path(tmp)
        for key in ("runtime","cache","config","data","home","state"):(private/key).mkdir(mode=0o700)
        env.update(XDG_RUNTIME_DIR=str(private/"runtime"),XDG_CACHE_HOME=str(private/"cache"),XDG_CONFIG_HOME=str(private/"config"),XDG_DATA_HOME=str(private/"data"),HOME=str(private/"home"),XDG_STATE_HOME=str(private/"state"),GSETTINGS_BACKEND="memory",NO_AT_BRIDGE="0")
        setup_receipt=prepare_root_focused(package,fixture,env)
        (out/"prelaunch-root-seed-receipt.json").write_text(json.dumps(setup_receipt,indent=2))
        report["prelaunchRootSeed"]={"workspaceOpen":setup_receipt["workspaceRootOpen"],
            "focusedWorkspace":setup_receipt["focusedWorkspace"],"publicNpcStage":setup_receipt["publicNpcStage"],
            "campaignUnchanged":setup_receipt["campaignInspectAfterSetup"]["campaign"]==fixture["baselineCampaign"]}
        def log(name):f=(out/name).open("w");logs.append(f);return f
        def launch(argv,**kw):p=subprocess.Popen([str(x) for x in argv],env=env,**kw);proc.append(p);return p
        def shell(*args,required=True):return subprocess.run([str(x) for x in args],env=env,text=True,capture_output=True,check=required,timeout=25).stdout.strip()
        def xdo(*args,required=True):return shell(XDOTOOL,*args,required=required)
        def focused_window():
            raw=xdo("getwindowfocus").strip()
            try:return int(raw,0)
            except ValueError:return int(raw,10)
        def firstline(p):assert select.select([p.stdout],[],[],15)[0],p.args;return p.stdout.readline().strip()
        def window(title):
            found=xdo("search","--onlyvisible","--name",f"^{title}$",required=False).splitlines();assert len(found)<=1,(title,found);return found[0] if found else None
        def capture(wid,name):shell("import","-window",wid,out/(name+".png"))
        try:
            xv=launch([os.environ.get("CAMPAIGN_XVFB","Xvfb"),"-displayfd","1","-screen","0","3200x2400x24","-nolisten","tcp","-ac"],stdout=subprocess.PIPE,stderr=log("xvfb.log"),text=True)
            display=firstline(xv);assert display.isdigit();env["DISPLAY"]=":"+display
            db=launch(["dbus-daemon","--session","--nofork","--print-address=1"],stdout=subprocess.PIPE,stderr=log("dbus.log"),text=True);env["DBUS_SESSION_BUS_ADDRESS"]=firstline(db)
            session=common.connect(env["DBUS_SESSION_BUS_ADDRESS"]);busref=("org.a11y.Bus","/org/a11y/bus")
            common.call(session,busref,PROPERTIES,"Set",GLib.Variant("(ssv)",("org.a11y.Status","IsEnabled",GLib.Variant("b",True))))
            env["AT_SPI_BUS_ADDRESS"]=common.call(session,busref,"org.a11y.Bus","GetAddress")[0]
            access=common.connect(env["AT_SPI_BUS_ADDRESS"]);common.children(access,REGISTRY)
            launch([os.environ.get("CAMPAIGN_X11_WM","xfwm4"),"--compositor=off","--replace"],stdout=log("wm.log"),stderr=subprocess.STDOUT)
            common.wait(lambda:"# 0x" in shell("xprop","-root","_NET_SUPPORTING_WM_CHECK",required=False),"private window manager")
            wire_path=out/"wire.jsonl";env.update(CAMPAIGN_HOST=str(Path(__file__).resolve()),CAMPAIGN_SUBFACTION_REAL_HOST=str(HOST),CAMPAIGN_SUBFACTION_WIRE=str(wire_path),CAMPAIGN_SUBFACTION_PROXY="1")
            native=launch([NATIVE,str(package)],stdout=log("native.log"),stderr=subprocess.STDOUT)
            assert os.path.samefile(f"/proc/{native.pid}/exe",NATIVE),"The GUI process must be the exact candidate executable"
            gm_wid=common.wait(lambda:window("Campaign Manager"),"GM window")
            xdo("windowsize",gm_wid,2300,2250);xdo("windowmove",gm_wid,10,10);xdo("windowactivate","--sync",gm_wid)
            def native_app_ref():
                matches=[]
                for ref in common.children(access,REGISTRY):
                    if common.call(access,("org.freedesktop.DBus","/org/freedesktop/DBus"),DBUS,"GetConnectionUnixProcessID",GLib.Variant("(s)",(ref[0],)))[0]==native.pid:
                        matches.append(ref)
                assert len(matches)<=1,matches
                return matches[0] if matches else None
            appref=common.wait(native_app_ref,"native accessibility process")
            def child_refs(ref):return common.children(access,ref)
            gmref=common.wait(lambda:next((r for r in child_refs(appref) if common.props(access,r).get("Name")=="Campaign Manager"),None),"GM AT-SPI window")
            # Full tree reads can race AT-SPI remounts at a mode transition.
            # Retry only read-only full traversals for a short bounded window;
            # no user action is dispatched or repeated here, and partial trees
            # are never returned or used as witnesses.
            tree_read_events=[]
            def refresh_accessible_ref(window_name):
                nonlocal appref,gmref,playerref
                fresh_app=native_app_ref()
                if fresh_app is not None:appref=fresh_app
                matches=[r for r in child_refs(appref) if common.props(access,r).get("Name")==window_name]
                assert len(matches)<=1,(window_name,matches)
                if not matches:return None
                if window_name=="Campaign Manager":gmref=matches[0]
                elif window_name=="Player preview":playerref=matches[0]
                return matches[0]
            def complete_tree(window_name):
                deadline=time.monotonic()+12
                last_error=None
                screenshot_taken=False
                for attempt in range(1,9):
                    try:
                        ref=refresh_accessible_ref(window_name)
                        if ref is None:
                            last_error=RuntimeError(window_name+" AT-SPI root not currently registered")
                            tree_read_events.append({"window":window_name,"attempt":attempt,"error":str(last_error),"time":time.time()})
                        else:
                            result=common.tree(access,ref,True)
                            assert result and result[0]["ref"]==list(ref) and result[0]["name"]==window_name,(window_name,ref,result[:1])
                            return result
                    except GLib.Error as exc:
                        last_error=exc
                        event={"window":window_name,"attempt":attempt,"error":str(exc),"time":time.time()}
                        tree_read_events.append(event)
                        if not screenshot_taken:
                            screenshot_taken=True
                            try:
                                wid=window(window_name)
                                if wid:
                                    shot=out/f"tree-retry-{('gm' if window_name=='Campaign Manager' else 'player')}.png"
                                    subprocess.run(["import","-window",wid,str(shot)],env=env,text=True,capture_output=True,check=True,timeout=3)
                                    event["screenshot"]=shot.name
                            except Exception as capture_error:
                                event["screenshotError"]=repr(capture_error)
                    if attempt<8 and time.monotonic()<deadline:time.sleep(.15)
                    else:break
                raise AssertionError(f"Could not read a complete current {window_name} AT-SPI tree after bounded retries: {last_error!r}") from last_error
            def rows():return complete_tree("Campaign Manager")
            def keyed(key):
                found=[tuple(r["ref"]) for r in rows() if r["id"]==key];assert len(found)<=1,(key,found);return found[0] if found else None
            screen=(0,0,3200,2400)
            viewport_log=[]
            def extents(ref):
                value=common.call(access,ref,COMPONENT,"GetExtents",GLib.Variant("(u)",(0,)))
                # D-Bus returns one output whose payload is the (x,y,w,h) struct.
                assert isinstance(value,tuple) and len(value)==1,(ref,value)
                bounds=value[0]
                assert isinstance(bounds,(tuple,list)) and len(bounds)==4,(ref,value)
                return tuple(int(v) for v in bounds)
            def rect_intersection(a,b):
                x=max(a[0],b[0]);y=max(a[1],b[1]);right=min(a[0]+a[2],b[0]+b[2]);bottom=min(a[1]+a[3],b[1]+b[3])
                return (x,y,max(0,right-x),max(0,bottom-y))
            def window_viewport():
                return rect_intersection(extents(gmref),screen)
            def hit_is_inside(hit,target):
                current=tuple(hit)
                for _ in range(24):
                    if current==tuple(target):return True
                    parent=common.props(access,current).get("Parent")
                    if not isinstance(parent,(tuple,list)) or len(parent)!=2 or not parent[0] or not parent[1]:return False
                    current=tuple(parent)
                return False
            def control_visible(ref):
                bounds=extents(ref);view=window_viewport()
                if bounds[2]<=0 or bounds[3]<=0 or rect_intersection(bounds,view)[2]<=0 or rect_intersection(bounds,view)[3]<=0:return False
                cx=bounds[0]+bounds[2]//2;cy=bounds[1]+bounds[3]//2
                if not (view[0]<=cx<view[0]+view[2] and view[1]<=cy<view[1]+view[3]):return False
                try:
                    # Hit-test from the live top-level window; asking the target
                    # itself can return a descendant or unrelated proxy object.
                    hit=common.call(access,gmref,COMPONENT,"GetAccessibleAtPoint",GLib.Variant("(iiu)",(cx,cy,0)))
                except Exception:return False
                if not isinstance(hit,tuple) or len(hit)!=1:return False
                target=hit[0]
                return bool(isinstance(target,(tuple,list)) and len(target)==2 and target[0] and target[1] and hit_is_inside(target,ref))
            def ensure_visible(key):
                # Re-read the complete accessibility tree after every physical
                # scroll. Scroll coordinates are constrained to the live window
                # viewport; no offscreen AT-SPI DoAction shortcuts are used.
                for attempt in range(24):
                    ref=keyed(key)
                    if ref:
                        if ENABLED not in common.states(access,ref):return None
                        if control_visible(ref):return ref
                    view=window_viewport();assert view[2]>80 and view[3]>80,(key,view)
                    x=view[0]+max(40,min(view[2]-40,view[2]*3//4));y=view[1]+max(40,min(view[3]-40,view[3]*3//4))
                    assert view[0]<=x<view[0]+view[2] and view[1]<=y<view[1]+view[3],(view,x,y)
                    target_bounds=extents(ref) if ref else view
                    direction="5" if target_bounds[1]+target_bounds[3]>view[1]+view[3] else "4"
                    if target_bounds[0]+target_bounds[2]>view[0]+view[2]:direction="7"
                    elif target_bounds[0]<view[0]:direction="6"
                    viewport_log.append({"kind":"physical-scroll","key":key,"viewport":view,"target":target_bounds,"point":[x,y],"button":direction})
                    xdo("mousemove",x,y);xdo("click",direction)
                raise AssertionError("Control never entered actual visible viewport: "+key)
            def physical_click_ref(ref,key):
                assert control_visible(ref),(key,extents(ref),window_viewport())
                bounds=extents(ref);view=window_viewport();point=[bounds[0]+bounds[2]//2,bounds[1]+bounds[3]//2]
                assert view[0]<=point[0]<view[0]+view[2] and view[1]<=point[1]<view[1]+view[3]
                viewport_log.append({"kind":"physical-click","key":key,"viewport":view,"control":bounds,"point":point})
                xdo("mousemove",*point);xdo("click","1")
            def enabled(key):
                ref=keyed(key);return bool(ref and ENABLED in common.states(access,ref))
            def visible_named(name):
                return [tuple(r["ref"]) for r in rows() if r["name"]==name and r["id"].startswith("t-tab-")]
            def text(key):
                ref=keyed(key);return common.props(access,ref).get("Name","") if ref else ""
            def wire():return [json.loads(line) for line in wire_path.read_text().splitlines() if line.strip()] if wire_path.exists() else []
            def sent(method):return [x for x in wire() if x["phase"]=="sent" and x["request"].get("method")==method]
            def ack(method):return [x for x in wire() if x["phase"]=="ack" and x["response"].get("result") is not None and x["response"].get("error") is None and x["response"].get("id") is not None and x["response"].get("jsonrpc")=="2.0" and method==next((q["request"]["method"] for q in wire() if q["phase"]=="sent" and q["request"].get("id")==x["response"].get("id")),None)]
            def settle_directory_scroll():
                # Faction-directory scroll positions are checkpointed after a
                # short debounce. Wait for a stable workspace.apply count before
                # attributing any later request to a pager click.
                prior=None;stable=0;deadline=time.monotonic()+6
                while time.monotonic()<deadline:
                    count=len(sent("workspace.apply"))
                    if count==prior:stable+=1
                    else:stable=0
                    if stable>=2:return count
                    prior=count;time.sleep(.35)
                raise AssertionError("directory scroll checkpoint stream did not settle")
            def stable_enabled_control(key):
                # A heartbeat can remount/disable the exact pager between
                # the tree snapshot and a direct state read. Retry only the
                # passive, paired readiness observation; dispatch no action
                # until two exact enabled/visible/closed-wire observations.
                previous=None
                names={"faction-subfactions-next":"Next sub-factions",
                       "faction-subfactions-prev":"Previous sub-factions"}
                def observe():
                    nonlocal previous
                    try:
                        matches=[r for r in rows() if r["id"]==key]
                        if len(matches)!=1:
                            previous=None;return None
                        row=matches[0];ref=tuple(row["ref"])
                        if (row["name"]!=names[key] or ENABLED not in row["states"]
                                or ENABLED not in common.states(access,ref)
                                or ACTION not in row["interfaces"]):
                            previous=None;return None
                        count=common.props(access,ref,ACTION)["NActions"]
                        actions=tuple(common.call(access,ref,ACTION,"GetName",GLib.Variant("(i)",(i,)))[0]
                                      for i in range(count))
                        if actions.count("click")!=1 or not control_visible(ref) or focused_window()!=int(gm_wid,0):
                            previous=None;return None
                        bounds=extents(ref)
                        stream=wire()
                        requests=[r["request"] for r in stream if r["phase"]=="sent"]
                        responses=[r["response"] for r in stream if r["phase"]=="ack"]
                        ids=[q["id"] for q in requests]
                        if (len(requests)!=len(responses) or len(ids)!=len(set(ids))
                                or not all(q["id"]==a["id"] and "result" in a and "error" not in a
                                           for q,a in zip(requests,responses))):
                            previous=None;return None
                        observation=(ref,actions,bounds,row["name"],tuple(ids))
                        if observation!=previous:
                            previous=observation;return None
                        return ref
                    except (GLib.Error,OSError,IndexError,KeyError):
                        previous=None;return None
                return common.wait(observe,key+" exact stable enabled action, geometry, GM focus and closed wire",30)
            def workspace_apply_acks_ready(entries=None):
                entries=wire() if entries is None else entries
                request_ids=[e["request"].get("id") for e in entries
                    if e["phase"]=="sent" and e["request"].get("method")=="workspace.apply"]
                return all(request_id is not None and any(e["phase"]=="ack" and e["response"].get("id")==request_id
                    and "result" in e["response"] and "error" not in e["response"] for e in wire()) for request_id in request_ids)
            def click_key(key):
                # A disabled-but-mounted control is a load-state witness, not
                # a scrolling target. Wait for admission before any scrolling.
                common.wait(lambda:(r if (r:=keyed(key)) and ENABLED in common.states(access,r) else None),key+" enabled")
                ref=common.wait(lambda:ensure_visible(key),key+" enabled and in actual viewport")
                physical_click_ref(ref,key)
            def click_name(name):
                ref=common.wait(lambda:r if len((r:=visible_named(name)))==1 else None,"unique exact tab "+name)
                assert ENABLED in common.states(access,ref) and control_visible(ref),(name,extents(ref),window_viewport())
                physical_click_ref(ref,"tab:"+name)
            def exact_focused_workspace(status,expected_kind,expected_id):
                assert status["campaignId"]==fixture["campaignId"]
                working=status["state"]["working"];focused=working["focusedPane"];tree=working["tree"]
                def find_pane(node):
                    if node["kind"]=="pane":return node if node["id"]==focused else None
                    return find_pane(node["first"]) or find_pane(node["second"])
                pane=find_pane(tree);assert pane,(focused,tree)
                active=pane.get("activeTab");tabs=[t for t in pane["tabs"] if t["id"]==active]
                assert len(tabs)==1,(active,pane)
                tab=tabs[0]
                destination=tab["destination"]
                expected=(
                    {"kind":"directory","directory":expected_id}
                    if expected_kind=="directory"
                    else {"kind":"record","recordKind":expected_kind,"recordId":expected_id}
                )
                assert destination==expected,(expected,destination)
                return {"focusedPane":focused,"activeTabId":active,"destination":destination}
            def navigate(key,expected_id):
                common.wait(lambda:(r if (r:=keyed(key)) and ENABLED in common.states(access,r) else None),key+" enabled")
                target=common.wait(lambda:ensure_visible(key),key+" enabled and in actual viewport")
                settle_directory_scroll()
                before=len(sent("workspace.apply"));before_hb=len(ack("presentation.heartbeat"));physical_click_ref(target,key)
                common.wait(lambda:len(sent("workspace.apply"))>=before+1,"workspace navigation request")
                common.wait(lambda:len(ack("workspace.apply"))>=before+1,"workspace navigation acknowledgement")
                # A subsequent elapsed heartbeat acknowledgement drains all earlier
                # serialized UI work, making the exactly-one assertion stable.
                common.wait(lambda:len(ack("presentation.heartbeat"))>before_hb,"post-navigation heartbeat barrier",25)
                applies=sent("workspace.apply")[before:]
                assert len(applies)==1,applies
                request=applies[0]["request"];params=request.get("params",{})
                assert params.get("campaignId")==fixture["campaignId"],params
                action=params.get("action",{})
                expected_destination={"kind":"record","recordKind":"faction","recordId":expected_id}
                assert action.get("kind")=="open" and action.get("destination")==expected_destination,action
                request_id=request.get("id")
                response=next((x["response"] for x in wire() if x["phase"]=="ack" and x["response"].get("id")==request_id),None)
                assert response and "result" in response and request_id is not None,(applies,response)
                focused=exact_focused_workspace(response["result"],"faction",expected_id)
                # Confirm the live full AT-SPI tree exposes exactly the focused
                # tab and dossier title adopted by the workspace acknowledgement.
                tab_key=f"t-tab-{focused['activeTabId']}";archived=expected_id==fixture["archivedChildId"]
                pane_key="archived-record-summary" if archived else "dossier-name-read"
                expected_name=fixture["childNames"][expected_id]
                def title_witness(tree):
                    if not archived:
                        titles=[r for r in tree if r["id"]==pane_key]
                        return len(titles)==1 and titles[0]["name"]==expected_name
                    # Archived owners deliberately use the generic read-only
                    # summary, not the active dossier editor's name control.
                    names=[r["name"] for r in tree]; keyed_rows={r["id"]:r for r in tree if r["id"]}
                    stage=keyed_rows.get("stage-archived-disabled")
                    return ("name: "+expected_name+"\n" in names
                            and "Archived record (read only). Restore explicitly before editing." in names
                            and "Archived — read-only. Restore before editing or staging. Historical links remain." in names
                            and stage is not None and ENABLED not in stage["states"]
                            and "record-restore" in keyed_rows
                            and not any(key in keyed_rows for key in ("faction-open","dossier-edit","dossier-name","dossier-name-read")))
                def focused_view():
                    current_tree=rows()
                    return current_tree if any(r["id"]==tab_key and r["name"]==expected_name and SELECTED in r["states"] for r in current_tree) and title_witness(current_tree) else None
                complete=common.wait(focused_view,"focused exact tab and active or archived dossier witness")
                tabs=[r for r in complete if r["id"]==tab_key]
                assert len(tabs)==1 and tabs[0]["name"]==expected_name and SELECTED in tabs[0]["states"],(focused,tabs)
                assert title_witness(complete),(focused,complete)
                optional=[x for x in sent("faction.get") if expected_id in json.dumps(x)]
                for read in optional:assert read["request"].get("params",{}).get("factionId")==expected_id,read
                return {"workspaceApply":{"sent":applies[0],"ack":{"id":request_id,"focused":focused,"response":response}},"optionalFactionReads":optional,"focusedTabKey":tab_key,"focusedTitleKey":pane_key,"focusedTree":complete}
            def click_root_tab():
                click_key(root_tab_key)
                common.wait(lambda:(ref:=keyed(root_tab_key)) is not None and SELECTED in common.states(access,ref)
                    and text("dossier-name-read")=="Root organization"
                    and (enabled("faction-open") or enabled("faction-back")),"workspace-acknowledged exact root tab selected")
            def open_root_panel():
                if enabled("faction-back"):click_key("faction-back")
                common.wait(lambda:enabled("faction-open"),"root dossier mode")
                click_key("faction-open")
                common.wait(lambda:enabled("faction-subfaction-0"),"root direct sub-faction page")
            def audit_workspace_applies(entries,known_tabs,expected_open_ids):
                applies=[e for e in entries if e["phase"]=="sent" and e["request"].get("method")=="workspace.apply"]
                opens=[]
                prior_status=None
                for entry in applies:
                    request=entry["request"];params=request.get("params",{});action=params.get("action",{})
                    assert params.get("campaignId")==fixture["campaignId"],request
                    kind=action.get("kind")
                    request_id=request.get("id");assert request_id is not None,request
                    replies=[e["response"] for e in entries if e["phase"]=="ack" and e["response"].get("id")==request_id]
                    assert len(replies)==1 and "result" in replies[0] and "error" not in replies[0],(request,replies)
                    status=replies[0]["result"]
                    if prior_status is not None:
                        assert params.get("expectedWorkspaceRevision")==prior_status.get("workspaceRevision"),(params,prior_status)
                    assert status.get("campaignId")==fixture["campaignId"]
                    assert status.get("workspaceRevision")==params.get("expectedWorkspaceRevision",-1)+1,(params,status)
                    if kind=="open":
                        destination=action.get("destination",{})
                        if destination.get("kind")=="record":
                            opened=(destination.get("recordKind"),destination.get("recordId"))
                        elif destination.get("kind")=="directory":
                            opened=("directory",destination.get("directory"))
                        else:
                            raise AssertionError(("unsupported workspace open destination",destination))
                        assert opened in expected_open_ids and opened in set(known_tabs.values()),action
                        if prior_status is not None:
                            active=prior_status["state"]["working"]["focusedPane"]
                            def active_destination(node):
                                if node["kind"]=="pane":
                                    if node["id"]!=active:return None
                                    tab_id=node.get("activeTab");return next((t["destination"] for t in node["tabs"] if t["id"]==tab_id),None)
                                return active_destination(node["first"]) or active_destination(node["second"])
                            assert active_destination(prior_status["state"]["working"]["tree"])!=destination,(action,prior_status)
                        opens.append(opened);prior_status=status;continue
                    assert kind=="setPosition",("unexpected workspace action",action)
                    tab_id=action.get("tabId");assert tab_id in known_tabs,(tab_id,known_tabs,action)
                    position=action.get("position",{})
                    assert set(position)=={"scrollX","scrollY","camera","selectedPinId","selectedRecordId","inspector","catalog","filter"},position
                    assert isinstance(position["scrollX"],(int,float)) and 0<=position["scrollX"]<=1e9
                    assert isinstance(position["scrollY"],(int,float)) and 0<=position["scrollY"]<=1e9
                    assert position["camera"] is None and position["selectedPinId"] is None and position["selectedRecordId"] is None
                    assert position["inspector"] is None and position["catalog"] is None and position["filter"]=="",position
                    if prior_status is not None:
                        all_tabs=[]
                        def collect_tabs(node):
                            if node["kind"]=="pane":all_tabs.extend(node["tabs"])
                            else:collect_tabs(node["first"]);collect_tabs(node["second"])
                        collect_tabs(prior_status["state"]["working"]["tree"])
                        previous=next((tab for tab in all_tabs if tab["id"]==tab_id),None)
                        assert previous is not None and previous["position"]!=position,(action,previous)
                    focused=exact_focused_workspace(status,*known_tabs[tab_id])
                    assert focused["focusedPane"]==status["state"]["working"]["focusedPane"] and focused["activeTabId"]==tab_id,(focused,status)
                    prior_status=status
                assert opens==list(expected_open_ids),(opens,expected_open_ids)
                return applies
            # The package path supplied to the native app pre-fills its picker;
            # opening it is still an explicit, physically witnessed action.
            before_open=len(sent("campaign.open"))
            click_key("open-campaign")
            common.wait(lambda:len(sent("campaign.open"))==before_open+1,"campaign.open request")
            opens=sent("campaign.open")[before_open:]
            assert len(opens)==1,opens
            open_request=opens[0]["request"]
            assert open_request.get("params",{}).get("path")==fixture["campaign"],open_request
            open_id=open_request.get("id");assert open_id is not None,open_request
            common.wait(lambda:any(x["phase"]=="ack" and x["response"].get("id")==open_id for x in wire()),"matching campaign.open acknowledgement")
            open_response=next(x["response"] for x in wire() if x["phase"]=="ack" and x["response"].get("id")==open_id)
            assert open_response.get("jsonrpc")=="2.0" and "result" in open_response and "error" not in open_response,open_response
            assert open_response["result"].get("path")==fixture["campaign"],open_response
            assert open_response["result"].get("campaign",{}).get("id")==fixture["campaignId"],open_response
            # The host setup receipt seeded a clean exact root-focused workspace
            # and staged only the public NPC. Prove the native campaign-open UI
            # restored that exact tab; do not dispatch directory or record navigation.
            workspace_status_ack=common.wait(lambda:next((x for x in ack("workspace.status")
                if x.get("response",{}).get("result",{}).get("campaignId")==fixture["campaignId"]
                and x["response"]["result"].get("workspaceRevision") is not None),None),
                "native workspace.status ACK for seeded root")
            workspace_ack=workspace_status_ack["response"]["result"]
            root_focus=exact_focused_workspace(workspace_ack,"faction",fixture["rootId"])
            root_tab_key=f"t-tab-{root_focus['activeTabId']}"
            common.wait(lambda:any(r["id"]==root_tab_key and r["name"]=="Root organization" for r in rows())
                and text("dossier-name-read")=="Root organization","exact seeded root dossier tab and title")
            report["rootSeedAdmission"]={"focusedWorkspace":root_focus,"workspaceStatus":workspace_ack,
                "campaignOpenRequest":open_request,"campaignOpenResponse":open_response}
            known_tabs={root_focus["activeTabId"]:("faction",fixture["rootId"])}
            before_play=len(sent("presentation.play"));click_key("play")
            common.wait(lambda:len(sent("presentation.play"))==before_play+1,"actual Player play request")
            play_rows=sent("presentation.play")[before_play:];assert len(play_rows)==1,play_rows
            player_wid=common.wait(lambda:window("Player preview"),"Player window")
            xdo("windowmove",player_wid,2350,30);xdo("windowactivate","--sync",gm_wid)
            playerref=common.wait(lambda:next((r for r in child_refs(appref) if common.props(access,r).get("Name")=="Player preview"),None),"Player accessibility window")
            click_key("pause");common.wait(lambda:"Paused" in text("presenter-status"),"held Player checkpoint")
            from presenter_mode_proof import return_gm_after_play
            return_gm_after_play(access,gmref)
            # Play/return can replace the accessible top-level object even when
            # the native process and X11 window persist. Refresh both references.
            gm_wid=common.wait(lambda:window("Campaign Manager"),"GM X11 window after Player return")
            player_before=complete_tree("Player preview")
            rows()  # refresh and require a complete current GM tree after mode switch
            def player_semantics(tree):return json.dumps([{k:r.get(k) for k in ("name","id","text")} for r in tree],sort_keys=True)
            def exact_player_value(tree,key):
                found=[r for r in tree if r["id"]==key];assert len(found)==1,(key,found)
                return found[0].get("text") or found[0]["name"]
            assert exact_player_value(player_before,"public-name")=="Held guide",player_before
            assert exact_player_value(player_before,"public-description")=="A public description held during GM navigation.",player_before
            assert "Paused" in text("presenter-status") and "Live held" in text("presenter-status")
            player_before_text=player_semantics(player_before);capture(player_wid,"held-player-before")
            # Root identity was established by the prelaunch typed workspace
            # receipt and the fresh native workspace/status/tab witness.
            common.wait(lambda:enabled("faction-open") and text("dossier-name-read")=="Root organization",
                        "root structure entry on exact seeded root tab")
            xdo("windowactivate","--sync",gm_wid)
            common.wait(lambda:focused_window()==int(gm_wid,0),"GM focus before root structure entry")
            root_open=common.wait(lambda:ensure_visible("faction-open"),"root structure entry visible")
            settle_directory_scroll()
            common.wait(workspace_apply_acks_ready,"root view-position checkpoints acknowledged before mode change",25)
            xdo("windowactivate","--sync",gm_wid)
            common.wait(lambda:focused_window()==int(gm_wid,0),"GM focus before root structure click")
            root_open=keyed("faction-open")
            root_row=next((r for r in rows() if r["id"]=="faction-open"),None)
            assert root_row and tuple(root_row["ref"])==root_open
            assert root_row["name"]=="Faction affiliations / structure…" and ENABLED in root_row["states"]
            assert control_visible(root_open)
            def root_click_snapshot(phase):
                current=rows();stream=wire()
                selected_ids={"workspace-status","dossier-name-read","faction-open","faction-back"}
                controls=[{k:r.get(k) for k in ("id","name","states","interfaces","ref")} for r in current
                          if r.get("id") in selected_ids or r.get("id","").startswith(("faction-hierarchy-","faction-subfaction-"))]
                open_rows=[r for r in current if r["id"]=="faction-open"]
                open_ref=tuple(open_rows[0]["ref"]) if len(open_rows)==1 else None
                bounds=extents(open_ref) if open_ref else None
                point=(bounds[0]+bounds[2]//2,bounds[1]+bounds[3]//2) if bounds else None
                hit_raw=(common.call(access,gmref,COMPONENT,"GetAccessibleAtPoint",GLib.Variant("(iiu)",(point[0],point[1],0))) if point else None)
                hit=list(hit_raw[0]) if isinstance(hit_raw,tuple) and len(hit_raw)==1 and isinstance(hit_raw[0],(tuple,list)) and len(hit_raw[0])==2 else None
                pending=[]
                for entry in stream:
                    if entry.get("phase")=="sent" and entry.get("request",{}).get("method")=="workspace.apply":
                        rid=entry["request"].get("id")
                        if not any(x.get("phase")=="ack" and x.get("response",{}).get("id")==rid for x in stream):pending.append(rid)
                return {"phase":phase,"time":time.time(),"focusedXWindow":xdo("getwindowfocus",required=False),
                    "focusedGM":focused_window()==int(gm_wid,0),"controlBounds":bounds,"center":point,
                    "centerHitRef":hit,"centerHitWithinControl":bool(hit and open_ref and hit_is_inside(hit,open_ref)),
                    "dossierName":text("dossier-name-read"),"workspaceStatus":text("workspace-status"),
                    "controls":controls,"workspaceApplyCount":len(sent("workspace.apply")),
                    "pendingWorkspaceApplyIds":pending,"wireCount":len(stream),"wireTail":stream[-8:]}
            root_click_diagnostic={"actionCount":0,"observations":[]}
            root_click_diagnostic["before"]=root_click_snapshot("immediately-before-single-click")
            assert root_click_diagnostic["before"]["focusedGM"] and root_click_diagnostic["before"]["centerHitWithinControl"],root_click_diagnostic["before"]
            assert root_click_diagnostic["before"]["dossierName"]=="Root organization"
            physical_click_ref(root_open,"faction-open")
            root_click_diagnostic["actionCount"]=1
            root_panel_deadline=time.monotonic()+18;root_panel_tree=None
            while time.monotonic()<root_panel_deadline:
                observed=root_click_snapshot("post-click-read-only")
                root_click_diagnostic["observations"].append(observed)
                current=rows()
                outline_rows=[r for r in current if r["id"].startswith("faction-hierarchy-") and r["id"].rsplit("-",1)[1].isdigit()]
                direct_rows=[r for r in current if r["id"].startswith("faction-subfaction-")]
                if len(outline_rows)==25 and len(direct_rows)==25 and enabled("faction-subfaction-0"):
                    root_panel_tree=current;break
                time.sleep(.35)
            (out/"root-structure-click-diagnostic.json").write_text(json.dumps(root_click_diagnostic,indent=2))
            assert root_panel_tree is not None,("Timed out: root structure panel readiness",root_click_diagnostic)
            report["rootAdmissionEvidence"]={"prelaunchFocusedWorkspace":setup_receipt["focusedWorkspace"],
                "nativeWorkspaceStatus":workspace_ack,"rootTabKey":root_tab_key,
                "rootDossierName":text("dossier-name-read"),"rootPanelOpened":True}
            known_tabs={root_focus["activeTabId"]:("faction",fixture["rootId"])}
            settle_directory_scroll()
            common.wait(workspace_apply_acks_ready,"all pre-baseline workspace opens/scroll checkpoints acknowledged",25)
            pre_navigation_wire=wire()
            pre_navigation_applies=audit_workspace_applies(pre_navigation_wire,known_tabs,[])
            report["preNavigationWorkspaceApplyCount"]=len(pre_navigation_applies)
            base_wire=len(pre_navigation_wire)
            mutation_methods=set(common.rpc(HOST,env,[("system.describe",{})])[0]["mutations"])
            report["navigationEvidence"]=[]
            background_reads={"presentation.heartbeat","presentation.status","presentation.live","workspace.status"}
            def nonbackground_sent():
                return [entry for entry in wire() if entry["phase"]=="sent"
                        and entry["request"].get("method") not in background_reads]
            def hierarchy_entries(tree):
                entries=[r for r in tree if r["id"].startswith("faction-hierarchy-")
                         and r["id"].rsplit("-",1)[1].isdigit()]
                return sorted(entries,key=lambda r:int(r["id"].rsplit("-",1)[1]))
            expected_outline=[(fixture["children"][0],"PRIVATE_TWIN_UNIT",0,False),
                (fixture["grandchildId"],fixture["grandchildName"],1,False)]
            expected_outline.extend((child_id,fixture["childNames"][child_id],0,child_id==fixture["archivedChildId"])
                                    for child_id in fixture["children"][1:])
            def assert_outline_page(tree,start):
                entries=hierarchy_entries(tree)
                end=min(start+25,len(expected_outline))
                assert len(entries)==end-start,(start,end,entries)
                for local,row in enumerate(entries):
                    index=start+local
                    child_id,name,depth,archived=expected_outline[index]
                    indentation="  "*depth
                    expected_name=f"{indentation}{name} · [{child_id}]"+(" · archived" if archived else "")
                    assert row["id"]==f"faction-hierarchy-{index}",(index,row)
                    assert row["name"]==expected_name,(index,expected_name,row)
                    assert ACTION not in row["interfaces"],("hierarchy rows must not expose actions",row)
                assert any(r["name"]=="Hierarchy outline (GM only; parent edges)" for r in tree)
                return entries
            def assert_direct_page(tree,expected_ids):
                entries=sorted((r for r in tree if r["id"].startswith("faction-subfaction-")),
                               key=lambda r:int(r["id"].rsplit("-",1)[1]))
                assert len(entries)==len(expected_ids),(expected_ids,entries)
                for index,(row,child_id) in enumerate(zip(entries,expected_ids)):
                    assert row["id"]==f"faction-subfaction-{index}" and child_id in row["name"],(child_id,row)
                assert sum("PRIVATE_TWIN_UNIT" in row["name"] for row in entries)==len([i for i in expected_ids if i in fixture["sameNameIds"]])
                return entries
            def outline_page_with_count(count):
                current=rows()
                return current if len(hierarchy_entries(current))==count else None
            def direct_page_with_count(count):
                current=rows()
                return current if len([r for r in current if r["id"].startswith("faction-subfaction-")])==count else None
            tree1=rows()
            direct1=assert_direct_page(tree1,fixture["children"][:25])
            hierarchy1=assert_outline_page(tree1,0)
            assert [r["name"] for r in hierarchy1[:2]]==[
                f"PRIVATE_TWIN_UNIT · [{fixture['children'][0]}]",
                f"  {fixture['grandchildName']} · [{fixture['grandchildId']}]",
            ]
            assert not any(fixture["allyOnlyId"] in r["name"] for r in hierarchy1)
            assert enabled("faction-subfactions-next") and enabled("faction-hierarchy-next")
            capture(gm_wid,"gm-hierarchy-page1");(out/"gm-hierarchy-page1-tree.json").write_text(json.dumps(tree1,indent=2))
            # The outline pager is an in-process read-only presentation control;
            # allow only periodic held-heartbeat traffic while proving page order.
            next_outline=common.wait(lambda:ensure_visible("faction-hierarchy-next"),"hierarchy Next in live viewport")
            settle_directory_scroll()
            before_outline=nonbackground_sent()
            physical_click_ref(next_outline,"faction-hierarchy-next")
            page2=common.wait(lambda:outline_page_with_count(3),
                              "exact hierarchy outline page two")
            assert_outline_page(page2,25)
            assert nonbackground_sent()==before_outline,"outline page action reached the host"
            capture(gm_wid,"gm-hierarchy-page2");(out/"gm-hierarchy-page2-tree.json").write_text(json.dumps(page2,indent=2))
            prev_outline=common.wait(lambda:ensure_visible("faction-hierarchy-prev"),"hierarchy Previous in live viewport")
            settle_directory_scroll()
            before_outline=nonbackground_sent()
            physical_click_ref(prev_outline,"faction-hierarchy-prev")
            page1_again=common.wait(lambda:outline_page_with_count(25),
                                    "exact hierarchy outline return page")
            assert_outline_page(page1_again,0)
            assert nonbackground_sent()==before_outline,"outline previous-page action reached the host"
            # Existing direct-child paging stays independently exact and local.
            common.wait(lambda:ensure_visible("faction-subfactions-next"),"direct sub-factions Next in live viewport")
            settle_directory_scroll()
            next_direct=stable_enabled_control("faction-subfactions-next")
            before_direct_page=nonbackground_sent()
            physical_click_ref(next_direct,"faction-subfactions-next")
            direct2=common.wait(lambda:direct_page_with_count(2),
                                "exact direct sub-faction page two")
            assert_direct_page(direct2,fixture["children"][25:])
            archived_direct=next(r for r in direct2 if fixture["archivedChildId"] in r["name"])
            assert "archived" in archived_direct["name"].lower(),archived_direct
            assert nonbackground_sent()==before_direct_page,"direct-child page action reached the host"
            common.wait(lambda:ensure_visible("faction-subfactions-prev"),"direct sub-factions Previous in live viewport")
            settle_directory_scroll()
            prev_direct=stable_enabled_control("faction-subfactions-prev")
            before_direct_prev=nonbackground_sent()
            physical_click_ref(prev_direct,"faction-subfactions-prev")
            direct1_again=common.wait(lambda:direct_page_with_count(25),
                                      "exact direct sub-faction return page")
            assert_direct_page(direct1_again,fixture["children"][:25])
            assert nonbackground_sent()==before_direct_prev,"direct-child previous-page action reached the host"
            # This scoped proof has no directory or record navigation after
            # launch; all root and child-page checks remained on the seeded root tab.
            settle_directory_scroll()
            common.wait(lambda:all(any(e["phase"]=="ack" and e["response"].get("id")==entry["request"].get("id")
                for e in wire()[base_wire:]) for entry in wire()[base_wire:]
                if entry["phase"]=="sent" and entry["request"].get("method")=="workspace.apply"),
                "all exact root workspace checkpoints acknowledged",25)
            root_again=rows()
            assert_direct_page(root_again,fixture["children"][:25])
            assert_outline_page(root_again,0)
            after_nav=wire()[base_wire:]
            audited_applies=audit_workspace_applies(after_nav,known_tabs,[])
            observed_mutations=[entry["request"].get("method") for entry in after_nav
                                if entry["phase"]=="sent" and entry["request"].get("method") in mutation_methods]
            assert set(observed_mutations)<={"workspace.apply","presentation.heartbeat"},observed_mutations
            workspace_opens=[entry for entry in after_nav if entry["phase"]=="sent" and entry["request"].get("method")=="workspace.apply"]
            assert not workspace_opens,workspace_opens
            after_player=complete_tree("Player preview")
            assert exact_player_value(after_player,"public-name")=="Held guide",after_player
            assert exact_player_value(after_player,"public-description")=="A public description held during GM navigation.",after_player
            after_text=player_semantics(after_player)
            capture(player_wid,"held-player-after")
            assert after_text==player_before_text,(player_before_text,after_text)
            before_image=Image.open(out/"held-player-before.png").convert("RGBA")
            after_image=Image.open(out/"held-player-after.png").convert("RGBA")
            assert before_image.size==after_image.size and before_image.tobytes()==after_image.tobytes(),"held Player pixels changed during GM-only read navigation"
            canaries=("PRIVATE_TWIN_UNIT","PRIVATE_UNIT_","PRIVATE_GRANDCHILD_CANARY","PRIVATE_ALLY_ONLY_CANARY","PRIVATE_ALLY_EDGE_CANARY")
            assert not any(x in after_text for x in canaries),after_text
            player_wire=[entry for entry in wire() if entry.get("phase") in ("sent","ack") and (entry.get("request",{}).get("method","").startswith("presentation.") or next((q.get("request",{}).get("method","") for q in wire() if q.get("phase")=="sent" and q.get("request",{}).get("id")==entry.get("response",{}).get("id")),"").startswith("presentation."))]
            assert not any(x in json.dumps(player_wire) for x in canaries),player_wire
            (out/"player-presentation-wire.json").write_text(json.dumps(player_wire,indent=2))
            assert len(sent("campaign.save"))==0 and len(sent("faction.structure.set"))==0 and len(sent("faction.affiliation.set"))==0
            (out/"player-before-tree.json").write_text(json.dumps(player_before,indent=2));(out/"player-after-tree.json").write_text(json.dumps(after_player,indent=2))
            (out/"tree-read-retries.json").write_text(json.dumps(tree_read_events,indent=2))
            (out/"workspace-navigation-wire.json").write_text(json.dumps(wire()[base_wire:],indent=2))
            (out/"viewport-interactions.json").write_text(json.dumps(viewport_log,indent=2))
            close_wire_index=len(wire())
            xdo("windowactivate","--sync",gm_wid);xdo("key","alt+F4")
            assert native.wait(timeout=30)==0,"normal native exit"
            common.wait(lambda:not window("Campaign Manager"),"GM window closed")
            closed_wire=wire()
            assert closed_wire and len(closed_wire)%2==0
            request_ids=[]
            for sent_entry,ack_entry in zip(closed_wire[::2],closed_wire[1::2],strict=True):
                assert sent_entry["phase"]=="sent" and ack_entry["phase"]=="ack"
                request=sent_entry["request"];response=ack_entry["response"]
                assert request.get("jsonrpc")==response.get("jsonrpc")=="2.0"
                assert request.get("id") is not None and request["id"]==response.get("id")
                assert "result" in response and "error" not in response
                request_ids.append(request["id"])
            assert len(request_ids)==len(set(request_ids))
            closed_forbidden={method:len(sent(method)) for method in ("campaign.save","faction.structure.set","faction.affiliation.set")}
            assert all(count==0 for count in closed_forbidden.values()),closed_forbidden
            report["closedWireForbiddenCounts"]=closed_forbidden
            (out/"closed-wire.json").write_text(json.dumps(closed_wire,indent=2))
            # Classify the complete closed application wire against the
            # authoritative public mutation catalog. Authoring and recovery
            # writes are forbidden even when they would be no-ops or reversals.
            full_workspace_applies=audit_workspace_applies(closed_wire,known_tabs,[])
            def exact_request_result(method):
                requests=[e["request"] for e in closed_wire if e["phase"]=="sent" and e["request"].get("method")==method]
                assert len(requests)==1,(method,requests)
                request=requests[0];request_id=request.get("id");assert request_id is not None,request
                replies=[e["response"] for e in closed_wire if e["phase"]=="ack" and e["response"].get("id")==request_id]
                assert len(replies)==1 and "result" in replies[0] and "error" not in replies[0],(method,request,replies)
                return request,replies[0]["result"]
            campaign_open_request,campaign_open_result=exact_request_result("campaign.open")
            assert campaign_open_request.get("params")=={"path":fixture["campaign"],"expectedRevision":0,
                "discardChanges":False,"responseView":"overview"},campaign_open_request
            assert campaign_open_result.get("path")==fixture["campaign"] and campaign_open_result.get("campaign",{}).get("id")==fixture["campaignId"],campaign_open_result
            stage_request=setup_receipt["publicNpcStage"]["request"]
            stage_result=setup_receipt["publicNpcStage"]["response"]
            play_request,play_result=exact_request_result("presentation.play")
            pause_request,pause_result=exact_request_result("presentation.pause")
            stage_params=stage_request.get("params",{})
            assert stage_request.get("method")=="presentation.stage"
            assert set(stage_params)=={"campaignId","expectedPresentationRevision","selection"}
            assert stage_params.get("campaignId")==fixture["campaignId"] and stage_params.get("selection")=={"kind":"npc","npcId":fixture["npcId"]},stage_params
            assert isinstance(stage_params.get("expectedPresentationRevision"),int) and stage_params["expectedPresentationRevision"]>=0
            play_params=play_request.get("params",{})
            assert set(play_params)=={"campaignId","expectedPresentationRevision"} and play_params.get("campaignId")==fixture["campaignId"]
            # Presentation revisions are session-local: prelaunch seeding
            # stores the exact public checkpoint, but the fresh native host
            # opens it at revision 1 rather than the seed process revision 2.
            assert stage_result.get("presentationRevision")==stage_params["expectedPresentationRevision"]+1
            assert play_params.get("expectedPresentationRevision")==1,play_params
            pause_params=pause_request.get("params",{})
            assert set(pause_params)=={"campaignId","expectedPresentationRevision"} and pause_params.get("campaignId")==fixture["campaignId"]
            assert pause_params.get("expectedPresentationRevision")==play_result.get("presentationRevision"),(pause_params,play_result)
            assert stage_result.get("status")=="stopped" and stage_result.get("nextSelection")=={"kind":"npc","npcId":fixture["npcId"]},stage_result
            assert play_result.get("status")=="live" and play_result.get("liveSelection")==play_result.get("nextSelection")=={"kind":"npc","npcId":fixture["npcId"]},play_result
            assert pause_result.get("status")=="paused" and pause_result.get("checkpointPaused") is True
            assert pause_result.get("liveSelection")==pause_result.get("nextSelection")=={"kind":"npc","npcId":fixture["npcId"]},pause_result
            assert play_result.get("presentationRevision")==play_params["expectedPresentationRevision"]+1
            assert pause_result.get("presentationRevision")==play_result.get("presentationRevision",-2)+1
            stop_requests=[e for e in closed_wire if e["phase"]=="sent" and e["request"].get("method")=="presentation.stop"]
            assert len(stop_requests)==1,stop_requests
            if stop_requests:
                stop_entry=stop_requests[0];assert closed_wire.index(stop_entry)>=close_wire_index,stop_entry
                stop_request=stop_entry["request"];stop_params=stop_request.get("params",{})
                assert set(stop_params)=={"campaignId","expectedPresentationRevision"}
                assert stop_params.get("campaignId")==fixture["campaignId"]
                assert stop_params.get("expectedPresentationRevision")==pause_result.get("presentationRevision"),(stop_params,pause_result)
                stop_result=exact_request_result("presentation.stop")[1]
                assert stop_result.get("status")=="stopped",stop_result
            heartbeat_requests=[e["request"] for e in closed_wire if e["phase"]=="sent" and e["request"].get("method")=="presentation.heartbeat"]
            for request in heartbeat_requests:
                params=request.get("params",{})
                assert set(params)=={"campaignId","expectedPresentationRevision"} and params.get("campaignId")==fixture["campaignId"],request
                assert isinstance(params.get("expectedPresentationRevision"),int) and 0<=params["expectedPresentationRevision"]<=pause_result["presentationRevision"],request
            closed_mutation_requests=[e["request"] for e in closed_wire if e["phase"]=="sent" and e["request"].get("method") in mutation_methods]
            allowed_mutations={"campaign.open","workspace.apply","presentation.play","presentation.pause","presentation.stop","presentation.heartbeat"}
            unexpected_mutations=[request for request in closed_mutation_requests if request.get("method") not in allowed_mutations]
            assert not unexpected_mutations,(sorted(mutation_methods),unexpected_mutations)
            for request in closed_mutation_requests:
                request_id=request.get("id");assert request_id is not None,request
                replies=[e["response"] for e in closed_wire if e["phase"]=="ack" and e["response"].get("id")==request_id]
                assert len(replies)==1 and "result" in replies[0] and "error" not in replies[0],(request,replies)
            report["closedMutationAudit"]={"publicMutationCatalog":sorted(mutation_methods),
                "observedMutations":[request.get("method") for request in closed_mutation_requests],
                "allowedMutations":sorted(allowed_mutations),"workspaceApplyCount":len(full_workspace_applies),
                "presenterLifecycleCounts":{method:len(sent(method)) for method in ("presentation.stage","presentation.play","presentation.pause","presentation.stop","presentation.heartbeat")}}
            opened,inspected,status,live=common.rpc(HOST,env,[
                ("campaign.open",dict(path=fixture["campaign"],expectedRevision=0)),
                ("campaign.inspect",{}),("presentation.status",{}),("presentation.live",{})])
            assert opened["path"]==fixture["campaign"] and opened["campaign"]==fixture["baselineCampaign"]
            assert inspected["campaign"]==fixture["baselineCampaign"] and not inspected["dirty"]
            assert status["status"]=="stopped" and live is None
            assert status["checkpointPaused"]==stop_result["checkpointPaused"] is True
            assert status["liveSelection"]==status["nextSelection"]=={"kind":"npc","npcId":fixture["npcId"]}
            assert status["live"]==stop_result["live"] and status["next"]==stop_result["next"]
            assert status["presentationRevision"]==1
            assert "PRIVATE" not in json.dumps(status),status
            (out/"final-raw-readback.json").write_text(json.dumps({"opened":opened,"inspected":inspected,
                "presentationStatus":status,"presentationLive":live},indent=2))
            # Keep full request IDs and correlation evidence in the report.
            report["workspaceApplyCount"]=len(sent("workspace.apply"));report["factionGetCount"]=len(sent("faction.get"));report["campaignSaveCount"]=len(sent("campaign.save"));report["directChildCount"]=len(fixture["children"]);report["outlineDescendantCount"]=len(expected_outline);report["outlinePageSizes"]=[25,3];report["directPageSizes"]=[25,2];report["campaignMutationCounts"]={m:len(sent(m)) for m in ("faction.structure.set","faction.affiliation.set","faction.update","faction.create","campaign.update")}
            report["mutationMethods"]=sorted(mutation_methods);report["mutationsAfterReadNavigation"]=observed_mutations
            report["playerTreeSha256"]=hashlib.sha256(after_text.encode()).hexdigest()
            report["treeReadRetryCount"]=len(tree_read_events)
            report["evidenceHashes"]={path.name:hashlib.sha256(path.read_bytes()).hexdigest() for path in sorted(out.iterdir()) if path.is_file() and (path.name in {"fixture.json","prelaunch-root-seed-receipt.json","root-structure-click-diagnostic.json","wire.jsonl","workspace-navigation-wire.json","closed-wire.json","gm-hierarchy-page1-tree.json","gm-hierarchy-page2-tree.json","final-raw-readback.json","player-before-tree.json","player-after-tree.json","held-player-before.png","held-player-after.png","gm-hierarchy-page1.png","gm-hierarchy-page2.png","viewport-interactions.json","player-presentation-wire.json","tree-read-retries.json"} or path.name.startswith("tree-retry-"))}
            report["passed"]=True
            (out/"report.json").write_text(json.dumps(report,indent=2))
        except Exception as exc:
            report["error"]=repr(exc)
            try:
                if wid:=window("Campaign Manager"):capture(wid,"failed-gm")
                if wid:=window("Player preview"):capture(wid,"failed-player")
                if 'rows' in locals():(out/"failed-tree.json").write_text(json.dumps(rows(),indent=2))
                if 'wire' in locals():(out/"failed-wire.json").write_text(json.dumps(wire(),indent=2))
            except Exception:pass
            if 'tree_read_events' in locals():(out/"tree-read-retries.json").write_text(json.dumps(tree_read_events,indent=2))
            (out/"report.json").write_text(json.dumps(report,indent=2));raise
        finally:
            for p in reversed(proc):
                if p.poll() is None:p.terminate()
            for p in reversed(proc):
                try:p.wait(timeout=8)
                except subprocess.TimeoutExpired:p.kill();p.wait()
            for f in logs:f.close()
            report["candidateAfter"]={str(HOST):hashlib.sha256(HOST.read_bytes()).hexdigest(),str(NATIVE):hashlib.sha256(NATIVE.read_bytes()).hexdigest()}
            assert report["candidateAfter"]==report["candidate"],"Candidate executable changed during the verifier run"
            (out/"report.json").write_text(json.dumps(report,indent=2))
    print(f"PASS: seeded-root faction hierarchy pages, direct-child paging, held Player privacy, no campaign mutation: {out}")

if __name__=="__main__":main()
