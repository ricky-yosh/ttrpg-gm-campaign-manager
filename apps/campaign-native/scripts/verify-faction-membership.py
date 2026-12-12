#!/usr/bin/env python3
"""Real native GM canonical faction workflow; fresh synthetic packages only."""
import json,os,subprocess,sys,tempfile
from pathlib import Path
app=Path(__file__).resolve().parent.parent
host=Path(os.environ.get("CAMPAIGN_FACTION_REAL_HOST",os.environ.get("CAMPAIGN_HOST",app.parent.parent/"target/debug/campaign"))).resolve()
binary=Path(os.environ.get("CAMPAIGN_NATIVE_BIN",app/"target/debug/campaign-native")).resolve()
def proxy():
    mode=os.environ["CAMPAIGN_FACTION_PROXY"]
    p=subprocess.Popen([host,"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
    mutation=False
    try:
        with open(os.environ["CAMPAIGN_FACTION_WIRE"],"w",buffering=1) as log:
            for line in sys.stdin:
                request=json.loads(line);method=request["method"]
                entry=dict(method=method,phase="sent")
                if method in ("faction.affiliation.set","faction.structure.set","faction.members"):entry["params"]=request["params"]
                log.write(json.dumps(entry)+"\n")
                p.stdin.write(line);p.stdin.flush();response=p.stdout.readline()
                if not response:break
                r=json.loads(response);ok="result" in r
                if ok and method=="faction.affiliation.set":
                    mutation=True
                    if mode=="bad-ack":
                        r["result"]["npc"]["name"]="SYNTHETIC WRONG ACK";response=json.dumps(r)+"\n"
                    if mode=="drop-ack":
                        log.write(json.dumps(dict(method=method,phase="dropped"))+"\n");break
                if mode=="bad-readback" and mutation and ok and method=="npc.get":
                    r["result"]["npc"]["name"]="SYNTHETIC WRONG READBACK";response=json.dumps(r)+"\n";mutation=False
                sys.stdout.write(response);sys.stdout.flush()
                entry=dict(method=method,phase="ack",ok=ok)
                if method in ("faction.affiliation.set","faction.structure.set","faction.members"):entry["result" if ok else "error"]=r["result" if ok else "error"]
                log.write(json.dumps(entry)+"\n")
    except BrokenPipeError:pass
    finally:
        p.stdin.close()
        try:p.wait(timeout=3)
        except subprocess.TimeoutExpired:p.kill();p.wait()
if os.environ.get("CAMPAIGN_FACTION_PROXY"):
    proxy();sys.exit()
out=Path(sys.argv[1]).resolve() if len(sys.argv)>1 else Path(tempfile.mkdtemp(prefix="native-faction-"))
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
    edit("campaign.new",name="Canonical faction demo (synthetic)")
    guide=edit("npc.create",name="Guide")["npc"];friend=edit("npc.create",name="Friendly witness")["npc"];old=edit("npc.create",name="Historic member")["npc"]
    guild=edit("faction.create",name="Guild")["faction"];annex=edit("faction.create",name="Annex")["faction"]
    historic=edit("faction.create",name="Historical A")["faction"];retained=edit("faction.create",name="Historical B")["faction"]
    guild["description"]="Ordinary traders.";guild["gmNotes"]="PRIVATE_FACTION_NOTES_CANARY";edit("faction.update",faction=guild)
    guide["presentation"]["playerDescription"]="A patient guide."
    guide["presentation"]["factions"]=[{"targetId":guild["id"],"label":" mEmBeR "},{"targetId":historic["id"],"label":"Historical ally"},{"targetId":retained["id"],"label":"PRIVATE_RETAINED_LINK"}]
    friend["presentation"]["factions"]=[{"targetId":guild["id"],"label":" Friendly "}]
    old["presentation"]["factions"]=[{"targetId":guild["id"],"label":"Member"}]
    for npc in (guide,friend,old):edit("npc.update",npcId=npc["id"],presentation=npc["presentation"])
    edit("record.archive",target={"kind":"faction","id":historic["id"]})
    edit("record.archive",target={"kind":"faction","id":retained["id"]})
    edit("record.archive",target={"kind":"npc","id":old["id"]})
    edit("campaign.save",path=str(package));p.stdin.close();assert p.wait()==0
    return work,package,dict(guide=guide["id"],friend=friend["id"],old=old["id"],guild=guild["id"],annex=annex["id"],historic=historic["id"],retained=retained["id"])
def tap(e,t,key):
    # The native status-check button is mounted only when the verified
    # host is ready and authoritative controls are not blocked. A scripted
    # wait_s waits for an actual live key with the virtual clock stopped;
    # merely move the pointer there (never click or send a check RPC).
    # This avoids a fixed-time tap racing a short elapsed-only heartbeat.
    e.append(dict(t=t,type="move",key="check-host-state",wait_s=4.,window="gm"))
    e.append(dict(t=t,type="tap",key=key,hold=.04,wait_s=4.,window="gm"))
def typ(e,t,text):e.append(dict(t=t,type="type",text=text,every=.02,window="gm"))
def replace(e,t,key,text):
    tap(e,t,key);e.append(dict(t=t+.15,type="key",name="a",cmd=True,window="gm"));typ(e,t+.3,text)
def opening(package):
    e=[];tap(e,.4,"browse-open");e.append(dict(t=.85,type="file-dialog",path=str(package),window="gm"));tap(e,1.4,"open-campaign");tap(e,3.1,"npc-0");return e
def npc_phase(e,start=4.5):
    tap(e,start,"faction-open")
    # One admitted local selection/classification, before role input.
    tap(e,start+1.15,"faction-affiliation-0")
    tap(e,start+2.2,"faction-class-member")
    tap(e,start+2.9,"faction-member-role");typ(e,start+3.1," PRIVATE_ROLE_NPC ")
def run(name,work,e,at,checkpoints="",mode="normal",window="gm"):
    script=work/(name+"-journey.json");script.write_text(json.dumps(dict(events=e)))
    wire=out/(name+"-wire.jsonl")
    local=work/(name+"-xdg")
    for key in ("home","runtime","state","config","data","cache"):
        (local/key).mkdir(parents=True,exist_ok=True,mode=0o700)
    env=dict(os.environ,CAMPAIGN_HOST=str(Path(__file__).resolve()),CAMPAIGN_FACTION_REAL_HOST=str(host),CAMPAIGN_FACTION_PROXY=mode,CAMPAIGN_FACTION_WIRE=str(wire),
             HOME=str(local/"home"),XDG_RUNTIME_DIR=str(local/"runtime"),XDG_STATE_HOME=str(local/"state"),XDG_CONFIG_HOME=str(local/"config"),XDG_DATA_HOME=str(local/"data"),XDG_CACHE_HOME=str(local/"cache"))
    env.pop("CAMPAIGN_DEVELOPMENT_FIXTURE_PATH",None)
    args=[binary,"--realtime","--window",window,"--size","1600x1800" if window=="gm" else "1600x1500","--scale","1","--fps","30","--script",script,"--at",str(at),"--tree",out/f"{name}.json","--snap",out/f"{name}.png"]
    if checkpoints:args+=["--tree-at",checkpoints]
    with (out/f"{name}.log").open("w")as log:subprocess.run(args,env=env,stdout=log,stderr=subprocess.STDOUT,check=True)
    return json.loads((out/f"{name}.json").read_text()),[json.loads(l) for l in wire.read_text().splitlines()]
def run_full_x11(package):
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
    with tempfile.TemporaryDirectory(prefix="native-faction-x11-") as private:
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
            env.update(CAMPAIGN_HOST=str(Path(__file__).resolve()),CAMPAIGN_FACTION_REAL_HOST=str(host),
                       CAMPAIGN_FACTION_PROXY="normal",CAMPAIGN_FACTION_WIRE=str(wire_path))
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
                assert call(access,ref,ACTION,"DoAction",GLib.Variant("(i)",(actions.index("click"),)))[0],key
            def replace(key,value,expected_initial=None):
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
                if expected_initial is not None:
                    interfaces=call(access,ref,A,"GetInterfaces")[0]
                    if expected_initial=="" and TEXT not in interfaces:
                        # Rune exposes an empty editable field as its
                        # exact placeholder without the Text interface.
                        placeholders={"faction-member-role":"Optional member role","faction-relation-label":"Directed link label"}
                        assert key in placeholders and props(access,ref).get("Name")==placeholders[key],(key,interfaces)
                        assert EDITABLE in state(access,ref)
                        shot(gm_wid,"empty-"+key+"-"+str(count("faction.affiliation.set")))
                    else:assert field()==expected_initial,(key,field())
                assert call(access,ref,COMPONENT,"GrabFocus")[0]
                common.wait(lambda:FOCUSED in state(access,keyed(key)),key+" focused")
                xdo("key","ctrl+a");xdo("type","--clearmodifiers",value)
                common.wait(lambda:field()==value,key+" exact value")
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
            click("open-campaign")
            common.wait(lambda:count("campaign.open")==1,"campaign open")
            act("npc-0","workspace.apply")
            common.wait(lambda:enabled("faction-open") and text("selected-npc")=="Guide","exact NPC read dossier")
            act("stage-npc","presentation.stage")
            act("play","presentation.play")
            player_wid=common.wait(lambda:window("Player preview"),"player window")
            player_ref=common.wait(lambda:window_ref("Player preview"),"player accessibility window")
            xdo("windowmove",player_wid,2000,30);xdo("windowactivate","--sync",gm_wid)
            act("pause","presentation.pause")
            from presenter_mode_proof import return_gm_after_play
            return_gm_after_play(access,gm_ref)
            common.wait(lambda:any(r["id"]=="public-name" and r["name"]=="Guide" for r in common.tree(access,player_ref)),"held public guide")
            shot(player_wid,"full-held-before")

            click("faction-open");common.wait(lambda:enabled("faction-affiliation-0"),"NPC faction panel")
            click("faction-affiliation-0");click("faction-class-member")
            replace("faction-member-role"," PRIVATE_ROLE_NPC ",expected_initial="")
            before=count("campaign.save","sent")
            click("save-campaign")
            common.wait(lambda:"canonical faction draft" in text("status").lower(),"dirty Save guard")
            assert count("campaign.save","sent")==before
            checkpoint(0)
            before=count("workspace.apply","sent")
            click("workspace-factions")
            common.wait(lambda:enabled("draft-nav-cancel"),"explicit dirty navigation confirmation")
            assert count("workspace.apply","sent")==before
            checkpoint(1)
            click("draft-nav-cancel")
            common.wait(lambda:enabled("faction-affiliation-apply"),"exact retained faction draft")
            role=keyed("faction-member-role")
            assert call(access,role,TEXT,"GetText",GLib.Variant("(ii)",(0,-1)))[0]==" PRIVATE_ROLE_NPC "
            assert count("workspace.apply","sent")==before
            act("faction-affiliation-apply","faction.affiliation.set")
            common.wait(lambda:"Private canonical faction relationship updated" in text("status"),"exact membership applied")
            checkpoint(2)
            click("faction-affiliation-1")
            act("faction-affiliation-remove","faction.affiliation.set")
            common.wait(lambda:"Private canonical faction relationship updated" in text("status"),"historical affiliation removed")
            checkpoint(3)
            click("faction-back");common.wait(lambda:enabled("faction-open"),"NPC read dossier restored")
            act("workspace-factions","workspace.apply")
            act("directory-2-dossier-0","workspace.apply")
            common.wait(lambda:enabled("faction-open"),"Faction read dossier")
            click("faction-open");common.wait(lambda:enabled("faction-members-all"),"Faction membership panel mounted")
            act("faction-members-all","faction.members")
            common.wait(lambda:any("Historic member" in r["name"] for r in rows()),"historic all-members page")
            checkpoint(4)
            act("faction-members-active","faction.members")
            common.wait(lambda:not any("Historic member" in r["name"] for r in rows()),"active-only members")
            checkpoint(5)
            click("faction-npc-1")
            click("faction-class-member")
            replace("faction-affiliation-label","Member")
            replace("faction-member-role"," PRIVATE_ROLE_FACTION ",expected_initial="")
            act("faction-affiliation-apply","faction.affiliation.set")
            common.wait(lambda:"Private canonical faction relationship updated" in text("status"),"exact second NPC membership")
            checkpoint(6)
            act("faction-members-active","faction.members")
            common.wait(lambda:all(any(token in r["name"] or token in (r.get("text") or "") for r in rows(True)) for token in ("PRIVATE_ROLE_FACTION","PRIVATE_ROLE_NPC")),"both exact private roles")
            checkpoint(7)
            click("faction-structure-target-0")
            act("faction-parent-set","faction.structure.set")
            common.wait(lambda:"Private canonical faction relationship updated" in text("status"),"exact parent")
            checkpoint(8)
            click("faction-structure-target-0")
            replace("faction-relation-label","PRIVATE_TREATY_CANARY",expected_initial="")
            act("faction-ally-set","faction.structure.set")
            common.wait(lambda:"Private canonical faction relationship updated" in text("status"),"exact directed ally")
            checkpoint(9)
            act("save-campaign","campaign.save")
            common.wait(lambda:"Campaign saved" in text("status"),"saved canonical faction")
            checkpoint(10)
            shot(player_wid,"full-held-after")
            assert subprocess.run(["compare","-metric","AE",str(out/"full-held-before.png"),str(out/"full-held-after.png"),"null:"],env=env,capture_output=True,text=True).returncode==0
            act("stage-faction","presentation.stage")
            act("resume","presentation.resume")
            common.wait(lambda:any(r["id"]=="public-name" and r["name"]=="Guild" for r in common.tree(access,player_ref)),"resumed public Guild")
            player=common.wait(lambda:common.tree(access,player_ref,True),"complete player accessibility tree")
            assert not any(canary in json.dumps(player) for canary in ("PRIVATE_ROLE","PRIVATE_TREATY","PRIVATE_RETAINED","PRIVATE_FACTION_NOTES"))
            (out/"full-player-ax.json").write_text(json.dumps(player,indent=2));shot(player_wid,"full-player")
            final=checkpoint("final");(out/"full.json").write_text(json.dumps(final,indent=2));shot(gm_wid,"full")
            complete=common.wait(lambda:w if (w:=wire()) and len(w)%2==0 and all(a["phase"]=="sent" and b["phase"]=="ack" and a["method"]==b["method"] and b["ok"] for a,b in zip(w[::2],w[1::2])) else None,"complete successful normal wire pairs")
            return final,complete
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

def readback(package,ids):
    calls=[("campaign.open",dict(path=str(package),expectedRevision=0)),("npc.get",dict(npcId=ids["guide"])),("npc.get",dict(npcId=ids["friend"])),("faction.get",dict(factionId=ids["guild"])),("faction.get",dict(factionId=ids["annex"])),("faction.members",dict(factionId=ids["guild"],scope="active",offset=0,limit=50)),("faction.members",dict(factionId=ids["guild"],scope="all",offset=0,limit=50)),("presentation.faction",dict(factionId=ids["guild"])),("presentation.status",{}),("presentation.live",{})]
    raw="".join(json.dumps(dict(method=m,params=p))+"\n"for m,p in calls)
    r=[json.loads(l)for l in subprocess.check_output([host,"run"],input=raw,text=True).splitlines()]
    assert all("result"in x for x in r),r;return [x["result"]for x in r]
def at(name,i):return json.loads((out/f"{name}.{i}.json").read_text())
def visible(t,key):return " ".join(x.get("text")or""for x in t["elements"]if x.get("key")==key and not x.get("exiting",False))
def has(t,string):return any(string in (x.get("text")or"")and not x.get("exiting",False)for x in t["elements"])
def sent(w,m):return [x for x in w if x["phase"]=="sent"and x["method"]==m]
def ack(w,m):return [x for x in w if x["phase"]=="ack"and x["method"]==m]
def journey(package):
    e=opening(package);tap(e,4.3,"stage-npc");tap(e,5.6,"play");tap(e,7.0,"pause")
    tap(e,7.7,"shell-mode-gm")  # explicit GM authoring after automatic Presenter entry
    npc_phase(e,8.3)
    tap(e,12.5,"save-campaign");tap(e,13.2,"workspace-factions");tap(e,13.6,"draft-nav-cancel") # dirty guarded, no implicit apply
    tap(e,14.0,"faction-affiliation-apply")
    tap(e,15.6,"faction-affiliation-1");tap(e,16.4,"faction-affiliation-remove")
    tap(e,18.2,"faction-back");tap(e,19.0,"workspace-factions");tap(e,20.4,"directory-2-dossier-0")
    tap(e,21.7,"faction-open");tap(e,22.5,"faction-members-all")
    tap(e,24.0,"faction-members-active")
    tap(e,25.4,"faction-npc-1") # active Friendly legacy target, not yet member
    tap(e,26.8,"faction-class-member");replace(e,27.5,"faction-affiliation-label","Member")
    tap(e,28.6,"faction-member-role");typ(e,28.8," PRIVATE_ROLE_FACTION ")
    tap(e,29.9,"faction-affiliation-apply")
    tap(e,31.4,"faction-members-active")
    tap(e,32.8,"faction-structure-target-0");tap(e,33.6,"faction-parent-set")
    tap(e,35.2,"faction-structure-target-0");tap(e,36.0,"faction-relation-label");typ(e,36.2,"PRIVATE_TREATY_CANARY")
    tap(e,37.2,"faction-ally-set")
    tap(e,39.2,"save-campaign");tap(e,41.4,"stage-faction");tap(e,42.8,"resume")
    return e
if len(sys.argv)>2 and sys.argv[2]=="probe":
    work,pkg,ids=seed("probe")
    tree,wire=run("probe",work,journey(pkg),10.0,"8.5,8.9,9.3,9.8")
    assert any(x.get("key")=="faction-class-member" and x.get("focusable") for x in tree["elements"]),tree
    assert not sent(wire,"faction.affiliation.set") and not sent(wire,"faction.structure.set") and not sent(wire,"state.events")
    print(f"Local-only faction selection probe: {out}")
    sys.exit()
work,pkg,ids=seed("full")
tree,wire=run_full_x11(pkg)
assert len(sent(wire,"faction.affiliation.set"))==3 and len(sent(wire,"faction.structure.set"))==2 and len(sent(wire,"campaign.save"))==1,wire
assert not sent(wire,"state.events"),wire
assert "canonical faction draft" in visible(at("full",0),"status").lower()
pages=[x["result"] for x in ack(wire,"faction.members") if x["ok"]]
assert [[m["npcId"] for m in p["members"]] for p in pages]==[[ids["guide"],ids["old"]],[ids["guide"]],[ids["guide"],ids["friend"]]],pages
assert has(at("full",4),"Historic member") and not has(at("full",5),"Historic member")
assert has(at("full",7),"PRIVATE_ROLE_FACTION") and has(at("full",7),"PRIVATE_ROLE_NPC")
r=readback(pkg,ids);guide=r[1]["npc"];friend=r[2]["npc"];guild=r[3]["faction"];annex=r[4]["faction"]
links=guide["presentation"]["factions"];assert links==[{"targetId":ids["guild"],"label":" mEmBeR ","classification":{"kind":"member","role":" PRIVATE_ROLE_NPC "}},{"targetId":ids["retained"],"label":"PRIVATE_RETAINED_LINK"}],links
assert friend["presentation"]["factions"]==[{"targetId":ids["guild"],"label":"Member","classification":{"kind":"member","role":" PRIVATE_ROLE_FACTION "}}]
assert guild["structure"]=={"parentId":ids["annex"],"allies":[{"targetId":ids["annex"],"label":"PRIVATE_TREATY_CANARY"}],"rivals":[]}
assert "structure" not in annex
assert r[5]["total"]==2 and r[6]["total"]==3
assert not any(canary in json.dumps(r[7:])for canary in ("PRIVATE_ROLE","PRIVATE_TREATY","PRIVATE_RETAINED","PRIVATE_FACTION_NOTES"))
assert r[-1] is None # reopening merely restores stopped checkpoint
# Reopen the saved package in a fresh GUI process; explicit Play restores
# its saved public faction checkpoint. The independent player window never
# receives canonical membership, historical links, roles or structure.
# --size applies to the captured Player window, not its default 1200x760
# GM peer. Resize the separate GM to this verifier's 1600x1800 GM geometry
# before opening; the added sidebar directories otherwise clip npc-0.
e=[dict(t=.1,type="resize",dw=400,dh=1040,dur=.2,window="gm")]
e.extend(opening(pkg));tap(e,4.5,"play")
player,pwire=run("player",work,e,6.7,window="player")
assert visible(player,"public-name")=="Guild" and visible(player,"public-description")=="Ordinary traders.",player
assert not any(canary in json.dumps(player)for canary in ("PRIVATE_ROLE","PRIVATE_TREATY","PRIVATE_RETAINED","PRIVATE_FACTION_NOTES"))
assert not sent(pwire,"faction.affiliation.set") and not sent(pwire,"faction.structure.set") and not sent(pwire,"campaign.save") and not sent(pwire,"state.events")
# Unsupported accepted acknowledgement, lost result, and same-revision
# altered changed NPC readback are never retried or implicitly saved.
for mode in ("bad-ack","drop-ack","bad-readback"):
    failwork,failpkg,failids=seed(mode)
    e=opening(failpkg);npc_phase(e,4.5);tap(e,8.9,"faction-affiliation-apply")
    t,w=run(mode,failwork,e,11.2,mode=mode)
    assert len(sent(w,"faction.affiliation.set"))==1 and not sent(w,"campaign.save") and not sent(w,"state.events")
    assert "no automatic retry" in visible(t,"status") or "reconcile" in visible(t,"status").lower(),visible(t,"status")
    assert "SYNTHETIC WRONG" not in visible(t,"status")
    saved=readback(failpkg,failids)
    assert saved[1]["npc"]["presentation"]["factions"][0]=={"targetId":failids["guild"],"label":" mEmBeR "}
print(f"Native canonical faction two-page workflow, exact private labels/roles, computed membership, directed structure, actual player redaction and uncertainty verified: {out}")
