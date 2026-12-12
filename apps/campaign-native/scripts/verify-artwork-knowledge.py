#!/usr/bin/env python3
"""Actual isolated Linux X11 seven-slot artwork/knowledge acceptance.

Requires system Python with Pillow and Gio/GLib, Xvfb, xfwm4, xdotool,
ImageMagick and a real XDG FileChooser portal backed by GTK. To use an
extracted Debian portal fixture, set CAMPAIGN_PORTAL_ROOT to its root.
All app, D-Bus, portal, display and campaign state is synthetic/private.
"""
from PIL import Image
import signal,time,select,shutil
from gi.repository import Gio, GLib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

app=Path(__file__).resolve().parent.parent
host = Path(os.environ.get("CAMPAIGN_HOST", app.parent.parent / "target/debug/campaign")).resolve()
binary = Path(os.environ.get("CAMPAIGN_NATIVE_BIN", app / "target/debug/campaign-native")).resolve()
out = Path(sys.argv[1]).resolve()
out.mkdir(parents=True, exist_ok=True)
import hashlib
HASHES={"host":hashlib.file_digest(host.open("rb"),"sha256").hexdigest(),"native":hashlib.file_digest(binary.open("rb"),"sha256").hexdigest()}
# Preflight before seeding the disposable package. Never substitute a mocked
# chooser or fall back to the host's current display/session.
portal_root=Path(os.environ.get("CAMPAIGN_PORTAL_ROOT","/")).resolve()
portal_names=("xdg-permission-store","xdg-document-portal","xdg-desktop-portal-gtk","xdg-desktop-portal")
portal_executables={}
for name in portal_names:
    candidates=(portal_root/"usr/libexec"/name,portal_root/"usr/lib"/name)
    executable=next((p for p in candidates if p.is_file() and os.access(p,os.X_OK)),None)
    assert executable,f"Required real XDG portal executable unavailable: {name}; set CAMPAIGN_PORTAL_ROOT"
    portal_executables[name]=executable
portal_descriptors=portal_root/"usr/share/xdg-desktop-portal/portals"
assert (portal_descriptors/"gtk.portal").is_file(),f"Required GTK FileChooser descriptor unavailable: {portal_descriptors}"
xvfb=os.environ.get("CAMPAIGN_XVFB","Xvfb")
xdotool=os.environ.get("CAMPAIGN_XDOTOOL","xdotool")
wm=os.environ.get("CAMPAIGN_X11_WM","xfwm4")
for command_name in (xvfb,xdotool,wm,"dbus-daemon","gdbus","xprop","import"):
    assert shutil.which(command_name),f"Required private X11 verifier executable unavailable: {command_name}"
work = Path(tempfile.mkdtemp(prefix="artwork-knowledge-", dir=out))
package = work / "synthetic.campaign"
images = {}
for slot_name, color in zip(["NpcBanner","NpcPortrait","NpcToken","LocationBanner","LocationImage","FactionImage","ItemImage"],
                             ["red","blue","green","yellow","purple","orange","pink"]):
    image=work/(slot_name+".png")
    Image.new("RGB",(16,16),color).save(image)
    images[slot_name]=image
