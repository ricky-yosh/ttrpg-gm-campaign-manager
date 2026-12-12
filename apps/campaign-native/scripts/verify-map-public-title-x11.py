#!/usr/bin/python3
"""Actual X11/AT-SPI acceptance for explicit map public titles.
Synthetic decorative map, typed real host and isolated private XDG environment.
One admitted action per gesture; retry observations only.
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
PROXY_MODE = bool(os.environ.get("CAMPAIGN_MAP_TITLE_PROXY"))
if PROXY_MODE:
    WIRE = Path(os.environ["CAMPAIGN_MAP_TITLE_WIRE"]).resolve()
    CLOSED = Path(os.environ["CAMPAIGN_MAP_TITLE_CLOSED"]).resolve()
else:
    OUT = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else Path(tempfile.mkdtemp(prefix="map-public-title-x11-"))
    OUT.mkdir(parents=True, exist_ok=True)
    WORK = Path(tempfile.mkdtemp(prefix="synthetic-map-title-", dir=OUT))
    PACKAGE = WORK / "Synthetic map title.campaign"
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
                    # Separate read-only verifier probes, not native wire
                    # actions. Same authoritative host while its pipe is open.
                    if "result" in row and req["method"] in ("campaign.open","map.visibility.setTitle","campaign.save"):
                        probes=[]
                        for method,params in (
                            ("campaign.inspect",{}),
                            ("map.get",{"mapId":os.environ["CAMPAIGN_MAP_TITLE_MAP_ID"]}),
                            ("playerLink.list",{}),
                            ("presentation.location",{"locationId":os.environ["CAMPAIGN_MAP_TITLE_LOCATION_ID"]}),
                            ("presentation.status",{}),
                            ("presentation.live",{}),
                        ):
                            query=dict(jsonrpc="2.0",id=f"title-proof-{req['id']}-{method}",method=method,params=params)
                            child.stdin.write(json.dumps(query)+"\n");child.stdin.flush()
                            receipt=json.loads(child.stdout.readline())
                            assert receipt.get("id")==query["id"] and receipt.get("jsonrpc")=="2.0" and "result" in receipt,receipt
                            probes.append(dict(request=query,response=receipt))
                        ack["verifierProbes"]=probes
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
EDITABLE_TEXT = "org.a11y.atspi.EditableText"
PROPERTIES = "org.freedesktop.DBus.Properties"
DBUS = "org.freedesktop.DBus"
DBUS_PATH = "/org/freedesktop/DBus"
REGISTRY = ("org.a11y.atspi.Registry", "/org/a11y/atspi/accessible/root")
EDITABLE, ENABLED, FOCUSED = 7, 8, 12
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
        cid = edit("campaign.new", name="Synthetic public map title")["campaign"]["id"]
        harbor = edit("location.create", name="Fictional Quay")["location"]
        edit("knowledge.set", target=dict(kind="location",id=harbor["id"]), state="known")
        prepared = call("asset.prepareImage", base64=base64.b64encode(buf.getvalue()).decode())
        map_record = edit("map.create", name="PRIVATE_MAP_TITLE_CANARY", kind="City",
                         image=dict(type="img", url=prepared["dataUrl"]), width=400, height=300,
                         locationIds=[harbor["id"]], party=None,
                         pins=[dict(id="PRIVATE_PIN_ID", x=.25, y=.5, locationId=harbor["id"],
                                    label="PRIVATE_PIN_LABEL_CANARY", destinationMapId=None)])["map"]
        mid=map_record["id"]
        # Explicit title and one permission at seed; clearing the title
        # suppresses public summaries but preserves the historical permission.
        edit("map.visibility.setTitle",mapId=mid,publicTitle="Harbor Sketch")
        edit("map.fog.paint",mapId=mid,mode="reveal",rects=[dict(min=dict(x=0.,y=0.),max=dict(x=.5,y=1.))])
        edit("map.visibility.set",mapId=mid,target=dict(kind="pin",pinId="PRIVATE_PIN_ID"),
             visible=True,publicLabel="Quay marker")
        links=[dict(kind="mapOf",locationId=harbor["id"],mapId=mid),
               dict(kind="appearsOn",locationId=harbor["id"],mapId=mid,pinId="PRIVATE_PIN_ID")]
        for link in links:edit("playerLink.set",link=link,revealed=True)
        edit("campaign.save", path=str(PACKAGE))
        ws = call("workspace.status")
        def workspace_action(action):
            nonlocal ws
            ws = call("workspace.apply", campaignId=cid,
                      expectedWorkspaceRevision=ws["workspaceRevision"], action=action)
        workspace_action(dict(kind="open", destination=dict(kind="record", recordKind="map", recordId=mid)))
        workspace_action(dict(kind="saveLayout"))
        baseline = call("campaign.inspect")["campaign"]
        assert baseline["playerLinkReveals"]==links
        assert call("presentation.location",locationId=harbor["id"])["links"]==[
            dict(kind="mapOf",name="Harbor Sketch"),dict(kind="appearsOn",name="Harbor Sketch")]
        p.stdin.close(); assert p.wait(timeout=10) == 0
    return cid, {"map":mid,"harbor":harbor["id"]}, baseline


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
    with tempfile.TemporaryDirectory(prefix="map-title-private-xdg-", ignore_cleanup_errors=True) as private:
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
                       CAMPAIGN_MAP_TITLE_PROXY="1",CAMPAIGN_MAP_TITLE_WIRE=str(WIRE),
                       CAMPAIGN_MAP_TITLE_CLOSED=str(closed_marker),
                       CAMPAIGN_MAP_TITLE_MAP_ID=ids["map"],CAMPAIGN_MAP_TITLE_LOCATION_ID=ids["harbor"])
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
                expected_names={"map-tools-public-title":"Edit public map title",
                                "map-public-title-apply":"Apply title",
                                "map-public-title-cancel":"Cancel title draft",
                                "save-campaign":"Save","pause":"Pause","resume":"Resume","stop":"Stop"}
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
            OLD, NEW, CANCEL = "Harbor Sketch", "Lantern Passage", "NEVER_PUBLISHED_DRAFT_CANARY"
            assert live_before["kind"]=="map" and live_before["title"]==OLD
            assert paused_before["next"]==live_before
            def rows():
                data=WIRE.read_text().splitlines()
                return [json.loads(x) for x in data if x.endswith("}")]
            def sent(method):return [r for r in rows() if r["phase"]=="sent" and r["method"]==method]
            def acks(method):return [r for r in rows() if r["phase"]=="ack" and r["method"]==method and r["ok"]]
            def status():
                r=next(r for r in reversed(rows()) if r["phase"]=="ack" and r["ok"]
                       and r["method"].startswith("presentation.") and isinstance(r.get("result"),dict)
                       and "status" in r["result"] and "next" in r["result"])
                return r["result"]
            def latest_status(phase,live_title,next_title):
                s=status()
                return s if s["status"]==phase and s["live"].get("title")==live_title and s["next"].get("title")==next_title else None
            def public_frame(frame,title):
                assert frame["kind"]=="map" and frame["title"]==title,frame
                assert frame["markers"]==[dict(kind="pin",x=.25,y=.5,label="Quay marker")],frame["markers"]
                text=json.dumps(frame)
                for secret in ("PRIVATE_MAP_TITLE_CANARY","PRIVATE_PIN_ID","PRIVATE_PIN_LABEL_CANARY",CANCEL,ids["map"],ids["harbor"]):
                    assert secret not in text,secret
            def capture_held(name,reference,title):
                # Compare the actual held player raster and its own tree.
                p=OUT/(name+".png")
                capture_player(p)
                with Image.open(reference) as a,Image.open(p) as b:
                    assert a.size==b.size and ImageChops.difference(a.convert("RGB"),b.convert("RGB")).getbbox() is None,name
                public_tree=wait(lambda:tree(access,player),"current Player accessibility tree")
                text=all_text(public_tree)
                assert title in text,(title,text)
                for secret in ("PRIVATE_MAP_TITLE_CANARY","PRIVATE_PIN_ID","PRIVATE_PIN_LABEL_CANARY",CANCEL,ids["map"],ids["harbor"]):
                    assert secret not in json.dumps(public_tree),secret
                (OUT/(name+"-player.json")).write_text(json.dumps(public_tree,indent=2))
            def probes(ack):
                result={}
                for probe in ack["verifierProbes"]:
                    req,reply=probe["request"],probe["response"]
                    assert req["id"]==reply["id"] and req["jsonrpc"]==reply["jsonrpc"]=="2.0"
                    assert set(reply)=={"jsonrpc","id","result"}
                    assert req["method"] not in result
                    result[req["method"]]=reply["result"]
                assert set(result)=={"campaign.inspect","map.get","playerLink.list","presentation.location","presentation.status","presentation.live"}
                return result
            baseline_probes=probes(package_ack)
            assert baseline_probes["campaign.inspect"]["campaign"]==baseline
            original_links=baseline["playerLinkReveals"]
            def raw_map(campaign):
                match=[m for m in campaign["maps"] if m["id"]==ids["map"]]
                assert len(match)==1
                return match[0]
            def exact_saved_links(p,public_title):
                assert p["playerLink.list"]["links"]==original_links
                assert p["campaign.inspect"]["campaign"]["playerLinkReveals"]==original_links
                card=p["presentation.location"]
                expected=[] if public_title is None else [dict(kind="mapOf",name=public_title),dict(kind="appearsOn",name=public_title)]
                assert card.get("links",[])==expected,card
                for secret in ("PRIVATE_MAP_TITLE_CANARY","PRIVATE_PIN_ID","PRIVATE_PIN_LABEL_CANARY",CANCEL,ids["map"],ids["harbor"]):
                    assert secret not in json.dumps(card),secret
            def verify_campaign(ack,prior,title,dirty):
                p=probes(ack)
                snap=p["campaign.inspect"]
                expected=copy.deepcopy(prior["campaign"])
                raw_map(expected)["visibility"]["publicTitle"]=title
                if ack["method"]=="map.visibility.setTitle":
                    assert isinstance(snap["campaign"]["updatedAt"],str)
                    expected["updatedAt"]=snap["campaign"]["updatedAt"]
                assert snap["campaign"]==expected
                assert snap["path"]==prior["path"] and snap["revision"]==prior["revision"]+1 and snap["dirty"] is dirty
                assert p["map.get"]==dict(revision=snap["revision"],map=raw_map(expected))
                if ack["method"]=="map.visibility.setTitle":assert ack["result"]==p["map.get"]
                return snap,p
            def exact_title_field(row,value):
                # Pinned AT-SPI exports Text/EditableText only if the
                # AccessKit node supports text ranges. An actually emptied
                # single-line input can have neither interface (and no
                # "text" DTO key), while retaining the exact entry role,
                # name, identity and Editable state. Never interpret other
                # missing/unsupported text as a match to nonempty input.
                if not (row.get("id")=="map-public-title" and row.get("name")=="Public map title"
                        and row.get("role")==79 and {EDITABLE,ENABLED}.issubset(row["states"])
                        and COMPONENT in row["interfaces"]):
                    return False
                if TEXT in row["interfaces"]:
                    return row.get("text")==value
                return (value=="" and "text" not in row and EDITABLE_TEXT not in row["interfaces"])
            def replace(value):
                def stable_input():
                    r=keyed("map-public-title")
                    return r if {EDITABLE,ENABLED}.issubset(r["states"]) and COMPONENT in r["interfaces"] else None
                r=wait(stable_input,"exact current editable title field")
                assert call(access,r["ref"],COMPONENT,"GrabFocus")[0]
                wait(lambda:FOCUSED in keyed("map-public-title")["states"],"current title field focus")
                subprocess.run([xdotool,"key","ctrl+a"],env=env,check=True)
                if value:
                    subprocess.run([xdotool,"type","--delay","15","--clearmodifiers",value],env=env,check=True)
                else:
                    subprocess.run([xdotool,"key","BackSpace"],env=env,check=True)
                wait(lambda:exact_title_field(keyed("map-public-title"),value),"exact title field text/empty entry "+repr(value))
            def draft(value):
                click("map-tools-public-title")
                wait(lambda:keyed("map-public-title").get("text") is not None,"title input")
                replace(value)
            def absent(key):return not any(r["id"]==key for r in gm_rows())
            def controls_ready():
                return any(r["id"]=="map-tools-public-title" and ENABLED in r["states"] for r in gm_rows())
            def qualified_title_apply(value,revision):
                # A normal auto-recovery checkpoint is due for this draft.
                # Wait for the exact private buffer receipt, then for a newly
                # observed elapsed-only heartbeat ACK. This leaves a full
                # five-second native cadence rather than racing a busy frame.
                # All polling is read-only; the semantic Apply is sent once.
                button=keyed("map-public-title-apply")
                field=keyed("map-public-title")
                assert button["name"]=="Apply title" and exact_title_field(field,value)
                def exact_recovery():
                    wire=rows()
                    for req,reply in zip(wire[::2],wire[1::2]):
                        if req["method"]!="recovery.autoCheckpoint" or req["phase"]!="sent" or not reply.get("ok"):
                            continue
                        assert req["requestId"]==reply["requestId"] and reply["phase"]=="ack"
                        expected_fields=[[f'Map {{ id: "{ids["map"]}" }}: Public map title (GM-only review; map {ids["map"]}; revision {revision})',value]]
                        if req["params"]==dict(draftFields=expected_fields,expectedRevision=revision):
                            assert reply["result"]["capturedRevision"]==revision and reply["result"]["draftFieldCount"]==1
                            assert reply["result"]["campaignId"]==cid
                            return reply["requestId"]
                    return None
                recovery_id=wait(exact_recovery,"exact GM-only title auto-recovery receipt")
                # For the empty-entry representation, this independent
                # authoritative recovery receipt is mandatory proof that the
                # literal buffer is empty, before any single Apply action.
                # Require a heartbeat ACK strictly newer than this receipt and
                # the heartbeat seen at entry; never use an old idle sample.
                previous=max([r["requestId"] for r in acks("presentation.heartbeat")]+[recovery_id])
                def fresh_idle():
                    wire=rows()
                    if len(wire)%2 or not wire:return None
                    req,reply=wire[-2:]
                    if not (req["method"]==reply["method"]=="presentation.heartbeat"
                            and req["phase"]=="sent" and reply["phase"]=="ack" and reply.get("ok")
                            and req["requestId"]==reply["requestId"] and reply["requestId"]>previous):
                        return None
                    return reply["requestId"]
                heartbeat_id=wait(fresh_idle,"fresh acknowledged elapsed-only heartbeat after exact title recovery")
                def stable_direct():
                    # No full tree traversal once the idle window opens:
                    # reacquire the exact same accessible references and state.
                    if fresh_idle()!=heartbeat_id:return None
                    b=node(access,button["ref"]);f=node(access,field["ref"])
                    if b["id"]!="map-public-title-apply" or b["name"]!="Apply title" or b["role"]!=button["role"] or ENABLED not in b["states"] or "click" not in b.get("actions",[]):return None
                    if not exact_title_field(f,value):return None
                    if fresh_idle()!=heartbeat_id:return None
                    return b,f
                before=len(sent("map.visibility.setTitle"))
                def qualified_pair():
                    # Both samples must independently meet the same exact
                    # field/button and heartbeat gates. Incidental AT-SPI
                    # paint/focus state can change between samples; compare
                    # only the action-relevant identity, not every state bit.
                    first=stable_direct()
                    second=stable_direct() if first is not None else None
                    if second is None:return None
                    def identity(pair):
                        return tuple((tuple(r["ref"]),r["id"],r["name"],r["role"],
                                      tuple(r.get("actions",[]))) for r in pair)
                    if identity(first)!=identity(second):return None
                    if fresh_idle()!=heartbeat_id:return None
                    return first,second
                first,(b,f)=wait(qualified_pair,"two exact idle title field and enabled Apply observations",seconds=3)
                assert len(sent("map.visibility.setTitle"))==before
                assert fresh_idle()==heartbeat_id,"new worker activity before single Apply action"
                # Dispatch exactly once, never inside a wait/retry. Keep
                # both admitted observations even on an action failure.
                receipt=dict(expectedRevision=revision,recoveryRequestId=recovery_id,heartbeatRequestId=heartbeat_id,
                             button=b,field=f,nativeTitleMutationsBefore=before,
                             previousButton=first[0],previousField=first[1])
                try:
                    assert call(access,b["ref"],ACTION,"DoAction",GLib.Variant("(i)",(b["actions"].index("click"),)))[0]
                finally:
                    (OUT/f"qualified-apply-{before+1}.json").write_text(json.dumps(receipt,indent=2,ensure_ascii=False)+"\n")
            def wait_no_new_mutations(expected_title,expected_save):
                # Read-only wait after local action, with strict mutation counts.
                time.sleep(.8)
                assert len(sent("map.visibility.setTitle"))==expected_title
                assert len(sent("campaign.save"))==expected_save
            public_frame(live_before,OLD)
            capture_held("initial-held",held_before,OLD)
            exact_saved_links(baseline_probes,OLD)
            click("toggle-map-tools");wait(controls_ready,"public title edit control")
            # Cancel and premature Save must be local, not map or Save RPC.
            draft(CANCEL);capture_gm("cancel-draft")
            click("save-campaign")
            wait(lambda:"Confirm or cancel the display-tool draft explicitly before Save." in all_text(gm_rows()),"premature Save rejected")
            wait_no_new_mutations(0,0)
            capture_held("cancel-draft-held",held_before,OLD)
            click("map-public-title-cancel");wait(controls_ready,"cancel restored map tool controls")
            assert absent("map-public-title")
            wait_no_new_mutations(0,0)
            capture_gm("cancel-restored")
            # Explicit Apply changes exactly one raw title, not published output.
            draft("  "+NEW+"  ");capture_gm("apply-draft")
            qualified_title_apply("  "+NEW+"  ",baseline_probes["campaign.inspect"]["revision"])
            ack=wait(lambda:(a:=acks("map.visibility.setTitle")) and a[-1],"title Apply acknowledgement")
            assert len(sent("map.visibility.setTitle"))==1
            assert sent("map.visibility.setTitle")[0]["params"]==dict(mapId=ids["map"],publicTitle=NEW,expectedRevision=baseline_probes["campaign.inspect"]["revision"])
            working_1,p1=verify_campaign(ack,baseline_probes["campaign.inspect"],NEW,True)
            exact_saved_links(p1,OLD)
            assert p1["presentation.status"]["status"]=="paused" and p1["presentation.status"]["live"]==live_before and p1["presentation.status"]["next"]==live_before
            wait(controls_ready,"applied title accepted locally")
            capture_held("applied-unsaved-held",held_before,OLD)
            capture_gm("applied-unsaved")
            wait_no_new_mutations(1,0)
            click("save-campaign")
            save_1=wait(lambda:(a:=acks("campaign.save")) and a[-1],"first explicit Save")
            assert len(sent("campaign.save"))==1
            saved_1,q1=verify_campaign(save_1,working_1,NEW,False)
            exact_saved_links(q1,NEW)
            assert q1["presentation.status"]["live"]==live_before
            public_frame(q1["presentation.status"]["next"],NEW)
            wait(lambda:latest_status("paused",OLD,NEW),"paused saved-only Next")
            capture_held("saved-next-held",held_before,OLD)
            click("shell-mode-presenter")
            wait(lambda:any(r["id"]=="preview-next" and ENABLED in r["states"] for r in gm_rows()),"Presenter Next")
            click("preview-next")
            wait(lambda:keyed("gm-preview-name").get("name")==NEW or keyed("gm-preview-name").get("text")==NEW,"new title visible in exact GM Next card")
            capture_gm("saved-next")
            click("resume")
            resumed_1=wait(lambda:(a:=acks("presentation.resume")) and a[-1],"Resume first title")
            public_frame(resumed_1["result"]["live"],NEW)
            wait(lambda:NEW in all_text(tree(access,player)),"Player new title")
            capture_player(OUT/"resumed-new.png")
            with Image.open(held_before) as a,Image.open(OUT/"resumed-new.png") as b:
                assert a.size==b.size and ImageChops.difference(a.convert("RGB"),b.convert("RGB")).getbbox() is not None
            click("pause")
            second_pause=wait(lambda:len(acks("presentation.pause"))==2 and acks("presentation.pause")[-1],"second Pause")
            new_live=second_pause["result"]["live"]
            public_frame(new_live,NEW)
            new_held=OUT/"new-held-before-clear.png";capture_player(new_held)
            click("shell-mode-gm")
            wait(lambda:any(r["id"]=="toggle-map-tools" and ENABLED in r["states"] for r in gm_rows()),"back to GM")
            if not controls_ready():click("toggle-map-tools")
            wait(controls_ready,"title control returned")
            # Empty input is a deliberate clear, not a private-name fallback.
            draft("");capture_gm("clear-draft")
            qualified_title_apply("",saved_1["revision"])
            clear_ack=wait(lambda:len(acks("map.visibility.setTitle"))==2 and acks("map.visibility.setTitle")[-1],"clear acknowledgement")
            assert sent("map.visibility.setTitle")[-1]["params"]==dict(mapId=ids["map"],publicTitle=None,expectedRevision=saved_1["revision"])
            working_2,p2=verify_campaign(clear_ack,saved_1,None,True)
            exact_saved_links(p2,NEW)
            assert p2["presentation.status"]["live"]==new_live and p2["presentation.status"]["next"]==new_live
            wait(controls_ready,"clear accepted locally")
            capture_held("clear-unsaved-held",new_held,NEW)
            click("save-campaign")
            save_2=wait(lambda:len(acks("campaign.save"))==2 and acks("campaign.save")[-1],"second explicit Save")
            saved_2,q2=verify_campaign(save_2,working_2,None,False)
            exact_saved_links(q2,None)
            assert q2["presentation.status"]["live"]==new_live
            public_frame(q2["presentation.status"]["next"],"Map")
            wait(lambda:latest_status("paused",NEW,"Map"),"paused generic Next")
            capture_held("clear-saved-held",new_held,NEW)
            click("shell-mode-presenter");click("preview-next")
            wait(lambda:keyed("gm-preview-name").get("name")=="Map" or keyed("gm-preview-name").get("text")=="Map","generic title visible in exact GM Next card")
            capture_gm("cleared-generic-next")
            click("resume")
            resumed_2=wait(lambda:len(acks("presentation.resume"))==2 and acks("presentation.resume")[-1],"Resume generic title")
            public_frame(resumed_2["result"]["live"],"Map")
            wait(lambda:any(r.get("name")=="Map" or r.get("text")=="Map" for r in tree(access,player)),"Player generic exact title")
            capture_player(OUT/"cleared-generic-live.png")
            final_player=tree(access,player)
            (OUT/"cleared-generic-player.json").write_text(json.dumps(final_player,indent=2))
            for secret in ("PRIVATE_MAP_TITLE_CANARY","PRIVATE_PIN_ID","PRIVATE_PIN_LABEL_CANARY",CANCEL,OLD,NEW):
                assert secret not in json.dumps(final_player),secret
            # Explicit Stop must clear output and close the GUI writer/pipe.
            click("stop")
            stop=wait(lambda:(a:=acks("presentation.stop")) and a[-1],"Stop ack")
            assert stop["result"]["status"]=="stopped"
            wait(lambda:window_ref("Player preview") is None,"Player window closed")
            native.terminate();native.wait(timeout=10)
            wait(lambda:closed_marker.is_file(),"host proxy closed")
            closed=json.loads(closed_marker.read_text());assert closed==dict(childExitCode=0,closed=True)
            raw_wire=WIRE.read_bytes();assert raw_wire.endswith(b"\n")
            wire=[json.loads(x) for x in raw_wire.splitlines()]
            assert len(wire)%2==0
            for request,reply in zip(wire[::2],wire[1::2],strict=True):
                assert request["phase"]=="sent" and reply["phase"]=="ack"
                assert request["requestId"]==reply["requestId"] and request["method"]==reply["method"]
                assert request["jsonrpc"]==reply["jsonrpc"]=="2.0" and reply["ok"] and "result" in reply
            for r in wire:
                if r["phase"]=="ack" and r["method"].startswith("presentation.") and isinstance(r.get("result"),dict):
                    value=r["result"]
                    if "live" in value and "next" in value:
                        for frame in (value["live"], value["next"]):
                            if isinstance(frame,dict) and frame.get("kind")=="map":
                                assert frame["title"] in (OLD,NEW,"Map")
                                public_frame(frame,frame["title"])
            desc=json.loads(subprocess.check_output([str(HOST),"run"],input=json.dumps(dict(method="system.describe",params={}))+"\n",text=True))["result"]
            mutations=[r["method"] for r in wire if r["phase"]=="sent" and r["method"] in set(desc["mutations"])
                       and r["method"] not in {"presentation.heartbeat","recovery.autoCheckpoint","workspace.apply"}]
            assert mutations==["campaign.open","presentation.stage","presentation.play","presentation.pause","map.visibility.setTitle","campaign.save","presentation.resume","presentation.pause","map.visibility.setTitle","campaign.save","presentation.resume","presentation.stop"],mutations
            # Independent saved-only raw campaign, permission retention and
            # stopped/null status after closure, never a concurrent writer.
            calls=[("campaign.open",dict(path=str(PACKAGE),expectedRevision=0)),("campaign.inspect",{}),
                   ("map.get",dict(mapId=ids["map"])),("playerLink.list",{}),
                   ("presentation.location",dict(locationId=ids["harbor"])),("presentation.status",{}),("presentation.live",{})]
            readback=[json.loads(x)["result"] for x in subprocess.check_output([str(HOST),"run"],input="".join(
                json.dumps(dict(method=m,params=p))+"\n" for m,p in calls),text=True).splitlines()]
            assert readback[1]["campaign"]==saved_2["campaign"]
            assert readback[2]["map"]==raw_map(saved_2["campaign"])
            assert readback[3]["links"]==original_links
            assert not readback[4].get("links")
            assert readback[5]["status"]=="stopped" and readback[6] is None
            (OUT/"independent-readback.json").write_text(json.dumps(readback,indent=2))
            result=dict(result="PASS",hashes=hashes,ids=ids,closedWire=closed,wireSha256=hashlib.sha256(raw_wire).hexdigest(),
                        rawCampaignBefore=baseline,rawCampaignAfter=readback[1]["campaign"],
                        titleMutations=[r["params"] for r in sent("map.visibility.setTitle")],mutations=mutations,
                        heldRasterSha256=hashlib.sha256(held_before.read_bytes()).hexdigest(),
                        secondHeldRasterSha256=hashlib.sha256(new_held.read_bytes()).hexdigest(),
                        linksRetained=original_links,evidence=str(OUT))
            (OUT/"final-result.json").write_text(json.dumps(result,indent=2))
            print(json.dumps({k:v for k,v in result.items() if not k.startswith("rawCampaign")},indent=2))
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
