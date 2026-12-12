#!/usr/bin/python3
"""Actual AT-SPI/X11 acceptance for read-only selected marker metadata.

Synthetic package only. Uses one exact pointer click per selection, verifies
same-name private identities, and brackets no-authoring preview in paired wire evidence.
"""
import base64, hashlib, io, json, os, select, subprocess, sys, tempfile, time
from pathlib import Path

SCRIPT_DIR = Path(__file__).resolve().parent
APP_CANDIDATE = Path(os.environ.get("CAMPAIGN_NATIVE_APP_DIR", SCRIPT_DIR.parent if SCRIPT_DIR.name == "scripts" else Path.cwd() / "apps/campaign-native")).resolve()
APP = APP_CANDIDATE if (APP_CANDIDATE / "scripts/presenter_mode_proof.py").is_file() else (Path.cwd() / "apps/campaign-native").resolve()
sys.path.insert(0, str(APP / "scripts"))
from compact_evidence import capture_full_readback, exact_result

HOST = Path(os.environ.get("CAMPAIGN_HOST", APP.parent.parent / "target/debug/campaign")).resolve()
NATIVE = Path(os.environ.get("CAMPAIGN_NATIVE_BIN", APP / "target/debug/campaign-native")).resolve()
PROXY_MODE = bool(os.environ.get("CAMPAIGN_MARKER_PREVIEW_PROXY"))
if PROXY_MODE:
    WIRE = Path(os.environ["CAMPAIGN_MARKER_PREVIEW_WIRE"]).resolve()
    CLOSED = Path(os.environ["CAMPAIGN_MARKER_PREVIEW_CLOSED"]).resolve()
else:
    assert len(sys.argv)==2, "Pass a fresh evidence directory"
    OUT = Path(sys.argv[1]).resolve()
    OUT.mkdir(parents=True, exist_ok=False)
    WORK = Path(tempfile.mkdtemp(prefix="synthetic-selected-marker-", dir=OUT))
    PACKAGE = WORK / "Synthetic selected map marker.campaign"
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

from gi.repository import Gio, GLib
from PIL import Image, ImageChops
from presenter_mode_proof import return_gm_after_play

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


PRIVATE_NAME = "PRIVATE_SAME_NAME_CANARY"
PRIVATE_DEFINITION = "PRIVATE_DEFINITION_CANARY"
PRIVATE_VERSION = "private-version-canary"
PRIVATE_NOTE = "PRIVATE_NPC_NOTE_CANARY"
PRIVATE_CREATURE_NOTE = "PRIVATE_CREATURE_NOTE_CANARY"
PRIVATE_MAP_TITLE = "PRIVATE_MAP_TITLE_CANARY"
ARCHIVED_PUBLIC_ALIAS = "ARCHIVED_ALIAS_MUST_NOT_PROJECT"
PUBLIC_TITLE = "Public river chart"
PUBLIC_ALIAS = "Scout"
ACTIVE_POINT = (.25,.35)
ARCHIVED_POINT = (.65,.35)
EMPTY_POINT = (.45,.80)
FOG_COLOR = (20,22,27,255)


