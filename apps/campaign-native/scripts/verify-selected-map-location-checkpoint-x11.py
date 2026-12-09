#!/usr/bin/python3
"""Actual AT-SPI/X11 acceptance for selected Location map previews.

Synthetic package only. Uses one exact click/open/back per gesture, records paused
Player raster stability, and brackets preview actions in typed host wire evidence.
"""
import base64, copy, hashlib, io, json, os, select, subprocess, sys, tempfile, time
from pathlib import Path

SCRIPT_DIR = Path(__file__).resolve().parent
APP_CANDIDATE = Path(os.environ.get("CAMPAIGN_NATIVE_APP_DIR", SCRIPT_DIR.parent if SCRIPT_DIR.name == "scripts" else Path.cwd() / "apps/campaign-native")).resolve()
APP = APP_CANDIDATE if (APP_CANDIDATE / "scripts/presenter_mode_proof.py").is_file() else (Path.cwd() / "apps/campaign-native").resolve()
sys.path.insert(0, str(APP / "scripts"))
from gi.repository import Gio, GLib
from PIL import Image, ImageChops
from presenter_mode_proof import return_gm_after_play
from compact_evidence import capture_full_readback, exact_result

HOST = Path(os.environ.get("CAMPAIGN_HOST", APP.parent.parent / "target/debug/campaign")).resolve()
NATIVE = Path(os.environ.get("CAMPAIGN_NATIVE_BIN", APP / "target/debug/campaign-native")).resolve()
PROXY_MODE = bool(os.environ.get("CAMPAIGN_LOCATION_PREVIEW_PROXY"))
if PROXY_MODE:
    WIRE = Path(os.environ["CAMPAIGN_LOCATION_PREVIEW_WIRE"]).resolve()
    CLOSED = Path(os.environ["CAMPAIGN_LOCATION_PREVIEW_CLOSED"]).resolve()
else:
    OUT = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else Path(tempfile.mkdtemp(prefix="selected-map-location-x11-"))
    OUT.mkdir(parents=True, exist_ok=True)
    WORK = Path(tempfile.mkdtemp(prefix="synthetic-selected-location-", dir=OUT))
    PACKAGE = WORK / "Synthetic selected map location.campaign"
    WIRE = OUT / "wire.jsonl"

if PROXY_MODE:
    child = subprocess.Popen([os.environ["CAMPAIGN_REAL_HOST"], "serve"], stdin=subprocess.PIPE,
                             stdout=subprocess.PIPE, text=True)
    try:
        with WIRE.open("w", buffering=1) as log:
            try:
                for line in sys.stdin:
                    req = json.loads(line)
                    sent = dict(jsonrpc=req.get("jsonrpc"), requestId=req.get("id"), method=req["method"],
                                phase="sent", params=req["params"])
                    log.write(json.dumps(sent) + "\n")
                    child.stdin.write(line); child.stdin.flush()
                    response = child.stdout.readline()
                    if not response: break
                    row = json.loads(response)
                    details = capture_full_readback(child, req, row, ("campaign.open",))
                    ack = dict(jsonrpc=row.get("jsonrpc"), requestId=row.get("id"), method=req["method"],
                               phase="ack", ok="result" in row, **details)
                    if "result" in row: ack["result"] = row["result"]
                    if "error" in row: ack["error"] = row["error"]
                    log.write(json.dumps(ack) + "\n")
                    sys.stdout.write(response); sys.stdout.flush()
            finally:
                log.flush()
    finally:
        try: child.stdin.close()
        except BrokenPipeError: pass
        exit_code = child.wait(timeout=15)
        CLOSED.write_text(json.dumps(dict(childExitCode=exit_code, closed=True)) + "\n")
    raise SystemExit(0)

A = "org.a11y.atspi.Accessible"
ACTION = "org.a11y.atspi.Action"
COMPONENT = "org.a11y.atspi.Component"
TEXT = "org.a11y.atspi.Text"
PROPERTIES = "org.freedesktop.DBus.Properties"
DBUS = "org.freedesktop.DBus"
DBUS_PATH = "/org/freedesktop/DBus"
REGISTRY = ("org.a11y.atspi.Registry", "/org/a11y/atspi/accessible/root")
ENABLED, FOCUSED = 8, 12
PROCESSES, LOGS = [], []


