#!/usr/bin/env python3
"""Real synthetic item catalog journey through Rune, the serial worker and host."""
import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path

app = Path(__file__).resolve().parent.parent
host = os.environ.get("CAMPAIGN_HOST", str(app.parent.parent/"target/debug/campaign"))
binary = os.environ.get("CAMPAIGN_NATIVE_BIN", str(app/"target/debug/campaign-native"))
out = Path(sys.argv[1]).resolve() if len(sys.argv)>1 else Path(tempfile.mkdtemp())
out.mkdir(parents=True,exist_ok=True)
work = Path(tempfile.mkdtemp(prefix="item-packages-",dir=out))
proxy = app/"scripts/worker-host-proxy.py"

def host_session():
    p=subprocess.Popen([host,"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
    serial=rev=0
    def call(method, **params):
        nonlocal serial,rev
        serial+=1
        p.stdin.write(json.dumps(dict(jsonrpc="2.0",id=serial,method=method,params=params))+"\n");p.stdin.flush()
        reply=json.loads(p.stdout.readline());assert "result" in reply,reply
        result=reply["result"]
        if isinstance(result,dict):rev=result.get("revision",rev)
        return result
    def edit(method, **params):return call(method,expectedRevision=rev,**params)
    def close():p.stdin.close();assert p.wait()==0
    return call,edit,close

def seed(name):
    path=work/f"{name}.campaign"
    call,edit,close=host_session()
    edit("campaign.new",name="Native item catalog (synthetic)")
    item=edit("item.create",name="Amulet")["item"]
    fields=[
        dict(id="cost",label="Cost",kind="number",options=[]),
        dict(id="charged",label="Charged",kind="checkbox",options=[]),
        dict(id="quality",label="Quality",kind="choice",options=[dict(id="plain",label="Plain"),dict(id="fine",label="Fine")]),
        dict(id="inscription",label="Inscription",kind="text",options=[]),
    ]
    item.update(description="Useful",gmNotes="PRIVATE_ITEM_CANARY",values=dict(cost=12,charged=True,quality="plain",inscription=""))
    item=edit("item.update",item=item,newFields=fields)["item"]
    for name in ["Lantern","Torch","Archived item"]+[f"Supply {i:02}" for i in range(30)]:
        other=edit("item.create",name=name)["item"]
        if name=="Archived item":edit("record.archive",target=dict(kind="item",id=other["id"]))
    edit("campaign.save",path=str(path))
    close()
    return path,item,fields

# The expanded GM shell and detail panels require a taller authoring viewport.
# The narrow-catalog scrolling cases intentionally use a smaller pane.
def launch(name,path,events,at,window="gm",size="1800x2050",proxy_log=False):
    script=work/f"{name}.json";script.write_text(json.dumps(dict(events=events)))
    env=dict(os.environ,CAMPAIGN_HOST=str(proxy) if proxy_log else host)
    if proxy_log:env.update(CAMPAIGN_REAL_HOST=host,CAMPAIGN_WORKER_TEST_MODE="pass-through",
                             CAMPAIGN_WORKER_TEST_LOG=str(out/f"{name}-wire.jsonl"))
    env.pop("CAMPAIGN_DEVELOPMENT_FIXTURE_PATH",None)
    with (out/f"{name}.log").open("w") as log:
        subprocess.run([binary,"--realtime","--window",window,"--size",size,"--scale","1",
            "--fps","30","--script",str(script),"--at",str(at),"--snap",str(out/f"{name}.png"),
            "--tree",str(out/f"{name}.json")],env=env,stdout=log,stderr=subprocess.STDOUT,check=True)
    return json.loads((out/f"{name}.json").read_text())

def composer(path):
    events=[]
    def tap(t,key):events.append(dict(t=t,type="tap",key=key,hold=.03,window="gm"))
    def type_at(t,text):events.append(dict(t=t,type="type",text=text,every=.018,window="gm"))
    def replace(t,key,text):
        tap(t,key)
        events.append(dict(t=t+.1,type="key",name="a",cmd=True,window="gm"))
        type_at(t+.2,text)
    tap(.35,"open-path");type_at(.5,str(path));t=len(str(path))*.018+1.2
    tap(t,"open-campaign")
    return events,t,tap,type_at,replace

def element(tree,key):
    return next(e for e in tree["elements"] if e.get("key")==key)

def wire_count(name,method):
    return sum(row["method"]==method and row["phase"]=="sent" for row in
               map(json.loads,(out/f"{name}-wire.jsonl").read_text().splitlines()))

def readback(path,item):
    call,edit,close=host_session()
    edit("campaign.open",path=str(path))
    result=(call("item.get",itemId=item["id"])["item"],call("item.list"),
            call("inventory.get")["inventory"],call("workspace.status"),
            call("presentation.status"),call("presentation.live"))
    close()
    return result

path,item,fields=seed("catalog")
events,t,tap,type_at,replace=composer(path)
tap(t+1.1,"workspace-items")
tap(t+2.2,"catalog-column-2")
tap(t+3.1,"catalog-column-3")
replace(t+4,"catalog-filter","amu")
tap(t+4.8,"catalog-filter-apply")
tap(t+5.7,"catalog-sort-0")
tap(t+6.6,"catalog-sort-0")
tap(t+7.5,"directory-2-item-0")
tap(t+8.2,"item-edit")
replace(t+8.5,"item-description","Useful revised")
replace(t+9.5,"item-gm-notes","PRIVATE_ITEM_UPDATED")
replace(t+10.6,"item-field-0-value","0")
tap(t+11.5,"item-field-1-false")
tap(t+12.2,"item-field-2-choice-1")
replace(t+13,"item-new-label","Attuned")
tap(t+13.8,"item-new-kind-checkbox")
tap(t+14.5,"item-stage")
tap(t+15.3,"item-field-4-set")
tap(t+16.1,"workspace-inventory")  # must not leave dirty item
tap(t+16.6,"draft-nav-cancel")
tap(t+17.2,"item-apply")
tap(t+18.2,"save-campaign")
tap(t+20,"workspace-items")
replace(t+21,"new-item-name","New relic")
tap(t+22,"create-item")
tap(t+23.5,"save-campaign")
tap(t+25,"workspace-items")
tree=launch("catalog-saved",path,events,t+26,proxy_log=True)
assert element(tree,"catalog-filter")["text"]=="amu",element(tree,"catalog-filter")
assert element(tree,"stage-item-disabled")["label"]=="GM-only item catalog"
saved,listing,inventory,w,presenter,live=readback(path,item)
expected=json.loads(json.dumps(item))
expected.update(description="Useful revised",gmNotes="PRIVATE_ITEM_UPDATED")
expected["values"].update(cost=0,charged=False,quality="fine")
newdef=listing["itemFields"][-1]
assert newdef["label"]=="Attuned" and newdef["kind"]=="checkbox",newdef
expected["values"][newdef["id"]]=False
assert saved==expected,(saved,expected)
assert listing["itemFields"][:-1]==fields
assert sorted(i["name"] for i in listing["items"] if i["name"] in ["New relic","Archived item"])==["New relic"]
assert inventory=={"gold":0,"entries":[]},inventory
assert live is None and "PRIVATE_ITEM" not in json.dumps(presenter),presenter
assert wire_count("catalog-saved","item.update")==1
assert wire_count("catalog-saved","item.create")==1
assert wire_count("catalog-saved","inventory.update")==0
assert wire_count("catalog-saved","presentation.stage")==0
def tabs(node):
    if node["kind"]=="pane":return node["tabs"]
    return tabs(node["first"])+tabs(node["second"])
catalog=next(t for t in tabs(w["state"]["working"]["tree"]) if t["destination"]=={"kind":"directory","directory":"items"})
assert catalog["position"]["filter"]=="amu",catalog
assert catalog["position"]["catalog"]=={"columnIds":["cost","charged","quality","inscription"],"sortKey":"cost","descending":True},catalog
assert catalog["position"]["selectedRecordId"]==next(i["id"] for i in listing["items"] if i["name"]=="New relic"),catalog
events,t,tap,type_at,replace=composer(path)
tree=launch("catalog-reopen",path,events,t+1.8,size="1200x760")
assert element(tree,"catalog-filter")["text"]=="amu"
assert "Cost ↓"==element(tree,"catalog-sort-0")["label"]
assert not any(e.get("label")=="Archived item" for e in tree["elements"])
events,t,tap,type_at,replace=composer(path)
tap(t+1.2,"directory-2-item-0")
tap(t+2.3,"item-edit")
detail=launch("item-detail",path,events,t+3.5)
assert element(detail,"item-description")["text"]=="Useful revised"
assert element(detail,"item-gm-notes")["text"]=="PRIVATE_ITEM_UPDATED"
assert not element(detail,"stage-card-unavailable")["focusable"]
# Independently exercise actual user scroll and pinned Name in a narrow catalog.
# The current shell gives a 1200px window a 900px-wide catalog pane,
# which fits all four 145px columns and the 180px pinned name. Use an
# actually narrower window while leaving enough height for scrolling.
SCROLL_SIZE="1000x1000"
scroll_path,scroll_item,_=seed("scroll")
events,t,tap,type_at,replace=composer(scroll_path)
tap(t+1,"workspace-items")
tap(t+2,"catalog-column-2")
tap(t+3,"catalog-column-3")
before=launch("catalog-before-scroll",scroll_path,events,t+4,size=SCROLL_SIZE)
# The table key includes a process-local mount epoch and persisted offsets.
# Measure the actual clipping viewport in each preceding launch, then replay
# the original physical wheel delta at its center on the fresh launch.
def catalog_center(tree):
    viewports=[e for e in tree["elements"] if str(e.get("key","")).startswith("catalog-table-")]
    assert len(viewports)==1 and viewports[0]["clips"],viewports
    x,y,w,h=viewports[0]["rect"]
    assert w>0 and h>0 and 0<=x<x+w<=1000 and 0<=y<y+h<=1000,(x,y,w,h)
    return dict(x=x+w/2,y=y+h/2)
events,t,tap,type_at,replace=composer(scroll_path)
events.append(dict(t=t+1.4,type="scroll",**catalog_center(before),dx=-230,dy=0,dur=.35,window="gm"))
after_x=launch("catalog-scrolled-x",scroll_path,events,t+3.4,size=SCROLL_SIZE,proxy_log=True)
events,t,tap,type_at,replace=composer(scroll_path)
events.append(dict(t=t+1.4,type="scroll",**catalog_center(after_x),dx=0,dy=-150,dur=.35,window="gm"))
after=launch("catalog-scrolled",scroll_path,events,t+3.4,size=SCROLL_SIZE,proxy_log=True)
_,_,_,sw,_,_=readback(scroll_path,scroll_item)
scroll_tab=next(t for t in tabs(sw["state"]["working"]["tree"]) if t["destination"]=={"kind":"directory","directory":"items"})
assert scroll_tab["position"]["scrollX"]>10 and scroll_tab["position"]["scrollY"]>10,scroll_tab
assert wire_count("catalog-scrolled","workspace.apply")>=1
events,t,tap,type_at,replace=composer(scroll_path)
restored=launch("catalog-scroll-restored",scroll_path,events,t+1.8,size=SCROLL_SIZE)
def rect(tree,key):return element(tree,key)["rect"]
# Name is pinned on the x axis; an ordinary property travels underneath it.
assert abs(rect(before,"catalog-sort-name")[0]-rect(restored,"catalog-sort-name")[0])<2
assert abs(rect(after,"catalog-sort-name")[0]-rect(restored,"catalog-sort-name")[0])<2
assert abs(rect(after,"catalog-sort-0")[0]-rect(restored,"catalog-sort-0")[0])<2
assert rect(before,"catalog-sort-0")[0]-rect(restored,"catalog-sort-0")[0]>10
assert rect(before,"directory-2-item-5")[1]-rect(restored,"directory-2-item-5")[1]>10
assert abs(rect(after,"directory-2-item-5")[1]-rect(restored,"directory-2-item-5")[1])<2
print(f"Native item catalog, typed compound edit, creation, active filter, prefs/scroll reopen and privacy verified: {out}")
