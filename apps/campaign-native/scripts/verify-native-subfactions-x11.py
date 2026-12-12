#!/usr/bin/python3
"""Actual private-X11 acceptance for the GM-only canonical direct sub-faction view.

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
HOST=Path(os.environ.get("CAMPAIGN_HOST_BIN",os.environ.get("CAMPAIGN_HOST",REPO/"target/debug/campaign"))).resolve()
NATIVE=Path(os.environ.get("CAMPAIGN_NATIVE_BIN",REPO/"apps/campaign-native/target/debug/campaign-native")).resolve()
assert HOST.is_file() and NATIVE.is_file() and NATIVE.name=="campaign-native" and HOST==NATIVE.with_name("campaign"),(HOST,NATIVE)
helper_env=os.environ.get("CAMPAIGN_X11_HELPER",str(Path(__file__).resolve().with_name("verify-optimized-candidate-x11.py")))
assert Path(helper_env).is_absolute(),"CAMPAIGN_X11_HELPER must be an absolute path in the verifier environment"
HELPER=Path(helper_env).resolve()
assert HELPER.is_file(),HELPER
sys.path.insert(0,str(HELPER.parent))
spec=spec_from_file_location("subfaction_x11_common",HELPER); common=module_from_spec(spec); spec.loader.exec_module(common)
A,ACTION,COMPONENT,TEXT=common.A,common.ACTION,common.COMPONENT,common.TEXT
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
    campaign=edit("campaign.new",name="Synthetic canonical sub-faction acceptance")["campaign"]
    guide=edit("npc.create",name="Held guide")["npc"]
    guide["presentation"]["playerDescription"]="A public description held during GM navigation."
    edit("npc.update",npcId=guide["id"],presentation=guide["presentation"])
    root=edit("faction.create",name="Root organization")["faction"]
    children=[]
    for i in range(28):
        name="PRIVATE_TWIN_UNIT" if i in (0,1) else f"PRIVATE_UNIT_{i:02d}"
        children.append(edit("faction.create",name=name)["faction"])
    grand=edit("faction.create",name="PRIVATE_GRANDCHILD_CANARY")["faction"]
    ally=edit("faction.create",name="PRIVATE_ALLY_ONLY_CANARY")["faction"]
    for i,child in enumerate(children):
        edit("faction.structure.set",factionId=child["id"],structure={"parentId":root["id"],"allies":[],"rivals":[]})
    edit("faction.structure.set",factionId=grand["id"],structure={"parentId":children[0]["id"],"allies":[],"rivals":[]})
    edit("faction.structure.set",factionId=root["id"],structure={"parentId":None,"allies":[{"targetId":ally["id"],"label":"PRIVATE_ALLY_EDGE_CANARY"}],"rivals":[]})
    edit("record.archive",target={"kind":"faction","id":children[27]["id"]})
    edit("campaign.save",path=str(package))
    p.stdin.close();assert p.wait()==0
    return {"campaign":str(package),"campaignId":campaign["id"],"npcId":guide["id"],"rootId":root["id"],"children":[c["id"] for c in children],"grandchildId":grand["id"],"allyOnlyId":ally["id"],"archivedChildId":children[27]["id"],"sameNameIds":[children[0]["id"],children[1]["id"]]}

def main():
    out=Path(sys.argv[1] if len(sys.argv)>1 else tempfile.mkdtemp(prefix="native-subfaction-x11-")).resolve()
    if out.exists():assert out.is_dir() and not any(out.iterdir()),f"output directory must be fresh and empty: {out}"
    else:out.mkdir(parents=True)
    package=out/"synthetic.campaign"; fixture=seed(package);(out/"fixture.json").write_text(json.dumps(fixture,indent=2))
    report={"scope":"private X11; exact sibling GUI and pass-through host wire; synthetic campaign","fixture":fixture,"sourcePatchSha256":"17fbfd868068314a1c0f624cf17355079deac18c03fb24d126f48eef4d95f989","candidate":{str(HOST):hashlib.sha256(HOST.read_bytes()).hexdigest(),str(NATIVE):hashlib.sha256(NATIVE.read_bytes()).hexdigest()},"passed":False}
    proc=[];logs=[];env=dict(os.environ)
    for key in ("DISPLAY","WAYLAND_DISPLAY","WAYLAND_SOCKET","XAUTHORITY","AT_SPI_BUS_ADDRESS","DBUS_SESSION_BUS_ADDRESS","DBUS_STARTER_ADDRESS","DBUS_STARTER_BUS_TYPE","CAMPAIGN_DEVELOPMENT_FIXTURE_PATH"):env.pop(key,None)
    with tempfile.TemporaryDirectory(prefix="native-subfaction-private-") as tmp:
        private=Path(tmp)
        for key in ("runtime","cache","config","data","home","state"):(private/key).mkdir(mode=0o700)
        env.update(XDG_RUNTIME_DIR=str(private/"runtime"),XDG_CACHE_HOME=str(private/"cache"),XDG_CONFIG_HOME=str(private/"config"),XDG_DATA_HOME=str(private/"data"),HOME=str(private/"home"),XDG_STATE_HOME=str(private/"state"),GSETTINGS_BACKEND="memory",NO_AT_BRIDGE="0")
        def log(name):f=(out/name).open("w");logs.append(f);return f
        def launch(argv,**kw):p=subprocess.Popen([str(x) for x in argv],env=env,**kw);proc.append(p);return p
        def shell(*args,required=True):return subprocess.run([str(x) for x in args],env=env,text=True,capture_output=True,check=required,timeout=25).stdout.strip()
        def xdo(*args,required=True):return shell(XDOTOOL,*args,required=required)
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
                assert destination=={"kind":"record","recordKind":expected_kind,"recordId":expected_id},(expected_kind,expected_id,destination)
                return {"focusedPane":focused,"activeTabId":active,"destination":destination}
            def navigate(key,expected_id):
                before=len(sent("workspace.apply"));before_hb=len(ack("presentation.heartbeat"));click_key(key)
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
                expected_name="PRIVATE_TWIN_UNIT" if expected_id in fixture["sameNameIds"] else "PRIVATE_UNIT_27"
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
            # Select the sole seeded guide by its exact record ID before Stage;
            # require one exact workspace Open and correlate the successful ACK.
            before_guide=len(sent("workspace.apply"))
            click_key("npc-0")
            common.wait(lambda:len(sent("workspace.apply"))==before_guide+1,"guide workspace Open request")
            guide_applies=sent("workspace.apply")[before_guide:]
            assert len(guide_applies)==1,guide_applies
            guide_request=guide_applies[0]["request"];guide_params=guide_request.get("params",{})
            assert guide_params.get("campaignId")==fixture["campaignId"],guide_request
            guide_action=guide_params.get("action",{})
            guide_destination={"kind":"record","recordKind":"npc","recordId":fixture["npcId"]}
            assert guide_action.get("kind")=="open" and guide_action.get("destination")==guide_destination,guide_action
            guide_request_id=guide_request.get("id");assert guide_request_id is not None,guide_request
            common.wait(lambda:any(x["phase"]=="ack" and x["response"].get("id")==guide_request_id for x in wire()),"matching guide workspace acknowledgement")
            guide_response=next(x["response"] for x in wire() if x["phase"]=="ack" and x["response"].get("id")==guide_request_id)
            assert guide_response.get("jsonrpc")=="2.0" and "result" in guide_response and "error" not in guide_response,guide_response
            guide_focus=exact_focused_workspace(guide_response["result"],"npc",fixture["npcId"])
            common.wait(lambda:enabled("stage-npc") and text("selected-npc")=="Held guide","exact guide selected before Stage")
            report["initialAdmissionEvidence"]={"campaignOpenRequest":open_request,"campaignOpenResponse":open_response,
                "guideWorkspaceRequest":guide_request,"guideWorkspaceResponse":guide_response,"guideFocusedWorkspace":guide_focus}
            # Stage and hold the public guide before measuring Player output.
            # These are setup actions; private hierarchy acceptance below
            # asserts no campaign mutation or Save from its baseline onward.
            click_key("stage-npc");common.wait(lambda:any(x["request"].get("method")=="presentation.stage" for x in sent("presentation.stage")),"public guide staged")
            click_key("play");common.wait(lambda:any(x["request"].get("method")=="presentation.play" for x in sent("presentation.play")),"Player started")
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
            # Root faction is found through the accepted faction directory search,
            # so the test never assumes campaign collection order for identity.
            if not enabled("workspace-factions"):click_key("shell-mode-gm")
            click_key("workspace-factions")
            search_key=common.wait(lambda:next((r["id"] for r in rows() if r["id"].startswith("directory-") and r["id"].endswith("-hierarchy-search")),None),"faction hierarchy search")
            search_ref=keyed(search_key);assert EDITABLE in common.states(access,search_ref)
            common.call(access,search_ref,COMPONENT,"GrabFocus")
            xdo("key","ctrl+a");xdo("type","--clearmodifiers","Root organization")
            common.wait(lambda:any("Root organization" in r["name"] for r in rows()),"exact root directory result")
            root_key=common.wait(lambda:next((r["id"] for r in rows() if r["id"].startswith("directory-") and r["id"].endswith("-dossier-0")),None),"root dossier row")
            before_root=len(sent("workspace.apply"))
            click_key(root_key)
            common.wait(lambda:len(sent("workspace.apply"))==before_root+1,"root exact workspace Open request")
            root_applies=sent("workspace.apply")[before_root:]
            assert len(root_applies)==1,root_applies
            root_request=root_applies[0]["request"];root_params=root_request.get("params",{})
            assert root_params.get("campaignId")==fixture["campaignId"],root_request
            root_action=root_params.get("action",{})
            root_destination={"kind":"record","recordKind":"faction","recordId":fixture["rootId"]}
            assert root_action.get("kind")=="open" and root_action.get("destination")==root_destination,root_action
            root_request_id=root_request.get("id");assert root_request_id is not None,root_request
            common.wait(lambda:any(x["phase"]=="ack" and x["response"].get("id")==root_request_id for x in wire()),"root workspace acknowledgement")
            root_response=next(x["response"] for x in wire() if x["phase"]=="ack" and x["response"].get("id")==root_request_id)
            assert root_response.get("jsonrpc")=="2.0" and "result" in root_response and "error" not in root_response,root_response
            root_focus=exact_focused_workspace(root_response["result"],"faction",fixture["rootId"])
            root_tab_key=f"t-tab-{root_focus['activeTabId']}"
            common.wait(lambda:any(r["id"]==root_tab_key and r["name"]=="Root organization" for r in rows())
                and text("dossier-name-read")=="Root organization","root dossier matches acknowledged active tab")
            report["rootAdmissionEvidence"]={"workspaceApplyRequest":root_request,"workspaceApplyResponse":root_response,
                "focusedWorkspace":root_focus,"exactTabKey":root_tab_key}
            open_root_panel()
            base_wire=len(wire());report["navigationEvidence"]=[]
            tree1=rows();names1=[r["name"] for r in tree1 if r["id"].startswith("faction-subfaction-")]
            assert len([r for r in tree1 if r["id"].startswith("faction-subfaction-")])==25,tree1
            assert sum("PRIVATE_TWIN_UNIT" in s for s in names1)==2,names1
            buttons={r["id"]:r["name"] for r in tree1 if r["id"].startswith("faction-subfaction-")}
            rendered_page1={child_id for child_id in fixture["children"] if sum(child_id in label for label in buttons.values())==1}
            assert rendered_page1==set(fixture["children"][:25]),(rendered_page1,buttons)
            assert sum(fixture["sameNameIds"][0] in label for label in buttons.values())==1
            assert sum(fixture["sameNameIds"][1] in label for label in buttons.values())==1
            assert not any("PRIVATE_GRANDCHILD_CANARY" in n or "PRIVATE_ALLY_ONLY_CANARY" in n for n in buttons.values())
            assert enabled("faction-subfactions-next")
            capture(gm_wid,"gm-subfactions-page1");(out/"gm-page1-tree.json").write_text(json.dumps(tree1,indent=2))
            # Each row action must yield exactly one accepted workspace Open and
            # one exact faction.get request. Same-name rows prove IDs disambiguate.
            for i in (0,1):
                evidence=navigate(f"faction-subfaction-{i}",fixture["sameNameIds"][i])
                slug=f"same-name-{i}"
                tree=evidence.pop("focusedTree")
                (out/f"focused-{slug}-tree.json").write_text(json.dumps(tree,indent=2));capture(gm_wid,f"focused-{slug}")
                evidence["focusedTreeFile"]=f"focused-{slug}-tree.json";evidence["focusedScreenshot"]=f"focused-{slug}.png"
                report["navigationEvidence"].append(evidence)
                click_root_tab();open_root_panel()
            click_key("faction-subfactions-next")
            def exact_second_page():
                current=rows(); buttons=[r for r in current if r["id"].startswith("faction-subfaction-")]
                return current if len(buttons)==3 and all(any(child_id in r["name"] for r in buttons) for child_id in fixture["children"][25:]) else None
            page2=common.wait(exact_second_page,"exact second sub-faction page");rows2={r["id"]:r["name"] for r in page2 if r["id"].startswith("faction-subfaction-")}
            assert len(rows2)==3 and fixture["archivedChildId"] in json.dumps(rows2),rows2
            rendered_page2={child_id for child_id in fixture["children"] if sum(child_id in label for label in rows2.values())==1}
            assert rendered_page2==set(fixture["children"][25:]),(rendered_page2,rows2)
            assert "archived" in next(v for v in rows2.values() if fixture["archivedChildId"] in v).lower(),rows2
            assert not any("PRIVATE_GRANDCHILD_CANARY" in n or "PRIVATE_ALLY_ONLY_CANARY" in n for n in rows2.values())
            capture(gm_wid,"gm-subfactions-page2");(out/"gm-page2-tree.json").write_text(json.dumps(page2,indent=2))
            evidence=navigate("faction-subfaction-2",fixture["archivedChildId"])
            tree=evidence.pop("focusedTree")
            assert any("Archived record" in r["name"] for r in tree),tree
            (out/"focused-archived-child-tree.json").write_text(json.dumps(tree,indent=2));capture(gm_wid,"focused-archived-child")
            evidence["focusedTreeFile"]="focused-archived-child-tree.json";evidence["focusedScreenshot"]="focused-archived-child.png"
            report["navigationEvidence"].append(evidence)
            common.wait(lambda:"Archived record" in json.dumps(rows()),"archived child opens read-only")
            click_root_tab();open_root_panel();click_key("faction-subfactions-next")
            before_nav_mutations=[x for x in wire()[base_wire:] if x["phase"]=="sent" and x["request"].get("method") in ("campaign.save","faction.affiliation.set","faction.structure.set","faction.update","faction.create","campaign.update")]
            assert not before_nav_mutations,before_nav_mutations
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
            # Keep full request IDs and correlation evidence in the report.
            report["workspaceApplyCount"]=len(sent("workspace.apply"));report["factionGetCount"]=len(sent("faction.get"));report["campaignSaveCount"]=len(sent("campaign.save"));report["directChildCount"]=len(fixture["children"]);report["pageSizes"]=[25,3];report["campaignMutationCounts"]={m:len(sent(m)) for m in ("faction.structure.set","faction.affiliation.set","faction.update","faction.create","campaign.update")}
            report["playerTreeSha256"]=hashlib.sha256(after_text.encode()).hexdigest()
            report["treeReadRetryCount"]=len(tree_read_events)
            report["evidenceHashes"]={path.name:hashlib.sha256(path.read_bytes()).hexdigest() for path in sorted(out.iterdir()) if path.is_file() and (path.name in {"fixture.json","wire.jsonl","workspace-navigation-wire.json","gm-page1-tree.json","gm-page2-tree.json","player-before-tree.json","player-after-tree.json","held-player-before.png","held-player-after.png","gm-subfactions-page1.png","gm-subfactions-page2.png","focused-same-name-0.png","focused-same-name-1.png","focused-archived-child.png","focused-same-name-0-tree.json","focused-same-name-1-tree.json","focused-archived-child-tree.json","viewport-interactions.json","player-presentation-wire.json","tree-read-retries.json"} or path.name.startswith("tree-retry-"))}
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
    print(f"PASS: direct sub-faction pages, exact duplicate-name navigation, archived read-only history, no mutation, unchanged held Player: {out}")

if __name__=="__main__":main()
