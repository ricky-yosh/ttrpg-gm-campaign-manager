#!/usr/bin/env python3
"""Actual Rune item/thread card authoring and two-window redaction/hold proof.
Only synthetic disposable packages; never uses a development fixture.
"""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

app=Path(__file__).resolve().parent.parent
host=Path(os.environ.get("CAMPAIGN_HOST",app.parent.parent/"target/debug/campaign")).resolve()
binary=Path(os.environ.get("CAMPAIGN_NATIVE_BIN",app/"target/debug/campaign-native")).resolve()
out=Path(sys.argv[1]).resolve() if len(sys.argv)>1 else Path(tempfile.mkdtemp())
out.mkdir(parents=True,exist_ok=True)
mode=sys.argv[2] if len(sys.argv)>2 else "all"
proxy=app/"scripts/worker-host-proxy.py"
ITEM_TITLE="Lantern of the quay"
ITEM_DESC="Literal <img> · a small amber light."
THREAD_TITLE="Harbor reminder"
THREAD_DESC="A simple public promise."

def seed(name):
    work=Path(tempfile.mkdtemp(prefix="card-",dir=out))
    package=work/(name+".campaign")
    p=subprocess.Popen([host,"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
    serial=rev=0
    def call(method,**params):
        nonlocal serial,rev
        serial+=1
        p.stdin.write(json.dumps(dict(jsonrpc="2.0",id=serial,method=method,params=params))+"\n")
        p.stdin.flush()
        row=json.loads(p.stdout.readline());assert "result"in row,row
        r=row["result"]
        if isinstance(r,dict):rev=r.get("revision",rev)
        return r
    def edit(method,**params):return call(method,expectedRevision=rev,**params)
    edit("campaign.new",name="Synthetic explicit player cards")
    item=edit("item.create",name="PRIVATE_ITEM_NAME")["item"]
    item["description"]="PRIVATE_ITEM_DESCRIPTION";item["gmNotes"]="PRIVATE_ITEM_NOTES"
    item=edit("item.update",item=item)["item"]
    thread=edit("thread.create",title="PRIVATE_THREAD_TITLE")["thread"]
    thread["playerReminder"]="PRIVATE_LEGACY_REMINDER"
    thread["currentSituation"]=[{"type":"p","children":[{"text":"PRIVATE_THREAD_NOTE","bold":True}]}]
    thread["gmPossibilities"]=[{"type":"future","opaque":{"keep":True},"children":[{"text":"PRIVATE_THREAD_SECRET"}]}]
    thread=edit("thread.update",thread=thread)["thread"]
    archived=edit("item.create",name="PRIVATE_ARCHIVED_ITEM")["item"]
    arc_target={"kind":"item","id":archived["id"]}
    edit("record.publicCard.set",target=arc_target,card={"title":"Archived public title","description":"Archived public card"})
    edit("record.publicCard.reveal",target=arc_target,revealed=True)
    edit("record.archive",target=arc_target)
    edit("campaign.save",path=str(package))
    original=call("campaign.inspect")["campaign"]
    def ws(action):
        w=call("workspace.status")
        return call("workspace.apply",campaignId=w["campaignId"],expectedWorkspaceRevision=w["workspaceRevision"],action=action)
    ws({"kind":"open","destination":{"kind":"directory","directory":"items"}})
    wi=ws({"kind":"open","destination":{"kind":"record","recordKind":"item","recordId":item["id"]}})
    wt=ws({"kind":"open","destination":{"kind":"record","recordKind":"thread","recordId":thread["id"]}})
    def tabs(node):
        if node["kind"]=="pane":return node["tabs"]
        return tabs(node["first"])+tabs(node["second"])
    ts=tabs(wt["state"]["working"]["tree"])
    item_tab=next(t["id"] for t in ts if t["destination"].get("recordId")==item["id"])
    thread_tab=next(t["id"] for t in ts if t["destination"].get("recordId")==thread["id"])
    ws({"kind":"focus","tabId":item_tab})
    p.stdin.close();assert p.wait()==0
    return package,item,thread,archived,original,item_tab,thread_tab

def journey(name,window,at,tree_times=None,proxy_mode="pass-through"):
    package,item,thread,archived,original,item_tab,thread_tab=seed(name)
    e=[]
    if window=="player":
        # Selected player size does not resize the independent GM window.
        e.append(dict(t=.1,type="resize",dw=400,dh=740,dur=.2,window="gm"))
    def tap(t,k):e.append(dict(t=t,type="tap",key=k,hold=.04,window="gm"))
    def typ(t,value):e.append(dict(t=t,type="type",text=value,every=0,window="gm"))
    def scroll(t,dy):e.append(dict(t=t,type="scroll",key="presenter-scroll",dy=dy,dur=.3,window="gm"))
    tap(.4,"browse-open");e.append(dict(t=.85,type="file-dialog",path=str(package),window="gm"));tap(1.4,"open-campaign")
    tap(3,"public-card-open")
    tap(4,"public-card-title");typ(4.15,ITEM_TITLE)
    tap(5,"public-card-description");typ(5.15,ITEM_DESC)
    tap(6,"save-campaign") # must not apply local draft
    tap(7,"public-card-configure")
    if proxy_mode!="pass-through":
        # Drop/unsupported host result must never publish or replay. Reconcile
        # only a reachable host; accepted draft remains copyable for review.
        if proxy_mode!="drop-card-ack":tap(9,"refresh-host")
        e=[event for event in e if event["t"]<=at]
    else:
        tap(9,"public-card-permission") # reveal working only, still cannot stage
    tap(11,"save-campaign")
    tap(13,"stage-item-card")
    tap(15,"play")
    # Composition is now in the explicit Presenter workspace, while
    # card authoring stays in the GM workspace. Mode changes are local.
    tap(17,"shell-mode-presenter")
    tap(18,"presenter-compose-mode")
    scroll(18.6,-1000)
    tap(19.6,"presenter-layer-source-0-spotlight")
    scroll(20.3,1100)
    tap(21.4,"pause")
    tap(23,"shell-mode-gm")
    tap(24,f"t-tab-{thread_tab}");tap(25,"public-card-open")
    tap(26,"public-card-title");typ(26.15,THREAD_TITLE)
    tap(27,"public-card-description");typ(27.15,THREAD_DESC)
    tap(28,"public-card-configure");tap(30,"public-card-permission");tap(32,"save-campaign")
    tap(34,"stage-thread-card")
    # Inspect both eligible saved sources in Presenter, then return to GM.
    tap(36.2,"shell-mode-presenter")
    tap(38.5,"shell-mode-gm")
    tap(40,f"t-tab-{item_tab}");tap(41,"public-card-open")
    tap(42,"public-card-permission") # Hide item while paused
    tap(44,"save-campaign")
    # Item removed from saved source list; spotlight only thread.
    tap(46.5,"shell-mode-presenter")
    scroll(47.0,-1000)
    tap(48.2,"presenter-layer-source-0-spotlight")
    scroll(49.2,1100)
    tap(50.4,"resume")
    tap(53.4,"stop")
    # Leave explicit receipt/render admission for the Thread editor open,
    # Configure, and separate permission toggle. These actions each retain
    # their original order and are never automatically retried.
    if proxy_mode=="pass-through":
        if name in ("gm","held-before","held-after","resumed"):
            # Give Play, Presenter mode, Composition and the source catalog
            # bounded settling time. A same-run tree checkpoint immediately
            # before the first source action admits its exact enabled row.
            replacements={
                ("tap","shell-mode-presenter",17):17,
                ("tap","presenter-compose-mode",18):20,
                ("scroll","presenter-scroll",18.6):20.8,
                ("tap","presenter-layer-source-0-spotlight",19.6):24.5,
                ("scroll","presenter-scroll",20.3):25.2,
                ("tap","pause",21.4):26.3,
                ("tap","shell-mode-gm",23):28,
            }
            for event in e:
                old=event["t"]
                key=(event["type"],event.get("key"),old)
                if key in replacements:event["t"]=replacements[key]
                elif old>=23:
                    event["t"]+=5
                    if name=="gm" and old>=32:event["t"]+=8
                    if name=="gm" and event.get("key")=="stage-thread-card":event["t"]+=6
                    elif name=="gm" and old>34:event["t"]+=6
            at+=5+(37 if name=="gm" else 0)
        def shifted(t):
            return t+sum(delay for boundary,delay in ((25,1.5),(28,2.0),(30,2.5)) if t>=boundary)
        for event in e:
            event["t"]=shifted(event["t"])
        at=shifted(at)
        if tree_times:
            times=[shifted(float(t)+(5 if name!="gm" or float(t)>=25 else 0)
                           +((8 if float(t)>=32 else 0) if name=="gm" else 0)
                           +(6 if name=="gm" and float(t)>34 else 0)) for t in tree_times.split(",")]
            if name=="gm":
                # First row readiness before the one normal action, Thread
                # pending/accepted Configure checkpoints, and exact enabled
                # Thread Stage admission after its required Save.
                times += [38.5,39.8,50.0,58.0]
            tree_times=",".join(str(t) for t in sorted(times))
    script=package.parent/"journey.json";script.write_text(json.dumps({"events":e}))
    wire=out/(name+"-wire.jsonl")
    env=dict(os.environ,CAMPAIGN_HOST=str(proxy),CAMPAIGN_REAL_HOST=str(host),
        CAMPAIGN_WORKER_TEST_MODE=proxy_mode,CAMPAIGN_WORKER_TEST_LOG=str(wire))
    env.pop("CAMPAIGN_DEVELOPMENT_FIXTURE_PATH",None)
    args=[str(binary),"--realtime","--window",window,"--size","1600x1500" if window=="gm" else "720x520","--fps","30","--scale","1",
          "--script",str(script),"--at",str(at),"--tree",str(out/(name+".json")),"--snap",str(out/(name+".png"))]
    if tree_times:args+=["--tree-at",tree_times]
    with (out/(name+".log")).open("w") as log:subprocess.run(args,env=env,stdout=log,stderr=subprocess.STDOUT,check=True)
    tree=json.loads((out/(name+".json")).read_text())
    trace=[json.loads(x) for x in wire.read_text().splitlines()]
    return package,item,thread,archived,original,tree,trace

def readback(package,item,thread):
    req=[("campaign.open",dict(path=str(package),expectedRevision=0)),("item.get",dict(itemId=item["id"])),
         ("thread.get",dict(threadId=thread["id"])),("presentation.status",{}),("presentation.live",{})]
    rows=[json.loads(x) for x in subprocess.check_output([host,"run"],input="".join(json.dumps(dict(method=m,params=p))+"\n" for m,p in req),text=True).splitlines()]
    assert all("result"in x for x in rows),rows
    return [r["result"] for r in rows]
def sent(trace,m):return sum(r["phase"]=="sent"and r["method"]==m for r in trace)
def has(tree,key,text=None):return any(x.get("key")==key and not x.get("exiting") and (text is None or text in (x.get("text")or"")) for x in tree["elements"])
if mode=="probe":
    package,item,thread,archived,original,tree,wire=journey("probe","gm",11.8,"3.8,6.8,8.7,10.8")
    print("Probe:",out)
elif mode in ("all","gm"):
    # A GM run verifies explicit controls and full authoritative readback.
    package,item,thread,archived,original,tree,wire=journey("gm","gm",55.0,"6.8,8.8,10.8,12.8,23.5,35.5,37.5,45.5,49.0,49.5")
    all_g=[json.loads((out/f"gm.{i}.json").read_text())for i in range(14)]
    def enabled_label(tree,key,label):
        rows=[x for x in tree["elements"] if x.get("key")==key and not x.get("exiting",False)]
        assert len(rows)==1 and rows[0].get("focusable"),rows
        def nodes(node):
            yield node
            for child in node.get("children",[]):
                yield from nodes(child)
        ax=[node for node in nodes(tree["accessibility"]) if node.get("key")==key]
        assert len(ax)==1 and ax[0].get("name")==label and "click" in ax[0].get("actions",[]) and "disabled" not in ax[0].get("states",[]),ax
    pending,ready=all_g[5:7]
    # The same-run pre-dispatch checkpoint proves the source action was
    # available only after Presenter and Composition were explicitly selected
    # and the actual scroll moved its exact row into the viewport.
    admission=all_g[4]
    def ax_nodes(node):
        yield node
        for child in node.get("children",[]):yield from ax_nodes(child)
    def ax_unique(snapshot,key):
        found=[node for node in ax_nodes(snapshot["accessibility"]) if node.get("key")==key]
        assert len(found)==1,(key,found)
        return found[0]
    for key in ("shell-mode-presenter","presenter-compose-mode"):
        assert "checked" in ax_unique(admission,key)["states"],(key,ax_unique(admission,key))
    enabled_label(admission,"presenter-layer-source-0-spotlight","Spotlight")
    viewport_rows=[x for x in admission["elements"] if x.get("key")=="presenter-scroll" and not x.get("exiting")]
    source_rows=[x for x in admission["elements"] if x.get("key")=="presenter-layer-source-0-spotlight" and not x.get("exiting")]
    assert len(viewport_rows)==len(source_rows)==1,(viewport_rows,source_rows)
    vx,vy,vw,vh=viewport_rows[0]["rect"];sx,sy,sw,sh=source_rows[0]["rect"]
    assert sx>=vx and sx+sw<=vx+vw and sy>=vy and sy+sh<=vy+vh,(viewport_rows[0],source_rows[0])
    journey_events=json.loads((package.parent/"journey.json").read_text())["events"]
    event_times={(e.get("key"),e["t"]) for e in journey_events}
    assert ("play",15) in event_times and ("shell-mode-presenter",17) in event_times
    assert ("presenter-compose-mode",20) in event_times and ("presenter-scroll",20.8) in event_times
    assert ("presenter-layer-source-0-spotlight",24.5) in event_times
    method_order=[r["method"] for r in wire if r["phase"]=="sent"]
    first_layer=method_order.index("presentation.layers.apply")
    assert method_order.index("presentation.stage") < method_order.index("presentation.play") < first_layer
    assert method_order.index("presentation.pause") > first_layer
    save_positions=[i for i,m in enumerate(method_order) if m=="campaign.save"]
    stage_positions=[i for i,m in enumerate(method_order) if m=="presentation.stage"]
    assert len(save_positions)==3 and len(stage_positions)==2 and save_positions[1]<stage_positions[1]
    for admitted in (pending,ready):
        assert "PRIVATE_THREAD_TITLE" in json.dumps(admitted) and THREAD_TITLE in json.dumps(admitted) and THREAD_DESC in json.dumps(admitted),admitted
        assert has(admitted,"stage-card-unavailable")
    enabled_label(pending,"public-card-configure","Apply public text")
    enabled_label(ready,"public-card-permission","Reveal card")
    enabled_label(all_g[7],"save-campaign","Save")
    enabled_label(all_g[8],"stage-thread-card","Stage saved story card")
    # After the second source selection and return scroll, prove the exact
    # enabled Resume control is present immediately before its one scheduled
    # click. The paused held frame remains authoritative until it is clicked.
    resume_ready=all_g[13]
    assert has(resume_ready,"presenter-status","Paused • Live held")
    enabled_label(resume_ready,"resume","Resume")
    assert ("resume",75.4) in {(e.get("key"),e["t"]) for e in journey_events}
    g=all_g[:5]+all_g[9:]
    assert sent(wire,"record.publicCard.set")==2 and sent(wire,"record.publicCard.reveal")==3,wire
    assert sent(wire,"campaign.save")==3 and sent(wire,"presentation.stage")==2,wire
    assert sent(wire,"presentation.layers.apply")==2 and sent(wire,"presentation.pause")==1 and sent(wire,"presentation.resume")==1 and sent(wire,"presentation.stop")==1,wire
    assert sent(wire,"item.update")==sent(wire,"thread.update")==0
    assert has(g[0],"status","Apply or discard the separate public card draft explicitly")
    assert has(g[1],"stage-card-unavailable") and has(g[2],"stage-card-unavailable")
    assert has(g[3],"stage-item-card")
    assert has(g[5],"presenter-status","Paused") and has(g[5],"status","only update Next")
    for i in (1,2,7):
        unavailable=next(x for x in g[i]["elements"] if x.get("key")=="stage-card-unavailable")
        assert unavailable.get("focusable") is False
    assert has(g[6],"presenter-layer-source-0-spotlight") and has(g[6],"presenter-layer-source-1-spotlight")
    assert has(g[7],"stage-card-unavailable")
    assert has(g[8],"presenter-layer-source-0-spotlight") and not has(g[8],"presenter-layer-source-1-spotlight")
    assert has(tree,"presenter-status","Stopped")
    opened,irec,trec,status,live=readback(package,item,thread)
    ie=dict(item,publicCard={"title":ITEM_TITLE,"description":ITEM_DESC,"revealed":False})
    te=dict(thread,publicCard={"title":THREAD_TITLE,"description":THREAD_DESC,"revealed":True})
    assert irec["item"]==ie,(irec,ie)
    assert trec["thread"]==te,(trec,te)
    compare=json.loads(json.dumps(opened["campaign"]))
    for key in ("items","threads","updatedAt"):compare[key]=original[key]
    assert compare==original
    assert status["status"]=="stopped" and live is None
    expected={"kind":"thread","title":THREAD_TITLE,"description":THREAD_DESC}
    assert status["live"]["kind"]=="composition" and status["live"]["base"]==expected and status["live"]["spotlight"]==expected
    assert "PRIVATE_" not in json.dumps(status["live"])
if mode in ("all","players"):
    # The separate, event-driven helper inspects both native windows with
    # AT-SPI so Player captures and GM source admissions are observed directly.
    player_out=out/"player-atspi"
    subprocess.run([sys.executable,str(app/"scripts/verify-public-cards-player-x11.py"),str(player_out)],
                   env=os.environ,check=True)
    print("Native explicit cards: independent configure/reveal/save, saved-only stage, exact paused held revocation, resumed story composition, private readback verified:",out)

if mode in ("all","uncertainty"):
    for failure in ("bad-card-ack","bad-card-readback","drop-card-ack"):
        package,item,thread,archived,original,tree,trace=journey(failure,"gm",10.7,"8.7",failure)
        assert sent(trace,"record.publicCard.set")==1
        assert sent(trace,"campaign.save")==sent(trace,"presentation.stage")==sent(trace,"presentation.play")==0
        assert ITEM_TITLE in json.dumps(tree)
        before=json.loads((out/(failure+".0.json")).read_text())
        assert ITEM_TITLE in json.dumps(before)
        if failure!="drop-card-ack":
            assert has(before,"refresh-host")
            assert sent(trace,"campaign.inspect")>=2
        opened,irec,trec,status,live=readback(package,item,thread)
        assert irec["item"]==item and trec["thread"]==thread and "publicCard" not in irec["item"]
        assert live is None and status["live"]=={"kind":"blank"}
    print("Native card uncertainty: no automatic retry, retained text, no persisted change or publication verified.")