def host_seed():
    image = Image.new("RGB", (400, 300), "#52776a")
    buf = io.BytesIO(); image.save(buf, format="PNG")
    with subprocess.Popen([str(HOST), "serve"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True) as p:
        revision = serial = 0
        def call(method, **params):
            nonlocal revision, serial
            serial += 1
            p.stdin.write(json.dumps(dict(jsonrpc="2.0", id=serial, method=method, params=params)) + "\n")
            p.stdin.flush(); row = json.loads(p.stdout.readline())
            assert row.get("id") == serial and "result" in row, row
            result = row["result"]
            if isinstance(result, dict): revision = result.get("revision", revision)
            return result
        def edit(method, **params): return call(method, expectedRevision=revision, **params)
        cid = edit("campaign.new", name="Synthetic selected-location preview")["campaign"]["id"]
        parent = edit("location.create", name="Old Quay")["location"]
        harbor = edit("location.create", name="Harbor")["location"]
        harbor["parentId"] = parent["id"]
        harbor = edit("location.update", location=harbor)["location"]
        child = edit("location.create", name="Pier")["location"]
        child["parentId"] = harbor["id"]
        edit("location.update", location=child)
        other_parent = edit("location.create", name="South Inlet")["location"]
        duplicate = edit("location.create", name="Harbor")["location"]
        duplicate["parentId"] = other_parent["id"]
        edit("location.update", location=duplicate)
        archived = edit("location.create", name="ARCHIVED_TARGET_CANARY")["location"]
        prepared = call("asset.prepareImage", base64=base64.b64encode(buf.getvalue()).decode())
        map_record = edit("map.create", name="Synthetic location chart", kind="City",
                         image=dict(type="img", url=prepared["dataUrl"]), width=400, height=300,
                         locationIds=[harbor["id"], duplicate["id"], archived["id"]], party=None,
                         pins=[
                             dict(id="PIN_ACTIVE", x=.25, y=.5, locationId=harbor["id"],
                                  label="PRIVATE_PIN_LABEL_CANARY", destinationMapId=None),
                             dict(id="PIN_DUPLICATE_NAME", x=.75, y=.5, locationId=duplicate["id"],
                                  label="PRIVATE_SECOND_PIN_CANARY", destinationMapId=None),
                             dict(id="PIN_ARCHIVED_TARGET", x=.5, y=.5, locationId=archived["id"],
                                  label="PRIVATE_ARCHIVED_PIN_CANARY", destinationMapId=None),
                         ])["map"]
        edit("record.archive", target=dict(kind="location", id=archived["id"]))
        edit("campaign.save", path=str(PACKAGE))
        ws = call("workspace.status")
        def workspace_action(action):
            nonlocal ws
            ws = call("workspace.apply", campaignId=cid,
                      expectedWorkspaceRevision=ws["workspaceRevision"], action=action)
            return ws
        workspace_action(dict(kind="open", destination=dict(kind="record", recordKind="map", recordId=map_record["id"])))
        workspace_action(dict(kind="saveLayout"))
        baseline = call("campaign.inspect")["campaign"]
        p.stdin.close(); assert p.wait(timeout=10) == 0
    return cid, {"map": map_record["id"], "harbor": harbor["id"], "duplicate": duplicate["id"],
                 "archived": archived["id"]}, baseline


def connect(address):
    return Gio.DBusConnection.new_for_address_sync(address,
        Gio.DBusConnectionFlags.AUTHENTICATION_CLIENT | Gio.DBusConnectionFlags.MESSAGE_BUS_CONNECTION,
        None, None)


def call(conn, ref, interface, method, args=None, timeout=3000):
    return conn.call_sync(*ref, interface, method, args, None, Gio.DBusCallFlags.NONE, timeout, None).unpack()


def props(conn, ref, interface=A):
    return call(conn, ref, PROPERTIES, "GetAll", GLib.Variant("(s)", (interface,)))[0]


def children(conn, ref): return [tuple(c) for c in call(conn, ref, A, "GetChildren")[0]]

def states(conn, ref):
    words = call(conn, ref, A, "GetState")[0]
    return [32*i+j for i,w in enumerate(words) for j in range(32) if w & (1 << j)]


def node(conn, ref):
    p = props(conn, ref); interfaces = call(conn, ref, A, "GetInterfaces")[0]
    row = dict(ref=tuple(ref), name=p.get("Name", ""), id=p.get("AccessibleId", ""),
               states=states(conn, ref), interfaces=interfaces,
               role=call(conn, ref, A, "GetRole")[0])
    if ACTION in interfaces:
        count = props(conn, ref, ACTION)["NActions"]
        row["actions"] = [call(conn, ref, ACTION, "GetName", GLib.Variant("(i)", (i,)))[0] for i in range(count)]
    if TEXT in interfaces:
        row["text"] = call(conn, ref, TEXT, "GetText", GLib.Variant("(ii)", (0, -1)))[0]
    return row


def tree(conn, root):
    result=[]; seen=set()
    def walk(ref, depth=0):
        assert ref not in seen and len(seen)<4000 and depth<80
        seen.add(ref); result.append(node(conn, ref))
        for child in children(conn, ref): walk(child, depth+1)
    walk(root); return result


def wait(fn, description, seconds=30):
    deadline=time.monotonic()+seconds
    while time.monotonic()<deadline:
        try:
            if value:=fn(): return value
        except (GLib.Error, AssertionError, IndexError, KeyError, OSError): pass
        time.sleep(.12)
    raise AssertionError("Timed out: "+description)


def spawn(env, argv, **kwargs):
    p=subprocess.Popen(argv, env=env, **kwargs); PROCESSES.append(p); return p

def startup(p):
    ready,_,_=select.select([p.stdout],[],[],10); assert ready, p.args
    return p.stdout.readline().strip()

def log(name):
    f=(OUT/name).open("w"); LOGS.append(f); return f


def main():
    cid, ids, baseline = host_seed()
    (OUT/"campaign-before.json").write_text(json.dumps(baseline,indent=2,ensure_ascii=False)+"\n")
    hashes=dict(host=hashlib.sha256(HOST.read_bytes()).hexdigest(), native=hashlib.sha256(NATIVE.read_bytes()).hexdigest())
    with tempfile.TemporaryDirectory(prefix="selected-location-private-xdg-", ignore_cleanup_errors=True) as private:
        root=Path(private)
        for name in ("runtime","cache","config","data","home"): (root/name).mkdir(mode=0o700)
        env=dict(os.environ, XDG_RUNTIME_DIR=str(root/"runtime"), XDG_CACHE_HOME=str(root/"cache"),
                 XDG_CONFIG_HOME=str(root/"config"), XDG_DATA_HOME=str(root/"data"), HOME=str(root/"home"),
                 GSETTINGS_BACKEND="memory", NO_AT_BRIDGE="0")
        for name in ("DISPLAY","WAYLAND_DISPLAY","WAYLAND_SOCKET","XAUTHORITY","AT_SPI_BUS_ADDRESS",
                     "DBUS_SESSION_BUS_ADDRESS","DBUS_STARTER_ADDRESS","CAMPAIGN_DEVELOPMENT_FIXTURE_PATH"):
            env.pop(name,None)
        try:
            xvfb=spawn(env,[os.environ.get("CAMPAIGN_XVFB","Xvfb"),"-displayfd","1","-screen","0","3000x1800x24","-nolisten","tcp","-ac"],stdout=subprocess.PIPE,stderr=log("xvfb.log"),text=True)
            display=startup(xvfb); assert display.isdigit(); env["DISPLAY"]=":"+display
            bus=spawn(env,["dbus-daemon","--session","--nofork","--print-address=1"],stdout=subprocess.PIPE,stderr=log("dbus.log"),text=True)
            env["DBUS_SESSION_BUS_ADDRESS"]=startup(bus)
            session=connect(env["DBUS_SESSION_BUS_ADDRESS"]); bus_ref=("org.a11y.Bus","/org/a11y/bus")
            call(session,bus_ref,PROPERTIES,"Set",GLib.Variant("(ssv)",("org.a11y.Status","IsEnabled",GLib.Variant("b",True))))
            env["AT_SPI_BUS_ADDRESS"]=call(session,bus_ref,"org.a11y.Bus","GetAddress")[0]
            access=connect(env["AT_SPI_BUS_ADDRESS"]); children(access,("org.a11y.atspi.Registry","/org/a11y/atspi/accessible/root"))
            spawn(env,[os.environ.get("CAMPAIGN_X11_WM","xfwm4"),"--compositor=off","--replace"],stdout=log("wm.log"),stderr=subprocess.STDOUT)
            wait(lambda:"# 0x" in subprocess.run(["xprop","-root","_NET_SUPPORTING_WM_CHECK"],env=env,text=True,capture_output=True).stdout,"window manager")
            closed_marker=OUT/"wire-closed.json"
            env.update(CAMPAIGN_HOST=str(Path(__file__).resolve()),CAMPAIGN_REAL_HOST=str(HOST),
                       CAMPAIGN_LOCATION_PREVIEW_PROXY="1",CAMPAIGN_LOCATION_PREVIEW_WIRE=str(WIRE),
                       CAMPAIGN_LOCATION_PREVIEW_CLOSED=str(closed_marker))
            native=spawn(env,[str(NATIVE),str(PACKAGE)],stdout=log("native.log"),stderr=subprocess.STDOUT)
            def app_ref():
                for ref in children(access,("org.a11y.atspi.Registry","/org/a11y/atspi/accessible/root")):
                    pid=call(access,("org.freedesktop.DBus","/org/freedesktop/DBus"),"org.freedesktop.DBus","GetConnectionUnixProcessID",GLib.Variant("(s)",(ref[0],)))[0]
                    if pid==native.pid:return ref
            app=wait(app_ref,"native accessibility app")
            def window_ref(title):
                refs=children(access,app)
                return next((ref for ref in refs if props(access,ref).get("Name")==title),None)
            gm=wait(lambda:window_ref("Campaign Manager"),"GM window")
            def xid(title):
                result=subprocess.run([os.environ.get("CAMPAIGN_XDOTOOL","xdotool"),"search","--onlyvisible","--name",f"^{title}$"],env=env,text=True,capture_output=True,check=True)
                found=result.stdout.splitlines();assert len(found)==1,(title,found);return found[0]
            gm_xid=xid("Campaign Manager")
            xdotool=os.environ.get("CAMPAIGN_XDOTOOL","xdotool")
            subprocess.run([xdotool,"windowsize",gm_xid,"1600","1500"],env=env,check=True)
            subprocess.run([xdotool,"windowmove",gm_xid,"10","10"],env=env,check=True)
            subprocess.run([xdotool,"windowactivate","--sync",gm_xid],env=env,check=True)
            gm_id=props(access,gm).get("AccessibleId")
            def gm_rows():
                # Workspace remounts can destroy an AT-SPI child between
                # GetChildren and GetInterfaces. Retry the read-only tree walk;
                # action admission below compares the live target semantically.
                def current_tree():
                    try:return tree(access,gm)
                    except (GLib.Error,AssertionError,IndexError,KeyError,OSError):return None
                return wait(current_tree,"fresh current GM accessibility tree",seconds=15)
            def keyed(key):
                def unique():
                    matches=[r for r in gm_rows() if r["id"]==key]
                    return matches[0] if len(matches)==1 else None
                return wait(unique,"unique current ref: "+key)
            def click(key):
                previous=[None,0]
                expected_names={"map-open-pin-location":"Open linked location",
                                "workspace-back":"Back"}
                expected_name=expected_names.get(key)
                def current_enabled_stable():
                    rows=gm_rows()
                    matches=[r for r in rows if r["id"]==key]
                    if len(matches)!=1:return None
                    row=matches[0]
                    if ENABLED not in row["states"] or "click" not in row.get("actions",[]):return None
                    if expected_name is not None and row["name"]!=expected_name:return None
                    semantic=(tuple(row["ref"]),row["id"],row["name"],row["role"],tuple(row.get("actions",())),ENABLED in row["states"])
                    if semantic==previous[0]:previous[1]+=1
                    else:previous[:]=[semantic,1]
                    return row if previous[1]>=2 else None
                r=wait(current_enabled_stable,key+" stable unique current enabled semantic ref")
                i=r["actions"].index("click")
                assert call(access,r["ref"],ACTION,"DoAction",GLib.Variant("(i)",(i,)))[0]
            def all_text(rows):return "\n".join(" ".join(x for x in (r.get("name",""),r.get("text","")) if x) for r in rows)
            def capture_gm(name):
                rows=gm_rows()
                (OUT/(name+".json")).write_text(json.dumps(rows,indent=2,ensure_ascii=False))
                subprocess.run(["import","-window",gm_xid,str(OUT/(name+".png"))],env=env,check=True)
            def preview_text():
                # The map preview subtree is remounted on each pointer selection.
                # Read a fresh unique subtree and require identical consecutive
                # snapshots before any assertion; transient AT-SPI UnknownObject
                # during the remount is a retryable observation, never a gesture retry.
                previous=[None,0]
                def read_once():
                    refs=[r["ref"] for r in gm_rows() if r["id"]=="map-selected-location-preview"]
                    if len(refs)!=1:return None
                    seen=set(); parts=[]
                    def descend(ref,depth=0):
                        assert ref not in seen and len(seen)<128 and depth<12
                        seen.add(ref); current=node(access,ref)
                        parts.extend(x for x in (current.get("name",""),current.get("text","")) if x)
                        for child in children(access,ref): descend(child,depth+1)
                    descend(refs[0]); return "\n".join(parts)
                def stable():
                    try:value=read_once()
                    except (GLib.Error,AssertionError,IndexError,KeyError,OSError):return None
                    if value is None:return None
                    if value==previous[0]:previous[1]+=1
                    else:previous[:]=[value,1]
                    return value if previous[1]>=2 else None
                return wait(stable,"stable unique selected-location preview subtree",seconds=15)
            def current_workspace():
                for r in reversed([json.loads(x) for x in WIRE.read_text().splitlines() if x.endswith("}")]):
                    if r["phase"]=="ack" and r["ok"] and r["method"] in ("workspace.status","workspace.apply"):
                        return r["result"]
            def active_tab():
                w=current_workspace(); t=w["state"]["working"]["tree"]
                return next(tab for tab in t["tabs"] if tab["id"]==t["activeTab"])
            def find_tab(tree, tab_id):
                if tree["kind"]=="pane":
                    return next((tab for tab in tree["tabs"] if tab["id"]==tab_id),None)
                return find_tab(tree["first"],tab_id) or find_tab(tree["second"],tab_id)
            def workspace_pairs(rows):
                return [(sent,ack) for sent,ack in zip(rows[::2],rows[1::2],strict=True)
                        if sent["phase"]=="sent" and ack["phase"]=="ack"
                        and sent["method"]==ack["method"]=="workspace.apply"]
            def expected_position_ack(before, pane_id, tab_id, position):
                expected=copy.deepcopy(before)
                expected["workspaceRevision"]+=1
                expected["persisted"]=True
                state=expected["state"]
                tree=state["working"]["tree"]
                tab=find_tab(tree,tab_id)
                assert tab is not None and tab["id"]==tab_id
                tab["position"]=copy.deepcopy(position)
                raw_tab=copy.deepcopy(tab)
                destination=raw_tab["destination"]
                for key in ("history","recentlyClosed"):
                    for visit in state[key]:
                        if visit["layoutId"]==state["activeLayout"] and visit["tab"]["destination"]==destination:
                            visit["paneId"]=pane_id
                            visit["tab"]=copy.deepcopy(raw_tab)
                layout=next(item for item in state["layouts"] if item["id"]==state["activeLayout"])
                expected["layoutDirty"]=(state["working"]!=layout["saved"])
                return expected
            def active_destination():return active_tab()["destination"]
            wait(lambda:keyed("open-campaign"),"campaign open control"); click("open-campaign")
            def package_open_ack():
                rows=[json.loads(x) for x in WIRE.read_text().splitlines() if x.endswith("}")]
                return next((r for r in rows if r["phase"]=="ack" and r["method"]=="campaign.open" and r["ok"]),None)
            package_ack=wait(package_open_ack,"exact synthetic package-open acknowledgement")
            assert exact_result(package_ack)["campaign"]["id"]==cid,package_ack
            assert sum(r["phase"]=="sent" and r["method"]=="campaign.open"
                       for r in (json.loads(x) for x in WIRE.read_text().splitlines() if x.endswith("}")))==1
            wait(lambda:keyed("stage-map") and ENABLED in keyed("stage-map")["states"],"staged map controls")
            click("stage-map")
            wait(lambda:keyed("play") and ENABLED in keyed("play")["states"],"Play ready"); click("play")
            player=wait(lambda:next((r for r in children(access,app) if props(access,r).get("Name")=="Player preview"),None),"Player window")
            player_id=xid("Player preview")
            subprocess.run([os.environ.get("CAMPAIGN_XDOTOOL","xdotool"),"windowmove",player_id,"1700","30"],env=env,check=True)
            subprocess.run([os.environ.get("CAMPAIGN_XDOTOOL","xdotool"),"windowactivate","--sync",gm_xid],env=env,check=True)
            return_gm_after_play(access,gm)
            wait(lambda:keyed("pause") and ENABLED in keyed("pause")["states"],"Pause ready"); click("pause")
            wait(lambda:any(r["method"]=="presentation.pause" and r["phase"]=="ack" and r["ok"] for r in (json.loads(x) for x in WIRE.read_text().splitlines())),"paused acknowledgement")
            # return_gm_after_play restores the editing window while the Player keeps its held frame.
            held_before=OUT/"held-before.png"
            def capture_player(path):
                x,y,w,h=call(access,player,COMPONENT,"GetExtents",GLib.Variant("(u)",(0,)))[0]
                assert w>0 and h>0,(x,y,w,h)
                subprocess.run(["import","-window",player_xid(player),str(path)],env=env,check=True)
            def player_xid(ref):
                return player_id
            capture_player(held_before)
            held_status=next(r for r in reversed([json.loads(x) for x in WIRE.read_text().splitlines() if x.endswith("}")])
                             if r["phase"]=="ack" and r["method"] in ("presentation.pause","presentation.status")
                             and r.get("result",{}).get("status")=="paused")
            assert held_status["result"]["status"]=="paused"
            live_before=held_status["result"]["live"]
            paused_before=held_status["result"]
            before_wire_count=len([x for x in WIRE.read_text().splitlines() if x.endswith("}")])
            def map_rect():
                r=keyed("gm-map-canvas-image"); assert COMPONENT in r["interfaces"]
                x,y,w,h=call(access,r["ref"],COMPONENT,"GetExtents",GLib.Variant("(u)",(0,)))[0]
                assert w>100 and h>100,(x,y,w,h)
                return x,y,w,h
            rect=wait(map_rect,"current map image extents")
            gesture_rects=[]
            def pin_click(nx):
                subprocess.run([os.environ.get("CAMPAIGN_XDOTOOL","xdotool"),"windowactivate","--sync",gm_xid],env=env,check=True)
                current_rect=wait(map_rect,"current exact map artwork ref")
                wait(lambda:map_rect()==current_rect,"stable same map image bounds")
                gesture_rects.append(current_rect)
                x,y,w,h=current_rect
                px=int(x+nx*w);py=int(y+.5*h)
                subprocess.run([os.environ.get("CAMPAIGN_XDOTOOL","xdotool"),"mousemove",str(px),str(py)],env=env,check=True)
                subprocess.run([os.environ.get("CAMPAIGN_XDOTOOL","xdotool"),"click","1"],env=env,check=True)
            pin_click(.25)
            wait(lambda:all(value in preview_text() for value in ("Selected location","Harbor","Old Quay","Pier")),
                 "exact active pin preview subtree")
            assert "PRIVATE_PIN_LABEL_CANARY" not in preview_text()
            capture_gm("preview-active")
            current_map=active_destination(); assert current_map.get("recordId")==ids["map"]
            source_workspace_before=copy.deepcopy(current_workspace())
            selected_tab_before=active_tab()
            source_tab_id=selected_tab_before["id"]
            source_pane_id=source_workspace_before["state"]["working"]["focusedPane"]
            position_before=copy.deepcopy(selected_tab_before["position"])
            assert position_before.get("selectedPinId") is None
            camera_before=position_before["camera"]
            selection_before=preview_text()
            assert all(value in selection_before for value in ("Harbor","Old Quay","Pier")),selection_before
            def open_actions_for(target_id):
                return [r["params"]["action"] for r in (json.loads(x) for x in WIRE.read_text().splitlines() if x.endswith("}"))
                        if r["phase"]=="sent" and r["method"]=="workspace.apply"
                        and r["params"].get("action",{}).get("kind")=="open"
                        and r["params"]["action"].get("destination",{}).get("recordId")==target_id]
            selection_only_rows=[json.loads(x) for x in WIRE.read_text().splitlines() if x.endswith("}")]
            assert current_workspace()==source_workspace_before
            assert not any(r["phase"]=="sent" and r["method"]=="workspace.apply"
                           and r["params"].get("action",{}).get("kind")=="setPosition"
                           for r in selection_only_rows),"preview-only physical selection checkpointed position"
            prior_location_opens=len(open_actions_for(ids["harbor"]))
            before_open_rows=len(selection_only_rows)
            click("map-open-pin-location")
            wait(lambda:active_destination()==dict(kind="record",recordKind="location",recordId=ids["harbor"]),"exact Harbor dossier")
            assert len(open_actions_for(ids["harbor"]))==prior_location_opens+1
            after_open_rows=[json.loads(x) for x in WIRE.read_text().splitlines() if x.endswith("}")]
            open_slice=after_open_rows[before_open_rows:]
            open_pairs=workspace_pairs(open_slice)
            assert len(open_pairs)==2,[(a["params"].get("action"),b.get("error")) for a,b in open_pairs]
            set_sent,set_ack=open_pairs[0]
            open_sent,open_ack=open_pairs[1]
            set_action=set_sent["params"]["action"]
            assert set_action["kind"]=="setPosition" and set_action["tabId"]==source_tab_id,set_action
            expected_position=copy.deepcopy(position_before);expected_position["selectedPinId"]="PIN_ACTIVE"
            assert set_action["position"]==expected_position,(set_action["position"],expected_position)
            assert set_ack["ok"] and set_ack["result"]==expected_position_ack(
                source_workspace_before,source_pane_id,source_tab_id,expected_position)
            assert open_sent["params"]["action"]["kind"]=="open"
            assert open_sent["params"]["action"]["destination"]==dict(
                kind="record",recordKind="location",recordId=ids["harbor"])
            assert open_ack["ok"] and open_sent["requestId"]>set_sent["requestId"]
            checkpoint_status=set_ack["result"]
            assert checkpoint_status["state"]["historyIndex"]==source_workspace_before["state"]["historyIndex"]
            assert len(checkpoint_status["state"]["history"])==len(source_workspace_before["state"]["history"])
            map_history=[v for v in checkpoint_status["state"]["history"]
                         if v["layoutId"]==checkpoint_status["state"]["activeLayout"]
                         and v["tab"]["destination"]==current_map]
            assert len(map_history)==1 and map_history[0]["tab"]["position"]==expected_position
            capture_gm("location-open")
            before_back_rows=len(after_open_rows)
            click("workspace-back")
            wait(lambda:active_destination()==current_map,"Back to same map")
            after_back_rows=[json.loads(x) for x in WIRE.read_text().splitlines() if x.endswith("}")]
            back_pairs=workspace_pairs(after_back_rows[before_back_rows:])
            assert len(back_pairs)==1,[(a["params"].get("action"),b.get("error")) for a,b in back_pairs]
            back_sent,back_ack=back_pairs[0]
            assert back_sent["params"]["action"]==dict(kind="navigate",direction="back",disposition=None)
            assert back_ack["ok"]
            assert back_ack["result"]["state"]["historyIndex"]==source_workspace_before["state"]["historyIndex"]
            assert len(back_ack["result"]["state"]["history"])==len(checkpoint_status["state"]["history"])+1
            wait(lambda:all(value in preview_text() for value in ("Harbor","Old Quay","Pier")),"selected preview restored")
            def map_and_camera_restored():
                tab=active_tab()
                return tab if tab["destination"]==current_map and tab["position"]["camera"]==camera_before else None
            restored_tab=wait(map_and_camera_restored,"exact map camera restored")
            assert restored_tab["position"]==expected_position
            selection_after=preview_text()
            assert selection_after==selection_before,(selection_before,selection_after)
            rect_after=wait(map_rect,"map artwork bounds after Back")
            capture_gm("map-back")
            before_duplicate_rows=[json.loads(x) for x in WIRE.read_text().splitlines() if x.endswith("}")]
            pin_click(.75)
            wait(lambda:all(value in preview_text() for value in ("Harbor","South Inlet")),"duplicate-name target resolved by ID")
            duplicate_rows=[json.loads(x) for x in WIRE.read_text().splitlines() if x.endswith("}")]
            assert not any(r["phase"]=="sent" and r["method"]=="workspace.apply"
                           for r in duplicate_rows[len(before_duplicate_rows):]),"duplicate-name preview mutated workspace"
            assert "Old Quay" not in preview_text()
            capture_gm("preview-duplicate-name")
            before_archived_preview_rows=[json.loads(x) for x in WIRE.read_text().splitlines() if x.endswith("}")]
            pin_click(.5)
            wait(lambda:"Linked location is unavailable or archived." in all_text(gm_rows()),"archived target unavailable preview")
            after_archived_preview_rows=[json.loads(x) for x in WIRE.read_text().splitlines() if x.endswith("}")]
            assert not any(r["phase"]=="sent" and r["method"]=="workspace.apply"
                           for r in after_archived_preview_rows[len(before_archived_preview_rows):]),"archived pin preview mutated workspace"
            before_archived_open_rows=after_archived_preview_rows
            before_archived_open=sum(1 for r in before_archived_open_rows
                                     if r["phase"]=="sent" and r["method"]=="workspace.apply")
            set_positions_before_archive=sum(1 for r in before_archived_open_rows
                if r["phase"]=="sent" and r["method"]=="workspace.apply"
                and r["params"].get("action",{}).get("kind")=="setPosition")
            # Existing navigation action remains present; its state-level exact archive check rejects it.
            click("map-open-pin-location")
            wait(lambda:"Linked record is unavailable or archived." in all_text(gm_rows()),"archived target navigation rejected")
            assert active_destination()==current_map
            after_archived_open=sum(1 for r in (json.loads(x) for x in WIRE.read_text().splitlines() if x.endswith("}"))
                                    if r["phase"]=="sent" and r["method"]=="workspace.apply")
            assert after_archived_open==before_archived_open
            archived_rows=[json.loads(x) for x in WIRE.read_text().splitlines() if x.endswith("}")]
            assert sum(1 for r in archived_rows if r["phase"]=="sent" and r["method"]=="workspace.apply"
                and r["params"].get("action",{}).get("kind")=="setPosition")==set_positions_before_archive
            assert "Linked record is unavailable or archived." in all_text(gm_rows())
            assert "ARCHIVED_TARGET_CANARY" not in preview_text()
            capture_gm("preview-archived-target")
            # Separate Player tree never mounts the private preview.
            player_rows=tree(access,player)
            assert not any(r["id"]=="map-selected-location-preview" for r in player_rows)
            player_tree_json=json.dumps(player_rows,ensure_ascii=False)
            for secret in ("PRIVATE_PIN_LABEL_CANARY","PRIVATE_SECOND_PIN_CANARY","PRIVATE_ARCHIVED_PIN_CANARY",
                           "PIN_ACTIVE","PIN_DUPLICATE_NAME","PIN_ARCHIVED_TARGET"):
                assert secret not in player_tree_json,secret
            capture_player(OUT/"held-after.png")
            with Image.open(held_before) as a, Image.open(OUT/"held-after.png") as b:
                assert a.size==b.size and ImageChops.difference(a.convert("RGB"),b.convert("RGB")).getbbox() is None
            # Preserve this exact paused checkpoint before teardown; no independent host
            # connection is started while the native writer remains active.
            wire=[json.loads(x) for x in WIRE.read_text().splitlines() if x.endswith("}")]
            paused=[r for r in wire if r["phase"]=="ack" and r["ok"]
                    and r["method"] in ("presentation.pause","presentation.status")
                    and r.get("result",{}).get("status")=="paused"]
            assert paused and paused[-1]["result"]["live"]==live_before
            assert paused[-1]["result"]["next"]==live_before
            preview_end=len(wire)
            setup=wire[:before_wire_count]; post=wire[before_wire_count:preview_end]
            def sent_count(rows,method):
                return sum(r["phase"]=="sent" and r["method"]==method for r in rows)
            assert [sent_count(setup,m) for m in ("presentation.stage","presentation.play","presentation.pause")] == [1,1,1]
            assert all(sent_count(post,m)==0 for m in ("presentation.stage","presentation.play","presentation.pause","presentation.resume","presentation.stop"))
            open_actions=open_actions_for(ids["harbor"])
            assert sum(a["destination"]==dict(kind="record",recordKind="location",recordId=ids["harbor"]) for a in open_actions)==prior_location_opens+1
            post_actions=[r["params"]["action"] for r in after_back_rows[before_open_rows:]
                          if r["phase"]=="sent" and r["method"]=="workspace.apply"]
            assert [action["kind"] for action in post_actions]==["setPosition","open","navigate"],post_actions
            assert post_actions[0]["position"]["selectedPinId"]=="PIN_ACTIVE"
            assert post_actions[1]["destination"]==dict(kind="record",recordKind="location",recordId=ids["harbor"])
            assert post_actions[2]["direction"]=="back"
            assert all(a["destination"].get("recordId")!=ids["archived"] for a in open_actions)
            preview_mutations={"campaign.save","map.update","map.create","record.archive","asset.import",
                               "presentation.stage","presentation.play","presentation.pause","presentation.resume","presentation.stop"}
            forbidden=[r for r in post if r["phase"]=="sent" and r["method"] in preview_mutations]
            assert not forbidden,forbidden
            (OUT/"paused-checkpoint.json").write_text(json.dumps(dict(status="paused",response=paused_before,
                responseAfterPreview=paused[-1]["result"],wireRows=preview_end,
                heldRasterSha256=hashlib.sha256(held_before.read_bytes()).hexdigest()),indent=2)+"\n")

            # Presenter Stop is explicitly separated as teardown after the paused
            # raster comparison, then the GUI writer and proxy are closed.
            click("stop")
            wait(lambda:any(r["phase"]=="ack" and r["method"]=="presentation.stop" and r["ok"]
                            for r in (json.loads(x) for x in WIRE.read_text().splitlines() if x.endswith("}"))),"Stop acknowledgement")
            wait(lambda:window_ref("Player preview") is None,"Player window closed")
            stop_row=next(r for r in reversed([json.loads(x) for x in WIRE.read_text().splitlines() if x.endswith("}")])
                          if r["phase"]=="ack" and r["method"]=="presentation.stop")
            assert stop_row["result"]["status"]=="stopped"
            preview_wire=[json.loads(x) for x in WIRE.read_text().splitlines() if x.endswith("}")]
            native.terminate(); native.wait(timeout=10)
            wait(lambda:closed_marker.is_file(),"host proxy closed wire")
            closed=json.loads(closed_marker.read_text()); assert closed==dict(childExitCode=0,closed=True),closed
            wire_text=WIRE.read_text()
            assert wire_text.endswith("\n"),"wire did not close on a complete record"
            wire=[json.loads(x) for x in wire_text.splitlines()]
            assert len(wire)%2==0,wire[-4:]
            errors=[]
            for sent,ack in zip(wire[::2],wire[1::2],strict=True):
                assert sent["phase"]=="sent" and ack["phase"]=="ack"
                assert sent["jsonrpc"]==ack["jsonrpc"]=="2.0"
                assert sent["requestId"]==ack["requestId"] and sent["method"]==ack["method"],(sent,ack)
                assert ("result" in ack) != ("error" in ack),ack
                if "error" in ack: errors.append(dict(id=ack["requestId"],method=ack["method"],error=ack["error"]))
            assert not errors,errors
            final_size=WIRE.stat().st_size;time.sleep(.15);assert WIRE.stat().st_size==final_size
            closed_hash=hashlib.sha256(wire_text.encode()).hexdigest()

            # Independent package/Presenter readback starts only after native and
            # its host pipe have both terminated.
            readback="".join(json.dumps(dict(method=m,params=p))+"\n" for m,p in [
                ("campaign.open",dict(path=str(PACKAGE),expectedRevision=0)),("campaign.inspect",{}),
                ("presentation.status",{}),("presentation.live",{})])
            rows=[json.loads(x) for x in subprocess.check_output([str(HOST),"run"],input=readback,text=True).splitlines()]
            assert all("result" in r for r in rows),rows
            assert rows[1]["result"]["campaign"]==baseline
            (OUT/"independent-readback.json").write_text(json.dumps([r["result"] for r in rows],indent=2,ensure_ascii=False)+"\n")
            (OUT/"campaign-after-close.json").write_text(json.dumps(rows[1]["result"]["campaign"],indent=2,ensure_ascii=False)+"\n")
            assert rows[2]["result"]["status"]=="stopped" and rows[3]["result"] is None
            desc=json.loads(subprocess.check_output([str(HOST),"run"],input=json.dumps(dict(method="system.describe",params={}))+"\n",text=True))['result']
            setup=wire[:before_wire_count]; post_preview=wire[before_wire_count:preview_end]; teardown=wire[preview_end:]
            assert sent_count(teardown,"presentation.stop")==1
            assert sent_count(post_preview,"presentation.stop")==0
            assert sent_count(post_preview,"campaign.save")==0 and sent_count(post_preview,"map.update")==0
            forbidden_names=set(desc["mutations"])-{"workspace.apply","presentation.heartbeat","recovery.autoCheckpoint"}
            forbidden=[r for r in post_preview if r["phase"]=="sent" and r["method"] in forbidden_names]
            assert not forbidden,forbidden
            brackets={
                "setup":{"rowStart":0,"rowEnd":before_wire_count,"methods":[r["method"] for r in setup if r["phase"]=="sent"]},
                "preview":{"rowStart":before_wire_count,"rowEnd":preview_end,"methods":[r["method"] for r in post_preview if r["phase"]=="sent"]},
                "teardown":{"rowStart":preview_end,"rowEnd":len(wire),"methods":[r["method"] for r in teardown if r["phase"]=="sent"]},
            }
            (OUT/"wire-brackets.json").write_text(json.dumps(brackets,indent=2)+"\n")
            final_result=dict(result="PASS",ids=ids,hashes=hashes,artworkBoundsInitial=rect,
                artworkBoundsAfterBack=rect_after,geometryByGesture=gesture_rects,
                positionBeforeOpen=position_before,positionAfterBack=restored_tab["position"],
                selectionBeforeBack=selection_before,selectionAfterBack=selection_after,
                sourceHistoryIndex=source_workspace_before["state"]["historyIndex"],
                sourceHistoryCount=len(source_workspace_before["state"]["history"]),
                checkpointHistoryIndex=checkpoint_status["state"]["historyIndex"],
                checkpointHistoryCount=len(checkpoint_status["state"]["history"]),
                backHistoryIndex=back_ack["result"]["state"]["historyIndex"],
                backHistoryCount=len(back_ack["result"]["state"]["history"]),
                setPositionAction=set_action,setupRows=before_wire_count,previewRows=preview_end-before_wire_count,
                teardownRows=len(wire)-preview_end,wireSha256=closed_hash,closedWire=closed,
                errorPayloads=errors,campaignRawSha256=hashlib.sha256(json.dumps(rows[1]["result"]["campaign"],sort_keys=True,separators=(",", ":")).encode()).hexdigest(),
                heldRasterSha256=hashlib.sha256(held_before.read_bytes()).hexdigest(),
                wireBrackets=brackets,evidence=str(OUT))
            (OUT/"final-result.json").write_text(json.dumps(final_result,indent=2)+"\n")
            print(json.dumps(final_result,indent=2))
        except Exception as error:
            failed=dict(result="FAIL",error=repr(error),evidence=str(OUT))
            try:
                if "gm_rows" in locals():
                    failure_rows=gm_rows()
                    (OUT/"failure-atspi.json").write_text(json.dumps(failure_rows,indent=2,ensure_ascii=False)+"\n")
                    subprocess.run(["import","-window",gm_xid,str(OUT/"failure-gm.png")],env=env,check=False)
                if WIRE.exists(): failed["wireTail"]=WIRE.read_text()[-20000:]
            except Exception as capture_error:
                failed["failureCaptureError"]=repr(capture_error)
            (OUT/"final-result.json").write_text(json.dumps(failed,indent=2)+"\n")
            raise
        finally:
            for p in reversed(PROCESSES):
                if p.poll() is None:p.terminate()
            for p in reversed(PROCESSES):
                try:p.wait(timeout=8)
                except subprocess.TimeoutExpired:p.kill();p.wait()
            for f in LOGS:f.close()

try:
    main()
except Exception as error:
    try:
        if not (OUT/"final-result.json").exists():
            (OUT/"final-result.json").write_text(json.dumps(dict(result="FAIL",error=repr(error),evidence=str(OUT)),indent=2)+"\n")
    except Exception:
        pass
    raise