def host_seed():
    image=Image.new("RGB",(400,300),"#52776a")
    image.paste((210,20,173),(300,0,400,300))
    raster=io.BytesIO(); image.save(raster,format="PNG")
    token_art=io.BytesIO(); Image.new("RGB",(37,29),(222,63,71)).save(token_art,format="PNG")
    with subprocess.Popen([str(HOST),"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,
                          text=True) as p:
        revision=serial=0
        def call(method,**params):
            nonlocal revision,serial
            serial+=1
            p.stdin.write(json.dumps(dict(jsonrpc="2.0",id=serial,method=method,params=params))+"\n")
            p.stdin.flush()
            assert select.select([p.stdout],[],[],30)[0],method
            row=json.loads(p.stdout.readline())
            assert row.get("id")==serial and "result" in row,row
            result=row["result"]
            if isinstance(result,dict):revision=result.get("revision",revision)
            return result
        def edit(method,**params):return call(method,expectedRevision=revision,**params)
        campaign=edit("campaign.new",name="Synthetic selected marker metadata")["campaign"]
        cid=campaign["id"]
        npc=edit("npc.create",name=PRIVATE_NAME)["npc"]
        private_art=call("asset.prepareImage",base64=base64.b64encode(token_art.getvalue()).decode())
        npc["presentation"]["statblock"]["tokenImage"]=dict(type="img",url=private_art["dataUrl"])
        npc=edit("npc.update",npcId=npc["id"],presentation=npc["presentation"],
                 notes=[dict(type="p",children=[dict(text=PRIVATE_NOTE)])])["npc"]
        opaque=dict(fieldSetId="custom-fictional",fieldSetVersion=2,tokenImage=None,
                    data=dict(future=dict(private="PRIVATE_OPAQUE_CANARY",keep=[1,None,True])))
        definition=edit("creature.definition.create",sourceId="source-canary",sourceVersion=PRIVATE_VERSION,
                        name=PRIVATE_DEFINITION,statblock=opaque)["definition"]
        historical=edit("creature.instance.create",definitionId=definition["id"],name=PRIVATE_NAME,
                        notes=PRIVATE_CREATURE_NOTE)["instance"]
        prepared=call("asset.prepareImage",base64=base64.b64encode(raster.getvalue()).decode())
        map_record=edit("map.create",name=PRIVATE_MAP_TITLE,kind="City",
                        image=dict(type="img",url=prepared["dataUrl"]),width=400,height=300,
                        locationIds=[],pins=[],party=None)["map"]
        mid=map_record["id"]
        left=edit("token.create",mapId=mid,sourceKind="npc",sourceId=npc["id"],
                  x=ACTIVE_POINT[0],y=ACTIVE_POINT[1],snap=False,anchor="center",footprint=1)["token"]
        right=edit("token.create",mapId=mid,sourceKind="creature",sourceId=historical["id"],
                   x=ARCHIVED_POINT[0],y=ARCHIVED_POINT[1],snap=False,anchor="center",footprint=1)["token"]
        edit("map.visibility.setTitle",mapId=mid,publicTitle=PUBLIC_TITLE)
        for token,label in ((left,PUBLIC_ALIAS),(right,ARCHIVED_PUBLIC_ALIAS)):
            edit("map.visibility.set",mapId=mid,target=dict(kind="token",tokenId=token["id"]),
                 visible=True,publicLabel=label)
        # Both markers are in the revealed region. The archived creature is
        # independently omitted by lifecycle filtering, not accidentally fogged.
        edit("map.fog.paint",mapId=mid,mode="reveal",
             rects=[dict(min=dict(x=0,y=0),max=dict(x=.75,y=1))])
        edit("record.archive",target=dict(kind="creatureInstance",id=historical["id"]))
        edit("record.archive",target=dict(kind="creatureDefinition",id=definition["id"]))
        edit("campaign.save",path=str(PACKAGE))
        ws=call("workspace.status")
        ws=call("workspace.apply",campaignId=cid,expectedWorkspaceRevision=ws["workspaceRevision"],
                action=dict(kind="open",destination=dict(kind="record",recordKind="map",recordId=mid)))
        ws=call("workspace.apply",campaignId=cid,expectedWorkspaceRevision=ws["workspaceRevision"],
                action=dict(kind="saveLayout"))
        baseline=call("campaign.inspect")["campaign"]
        token_receipt=call("token.list",mapId=mid)
        p.stdin.close();assert p.wait(timeout=10)==0
    ids=dict(map=mid,npc=npc["id"],creature=historical["id"],definition=definition["id"],
             active=left["id"],archived=right["id"])
    assert token_receipt["mapId"]==mid and len(token_receipt["tokens"])==2
    assert baseline["maps"][0]["tokens"][0]["id"]==ids["active"]
    assert baseline["maps"][0]["tokens"][1]["id"]==ids["archived"]
    visibility=baseline["maps"][0]["visibility"]["tokens"]
    assert visibility[ids["active"]]==dict(visible=True,publicLabel=PUBLIC_ALIAS)
    assert visibility[ids["archived"]]==dict(visible=True,publicLabel=ARCHIVED_PUBLIC_ALIAS)
    assert baseline["npcs"][0]["name"]==baseline["creatureInstances"][0]["name"]==PRIVATE_NAME
    assert baseline["npcs"][0]["presentation"]["statblock"]["tokenImage"] is not None
    assert {"kind":"creatureInstance","id":ids["creature"]} in baseline["recordLifecycle"]["archived"]
    assert {"kind":"creatureDefinition","id":ids["definition"]} in baseline["recordLifecycle"]["archived"]
    expected=[
        dict(id=ids["active"],mapId=mid,sourceKind="npc",sourceId=ids["npc"],name=PRIVATE_NAME,
             available=True,hasArtwork=True,x=ACTIVE_POINT[0],y=ACTIVE_POINT[1],anchor="center",
             footprint=1,definitionId=None,definitionName=None,definitionAvailable=None,sourceVersion=None),
        dict(id=ids["archived"],mapId=mid,sourceKind="creature",sourceId=ids["creature"],name=PRIVATE_NAME,
             available=True,hasArtwork=False,x=ARCHIVED_POINT[0],y=ARCHIVED_POINT[1],anchor="center",
             footprint=1,definitionId=ids["definition"],definitionName=PRIVATE_DEFINITION,
             definitionAvailable=True,sourceVersion=PRIVATE_VERSION),
    ]
    assert token_receipt["tokens"]==expected,token_receipt
    assert "data:image/" not in json.dumps(token_receipt)
    (OUT/"seed-token-projection.json").write_text(json.dumps(token_receipt,indent=2,ensure_ascii=False)+"\n")
    return cid,ids,baseline,ws,expected,private_art["dataUrl"]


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
    assert HOST.name=="campaign" and NATIVE.name=="campaign-native"
    assert HOST.parent==NATIVE.parent,"Pass exact sibling candidate files"
    assert HOST.is_file() and NATIVE.is_file() and os.access(HOST,os.X_OK) and os.access(NATIVE,os.X_OK)
    cid,ids,baseline,workspace_before,expected_tokens,private_art_url=host_seed()
    (OUT/"campaign-before.json").write_text(json.dumps(baseline,indent=2,ensure_ascii=False)+"\n")
    hashes=dict(host=hashlib.sha256(HOST.read_bytes()).hexdigest(), native=hashlib.sha256(NATIVE.read_bytes()).hexdigest())
    with tempfile.TemporaryDirectory(prefix="selected-marker-private-xdg-", ignore_cleanup_errors=True) as private:
        root=Path(private)
        for name in ("runtime","cache","config","data","state","home","caller"): (root/name).mkdir(mode=0o700)
        env=dict({k:v for k,v in os.environ.items() if not k.startswith("CAMPAIGN_")},
                 XDG_RUNTIME_DIR=str(root/"runtime"), XDG_CACHE_HOME=str(root/"cache"),
                 XDG_CONFIG_HOME=str(root/"config"), XDG_DATA_HOME=str(root/"data"),
                 XDG_STATE_HOME=str(root/"state"), HOME=str(root/"home"),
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
                       CAMPAIGN_NATIVE_APP_DIR=str(APP),
                       CAMPAIGN_MARKER_PREVIEW_PROXY="1",CAMPAIGN_MARKER_PREVIEW_WIRE=str(WIRE),
                       CAMPAIGN_MARKER_PREVIEW_CLOSED=str(closed_marker))
            native=spawn(env,[str(NATIVE),str(PACKAGE)],cwd=root/"caller",
                         stdout=log("native.log"),stderr=subprocess.STDOUT)
            assert os.path.samefile(f"/proc/{native.pid}/exe",NATIVE)
            def exact_relay_child():
                for pid in subprocess.check_output(["ps","-o","pid=","--ppid",str(native.pid)],text=True).split():
                    try:
                        relay_argv=Path(f"/proc/{pid}/cmdline").read_bytes().rstrip(b"\0").split(b"\0")
                        if relay_argv[1:]!=[os.fsencode(Path(__file__).resolve()),b"serve"]:continue
                        relay_exe=Path(f"/proc/{pid}/exe").resolve()
                        if "python" not in relay_exe.name.lower():continue
                        assert f"PPid:\t{native.pid}" in Path(f"/proc/{pid}/status").read_text().splitlines()
                        for hp in subprocess.check_output(["ps","-o","pid=","--ppid",pid],text=True).split():
                            if os.path.samefile(f"/proc/{hp}/exe",HOST):
                                host_argv=Path(f"/proc/{hp}/cmdline").read_bytes().rstrip(b"\0").split(b"\0")
                                assert host_argv==[os.fsencode(HOST),b"serve"]
                                assert f"PPid:\t{pid}" in Path(f"/proc/{hp}/status").read_text().splitlines()
                                return dict(nativePid=native.pid,relayPid=int(pid),hostPid=int(hp),
                                            relayArgv=[os.fsdecode(x) for x in relay_argv],
                                            hostArgv=[os.fsdecode(x) for x in host_argv])
                    except (FileNotFoundError,subprocess.CalledProcessError):pass
            sibling=wait(exact_relay_child,"exact native relay and campaign host child")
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
                expected_name=None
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
            def wire_rows():
                if not WIRE.exists():return []
                return [json.loads(x) for x in WIRE.read_text().splitlines() if x.endswith("}")]
            def closed_prefix(rows):
                if len(rows)%2:return False
                ids_=[r.get("requestId") for r in rows[::2]]
                if None in ids_ or len(ids_)!=len(set(ids_)):return False
                return all(sent["phase"]=="sent" and ack["phase"]=="ack" and sent["jsonrpc"]==ack["jsonrpc"]=="2.0"
                           and sent["requestId"]==ack["requestId"] and sent["method"]==ack["method"]
                           and ack["ok"] and "result" in ack and "error" not in ack
                           for sent,ack in zip(rows[::2],rows[1::2],strict=True))
            def settled_wire():
                rows=wire_rows()
                return rows if rows and closed_prefix(rows) else None
            def current_workspace():
                return next((r["result"] for r in reversed(wire_rows()) if r["phase"]=="ack" and r["ok"]
                             and r["method"] in ("workspace.status","workspace.apply")),None)

            wait(lambda:keyed("open-campaign"),"campaign open control");click("open-campaign")
            package_ack=wait(lambda:next((r for r in wire_rows() if r["phase"]=="ack" and
                r["method"]=="campaign.open" and r["ok"]),None),"exact package-open acknowledgement")
            opened=exact_result(package_ack)
            assert opened["campaign"]==baseline and opened["path"]==str(PACKAGE) and not opened["dirty"]
            assert opened["campaign"]["id"]==cid
            token_ack=wait(lambda:next((r for r in wire_rows() if r["phase"]=="ack" and r["ok"]
                and r["method"]=="token.list"),None),"exact accepted marker metadata projection")
            assert token_ack["result"]==dict(revision=opened["revision"],mapId=ids["map"],tokens=expected_tokens)
            assert "data:image/" not in json.dumps(token_ack["result"])
            wait(lambda:keyed("stage-map") and ENABLED in keyed("stage-map")["states"],"Stage map ready")
            click("stage-map")
            wait(lambda:keyed("play") and ENABLED in keyed("play")["states"],"Play ready");click("play")
            player=wait(lambda:window_ref("Player preview"),"actual Player window")
            player_id=xid("Player preview")
            subprocess.run([xdotool,"windowmove",player_id,"1700","30"],env=env,check=True)
            subprocess.run([xdotool,"windowactivate","--sync",gm_xid],env=env,check=True)
            return_gm_after_play(access,gm)
            wait(lambda:keyed("pause") and ENABLED in keyed("pause")["states"],"Pause ready");click("pause")
            paused=wait(lambda:next((r["result"] for r in reversed(wire_rows()) if r["phase"]=="ack" and r["ok"]
                and r["method"]=="presentation.pause" and r["result"]["status"]=="paused"),None),"paused acknowledgement")
            live_before=paused["live"];next_before=paused["next"]
            assert live_before==next_before
            assert set(live_before)=={"kind","title","width","height","imageUrl","markers"}
            assert live_before["kind"]=="map" and live_before["title"]==PUBLIC_TITLE
            assert live_before["width"]==400 and live_before["height"]==300
            assert live_before["markers"]==[dict(kind="token",x=ACTIVE_POINT[0],y=ACTIVE_POINT[1],label=PUBLIC_ALIAS)]
            assert live_before["imageUrl"].startswith("data:image/webp;base64,")
            assert live_before["imageUrl"]!=private_art_url
            with Image.open(io.BytesIO(base64.b64decode(live_before["imageUrl"].split(",",1)[1]))) as public_raster:
                rgba=public_raster.convert("RGBA")
                assert rgba.size==(400,300)
                assert rgba.getpixel((50,50))[:3]!=(20,22,27)
                assert rgba.getpixel((260,105))[:3]!=(20,22,27),"archived marker position must be revealed, not hidden by fog"
                assert set(rgba.crop((320,0,400,300)).getdata())=={FOG_COLOR},"right-side source artwork was not fully concealed"
                rgba.save(OUT/"public-redacted-map.png")
            secrets=(PRIVATE_NAME,PRIVATE_DEFINITION,PRIVATE_VERSION,PRIVATE_NOTE,PRIVATE_CREATURE_NOTE,
                     PRIVATE_MAP_TITLE,"PRIVATE_OPAQUE_CANARY",ARCHIVED_PUBLIC_ALIAS,*ids.values())
            def assert_public(value):
                content=json.dumps(value,ensure_ascii=False)
                for secret in secrets:
                    assert secret not in content,secret
                assert private_art_url not in content
            assert_public(live_before)
            def player_rows_ready():
                try:rows=tree(access,player)
                except (GLib.Error,AssertionError,IndexError,KeyError,OSError):return None
                keyed_rows={r["id"]:r for r in rows}
                if "public-name" not in keyed_rows or keyed_rows["public-name"]["name"]!=PUBLIC_TITLE:return None
                labels=[r["name"] for r in rows if r["id"].startswith("public-marker-label-")]
                if labels!=[PUBLIC_ALIAS]:return None
                assert not any(r["id"].startswith("marker-preview-") or r["id"]=="map-selected-marker-preview"
                               or 7 in r["states"] for r in rows)
                assert_public(rows)
                return rows
            def capture_player(label):
                rows=wait(player_rows_ready,"exact public Player title and redacted marker label")
                (OUT/(label+"-tree.json")).write_text(json.dumps(rows,indent=2,ensure_ascii=False)+"\n")
                subprocess.run(["import","-window",player_id,str(OUT/(label+".png"))],env=env,check=True)
            capture_player("held-before")
            held_before=OUT/"held-before.png"
            initial=wait(settled_wire,"closed wire before any selection")
            before_wire_count=len(initial)
            assert [r["method"] for r in initial[::2] if r["method"] in ("presentation.stage","presentation.play","presentation.pause")]==["presentation.stage","presentation.play","presentation.pause"]
            accepted_workspace=current_workspace()
            assert accepted_workspace is not None
            # Revision starts over when opened; the persisted accepted workspace
            # state, not the earlier in-memory revision, must match the seed.
            assert accepted_workspace["state"]==workspace_before["state"]
            assert not any(r["id"]=="map-selected-marker-preview" for r in gm_rows())
            def map_rect():
                r=keyed("gm-map-canvas-image");assert COMPONENT in r["interfaces"]
                x,y,w,h=call(access,r["ref"],COMPONENT,"GetExtents",GLib.Variant("(u)",(0,)))[0]
                assert w>100 and h>100,(x,y,w,h)
                return x,y,w,h
            gestures=[]
            def pointer_once(point,label):
                subprocess.run([xdotool,"windowactivate","--sync",gm_xid],env=env,check=True)
                rect=wait(map_rect,"exact current map artwork bounds")
                wait(lambda:map_rect()==rect,"stable current map artwork bounds")
                x,y,w,h=rect
                pixel=(int(x+point[0]*w),int(y+point[1]*h))
                gestures.append(dict(label=label,rect=rect,point=point,pixel=pixel,dispatches=1))
                subprocess.run([xdotool,"mousemove",str(pixel[0]),str(pixel[1])],env=env,check=True)
                subprocess.run([xdotool,"click","1"],env=env,check=True)
            def preview(expected):
                previous=[None,0]
                def stable():
                    rows=gm_rows()
                    roots=[r for r in rows if r["id"]=="map-selected-marker-preview"]
                    if len(roots)!=1:return None
                    seen=set();sub=[]
                    def descend(ref,depth=0):
                        assert ref not in seen and len(seen)<128 and depth<12
                        seen.add(ref);sub.append(node(access,ref))
                        for child in children(access,ref):descend(child,depth+1)
                    descend(roots[0]["ref"])
                    got={}
                    for r in sub:
                        if r["id"].startswith("marker-preview-"):
                            assert r["id"] not in got,r
                            got[r["id"]]=r["name"]
                    if got!=expected:return None
                    assert all(7 not in r["states"] and ACTION not in r["interfaces"] for r in sub)
                    content=json.dumps(sub,ensure_ascii=False)
                    assert "data:image/" not in content and "asset:" not in content
                    assert private_art_url not in content
                    assert not any(secret in content for secret in (PRIVATE_NOTE,PRIVATE_CREATURE_NOTE,"PRIVATE_OPAQUE_CANARY"))
                    if got==previous[0]:previous[1]+=1
                    else:previous[:]=[got,1]
                    return sub if previous[1]>=2 else None
                return wait(stable,"stable exact selected marker metadata subtree",seconds=20)
            current_expected={
                "marker-preview-placement":"Placement: "+ids["active"],
                "marker-preview-source":"Source: NPC · "+ids["npc"],
                "marker-preview-name":PRIVATE_NAME,
                "marker-preview-status":"Active source",
                "marker-preview-artwork-status":"Token artwork on source record",
            }
            archived_expected={
                "marker-preview-placement":"Placement: "+ids["archived"],
                "marker-preview-source":"Source: Creature · "+ids["creature"],
                "marker-preview-name":PRIVATE_NAME,
                "marker-preview-status":"Archived source · historical link retained",
                "marker-preview-definition":"Definition: "+ids["definition"]+" · "+PRIVATE_DEFINITION,
                "marker-preview-definition-status":"Archived source · historical link retained",
                "marker-preview-version":"Source version: "+PRIVATE_VERSION,
            }
            observed={}
            def select_marker(point,label,expected):
                pointer_once(point,label)
                result=preview(expected)
                (OUT/(label+"-preview.json")).write_text(json.dumps(result,indent=2,ensure_ascii=False)+"\n")
                capture_gm(label)
                capture_player(label+"-held")
                with Image.open(held_before) as first,Image.open(OUT/(label+"-held.png")) as after:
                    assert first.size==after.size and ImageChops.difference(first.convert("RGB"),after.convert("RGB")).getbbox() is None
                observed[label]=expected
            select_marker(ACTIVE_POINT,"active-marker",current_expected)
            select_marker(ARCHIVED_POINT,"archived-marker",archived_expected)
            select_marker(ACTIVE_POINT,"active-marker-return",current_expected)
            pointer_once(EMPTY_POINT,"deselect")
            def deselected():
                rows=gm_rows()
                return rows if not any(r["id"]=="map-selected-marker-preview" or r["id"].startswith("marker-preview-") for r in rows) else None
            wait(deselected,"empty map click removes private marker preview")
            wait(deselected,"stable deselected map after separate observation")
            capture_gm("marker-deselected")
            capture_player("held-after")
            with Image.open(held_before) as first,Image.open(OUT/"held-after.png") as after:
                assert first.size==after.size and ImageChops.difference(first.convert("RGB"),after.convert("RGB")).getbbox() is None
            end=wait(settled_wire,"closed preview wire")
            preview_end=len(end)
            post=end[before_wire_count:]
            # The only permitted asynchronous work during local marker
            # inspection is existing Presenter elapsed/readonly refresh.
            passive_methods={"presentation.heartbeat","presentation.status","presentation.live"}
            assert all(r["method"] in passive_methods for r in post[::2]),post
            assert private_art_url not in json.dumps(post)
            assert current_workspace()==accepted_workspace,"marker-only selection changed workspace"
            for row in post:
                if row["phase"]!="ack" or row["method"]!="presentation.status":continue
                assert row["result"]["status"]=="paused"
                assert row["result"]["live"]==live_before and row["result"]["next"]==next_before
            (OUT/"paused-checkpoint.json").write_text(json.dumps(dict(before=paused,
                heldRasterSha256=hashlib.sha256(held_before.read_bytes()).hexdigest()),indent=2)+"\n")
            # Teardown is explicitly outside the selection-only bracket.
            click("stop")
            stop=wait(lambda:next((r["result"] for r in reversed(wire_rows()) if r["phase"]=="ack"
                and r["method"]=="presentation.stop" and r["ok"]),None),"Stop acknowledgement")
            wait(lambda:window_ref("Player preview") is None,"Player closed")
            assert stop["status"]=="stopped" and stop["live"]==live_before
            # Close native normally and wait for the one-to-one relay/host.
            subprocess.run([xdotool,"windowactivate","--sync",gm_xid],env=env,check=True)
            subprocess.run([xdotool,"key","alt+F4"],env=env,check=True)
            assert native.wait(timeout=30)==0
            wait(lambda:closed_marker.is_file(),"host proxy closed wire")
            closed=json.loads(closed_marker.read_text());assert closed==dict(childExitCode=0,closed=True),closed
            wire_text=WIRE.read_text()
            assert wire_text.endswith("\n")
            wire=[json.loads(x) for x in wire_text.splitlines()]
            assert closed_prefix(wire),"wire must be ordered unique successful request/ACK pairs"
            assert wire[:preview_end]==end
            final_size=WIRE.stat().st_size;time.sleep(.15);assert WIRE.stat().st_size==final_size

            # Full CLI readback after writer termination only. Workspace revision
            # is connection-local; persisted tree and all accepted record fields exact.
            requests=[("campaign.open",dict(path=str(PACKAGE),expectedRevision=0)),("campaign.inspect",{}),
                      ("token.list",dict(mapId=ids["map"])),("workspace.status",{}),("presentation.status",{}),
                      ("presentation.live",{}),("system.describe",{})]
            readback="".join(json.dumps(dict(method=m,params=p))+"\n" for m,p in requests)
            replies=[json.loads(x) for x in subprocess.check_output([str(HOST),"run"],input=readback,text=True).splitlines()]
            assert len(replies)==len(requests) and all("result" in r for r in replies),replies
            opened_cli,raw,tokens,ws,status,live,desc=[r["result"] for r in replies]
            assert raw==opened_cli and not raw["dirty"] and raw["path"]==str(PACKAGE)
            assert raw["campaign"]==baseline
            assert tokens["tokens"]==expected_tokens and tokens["mapId"]==ids["map"]
            assert ws["state"]==accepted_workspace["state"]
            assert status["status"]=="stopped" and live is None
            assert status["live"]==live_before and status["next"]==next_before
            after=OUT/"campaign-after-close.json"
            after.write_text(json.dumps(raw["campaign"],indent=2,ensure_ascii=False)+"\n")
            assert after.read_bytes()==(OUT/"campaign-before.json").read_bytes()
            (OUT/"independent-readback.json").write_text(json.dumps([r["result"] for r in replies[:-1]],indent=2,ensure_ascii=False)+"\n")
            # Strict all-native mutation sequence and no authoring anywhere.
            mutations=set(desc["mutations"])
            methods=[r["method"] for r in wire[::2]]
            assert [m for m in methods if m in mutations and m!="presentation.heartbeat"]==[
                "campaign.open","presentation.stage","presentation.play","presentation.pause","presentation.stop"],methods
            assert all(m in passive_methods for m in [r["method"] for r in wire[before_wire_count:preview_end:2]])
            hashes_after=dict(host=hashlib.sha256(HOST.read_bytes()).hexdigest(),
                              native=hashlib.sha256(NATIVE.read_bytes()).hexdigest())
            assert hashes_after==hashes
            brackets=dict(setup=dict(rowStart=0,rowEnd=before_wire_count,
                                    methods=[r["method"] for r in wire[:before_wire_count:2]]),
                          preview=dict(rowStart=before_wire_count,rowEnd=preview_end,
                                      methods=[r["method"] for r in wire[before_wire_count:preview_end:2]]),
                          teardown=dict(rowStart=preview_end,rowEnd=len(wire),
                                       methods=[r["method"] for r in wire[preview_end::2]]))
            (OUT/"wire-brackets.json").write_text(json.dumps(brackets,indent=2)+"\n")
            final_result=dict(result="PASS",ids=ids,hashes=hashes,hashesAfter=hashes_after,sibling=sibling,
                scriptSha256=hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),gestureEvidence=gestures,
                exactPreview=observed,previewDeselect=True,
                wirePairs=len(wire)//2,wireSha256=hashlib.sha256(wire_text.encode()).hexdigest(),closedWire=closed,
                campaignRawSha256=hashlib.sha256(after.read_bytes()).hexdigest(),
                heldRasterSha256=hashlib.sha256(held_before.read_bytes()).hexdigest(),wireBrackets=brackets,evidence=str(OUT))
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