with subprocess.Popen([host, "serve"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True) as p:
    serial = rev = 0
    def call(method, **params):
        global serial, rev
        serial += 1
        p.stdin.write(json.dumps(dict(jsonrpc="2.0", id=serial, method=method, params=params)) + "\n")
        p.stdin.flush()
        row = json.loads(p.stdout.readline())
        assert "result" in row, row
        r = row["result"]
        if isinstance(r, dict):
            rev = r.get("revision", rev)
        return r
    def edit(method, **params):
        return call(method, expectedRevision=rev, **params)
    edit("campaign.new", name="Synthetic artwork and knowledge")
    npc = edit("npc.create", name="Guide")["npc"]
    npc["notes"] = [{"type":"p","children":[{"text":"PRIVATE_NPC_ARTWORK_CANARY"}]}]
    npc["presentation"]["playerDescription"] = "A patient guide."
    npc = edit("npc.update", npcId=npc["id"], presentation=npc["presentation"], notes=npc["notes"])["npc"]
    loc = edit("location.create", name="Quay")["location"]
    loc["gmNotes"] = "PRIVATE_LOCATION_ARTWORK_CANARY"
    loc = edit("location.update", location=loc)["location"]
    fac = edit("faction.create", name="Guild")["faction"]
    fac["gmNotes"] = "PRIVATE_FACTION_ARTWORK_CANARY"
    fac = edit("faction.update", faction=fac)["faction"]
    item = edit("item.create", name="PRIVATE_ITEM_ARTWORK_CANARY")["item"]
    edit("campaign.save", path=str(package))
    p.stdin.close()
    assert p.wait() == 0

for name in ("runtime","cache","config","data","state","home"):
    (work/name).mkdir(mode=0o700)
env=dict(os.environ,HOME=str(work/"home"),XDG_RUNTIME_DIR=str(work/"runtime"),XDG_CACHE_HOME=str(work/"cache"),
         XDG_CONFIG_HOME=str(work/"config"),XDG_DATA_HOME=str(work/"data"),GSETTINGS_BACKEND="memory",NO_AT_BRIDGE="0", XDG_STATE_HOME=str(work/"state"))
for name in ["DISPLAY","WAYLAND_DISPLAY","WAYLAND_SOCKET","XAUTHORITY","AT_SPI_BUS_ADDRESS","DBUS_SESSION_BUS_ADDRESS","DBUS_STARTER_ADDRESS","DBUS_STARTER_BUS_TYPE"]:
    env.pop(name,None)
wire=out/"wire.jsonl"
native_env=dict(env,CAMPAIGN_HOST=str(app/"scripts/worker-host-proxy.py"),CAMPAIGN_REAL_HOST=str(host),CAMPAIGN_WORKER_TEST_MODE="pass-through",CAMPAIGN_WORKER_TEST_LOG=str(wire))
native_env.pop("CAMPAIGN_DEVELOPMENT_FIXTURE_PATH",None)
def command(*args,required=True):
    return subprocess.run([str(a) for a in args],env=env,text=True,stdout=subprocess.PIPE,stderr=subprocess.DEVNULL,check=required).stdout.strip()
def xdo(*args,required=True):return command(xdotool,*args,required=required)
def wait(fn,seconds=15):
    end=time.monotonic()+seconds
    while time.monotonic()<end:
        try:
            if result:=fn():return result
        except GLib.Error:pass
        time.sleep(.1)
    raise AssertionError("Timed out waiting for actual native action")
def window(title):return next(iter(xdo("search","--onlyvisible","--name",f"^{title}$",required=False).splitlines()),None)
def count(method):
    if not wire.exists():return 0
    return sum(row.get("phase")=="ack" and row.get("ok") and row["method"]==method for row in [json.loads(x) for x in wire.read_text().splitlines() if x.endswith("}")])
def click(wid,x,y,delay=.65):
    xdo("mousemove","--window",wid,x,y,"click",1);time.sleep(delay)
def capture(wid,name):subprocess.run(["import","-window",wid,str(out/(name+".png"))],env=env,check=True)
xv=wm_process=native=bus=None
portals=[]
A="org.a11y.atspi.Accessible"; ACTION="org.a11y.atspi.Action"; COMPONENT="org.a11y.atspi.Component"
PROPS="org.freedesktop.DBus.Properties"; REGISTRY=("org.a11y.atspi.Registry","/org/a11y/atspi/accessible/root")
def connect(address):
    flags=Gio.DBusConnectionFlags.AUTHENTICATION_CLIENT|Gio.DBusConnectionFlags.MESSAGE_BUS_CONNECTION
    return Gio.DBusConnection.new_for_address_sync(address,flags,None,None)
def rpc(c,ref,iface,method,args=None):
    return c.call_sync(*ref,iface,method,args,None,Gio.DBusCallFlags.NONE,3000,None).unpack()
def props(c,ref):return rpc(c,ref,PROPS,"GetAll",GLib.Variant("(s)",(A,)))[0]
def children(c,ref):return [tuple(x) for x in rpc(c,ref,A,"GetChildren")[0]]
try:
    xv=subprocess.Popen([xvfb,"-displayfd","1","-screen","0","2800x1640x24","-nolisten","tcp","-ac"],env=env,stdout=subprocess.PIPE,stderr=subprocess.DEVNULL,text=True)
    ready,_,_=select.select([xv.stdout],[],[],10)
    assert ready,"Private Xvfb did not allocate a display"
    display=xv.stdout.readline().strip()
    assert display.isdigit(),display
    env["DISPLAY"]=":"+display
    native_env["DISPLAY"]=env["DISPLAY"]
    bus=subprocess.Popen(["dbus-daemon","--session","--nofork","--print-address=1"],env=env,stdout=subprocess.PIPE,stderr=subprocess.DEVNULL,text=True)
    env["DBUS_SESSION_BUS_ADDRESS"]=bus.stdout.readline().strip()
    assert env["DBUS_SESSION_BUS_ADDRESS"]
    session=connect(env["DBUS_SESSION_BUS_ADDRESS"])
    bus_ref=("org.a11y.Bus","/org/a11y/bus")
    rpc(session,bus_ref,PROPS,"Set",GLib.Variant("(ssv)",("org.a11y.Status","IsEnabled",GLib.Variant("b",True))))
    env["AT_SPI_BUS_ADDRESS"]=rpc(session,bus_ref,"org.a11y.Bus","GetAddress")[0]
    access=connect(env["AT_SPI_BUS_ADDRESS"]);children(access,REGISTRY)
    native_env.update(DBUS_SESSION_BUS_ADDRESS=env["DBUS_SESSION_BUS_ADDRESS"],AT_SPI_BUS_ADDRESS=env["AT_SPI_BUS_ADDRESS"])
    portal_env=dict(env,XDG_CURRENT_DESKTOP="GNOME",XDG_DATA_DIRS=str(portal_root/"usr/share")+":/usr/local/share:/usr/share",XDG_DESKTOP_PORTAL_DIR=str(portal_descriptors),GDK_BACKEND="x11")
    for name in portal_names:
        exe=portal_executables[name]
        with (out/(name+".log")).open("w") as log:
            portals.append(subprocess.Popen([str(exe)]+(["--replace"] if name.startswith("xdg-desktop-portal") else []),env=portal_env,stdout=log,stderr=subprocess.STDOUT))
        time.sleep(.3)
    wait(lambda:"org.freedesktop.portal.FileChooser" in command("gdbus","introspect","--session","--dest","org.freedesktop.portal.Desktop","--object-path","/org/freedesktop/portal/desktop",required=False),30)

    wm_process=subprocess.Popen([wm,"--compositor=off","--replace"],env=env,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL,start_new_session=True)
    wait(lambda:"# 0x" in command("xprop","-root","_NET_SUPPORTING_WM_CHECK",required=False))
    with (out/"native.log").open("w") as log:native=subprocess.Popen([binary],env=native_env,stdout=log,stderr=subprocess.STDOUT)
    gm=wait(lambda:window("Campaign Manager"))
    xdo("windowsize",gm,1600,1500);xdo("windowmove",gm,10,10);xdo("windowactivate","--sync",gm)
    def registered():
        for ref in children(access,REGISTRY):
            pid=rpc(access,("org.freedesktop.DBus","/org/freedesktop/DBus"),"org.freedesktop.DBus","GetConnectionUnixProcessID",GLib.Variant("(s)",(ref[0],)))[0]
            if pid==native.pid:return ref
    app_ref=wait(registered)
    def frame():
        return next((r for r in children(access,app_ref) if props(access,r).get("Name")=="Campaign Manager"),None)
    gm_ref=wait(frame)
    def keyed(key):
        found=[]
        def walk(ref):
            if props(access,ref).get("AccessibleId")==key:found.append(ref)
            for child in children(access,ref):walk(child)
        walk(gm_ref)
        assert len(found)<=1,(key,found)
        return found[0] if found else None
    def enabled(ref):
        words=rpc(access,ref,A,"GetState")[0]
        return bool(words[0]&(1<<8))
    def tap(key):
        ref=wait(lambda:r if (r:=keyed(key)) and enabled(r) else None)
        assert props(access,ref).get("Name"),key
        assert rpc(access,ref,ACTION,"GetName",GLib.Variant("(i)",(0,)))[0]=="click",key
        assert rpc(access,ref,ACTION,"DoAction",GLib.Variant("(i)",(0,)))[0],key
        time.sleep(.35)
    def field(key,value):
        ref=wait(lambda:keyed(key))
        assert rpc(access,ref,COMPONENT,"GrabFocus")[0]
        wait(lambda:bool(rpc(access,keyed(key),A,"GetState")[0][0]&(1<<12)))
        xdo("key","ctrl+a");xdo("type","--clearmodifiers","--delay",6,value)
        wait(lambda:rpc(access,keyed(key),"org.a11y.atspi.Text","GetText",GLib.Variant("(ii)",(0,-1)))[0]==str(value))


    def wait_enabled(key):
        return wait(lambda:r if (r:=keyed(key)) and enabled(r) else None,30)
    def diagnostic_node(ref):
        try:
            attributes=props(access,ref)
            states=rpc(access,ref,A,"GetState")[0][0]
            iface=rpc(access,ref,A,"GetInterfaces")[0]
            out={"ref":ref,"name":attributes.get("Name"),"description":attributes.get("Description"),
                 "id":attributes.get("AccessibleId"),"role":attributes.get("Role"),"stateBits":states,
                 "enabled":bool(states&(1<<8)),"interfaces":iface}
            if "org.a11y.atspi.Text" in iface:
                try:out["text"]=rpc(access,ref,"org.a11y.atspi.Text","GetText",GLib.Variant("(ii)",(0,-1)))[0]
                except Exception as error:out["textError"]=repr(error)
            if ACTION in iface:
                try:out["action0"]=rpc(access,ref,ACTION,"GetName",GLib.Variant("(i)",(0,)))[0]
                except Exception as error:out["actionError"]=repr(error)
            return out
        except Exception as error:
            return {"ref":ref,"error":repr(error)}
    def diagnostic_tree(ref):
        node=diagnostic_node(ref)
        try:node["children"]=[diagnostic_tree(child) for child in children(access,ref)]
        except Exception as error:node["childrenError"]=repr(error)
        return node
    def artwork_diagnostic(slot_name, stage, path_value):
        label={"NpcBanner":"NPC banner (GM)","NpcPortrait":"NPC portrait (player-card eligible)","NpcToken":"NPC token artwork",
               "LocationBanner":"Location banner (GM)","LocationImage":"Location image (player-card eligible)",
               "FactionImage":"Faction image (player-card eligible)","ItemImage":"Item artwork (GM)"}[slot_name]
        path_ref=keyed("record-artwork-path")
        observed_path=None
        if path_ref:
            try:observed_path=rpc(access,path_ref,"org.a11y.atspi.Text","GetText",GLib.Variant("(ii)",(0,-1)))[0]
            except Exception as error:observed_path={"error":repr(error)}
        prepare_ref=keyed("record-artwork-prepare")
        apply_ref=keyed("record-artwork-apply")
        prepare=diagnostic_node(prepare_ref) if prepare_ref else None
        apply=diagnostic_node(apply_ref) if apply_ref else None
        image=Path(path_value)
        tree=diagnostic_tree(gm_ref)
        def label_nodes(node):
            hits=[]
            if node.get("name")==label or node.get("text")==label:hits.append(node)
            for child in node.get("children",[]):hits.extend(label_nodes(child))
            return hits
        data={"slot":slot_name,"expectedSlotLabel":label,"visibleSlotLabelNodes":label_nodes(tree),"stage":stage,"expectedPath":str(image),
              "observedPath":observed_path,"fileExists":image.is_file(),
              "fileSize":image.stat().st_size if image.is_file() else None,
              "fileSha256":hashlib.sha256(image.read_bytes()).hexdigest() if image.is_file() else None,
              "prepareAction":prepare,"applyAction":apply,
              "wireCounts":{m:count(m) for m in ("npc.update","location.update","faction.update","item.update","campaign.save")},
              "nativeLogTail":(out/"native.log").read_text(errors="replace")[-6000:] if (out/"native.log").exists() else None,
              "tree":tree}
        (out/f"diagnostic-{slot_name}-{stage}.json").write_text(json.dumps(data,indent=2,default=str))
        if window("Campaign Manager"):
            capture(gm,f"diagnostic-{slot_name}-{stage}")
        return data
    def status(label):
        print(label,flush=True)
    def slot(name):
        status(name)
        selected_ref=wait(lambda:r if (r:=keyed("artwork-slot-"+name)) and enabled(r) else None)
        assert props(access,selected_ref).get("AccessibleId")=="artwork-slot-"+name
        assert rpc(access,selected_ref,ACTION,"GetName",GLib.Variant("(i)",(0,)))[0]=="click"
        tap("artwork-slot-"+name)
        wait(lambda:keyed("record-artwork-path"))
        if name=="NpcBanner":
            tap("record-artwork-browse")
            picker=wait(lambda:window("Choose artwork for this exact record slot"),30)
            status("actual GTK artwork picker opened")
            xdo("windowactivate","--sync",picker);capture(picker,"actual-file-picker")
            xdo("key","ctrl+l");time.sleep(.2)
            xdo("type","--clearmodifiers",images[name]);time.sleep(.3)
            capture(picker,"exact-picker-path")
            xdo("key","Return")
            wait(lambda:not window("Choose artwork for this exact record slot"),30)
            xdo("windowactivate","--sync",gm)
            def chosen_path():
                ref=keyed("record-artwork-path")
                return rpc(access,ref,"org.a11y.atspi.Text","GetText",GLib.Variant("(ii)",(0,-1)))[0] if ref else None
            wait(lambda:chosen_path()==str(images[name]),30)
            capture(gm,"actual-picked-candidate")
        else:
            field("record-artwork-path",images[name])
        # Observe the currently mounted slot label/path and exact enabled
        # accessible Action before the one prepare dispatch. No retry occurs.
        before=artwork_diagnostic(name,"before-prepare",images[name])
        assert before["observedPath"]==str(images[name]),(name,before["observedPath"],images[name])
        assert len(before["visibleSlotLabelNodes"])==1,(name,before["expectedSlotLabel"],before["visibleSlotLabelNodes"])
        assert before["prepareAction"] and before["prepareAction"]["enabled"] and before["prepareAction"].get("action0")=="click",(name,before["prepareAction"])
        tap("record-artwork-prepare")
        artwork_diagnostic(name,"after-prepare-dispatch",images[name])
        try:
            wait_enabled("record-artwork-apply")
        except Exception as error:
            failure=artwork_diagnostic(name,"prepare-wait-failure",images[name])
            failure["waitFailure"]=repr(error)
            (out/f"diagnostic-{name}-prepare-wait-failure.json").write_text(json.dumps(failure,indent=2,default=str))
            raise
        artwork_diagnostic(name,"apply-enabled",images[name])
        capture(gm,name+"-prepared")
        assert count("campaign.save")==0
        tap("save-campaign")
        assert count("campaign.save")==0
        tap("record-artwork-apply")
        wait(lambda:not keyed("record-artwork-apply"),30)
        capture(gm,name+"-applied")
    def knowledge(key, expected):
        tap("knowledge-refresh")
        wait_enabled(key)
        tap(key)
        wait(lambda:count("knowledge.set")==expected,30)
    field("open-path",package)
    tap("open-campaign");wait(lambda:count("campaign.open")==1)
    tap("npc-0")
    wait_enabled("npc-edit")
    tap("npc-edit")
    for n in ["NpcBanner","NpcPortrait","NpcToken"]:slot(n)
    assert count("npc.update")==0
    tap("save-campaign");assert count("campaign.save")==0
    tap("apply");wait(lambda:count("npc.update")==1,30)
    knowledge("party-knowledge-known",1)
    tap("workspace-locations");tap("directory-2-dossier-0");wait_enabled("dossier-edit");tap("dossier-edit")
    slot("LocationBanner");slot("LocationImage")
    assert count("location.update")==0
    tap("save-campaign");assert count("campaign.save")==0
    tap("dossier-apply");wait(lambda:count("location.update")==1,30)
    knowledge("party-knowledge-visited",2)
    tap("workspace-factions");tap("directory-2-dossier-0");wait_enabled("dossier-edit");tap("dossier-edit")
    slot("FactionImage")
    assert count("faction.update")==0
    tap("save-campaign");assert count("campaign.save")==0
    tap("dossier-apply");wait(lambda:count("faction.update")==1,30)
    knowledge("party-knowledge-known",3)
    tap("workspace-items");tap("directory-2-item-0");slot("ItemImage");wait(lambda:count("item.update")==1,30)
    tap("save-campaign");wait(lambda:count("campaign.save")==1,30)
    capture(gm,"saved")
    assert not window("Player preview")
finally:
    # Stop every owned resource even if an earlier process failed to exit.
    # The WM owns a separate group; all other children retain the runner's
    # group so the aggregate timeout also terminates them.
    def stop_process(process, group=False):
        if process is None or process.poll() is not None:
            return
        try:
            if group: os.killpg(process.pid,signal.SIGTERM)
            else: process.terminate()
        except ProcessLookupError:
            pass
        try:
            process.wait(timeout=5)
        except subprocess.TimeoutExpired:
            try:
                if group: os.killpg(process.pid,signal.SIGKILL)
                else: process.kill()
            except ProcessLookupError:
                pass
            process.wait(timeout=5)
    errors=[]
    for process,group in [(native,False),(wm_process,True),*[(p,False) for p in reversed(portals)],(bus,False),(xv,False)]:
        try: stop_process(process,group)
        except (OSError,subprocess.TimeoutExpired) as error: errors.append(str(error))
    assert not errors,f"Private desktop cleanup failed: {errors}"
rows=[json.loads(line) for line in wire.read_text().splitlines()]
sent=lambda method:sum(r["method"]==method and r["phase"]=="sent" for r in rows)
assert len(rows)%2==0
assert all(a["phase"]=="sent" and b["phase"]=="ack" and a["method"]==b["method"] and b["ok"] for a,b in zip(rows[::2],rows[1::2],strict=True))
for method,count in [("npc.update",1),("location.update",1),("faction.update",1),("item.update",1),("knowledge.set",3),("campaign.save",1)]:
    assert sent(method)==count,(method,sent(method),count)
for method in ["presentation.stage","presentation.play","presentation.tabs.apply","presentation.layers.apply"]:
    assert sent(method)==0
requests=[("campaign.open",{"path":str(package),"expectedRevision":0}), ("npc.get",{"npcId":npc["id"]}),
 ("location.get",{"locationId":loc["id"]}),("faction.get",{"factionId":fac["id"]}),("item.get",{"itemId":item["id"]}),
 *[("knowledge.get",{"target":{"kind":k,"id":r["id"]}}) for k,r in [("npc",npc),("location",loc),("faction",fac)]],("presentation.live",{}),("presentation.npc",{"npcId":npc["id"]}),("presentation.location",{"locationId":loc["id"]}),("presentation.faction",{"factionId":fac["id"]})]
result=[json.loads(x)["result"] for x in subprocess.check_output([host,"run"], text=True,input="".join(json.dumps(dict(method=m,params=p))+"\n" for m,p in requests)).splitlines()]
actual_npc=result[1]["npc"]
actual_loc=result[2]["location"]
actual_fac=result[3]["faction"]
actual_item=result[4]["item"]
slots=[actual_npc["presentation"]["banner"],actual_npc["presentation"]["portrait"],actual_npc["presentation"]["statblock"]["tokenImage"],actual_loc["banner"],actual_loc["image"],actual_fac["image"],actual_item["image"]]
for a in slots:
    assert a["url"].startswith("data:image/webp;base64,"),a
assert len({a["url"] for a in slots})==7
npc["presentation"]["banner"],npc["presentation"]["portrait"],npc["presentation"]["statblock"]["tokenImage"]=slots[:3]
loc["banner"],loc["image"],fac["image"],item["image"]=slots[3:]
loc["partyKnowledge"]="visited"
assert (actual_npc,actual_loc,actual_fac,actual_item)==(npc,loc,fac,item)
assert result[9]["portraitUrl"]==slots[1]["url"]
assert result[10]["imageUrl"]==slots[4]["url"]
assert result[11]["imageUrl"]==slots[5]["url"]
public=json.dumps(result[9:])
assert "PRIVATE_" not in public and all(slots[i]["url"] not in public for i in [0,2,3,6])
assert [r["state"] for r in result[5:8]]==["known","visited","known"],result[5:8]
assert result[8] is None

import hashlib
assert HASHES=={"host":hashlib.file_digest(host.open("rb"),"sha256").hexdigest(),"native":hashlib.file_digest(binary.open("rb"),"sha256").hexdigest()}
(out/"report.json").write_text(json.dumps(dict(hashes=HASHES,script=hashlib.file_digest(Path(__file__).open("rb"),"sha256").hexdigest(),wire=hashlib.file_digest(wire.open("rb"),"sha256").hexdigest(),screenshots={p.name:hashlib.file_digest(p.open("rb"),"sha256").hexdigest() for p in out.glob("*.png")},readback=result,methods=[r["method"] for r in rows if r["phase"]=="sent"]),ensure_ascii=False,indent=2))
print("Verified seven prepared artwork slots, first actual GTK chooser, three explicit classifications, single save and no public mutation:", package)
