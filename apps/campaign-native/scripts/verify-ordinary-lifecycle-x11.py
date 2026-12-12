#!/usr/bin/python3
"""Actual X11 ordinary lifecycle regression; no fixture injection or fixed-time replay."""
import copy
from datetime import datetime
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import select
import subprocess
import sys
import tempfile
import time

from compact_evidence import capture_full_readback, exact_result

# Transparent synthetic test relay. Only read-only full campaign receipts are
# injected after compact native open/save ACKs, separately attributed.
if os.environ.get("CAMPAIGN_ORDINARY_LIFECYCLE_PROXY")=="1":
    child=subprocess.Popen([os.environ["CAMPAIGN_REAL_HOST"],"serve"],
        stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
    with Path(os.environ["CAMPAIGN_ORDINARY_LIFECYCLE_WIRE"]).open("w",buffering=1) as log:
        try:
            for line in sys.stdin:
                q=json.loads(line)
                log.write(json.dumps(dict(phase="sent",request=q))+"\n")
                child.stdin.write(line);child.stdin.flush()
                line=child.stdout.readline()
                assert line, q["method"]
                r=json.loads(line)
                assert q["id"]==r["id"] and q["jsonrpc"]==r["jsonrpc"]=="2.0"
                details=capture_full_readback(child,q,r,("campaign.open","campaign.save","campaign.new","campaign.inspect"))
                log.write(json.dumps(dict(phase="ack",method=q["method"],response=r,**details))+"\n")
                sys.stdout.write(line);sys.stdout.flush()
        finally:
            child.stdin.close()
            assert child.wait(timeout=15)==0
    raise SystemExit(0)

from gi.repository import GLib

spec=importlib.util.spec_from_file_location("common",Path(__file__).with_name("verify-optimized-candidate-x11.py"))
common=importlib.util.module_from_spec(spec);spec.loader.exec_module(common)
A,ACTION,TEXT,COMPONENT=common.A,common.ACTION,common.TEXT,common.COMPONENT
PROPERTIES,DBUS,REGISTRY=common.PROPERTIES,common.DBUS,common.REGISTRY
ENABLED,EDITABLE,FOCUSED,PRESSED,SELECTED=8,7,12,20,23
CAMPAIGN="Native lifecycle fixture"
ROOK="Rook"
TRUSTED="A trusted guide."
RETAINED="A retained draft."

def main():
    assert len(sys.argv)==3,"Pass the exact native and existing evidence directory"
    native=Path(sys.argv[1]).absolute();host=native.with_name("campaign")
    configured=Path(os.environ.get("CAMPAIGN_HOST",str(host))).absolute()
    assert native.name=="campaign-native" and host==configured
    assert native.is_file() and host.is_file() and not native.is_symlink() and not host.is_symlink()
    out=Path(sys.argv[2]).absolute();assert out.is_dir()
    evidence=out/"ordinary-x11";evidence.mkdir(mode=0o700)
    hashes={str(p):common.digest(p) for p in (native,host)}
    report=dict(candidate=hashes,script=common.digest(Path(__file__)),launches=[],
        scope="private actual X11, ordinary unseeded start, new synthetic packages only",
        layoutWitness="AT-SPI container keys may not register; exact selected host owner/tab and modal wording+controls in actual AT-SPI tree are asserted, never reconstructed")
    env={k:v for k,v in os.environ.items() if not k.startswith("CAMPAIGN_")}
    for key in ("DISPLAY","WAYLAND_DISPLAY","WAYLAND_SOCKET","XAUTHORITY","AT_SPI_BUS_ADDRESS",
                "DBUS_SESSION_BUS_ADDRESS","DBUS_STARTER_ADDRESS","DBUS_STARTER_BUS_TYPE",
                "DESKTOP_STARTUP_ID","XDG_ACTIVATION_TOKEN"):
        env.pop(key,None)
    xdotool=os.environ.get("CAMPAIGN_XDOTOOL","xdotool")
    xvfb=os.environ.get("CAMPAIGN_XVFB","Xvfb")
    wm=os.environ.get("CAMPAIGN_X11_WM","xfwm4")
    processes=[];logs=[]
    def store(name,data):
        (out/(name+".json")).write_text(json.dumps(data,indent=2,ensure_ascii=False)+"\n")
    def log(name):
        f=(evidence/name).open("w");logs.append(f);return f
    def launch(argv,env_override=None,**kwargs):
        p=subprocess.Popen([str(x) for x in argv],env=env_override or env,**kwargs)
        processes.append(p);return p
    def run(*argv,required=True):
        return subprocess.run([str(x) for x in argv],env=env,text=True,capture_output=True,
                              check=required,timeout=25).stdout.strip()
    def xdo(*args,required=True):
        return run(xdotool,*args,required=required)
    def window(title):
        rows=xdo("search","--onlyvisible","--name","^"+title+"$",required=False).splitlines()
        assert len(rows)<=1,(title,rows)
        return rows[0] if rows else None
    def firstline(p):
        assert select.select([p.stdout],[],[],15)[0],p.args
        line=p.stdout.readline().strip();assert line,p.args
        return line
    def capture(wid,label):
        shot=out/(label+".png")
        run("import","-window",wid,shot)
        assert shot.read_bytes().startswith(b"\x89PNG\r\n\x1a\n")
        return shot
    with tempfile.TemporaryDirectory(prefix="campaign-ordinary-lifecycle-") as temp:
        private=Path(temp)
        for name in ("runtime","cache","config","data","state","home","caller"):
            (private/name).mkdir(mode=0o700)
        env.update(XDG_RUNTIME_DIR=str(private/"runtime"),XDG_CACHE_HOME=str(private/"cache"),
            XDG_CONFIG_HOME=str(private/"config"),XDG_DATA_HOME=str(private/"data"),
            XDG_STATE_HOME=str(private/"state"),HOME=str(private/"home"),
            GSETTINGS_BACKEND="memory",NO_AT_BRIDGE="0")
        active=None
        try:
            display=launch([xvfb,"-displayfd","1","-screen","0","3200x2300x24","-nolisten","tcp","-ac"],
                stdout=subprocess.PIPE,stderr=log("xvfb.log"),text=True)
            number=firstline(display);assert number.isdigit();env["DISPLAY"]=":"+number
            bus=launch(["dbus-daemon","--session","--nofork","--print-address=1"],
                stdout=subprocess.PIPE,stderr=log("dbus.log"),text=True)
            env["DBUS_SESSION_BUS_ADDRESS"]=firstline(bus)
            session=common.connect(env["DBUS_SESSION_BUS_ADDRESS"]);bus_ref=("org.a11y.Bus","/org/a11y/bus")
            common.call(session,bus_ref,PROPERTIES,"Set",
                GLib.Variant("(ssv)",("org.a11y.Status","IsEnabled",GLib.Variant("b",True))))
            env["AT_SPI_BUS_ADDRESS"]=common.call(session,bus_ref,"org.a11y.Bus","GetAddress")[0]
            access=common.connect(env["AT_SPI_BUS_ADDRESS"]);common.children(access,REGISTRY)
            launch([wm,"--compositor=off","--replace"],stdout=log("wm.log"),stderr=subprocess.STDOUT)
            common.wait(lambda:"# 0x" in run("xprop","-root","_NET_SUPPORTING_WM_CHECK",required=False),"private WM")

            contracts=common.rpc(host,env,[("system.describe",{})])[0]
            query_methods=set(contracts["queries"])
            mutation_methods=set(contracts["mutations"])

            class Journey:
                def __init__(self,label,package,fixture):
                    self.label,self.package,self.fixture=label,package,fixture
                    self.wire=evidence/(label+"-wire.jsonl");self.actions=[]
                    assert not fixture and not package.exists()
                    child_env=dict(env,CAMPAIGN_HOST=str(Path(__file__).resolve()),CAMPAIGN_REAL_HOST=str(host),
                                   CAMPAIGN_ORDINARY_LIFECYCLE_PROXY="1",CAMPAIGN_ORDINARY_LIFECYCLE_WIRE=str(self.wire))
                    argv=[str(native)]
                    self.proc=launch(argv,env_override=child_env,cwd=private/"caller",
                        stdout=log(label+"-native.log"),stderr=subprocess.STDOUT)
                    assert os.path.samefile(f"/proc/{self.proc.pid}/exe",native)
                    self.wid=common.wait(lambda:window("Campaign Manager"),label+" GM window")
                    xdo("windowsize",self.wid,1600,1750);xdo("windowmove",self.wid,10,10)
                    xdo("windowactivate","--sync",self.wid)
                    def registered():
                        for ref in common.children(access,REGISTRY):
                            pid=common.call(access,(DBUS,"/org/freedesktop/DBus"),DBUS,
                                "GetConnectionUnixProcessID",GLib.Variant("(s)",(ref[0],)))[0]
                            if pid==self.proc.pid:return ref
                    self.app=common.wait(registered,label+" exact native accessibility app")
                    def lineage():
                        for pid in run("ps","-o","pid=","--ppid",self.proc.pid,required=False).split():
                            try:
                                relay_argv=Path(f"/proc/{pid}/cmdline").read_bytes().rstrip(b"\0").split(b"\0")
                                if relay_argv[1:]!=[os.fsencode(Path(__file__).resolve()),b"serve"]:continue
                                for hp in run("ps","-o","pid=","--ppid",pid,required=False).split():
                                    if os.path.samefile(f"/proc/{hp}/exe",host):
                                        host_argv=Path(f"/proc/{hp}/cmdline").read_bytes().rstrip(b"\0").split(b"\0")
                                        assert host_argv==[os.fsencode(host),b"serve"]
                                        assert f"PPid:\t{self.proc.pid}" in Path(f"/proc/{pid}/status").read_text().splitlines()
                                        assert f"PPid:\t{pid}" in Path(f"/proc/{hp}/status").read_text().splitlines()
                                        return dict(relayPid=int(pid),hostPid=int(hp),
                                            relayArgv=[os.fsdecode(x) for x in relay_argv],
                                            hostArgv=[os.fsdecode(x) for x in host_argv])
                            except FileNotFoundError:pass
                    self.lineage=common.wait(lineage,label+" exact sibling host via relay")
                    report["launches"].append(dict(label=label,fixture=fixture,package=str(package),
                        nativePid=self.proc.pid,argv=argv,**self.lineage))
                def ref(self,title):
                    matches=[c for c in common.children(access,self.app) if common.props(access,c).get("Name")==title]
                    assert len(matches)<=1,(title,matches)
                    return matches[0] if matches else None
                def rows(self,title="Campaign Manager"):
                    ref=self.ref(title)
                    if not ref:return None
                    try:return common.tree(access,ref,True)
                    except (GLib.Error,AssertionError,KeyError,IndexError):return None
                def one(self,rows,key):
                    matches=[r for r in rows if r["id"]==key]
                    assert len(matches)<=1,(key,matches)
                    return matches[0] if matches else None
                def name(self,rows,key):
                    row=self.one(rows,key)
                    return row["name"] if row else None
                def mode(self,rows,wanted):
                    g,p=(self.one(rows,k) for k in ("shell-mode-gm","shell-mode-presenter"))
                    return bool(g and p and (PRESSED in g["states"])==(wanted=="gm")
                                and (PRESSED in p["states"])==(wanted=="presenter"))
                def observe(self,predicate,description,title="Campaign Manager",seconds=45):
                    return common.wait(lambda:rows if (rows:=self.rows(title)) and predicate(rows) else None,
                                       self.label+" "+description,seconds)
                def wire_rows(self):
                    if not self.wire.exists():return []
                    raw=self.wire.read_text()
                    if raw and not raw.endswith("\n"):return None
                    return [json.loads(line) for line in raw.splitlines() if line]
                def pairs(self):
                    rows=self.wire_rows()
                    if rows is None or not rows or len(rows)%2:return None
                    ids=[r["request"]["id"] for r in rows[::2]]
                    assert len(ids)==len(set(ids)) and None not in ids
                    pairs=[]
                    for a,b in zip(rows[::2],rows[1::2],strict=True):
                        q,r=a["request"],b["response"]
                        assert a["phase"]=="sent" and b["phase"]=="ack" and q["method"]==b["method"]
                        assert q["id"]==r["id"] and q["jsonrpc"]==r["jsonrpc"]=="2.0"
                        assert "result" in r and "error" not in r,(q,r)
                        pairs.append((q,b))
                    return pairs
                def settled(self):
                    return common.wait(self.pairs,self.label+" closed successful wire prefix",45)
                def method(self,pairs,method):
                    return [(q,b) for q,b in pairs if q["method"]==method]
                def result(self,ack):
                    return exact_result(dict(result=ack["response"]["result"],
                        **({"fullReadback":ack["fullReadback"]} if "fullReadback" in ack else {})))
                def ack_after(self,method,prior):
                    def observed():
                        pairs=self.pairs()
                        if not pairs:return None
                        assert pairs[:len(prior)]==prior,(method,"wire prefix changed")
                        found=self.method(pairs[len(prior):],method)
                        assert len(found)<=1,(method,found)
                        return (found[0],pairs) if found else None
                    (q,b),pairs=common.wait(observed,self.label+" one exact "+method+" ACK",45)
                    return q,b,pairs
                def click(self,key,expected,predicate=lambda r:True):
                    previous=None
                    def admitted():
                        nonlocal previous
                        before=self.pairs();rows=self.rows()
                        if not before or not rows or not predicate(rows):
                            previous=None;return None
                        r=self.one(rows,key)
                        if not r or r["name"]!=expected or ENABLED not in r["states"] or ACTION not in r["interfaces"]:
                            previous=None;return None
                        ref=tuple(r["ref"])
                        expected_role=62 if key.startswith(("shell-mode-","preview-")) else 43
                        if common.call(access,ref,A,"GetRole")[0]!=expected_role:
                            previous=None;return None
                        actions=[common.call(access,ref,ACTION,"GetName",GLib.Variant("(i)",(i,)))[0]
                            for i in range(common.props(access,ref,ACTION)["NActions"])]
                        after=self.pairs()
                        if actions!=["click"] or after!=before:
                            previous=None;return None
                        if int(xdo("getwindowfocus"),0)!=int(self.wid,0):
                            previous=None;return None
                        signature=(ref,tuple(actions),tuple(r["states"]),len(before))
                        if signature!=previous:
                            previous=signature;return None
                        return ref,before
                    ref,before=common.wait(admitted,self.label+" stable enabled exact action "+key,45)
                    self.actions.append(dict(key=key,name=expected,ref=list(ref),beforeWirePairs=len(before)))
                    store(self.label+"-actions",self.actions)
                    assert common.call(access,ref,ACTION,"DoAction",GLib.Variant("(i)",(0,)))[0],key
                    return before
                def type_field(self,key,label,old,new):
                    previous=None
                    def field_ready(rows):
                        r=self.one(rows,key)
                        if not r or r["name"]!=label or EDITABLE not in r["states"] or ENABLED not in r["states"]:
                            return None
                        return r if r.get("text","")==old and (TEXT in r["interfaces"] or old=="") else None
                    def admitted():
                        nonlocal previous
                        prior=self.pairs(); rows=self.rows()
                        r=field_ready(rows) if rows else None
                        if not prior or not r or self.pairs()!=prior or int(xdo("getwindowfocus"),0)!=int(self.wid,0):
                            previous=None;return None
                        ref=tuple(r["ref"])
                        signature=(ref,tuple(r["states"]),len(prior))
                        if signature!=previous:previous=signature;return None
                        return r
                    field=common.wait(admitted,self.label+" exact editable field "+key,45)
                    assert common.call(access,tuple(field["ref"]),COMPONENT,"GrabFocus")[0]
                    self.observe(lambda r:bool((f:=field_ready(r)) and FOCUSED in f["states"]),
                                 "exact focused field "+key)
                    assert int(xdo("getwindowfocus"),0)==int(self.wid,0)
                    xdo("key","ctrl+a");xdo("type","--clearmodifiers","--delay","35",new)
                    rows=self.observe(lambda r:bool((f:=self.one(r,key)) and f.get("text")==new and
                        EDITABLE in f["states"] and TEXT in f["interfaces"]),"exact typed "+key)
                    self.actions.append(dict(key=key,action="type",before=old,value=new))
                    store(self.label+"-actions",self.actions)
                    return rows
                def clean(self,rows):
                    return self.name(rows,"dirty-indicator")=="NATIVE RUNE"
                def empty(self,rows):
                    return self.name(rows,"campaign-title")=="No campaign open" and "PRIVATE_FIXTURE" not in json.dumps(rows)
                def workspace(self,pairs):
                    statuses=[b["response"]["result"] for q,b in pairs if q["method"] in ("workspace.status","workspace.apply")]
                    return statuses[-1] if statuses else None
                def selected(self,rows,npc):
                    pairs=self.pairs()
                    if not pairs:return False
                    ws=self.workspace(pairs)
                    if not ws or ws["campaignId"]!=self.campaign_id:return False
                    working=ws["state"]["working"];tree=working["tree"]
                    if tree["kind"]!="pane" or working["focusedPane"]!=tree["id"]:return False
                    tabs=[t for t in tree["tabs"] if t["id"]==tree["activeTab"]]
                    if len(tabs)!=1 or tabs[0]["destination"]!=dict(kind="record",recordKind="npc",recordId=npc["id"]):
                        return False
                    tab=self.one(rows,f't-tab-{tabs[0]["id"]}')
                    return bool(tab and tab["name"]==ROOK and SELECTED in tab["states"]
                        and sum(r["id"].startswith("t-tab-") and SELECTED in r["states"] for r in rows)==1)
                def read_dossier(self,rows,npc,description):
                    edit=self.one(rows,"npc-edit")
                    return (self.name(rows,"campaign-title")==CAMPAIGN and self.selected(rows,npc)
                        and self.name(rows,"description-read")==description
                        and edit is not None and ENABLED in edit["states"] and ACTION in edit["interfaces"]
                        and self.one(rows,"description-field") is None)
                def exact_input(self,rows,key,value):
                    r=self.one(rows,key)
                    return bool(r and r.get("text","")==value and EDITABLE in r["states"])
                def local_only(self,before):
                    after=self.settled();assert after[:len(before)]==before
                    assert all(q["method"] in query_methods|{"recovery.autoCheckpoint"} for q,b in after[len(before):])
                def new(self,first):
                    before=self.click("new-campaign","New",lambda r:self.exact_input(r,"campaign-name",CAMPAIGN))
                    q,b,pairs=self.ack_after("campaign.new",before);snapshot=self.result(b)
                    assert q["params"]["name"]==CAMPAIGN and q["params"]["discardChanges"] is False
                    assert q["params"]["expectedRevision"]==(0 if first else self.saved_revision)
                    assert snapshot["revision"]==q["params"]["expectedRevision"]+1
                    assert snapshot["path"] is None and snapshot["dirty"] is True
                    assert snapshot["campaign"]["name"]==CAMPAIGN and snapshot["campaign"]["npcs"]==[]
                    self.observe(lambda r:self.name(r,"campaign-title")==CAMPAIGN and
                        self.name(r,"dirty-indicator")=="UNSAVED CHANGES" and self.one(r,"npc-0") is None,
                        "exact new empty campaign")
                    return snapshot
                def save(self,npc,value,prior_revision,expected_previous):
                    def draft(rows):
                        return (self.selected(rows,npc) and self.exact_input(rows,"description-field",value)
                            and self.name(rows,"dirty-indicator")=="UNSAVED CHANGES")
                    assert not self.package.exists() if expected_previous is None else self.package.is_dir()
                    before=self.click("save-campaign","Save",draft)
                    q,b,pairs=self.ack_after("npc.update",before)
                    assert q["params"]["npcId"]==npc["id"] and q["params"]["expectedRevision"]==prior_revision
                    expected_npc=copy.deepcopy(npc);expected_npc["presentation"]["playerDescription"]=value
                    applied=b["response"]["result"]
                    assert applied["revision"]==prior_revision+1 and applied["npc"]==expected_npc
                    # Save is the second host request from this sole UI action.
                    q_save,b_save,pairs=self.ack_after("campaign.save",before)
                    assert q_save["params"]["expectedRevision"]==applied["revision"]
                    if expected_previous is None:assert q_save["params"]["path"]==str(self.package)
                    saved=self.result(b_save)
                    assert saved["revision"]==applied["revision"]+1 and saved["dirty"] is False
                    assert saved["path"]==str(self.package) and self.package.is_dir()
                    campaign=saved["campaign"];assert campaign["id"]==self.campaign_id and campaign["name"]==CAMPAIGN
                    expected_campaign=copy.deepcopy(expected_previous if expected_previous is not None else self.created_campaign)
                    expected_campaign["npcs"]=[expected_npc]
                    assert datetime.fromisoformat(campaign["updatedAt"])>=datetime.fromisoformat(expected_campaign["updatedAt"])
                    expected_campaign["updatedAt"]=campaign["updatedAt"]
                    assert campaign==expected_campaign
                    self.saved=campaign;self.saved_revision=saved["revision"]
                    self.observe(lambda r:self.read_dossier(r,expected_npc,value) and self.clean(r) and
                        "reconcile" not in (self.name(r,"status") or "").lower(),"exact clean saved Rook dossier")
                    store(self.label+("-first-save-ack" if expected_previous is None else "-retained-save-ack"),saved)
                    return expected_npc
                def first_save(self):
                    rows=self.observe(self.empty,"ordinary empty initial startup")
                    assert not window("Player preview")
                    if self.label=="firstsav":self.shot("default",rows)
                    assert not self.package.exists()
                    self.type_field("campaign-name","New campaign name","Untitled campaign",CAMPAIGN)
                    first=self.new(True)
                    self.campaign_id=first["campaign"]["id"]
                    self.type_field("npc-name","New NPC name","","Rook")
                    before=self.click("create-npc","Create NPC",lambda r:self.exact_input(r,"npc-name",ROOK))
                    q,b,pairs=self.ack_after("npc.create",before)
                    created=b["response"]["result"]
                    assert q["params"]==dict(name=ROOK,expectedRevision=first["revision"])
                    assert created["revision"]==first["revision"]+1
                    npc=created["npc"];assert npc["name"]==ROOK and npc["presentation"]["playerDescription"]==""
                    def npc_created(rows):
                        if not self.read_dossier(rows,npc,"No description for players."):return False
                        pairs=self.pairs()
                        if not pairs:return False
                        tail=pairs[len(before):]
                        reads=self.method(tail,"campaign.inspect")
                        opens=self.method(tail,"workspace.apply")
                        gets=self.method(tail,"npc.get")
                        lifecycle=self.method(tail,"record.lifecycle.get")
                        target=dict(kind="npc",id=npc["id"])
                        if not (reads and opens and gets and lifecycle):return False
                        assert len(opens)==1
                        q_open,b_open=opens[0]
                        assert q_open["params"]==dict(campaignId=self.campaign_id,expectedWorkspaceRevision=1,
                            action=dict(kind="open",destination=dict(kind="record",recordKind="npc",recordId=npc["id"]),paneId=None))
                        ws=b_open["response"]["result"]
                        working=ws["state"]["working"]
                        assert ws["workspaceRevision"]==2 and ws["campaignId"]==self.campaign_id
                        assert working["focusedPane"]==2 and working["tree"]["activeTab"]==3
                        assert any(q["params"]==dict(npcId=npc["id"]) and b["response"]["result"]==dict(npc=npc,revision=created["revision"])
                            for q,b in gets)
                        assert any(q["params"]==dict(target=target) and b["response"]["result"]==dict(revision=created["revision"],
                            record=dict(target=target,name=ROOK,nameTruncated=False,status="active")) for q,b in lifecycle)
                        assert self.name(rows,"selected-npc")==ROOK
                        snapshot=self.result(reads[-1][1])
                        assert snapshot["revision"]==created["revision"] and snapshot["dirty"] and snapshot["path"] is None
                        campaign=snapshot["campaign"]
                        assert campaign["id"]==self.campaign_id and campaign["npcs"]==[npc]
                        expected=copy.deepcopy(first["campaign"]);expected["npcs"]=[npc];expected["updatedAt"]=campaign["updatedAt"]
                        assert expected==campaign
                        self.created_campaign=campaign
                        return True
                    self.observe(npc_created,"exact created Rook owner, lifecycle and full working raw")
                    self.click("npc-edit","Edit NPC",lambda r:self.read_dossier(r,npc,"No description for players."))
                    self.type_field("description-field","Description for Players","",TRUSTED)
                    self.type_field("save-path","New package folder path","",str(self.package))
                    npc=self.save(npc,TRUSTED,created["revision"],None)
                    if self.label=="firstsav":self.shot("first-save",self.observe(lambda r:self.read_dossier(r,npc,TRUSTED) and self.clean(r),"original first-save proof"))
                    return npc
                def pending(self,npc):
                    self.click("npc-edit","Edit NPC",lambda r:self.read_dossier(r,npc,TRUSTED) and self.clean(r))
                    rows=self.observe(lambda r:self.selected(r,npc) and self.exact_input(r,"description-field",TRUSTED),
                                      "exact pending initial editable field")
                    if self.label=="pendingx":self.shot("pending.0",rows)
                    self.type_field("description-field","Description for Players",TRUSTED,RETAINED)
                    self.type_field("open-path","Package folder path","",str(self.package))
                    before=self.click("open-campaign","Open",lambda r:self.selected(r,npc) and
                        self.exact_input(r,"description-field",RETAINED) and self.exact_input(r,"open-path",str(self.package)))
                    def modal(rows,target):
                        controls=[self.one(rows,k) for k in ("pending-save","pending-discard","pending-cancel")]
                        return bool(all(controls) and [x["name"] for x in controls]==["Save and continue","Discard changes","Cancel"]
                            and any(r["name"]==target for r in rows)
                            and any("Unsaved changes will not be discarded unless you explicitly choose to do so."==r["name"] for r in rows))
                    def open_pending(rows):
                        return (modal(rows,"Open "+str(self.package)+"?") and self.name(rows,"campaign-title")==CAMPAIGN
                            and self.selected(rows,npc) and any(r.get("text")==RETAINED for r in rows if r["id"]=="description-field"))
                    data=self.observe(open_pending,"exact open pending confirmation protecting retained draft")
                    self.local_only(before)
                    if self.label=="pendingx":self.shot("pending",data)
                    before=self.click("pending-cancel","Cancel",open_pending)
                    self.observe(lambda r:self.one(r,"pending-cancel") is None and self.selected(r,npc)
                        and self.exact_input(r,"description-field",RETAINED),"Cancel preserves exact retained draft")
                    self.local_only(before)
                    return modal
                def close_campaign(self,discard=False):
                    before=self.click("close-campaign","Close campaign")
                    if discard:
                        self.observe(lambda r:self.one(r,"pending-discard") is not None and
                            any(r["name"]=="Close active campaign? The manager remains open." for r in r),
                            "explicit dirty close confirmation")
                        self.local_only(before)
                        before=self.click("pending-discard","Discard changes")
                    q,b,pairs=self.ack_after("campaign.close",before)
                    assert q["params"]["discardChanges"] is discard
                    assert b["response"]["result"]["campaign"] is None
                    self.observe(self.empty,"closed campaign with no private fixture")
                def retain_then_reopen(self,npc,modal):
                    previous=self.saved;revision=self.saved_revision
                    npc=self.save(npc,RETAINED,revision,previous)
                    empty=self.new(False)
                    assert empty["campaign"]["id"]!=self.campaign_id
                    before=self.click("open-campaign","Open",lambda r:self.exact_input(r,"open-path",str(self.package)))
                    self.observe(lambda r:modal(r,"Open "+str(self.package)+"?"),"explicit dirty empty replacement prompt")
                    self.local_only(before)
                    before=self.click("pending-discard","Discard changes",lambda r:modal(r,"Open "+str(self.package)+"?"))
                    q,b,pairs=self.ack_after("campaign.open",before);opened=self.result(b)
                    assert q["params"]["path"]==str(self.package) and q["params"]["discardChanges"] is True
                    assert q["params"]["expectedRevision"]==empty["revision"]
                    assert opened["campaign"]==self.saved and not opened["dirty"]
                    before=self.click("npc-0",ROOK)
                    self.observe(lambda r:self.read_dossier(r,npc,RETAINED) and self.clean(r),"exact reopened Rook dossier")
                    q,b,pairs=self.ack_after("workspace.apply",before)
                    assert q["params"]["campaignId"]==self.campaign_id
                    assert q["params"]["action"]==dict(kind="open",destination=dict(kind="record",recordKind="npc",recordId=npc["id"]),paneId=None)
                    self.shot("reopened")
                    assert not window("Player preview")
                def shot(self,label,rows=None):
                    rows=rows or self.observe(lambda r:True,label)
                    store(label,dict(title="Campaign Manager",actualAtspi=rows))
                    capture(self.wid,label)
                def exit(self):
                    xdo("windowactivate","--sync",self.wid);xdo("key","alt+F4")
                    assert self.proc.wait(timeout=30)==0
                    common.wait(lambda:not window("Campaign Manager"),"ordinary GM closed")
                    def gone():
                        return not any(Path(f"/proc/{pid}/cmdline").exists() and
                            Path(f"/proc/{pid}/cmdline").read_bytes() for pid in
                            (self.lineage["relayPid"],self.lineage["hostPid"]))
                    common.wait(gone,"exact ordinary relay and sibling host exited",30)
                    pairs=self.settled();methods=[q["method"] for q,b in pairs]
                    allowed={"campaign.new","campaign.open","campaign.close","npc.create","npc.update",
                        "campaign.save","workspace.apply","recovery.autoCheckpoint"}
                    assert set(methods)&mutation_methods<=allowed
                    expected={"campaign.new":2 if self.label=="ordinary" else 1,"campaign.open":1 if self.label=="ordinary" else 0,
                        "campaign.close":1,"npc.create":1,"npc.update":2 if self.label=="ordinary" else 1,
                        "campaign.save":2 if self.label=="ordinary" else 1}
                    for method,count in expected.items():assert methods.count(method)==count,(method,methods.count(method),count)
                    store(self.label+"-wire-summary",dict(pairCount=len(pairs),counts={m:methods.count(m) for m in set(methods)},actions=self.actions))
                def fresh(self,expected):
                    requests=[dict(method="campaign.open",params=dict(path=str(self.package),expectedRevision=0)),
                              dict(method="campaign.inspect",params={})]
                    raw=subprocess.check_output([str(host),"run"],env=env,text=True,input="".join(json.dumps(x)+"\n" for x in requests))
                    (out/(self.label+"-readback.jsonl")).write_text(raw)
                    replies=[json.loads(line) for line in raw.splitlines()]
                    assert len(replies)==2 and all("result" in r for r in replies)
                    readback=replies[-1]["result"];assert replies[0]["result"]==readback
                    assert readback["dirty"] is False and readback["campaign"]==self.saved
                    assert readback["campaign"]["name"]==CAMPAIGN
                    npcs=readback["campaign"]["npcs"]
                    assert len(npcs)==1 and npcs[0]["name"]==ROOK
                    assert npcs[0]["presentation"]["playerDescription"]==expected
            for label in ("firstsav","pendingx","ordinary"):
                active=Journey(label,evidence/(label+".campaign"),False)
                npc=active.first_save()
                if label in ("pendingx","ordinary"):
                    modal=active.pending(npc)
                    if label=="ordinary":active.retain_then_reopen(npc,modal)
                active.close_campaign(discard=label=="pendingx")
                active.exit()
                active.fresh(RETAINED if label=="ordinary" else TRUSTED)
            report["passed"]=True
        except Exception as error:
            report["passed"]=False;report["error"]=repr(error)
            try:
                if active:
                    if (rows:=active.rows()):store("ordinary-failed-gm",rows)
                    if (wid:=window("Campaign Manager")):capture(wid,"ordinary-failed-gm")
                    if (wid:=window("Player preview")):capture(wid,"ordinary-failed-player")
            except Exception:pass
            raise
        finally:
            for p in reversed(processes):
                if p.poll() is None:p.terminate()
            for p in reversed(processes):
                try:p.wait(timeout=8)
                except subprocess.TimeoutExpired:p.kill();p.wait()
            for f in logs:f.close()
            report["candidateAfter"]={str(p):common.digest(p) for p in (native,host)}
            report["images"]={p.name:common.digest(p) for p in sorted(out.glob("*.png"))}
            store("ordinary-x11-report",report)
            assert report["candidateAfter"]==hashes
    print("PASS: actual ordinary lifecycle with independent durable first/pending/retained readbacks")


if __name__=="__main__":
    main()
