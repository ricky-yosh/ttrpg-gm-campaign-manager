#!/usr/bin/env python3
"""Real native GM directed relationship workflow; fresh synthetic packages only."""
import json,os,subprocess,sys,tempfile
from pathlib import Path
app=Path(__file__).resolve().parent.parent
host=Path(os.environ.get("CAMPAIGN_RELATIONSHIP_REAL_HOST",os.environ.get("CAMPAIGN_HOST",app.parent.parent/"target/debug/campaign"))).resolve()
binary=Path(os.environ.get("CAMPAIGN_NATIVE_BIN",app/"target/debug/campaign-native")).resolve()
def proxy():
    mode=os.environ["CAMPAIGN_RELATIONSHIP_PROXY"]
    p=subprocess.Popen([host,"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
    mutation=False
    try:
        with open(os.environ["CAMPAIGN_RELATIONSHIP_WIRE"],"w",buffering=1) as log:
            for line in sys.stdin:
                request=json.loads(line);method=request["method"]
                entry=dict(method=method,phase="sent")
                if method in ("npc.update","location.update","thread.update","session.update","presentation.live","campaign.open","workspace.apply"):entry["params"]=request["params"]
                log.write(json.dumps(entry)+"\n")
                p.stdin.write(line);p.stdin.flush();response=p.stdout.readline()
                if not response:break
                r=json.loads(response);ok="result" in r
                if ok and method=="npc.update":
                    mutation=True
                    if mode=="bad-ack":
                        r["result"]["npc"]["name"]="SYNTHETIC WRONG ACK";response=json.dumps(r)+"\n"
                    if mode=="drop-ack":
                        log.write(json.dumps(dict(method=method,phase="dropped"))+"\n");break
                if mode=="bad-readback" and mutation and ok and method=="npc.get":
                    r["result"]["npc"]["name"]="SYNTHETIC WRONG READBACK";response=json.dumps(r)+"\n";mutation=False
                sys.stdout.write(response);sys.stdout.flush()
                entry=dict(method=method,phase="ack",ok=ok)
                if method in ("npc.update","location.update","thread.update","session.update","presentation.live","campaign.open","workspace.apply"):entry["result" if ok else "error"]=r["result" if ok else "error"]
                log.write(json.dumps(entry)+"\n")
    except BrokenPipeError:pass
    finally:
        p.stdin.close()
        try:p.wait(timeout=3)
        except subprocess.TimeoutExpired:p.kill();p.wait()
if os.environ.get("CAMPAIGN_RELATIONSHIP_PROXY"):
    proxy();sys.exit()
out=Path(sys.argv[1]).resolve() if len(sys.argv)>1 else Path(tempfile.mkdtemp(prefix="native-relationship-"))
out.mkdir(parents=True,exist_ok=True)
def seed(name):
    work=Path(tempfile.mkdtemp(prefix=name+"-",dir=out));package=work/"synthetic.campaign"
    p=subprocess.Popen([host,"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
    serial=rev=0
    def call(method,**params):
        nonlocal serial,rev
        serial+=1;p.stdin.write(json.dumps(dict(jsonrpc="2.0",id=serial,method=method,params=params))+"\n");p.stdin.flush()
        row=json.loads(p.stdout.readline());assert "result" in row,row
        r=row["result"];rev=r.get("revision",rev) if isinstance(r,dict) else rev;return r
    def edit(method,**params):return call(method,expectedRevision=rev,**params)
    edit("campaign.new",name="Private relationships (synthetic)")
    guide=edit("npc.create",name="A Guide")["npc"];friend=edit("npc.create",name="B Witness")["npc"]
    old=edit("npc.create",name="C Archived")["npc"];missing=edit("npc.create",name="D Missing")["npc"]
    loc=edit("location.create",name="Harbor")["location"]
    fac=edit("faction.create",name="Guild")["faction"]
    thread=edit("thread.create",title="Thread")["thread"]
    session=edit("session.create",title="Session")["session"]
    plain=edit("item.create",name="Plain relic")["item"];padded=edit("item.create",name="Padded relic")["item"]
    guide=edit("faction.affiliation.set",npcId=guide["id"],factionId=fac["id"],affiliation={"label":"Member","classification":{"kind":"member","role":"PRIVATE_ROLE"}})["npc"]
    guide["presentation"]["playerDescription"]="A patient guide."
    guide["presentation"]["relationships"]=[{"targetId":old["id"],"label":"Historical archived"},{"targetId":missing["id"],"label":"Historical missing"}]
    edit("npc.update",npcId=guide["id"],presentation=guide["presentation"])
    session["links"]=[{"kind":"npc","targetId":old["id"],"label":"Archived session link"},{"kind":"npc","targetId":missing["id"],"label":"Missing session link"},{"kind":"item","targetId":plain["id"],"label":"Plain item link"}]
    edit("session.update",session=session)
    edit("record.archive",target={"kind":"npc","id":old["id"]})
    target={"kind":"npc","id":missing["id"]}
    edit("record.deletePermanent",target=target,confirmation={"target":target,"confirmed":True})
    edit("campaign.save",path=str(package));p.stdin.close();assert p.wait()==0
    # Only our freshly created synthetic package, never a user campaign.
    import sqlite3
    with sqlite3.connect(package/"campaign.sqlite") as db:
        items=json.loads(db.execute("SELECT items_json FROM item_catalog").fetchone()[0])
        for item in items:item["id"]="same" if item["id"]==plain["id"] else " same "
        db.execute("UPDATE item_catalog SET items_json=?",(json.dumps(items),))
        session=json.loads(db.execute("SELECT record_json FROM session_record WHERE id=?",(session["id"],)).fetchone()[0])
        session["links"][2]["targetId"]="same"
        db.execute("UPDATE session_record SET record_json=? WHERE id=?",(json.dumps(session),session["id"]))
    db.close()
    return work,package,dict(guide=guide["id"],friend=friend["id"],old=old["id"],missing=missing["id"],loc=loc["id"],fac=fac["id"],thread=thread["id"],session=session["id"])
def tap(e,t,key):e.append(dict(t=t,type="tap",key=key,hold=.04,window="gm"))
def typ(e,t,text):e.append(dict(t=t,type="type",text=text,every=.02,window="gm"))
def replace(e,t,key,text):
    tap(e,t,key);e.append(dict(t=t+.15,type="key",name="a",cmd=True,window="gm"));typ(e,t+.3,text)
def opening(package):
    e=[];tap(e,.4,"browse-open");e.append(dict(t=.85,type="file-dialog",path=str(package),window="gm"));tap(e,1.4,"open-campaign");tap(e,3.1,"npc-0");return e
def run(name,work,e,at,checkpoints="",mode="normal",window="gm"):
    script=work/(name+"-journey.json");script.write_text(json.dumps(dict(events=e)))
    wire=out/(name+"-wire.jsonl")
    env=dict(os.environ,CAMPAIGN_HOST=str(Path(__file__).resolve()),CAMPAIGN_RELATIONSHIP_REAL_HOST=str(host),CAMPAIGN_RELATIONSHIP_PROXY=mode,CAMPAIGN_RELATIONSHIP_WIRE=str(wire))
    env.pop("CAMPAIGN_DEVELOPMENT_FIXTURE_PATH",None)
    args=[binary,"--realtime","--window",window,"--size","1800x2400","--scale","1","--fps","30","--script",script,"--at",str(at),"--tree",out/f"{name}.json","--snap",out/f"{name}.png"]
    if checkpoints:args+=["--tree-at",checkpoints]
    with (out/f"{name}.log").open("w")as log:subprocess.run(args,env=env,stdout=log,stderr=subprocess.STDOUT,check=True)
    return json.loads((out/f"{name}.json").read_text()),[json.loads(l) for l in wire.read_text().splitlines()]
def at(name,i):return json.loads((out/f"{name}.{i}.json").read_text())
def visible(t,key):return " ".join(x.get("text")or""for x in t["elements"]if x.get("key")==key and not x.get("exiting",False))
def has(t,string):return any(string in (x.get("text")or"")and not x.get("exiting",False)for x in t["elements"])
def sent(w,m):return [x for x in w if x["phase"]=="sent"and x["method"]==m]
def ack(w,m):return [x for x in w if x["phase"]=="ack"and x["method"]==m]

def readback(pkg,ids):
    calls=[("campaign.open",dict(path=str(pkg),expectedRevision=0)),("npc.get",dict(npcId=ids["guide"])),("npc.get",dict(npcId=ids["friend"])),("location.get",dict(locationId=ids["loc"])),("thread.get",dict(threadId=ids["thread"])),("session.get",dict(sessionId=ids["session"])),("presentation.status",{}),("presentation.live",{})]
    raw="".join(json.dumps(dict(method=m,params=p))+"\n"for m,p in calls)
    r=[json.loads(l)for l in subprocess.check_output([host,"run"],input=raw,text=True).splitlines()]
    assert all("result"in x for x in r),r;return [x["result"]for x in r]
def run_full_x11(package,ids):
    """Real single enabled gestures instead of fixed-time headless taps.

    The pinned headless await-key API waits only for presence. The accepted
    Host-check row is deliberately stationary (may be disabled during
    elapsed work); it cannot certify action admission. Use real AT-SPI
    eligibility immediately after the exact elapsed ACK instead.
    """
    import select,time
    from importlib.util import spec_from_file_location,module_from_spec
    from gi.repository import Gio,GLib
    spec=spec_from_file_location("x11_sibling_helpers",Path(__file__).with_name("verify-optimized-candidate-x11.py"))
    common=module_from_spec(spec);spec.loader.exec_module(common)
    A,ACTION,COMPONENT,TEXT=common.A,common.ACTION,common.COMPONENT,common.TEXT
    PROPERTIES,DBUS,REGISTRY=common.PROPERTIES,common.DBUS,common.REGISTRY
    EDITABLE,ENABLED,FOCUSED=common.EDITABLE,common.ENABLED,common.FOCUSED
    call,props,state,children=common.call,common.props,common.states,common.children
    wire_path=out/"full-wire.jsonl"
    def wire():return [json.loads(x) for x in wire_path.read_text().splitlines() if x.endswith("}")] if wire_path.exists() else []
    def count(method,phase="ack"):return sum(x["method"]==method and x["phase"]==phase and (phase!="ack" or x["ok"]) for x in wire())
    processes=[];logs=[]
    env=dict(os.environ)
    for key in ("DISPLAY","WAYLAND_DISPLAY","WAYLAND_SOCKET","XAUTHORITY","AT_SPI_BUS_ADDRESS","DBUS_SESSION_BUS_ADDRESS","DBUS_STARTER_ADDRESS","DBUS_STARTER_BUS_TYPE","CAMPAIGN_DEVELOPMENT_FIXTURE_PATH"):
        env.pop(key,None)
    with tempfile.TemporaryDirectory(prefix="native-relationship-x11-") as private:
        private=Path(private)
        for key in ("runtime","cache","config","data","home","state"):
            (private/key).mkdir(mode=0o700)
        env.update(XDG_RUNTIME_DIR=str(private/"runtime"),XDG_CACHE_HOME=str(private/"cache"),
                   XDG_CONFIG_HOME=str(private/"config"),XDG_DATA_HOME=str(private/"data"),
                   HOME=str(private/"home"),XDG_STATE_HOME=str(private/"state"),GSETTINGS_BACKEND="memory",NO_AT_BRIDGE="0")
        def log(name):
            f=(out/name).open("w");logs.append(f);return f
        def launch(argv,**kwargs):
            p=subprocess.Popen([str(x) for x in argv],env=env,**kwargs);processes.append(p);return p
        def shell(*args,required=True):
            return subprocess.run([str(x) for x in args],env=env,text=True,capture_output=True,check=required,timeout=20).stdout.strip()
        def xdo(*args,required=True):
            return shell(os.environ.get("CAMPAIGN_XDOTOOL","xdotool"),*args,required=required)
        def firstline(p):
            assert select.select([p.stdout],[],[],15)[0],p.args
            return p.stdout.readline().strip()
        def window(title):
            found=xdo("search","--onlyvisible","--name",f"^{title}$",required=False).splitlines()
            assert len(found)<=1,(title,found)
            return found[0] if found else None
        def shot(wid,name):
            shell("import","-window",wid,out/(name+".png"))
        try:
            x=launch([os.environ.get("CAMPAIGN_XVFB","Xvfb"),"-displayfd","1","-screen","0","3200x2300x24","-nolisten","tcp","-ac"],stdout=subprocess.PIPE,stderr=log("full-xvfb.log"),text=True)
            display=firstline(x);assert display.isdigit();env["DISPLAY"]=":"+display
            b=launch(["dbus-daemon","--session","--nofork","--print-address=1"],stdout=subprocess.PIPE,stderr=log("full-dbus.log"),text=True)
            env["DBUS_SESSION_BUS_ADDRESS"]=firstline(b)
            session=common.connect(env["DBUS_SESSION_BUS_ADDRESS"])
            ref=("org.a11y.Bus","/org/a11y/bus")
            call(session,ref,PROPERTIES,"Set",GLib.Variant("(ssv)",("org.a11y.Status","IsEnabled",GLib.Variant("b",True))))
            env["AT_SPI_BUS_ADDRESS"]=call(session,ref,"org.a11y.Bus","GetAddress")[0]
            access=common.connect(env["AT_SPI_BUS_ADDRESS"]);children(access,REGISTRY)
            launch([os.environ.get("CAMPAIGN_X11_WM","xfwm4"),"--compositor=off","--replace"],stdout=log("full-wm.log"),stderr=subprocess.STDOUT)
            common.wait(lambda:"# 0x" in shell("xprop","-root","_NET_SUPPORTING_WM_CHECK",required=False),"private WM")
            env.update(CAMPAIGN_HOST=str(Path(__file__).resolve()),CAMPAIGN_RELATIONSHIP_REAL_HOST=str(host),
                       CAMPAIGN_RELATIONSHIP_PROXY="normal",CAMPAIGN_RELATIONSHIP_WIRE=str(wire_path))
            native=launch([binary,str(package)],stdout=log("full.log"),stderr=subprocess.STDOUT)
            gm_wid=common.wait(lambda:window("Campaign Manager"),"GM window")
            xdo("windowsize",gm_wid,1900,2100);xdo("windowmove",gm_wid,10,10);xdo("windowactivate","--sync",gm_wid)
            def registered():
                for ref in children(access,REGISTRY):
                    pid=call(access,(DBUS,"/org/freedesktop/DBus"),DBUS,"GetConnectionUnixProcessID",GLib.Variant("(s)",(ref[0],)))[0]
                    if pid==native.pid:return ref
            app_ref=common.wait(registered,"exact native accessibility application")
            def window_ref(title):
                return next((ref for ref in children(access,app_ref) if props(access,ref).get("Name")==title),None)
            gm_ref=common.wait(lambda:window_ref("Campaign Manager"),"GM accessibility window")
            def rows(full=False):
                return common.tree(access,gm_ref,full)
            def keyed(key):
                refs=[r["ref"] for r in rows() if r["id"]==key]
                assert len(refs)<=1,(key,refs)
                return tuple(refs[0]) if refs else None
            def enabled(key):
                ref=keyed(key)
                return ref and ENABLED in state(access,ref)
            def text(key):
                ref=keyed(key)
                return props(access,ref).get("Name","") if ref else ""
            def fresh_ack():
                if count("presentation.pause")==0:
                    return
                before=count("presentation.heartbeat")
                common.wait(lambda:count("presentation.heartbeat")>before and count("presentation.heartbeat","sent")==count("presentation.heartbeat"),"fresh elapsed ACK",15)
            def click(key):
                fresh_ack()
                ref=common.wait(lambda:r if (r:=keyed(key)) and ENABLED in state(access,r) else None,key+" enabled")
                actions=[call(access,ref,ACTION,"GetName",GLib.Variant("(i)",(i,)))[0]
                         for i in range(props(access,ref,ACTION)["NActions"])]
                assert "click" in actions,(key,actions)
                x,y,w,h=call(access,ref,COMPONENT,"GetExtents",GLib.Variant("(u)",(0,)))[0]
                assert w>0 and h>0 and x>=0 and y>=0,(key,x,y,w,h)
                xdo("mousemove",int(x+w/2),int(y+h/2));xdo("click",1)
            def replace(key,value):
                ref=common.wait(lambda:r if (r:=keyed(key)) and EDITABLE in state(access,r) and ENABLED in state(access,r) else None,key+" editable")
                def field():
                    # Re-resolve only the read-only exact field when Rune
                    # replaces accessibility interfaces during a heartbeat.
                    # Never replay GrabFocus, typing, or a UI action.
                    deadline=time.monotonic()+3
                    while time.monotonic()<deadline:
                        try:
                            current=keyed(key)
                            if current:
                                return call(access,current,TEXT,"GetText",GLib.Variant("(ii)",(0,-1)))[0]
                        except GLib.Error as error:
                            if not any(name in str(error) for name in (
                                "org.freedesktop.DBus.Error.UnknownObject",
                                "org.freedesktop.DBus.Error.UnknownInterface",
                            )):
                                raise
                        time.sleep(.1)
                    raise AssertionError(key+" exact text interface unavailable")
                assert call(access,ref,COMPONENT,"GrabFocus")[0]
                common.wait(lambda:FOCUSED in state(access,keyed(key)),key+" focused")
                # Independent GTK selection owner preserves exact Unicode
                # and leading/trailing whitespace through actual clipboard.
                paste_script = """import gi,sys
gi.require_version('Gtk','3.0')
from gi.repository import Gtk,Gdk
board=Gtk.Clipboard.get(Gdk.SELECTION_CLIPBOARD)
board.set_text(sys.argv[1],-1)
print('ready',flush=True)
Gtk.main()
"""
                cp=launch([sys.executable,"-c",paste_script,value],stdout=subprocess.PIPE,stderr=log("clipboard-"+key+f"-{time.monotonic_ns()}.log"),text=True)
                assert firstline(cp)=="ready"
                xdo("key","ctrl+a");xdo("key","ctrl+v")
                common.wait(lambda:field()==value,key+" exact value")
                cp.terminate();cp.wait(timeout=5)
            def act(key,method):
                before=count(method)
                click(key)
                common.wait(lambda:count(method)==before+1,method+" exact ACK")
                assert count(method,"sent")==before+1
            def checkpoint(i):
                raw=common.wait(lambda:rows(True),"complete current accessibility tree")
                # Preserve the original text/status assertions using a
                # direct projection of the independent actual AT-SPI tree;
                # retain the original raw tree beside each screenshot.
                (out/f"full.{i}-ax.json").write_text(json.dumps(raw,indent=2))
                normalized={"elements":[dict(key=r["id"],text=r.get("text") or r["name"],
                                             focusable=11 in r["states"],inert=ENABLED not in r["states"]) for r in raw]}
                (out/f"full.{i}.json").write_text(json.dumps(normalized,indent=2))
                shot(gm_wid,f"full.{i}")
                return normalized
            def await_status(message):
                common.wait(lambda:message.lower() in text("status").lower(),message)
            def expect_field(i,field):
                common.wait(lambda:not enabled(f"relationship-field-{i}") and any(field in row["name"] and "linked records" in row["name"] for row in rows()),field+" selected")
            def open_relationship():
                click("relationship-open")
                common.wait(lambda:enabled("relationship-back") and keyed("relationship-relationship-editor"),"exact relationship editor")
            def close_relationship():
                click("relationship-back")
                common.wait(lambda:enabled("relationship-open") and not keyed("relationship-relationship-editor"),"dossier retained")
            def add(i,label_index):
                click(f"relationship-add-{i}")
                common.wait(lambda:enabled(f"relationship-label-{label_index}"),"exact added link")
            def apply(method,index):
                act("relationship-apply",method)
                await_status("Private relationship links applied")
                checkpoint(index)
            def focused_destination():
                candidate=next((row["result"] for row in reversed(wire()) if row["phase"]=="ack" and row["method"]=="workspace.apply" and row["ok"]),None)
                if candidate is None:return None
                layout=candidate["state"]["working"]
                def pane(node):
                    if node["kind"]=="pane":return node if node["id"]==layout["focusedPane"] else None
                    return pane(node["first"]) or pane(node["second"])
                owner=pane(layout["tree"])
                return next(t["destination"] for t in owner["tabs"] if t["id"]==owner["activeTab"])
            def destination(directory,row,kind,record_id,ready_index):
                act("workspace-"+directory,"workspace.apply")
                assert focused_destination()=={"kind":"directory","directory":directory},focused_destination()
                common.wait(lambda:enabled(row),"exact enabled directory row")
                checkpoint(ready_index)
                act(row,"workspace.apply")
                assert focused_destination()=={"kind":"record","recordKind":kind,"recordId":record_id},focused_destination()
                common.wait(lambda:enabled("relationship-open"),"exact owner read dossier")
                open_relationship()
            click("open-campaign")
            common.wait(lambda:count("campaign.open")==1,"campaign open")
            act("npc-0","workspace.apply")
            assert focused_destination()=={"kind":"record","recordKind":"npc","recordId":ids["guide"]}
            common.wait(lambda:enabled("relationship-open") and text("selected-npc")=="A Guide","exact NPC read dossier")
            act("stage-npc","presentation.stage")
            act("play","presentation.play")
            player_wid=common.wait(lambda:window("Player preview"),"player window")
            player_ref=common.wait(lambda:window_ref("Player preview"),"player accessibility window")
            xdo("windowmove",player_wid,2000,30);xdo("windowactivate","--sync",gm_wid)
            act("pause","presentation.pause")
            from presenter_mode_proof import return_gm_after_play
            return_gm_after_play(access,gm_ref)
            common.wait(lambda:any(r["id"]=="public-name" and r["name"]=="A Guide" for r in common.tree(access,player_ref)),"held public guide")
            shot(player_wid,"full-held-before")
            open_relationship()
            replace("relationship-label-1","  PRIVATE_MISSING_NPC é  ")
            checkpoint(0)
            click("relationship-remove-0")
            common.wait(lambda:not keyed("relationship-label-1"),"exact archived link removed")
            add(0,1)
            replace("relationship-label-1","  PRIVATE_WITNESS é  ")
            click("relationship-field-1");expect_field(1,"Locations")
            add(0,0)
            replace("relationship-label-0","  PRIVATE_HARBOR é  ")
            checkpoint(1)
            before=count("campaign.save","sent");click("save-campaign")
            await_status("Apply or discard private relationship links")
            assert count("campaign.save","sent")==before
            before=count("workspace.apply","sent");click("workspace-locations")
            common.wait(lambda:enabled("draft-nav-cancel"),"explicit dirty navigation")
            assert count("workspace.apply","sent")==before
            click("draft-nav-cancel");await_status("draft retained")
            assert count("workspace.apply","sent")==before
            checkpoint(2)
            apply("npc.update",3);close_relationship()
            destination("locations","directory-2-dossier-0","location",ids["loc"],4)
            add(1,0);replace("relationship-label-0","  PRIVATE_ASSOC_NPC  ")
            click("relationship-field-1");expect_field(1,"Associated factions")
            add(0,0);replace("relationship-label-0","  PRIVATE_ASSOC_FACTION  ")
            checkpoint(5);apply("location.update",6);close_relationship()
            destination("threads","directory-2-story-0","thread",ids["thread"],7)
            add(0,0);replace("relationship-label-0","  PRIVATE_THREAD_PERSON  ")
            click("relationship-field-1");expect_field(1,"Locations")
            add(0,0);replace("relationship-label-0","  PRIVATE_THREAD_PLACE  ")
            click("relationship-field-2");expect_field(2,"Factions")
            add(0,0);replace("relationship-label-0","  PRIVATE_THREAD_FACTION  ")
            checkpoint(8);apply("thread.update",9);close_relationship()
            destination("sessions","directory-2-story-0","session",ids["session"],10)
            click("relationship-kind-item")
            common.wait(lambda:enabled("relationship-add-0") and not enabled("relationship-kind-item"),"exact item targets")
            add(0,3);replace("relationship-label-3","  PRIVATE_PADDED_ITEM é  ")
            replace("relationship-label-1","  PRIVATE_SESSION_MISSING  ")
            checkpoint(11);apply("session.update",12);close_relationship()
            act("save-campaign","campaign.save");await_status("Campaign saved")
            open_relationship()
            final=checkpoint("final")
            (out/"full.json").write_text(json.dumps(final,indent=2));shot(gm_wid,"full")
            shot(player_wid,"full-held-after")
            assert subprocess.run(["compare","-metric","AE",str(out/"full-held-before.png"),str(out/"full-held-after.png"),"null:"],env=env,capture_output=True,text=True).returncode==0
            player=common.wait(lambda:common.tree(access,player_ref,True),"complete player accessibility")
            assert "PRIVATE_" not in json.dumps(player)
            (out/"full-player-ax.json").write_text(json.dumps(player,indent=2))
            act("stop","presentation.stop")
            common.wait(lambda:not window("Player preview"),"verified stopped player")
            return final,wire()
        except Exception:
            try:checkpoint("failed")
            except Exception:pass
            raise
        finally:
            for p in reversed(processes):
                if p.poll() is None:p.terminate()
            for p in reversed(processes):
                try:p.wait(timeout=8)
                except subprocess.TimeoutExpired:p.kill();p.wait()
            for f in logs:f.close()

work,pkg,ids=seed("full")
tree,wire=run_full_x11(pkg,ids)
assert has(at("full",0),"Archived · historical link")
assert has(at("full",0),"Unavailable · historical link retained")
assert "draft" in visible(at("full",2),"status").lower()
for checkpoint,key in ((4,"directory-2-dossier-0"),(7,"directory-2-story-0"),(10,"directory-2-story-0")):
    assert any(x.get("key")==key and not x.get("exiting",False) for x in at("full",checkpoint)["elements"]),at("full",checkpoint)
for checkpoint in (3,6,9,12):
    assert "Private relationship links applied" in visible(at("full",checkpoint),"status")
assert has(tree,"Archived · historical link") and has(tree,"Unavailable · historical link retained")
for method in ("npc.update","location.update","thread.update","session.update","campaign.save"):
    assert len(sent(wire,method))==1 and all(x["ok"] for x in ack(wire,method)),method
assert not sent(wire,"faction.affiliation.set")
assert len(sent(wire,"presentation.stage"))==1
# Exactly one explicit published frame; changing private edges while paused
# must neither change it nor cause another publication.
live=[x["result"] for x in ack(wire,"presentation.live") if x["ok"] and x["result"] is not None]
assert live and all(x==live[0] for x in live),live
assert not any("PRIVATE_" in json.dumps(x)for x in live)
r=readback(pkg,ids);guide=r[1]["npc"];friend=r[2]["npc"];loc=r[3]["location"];thread=r[4]["thread"];session=r[5]["session"]
def link(target,label):return {"targetId":target,"label":label}
assert guide["presentation"]["relationships"]==[link(ids["missing"],"  PRIVATE_MISSING_NPC é  "),link(ids["friend"],"  PRIVATE_WITNESS é  ")]
assert guide["presentation"]["locations"]==[link(ids["loc"],"  PRIVATE_HARBOR é  ")]
assert guide["presentation"]["factions"]==[dict(link(ids["fac"],"Member"),classification={"kind":"member","role":"PRIVATE_ROLE"})]
assert friend["presentation"]["relationships"]==[] and friend["presentation"]["locations"]==[]
assert loc["associatedNpcs"]==[link(ids["friend"],"  PRIVATE_ASSOC_NPC  ")]
assert loc["associatedFactions"]==[link(ids["fac"],"  PRIVATE_ASSOC_FACTION  ")]
assert thread["people"]==[link(ids["guide"],"  PRIVATE_THREAD_PERSON  ")]
assert thread["locations"]==[link(ids["loc"],"  PRIVATE_THREAD_PLACE  ")]
assert thread["factions"]==[link(ids["fac"],"  PRIVATE_THREAD_FACTION  ")]
assert session["links"]==[dict(link(ids["old"],"Archived session link"),kind="npc"),dict(link(ids["missing"],"  PRIVATE_SESSION_MISSING  "),kind="npc"),dict(link("same","Plain item link"),kind="item"),dict(link(" same ","  PRIVATE_PADDED_ITEM é  "),kind="item")],session["links"]
assert r[-1] is None
assert "PRIVATE_" not in json.dumps(r[-2:])
# Fresh player renderer never receives private links, labels or role.
# --size selects the captured Player window, not the GM peer. The
# default 1200x760 GM sidebar clips npc-0 below its scroll viewport
# after the directory rows. Resize that separate GM viewport using
# the same 1800x1900 geometry already used by the dossier Player replay.
e=[dict(t=.1,type="resize",dw=600,dh=1140,dur=.2,window="gm")]
e.extend(opening(pkg));tap(e,4.5,"play")
player,pwire=run("player",work,e,6.7,window="player")
assert visible(player,"public-name")=="A Guide" and visible(player,"public-description")=="A patient guide.",player
assert "PRIVATE_" not in json.dumps(player)
assert not sent(pwire,"npc.update") and not sent(pwire,"campaign.save")
for mode in ("bad-ack","drop-ack","bad-readback"):
    failwork,failpkg,failids=seed(mode)
    e=opening(failpkg);tap(e,4.5,"relationship-open");replace(e,5.4,"relationship-label-1","  PRIVATE_RECOVERY  ");tap(e,7.0,"relationship-apply")
    t,w=run(mode,failwork,e,10.0,mode=mode)
    assert len(sent(w,"npc.update"))==1 and not sent(w,"campaign.save")
    assert "reconcile" in visible(t,"status").lower() or "no automatic retry" in visible(t,"status").lower(),visible(t,"status")
    assert "PRIVATE_RECOVERY" in json.dumps(t),t
    assert readback(failpkg,failids)[1]["npc"]["presentation"]["relationships"][1]["label"]=="Historical missing"
print(f"Native four-owner exact directed historical relationships, independent readback, player isolation and uncertainty verified: {out}")
