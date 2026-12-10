#!/usr/bin/python3
"""Settled actual-X11 tail for the development-fixture-only lifecycle regression.

Uses the genuine new-path development fixture on the exact native/host pair.
Ordinary first-save/pending/reopen assertions remain in verify-headless.sh.
Milestone trees are actual AT-SPI rows (not reconstructed Rune layout keys).
"""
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
if os.environ.get("CAMPAIGN_FIXTURE_LIFECYCLE_PROXY")=="1":
    child=subprocess.Popen([os.environ["CAMPAIGN_REAL_HOST"],"serve"],
        stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
    with Path(os.environ["CAMPAIGN_FIXTURE_LIFECYCLE_WIRE"]).open("w",buffering=1) as log:
        try:
            for line in sys.stdin:
                q=json.loads(line)
                log.write(json.dumps(dict(phase="sent",request=q))+"\n")
                child.stdin.write(line);child.stdin.flush()
                line=child.stdout.readline()
                assert line, q["method"]
                r=json.loads(line)
                assert q["id"]==r["id"] and q["jsonrpc"]==r["jsonrpc"]=="2.0"
                details=capture_full_readback(child,q,r,("campaign.open","campaign.save"))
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
HELD="A cheerful ferryman who knows every bend of the river."
NEXT="A ferryman carrying a green lantern."
PRIVATE_IVO="PRIVATE_FIXTURE_IVO: The ferryman has a hidden passenger."
PRIVATE_MIRA="PRIVATE_FIXTURE_MIRA: The map contains a counterfeit route."
CAMPAIGN="Lantern Crossing (synthetic)"
IVO="Ivo Reed"
MIRA="Mira of the Lantern"


def main():
    assert len(sys.argv)==3,"Pass the exact development native and existing ordinary evidence directory"
    native=Path(sys.argv[1]).absolute();host=native.with_name("campaign")
    configured=Path(os.environ.get("CAMPAIGN_HOST",str(host))).absolute()
    assert native.name=="campaign-native" and host==configured
    assert native.is_file() and host.is_file() and not native.is_symlink() and not host.is_symlink()
    out=Path(sys.argv[2]).absolute();assert out.is_dir()
    evidence=out/"fixture-x11";evidence.mkdir(mode=0o700)
    hashes={str(p):common.digest(p) for p in (native,host)}
    report=dict(candidate=hashes,script=common.digest(Path(__file__)),launches=[],
        scope="private actual X11, genuine development-fixture new synthetic packages only",
        layoutWitness="AT-SPI container keys may not register; exact unique card name/description and forbidden alternative card keys are asserted, never reconstructed")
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
    with tempfile.TemporaryDirectory(prefix="campaign-fixture-lifecycle-") as temp:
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
                    if fixture: assert not package.exists()
                    else: assert package.is_dir()
                    child_env=dict(env,CAMPAIGN_HOST=str(Path(__file__).resolve()),CAMPAIGN_REAL_HOST=str(host),
                                   CAMPAIGN_FIXTURE_LIFECYCLE_PROXY="1",CAMPAIGN_FIXTURE_LIFECYCLE_WIRE=str(self.wire))
                    if fixture:child_env["CAMPAIGN_DEVELOPMENT_FIXTURE_PATH"]=str(package)
                    argv=[str(native)] if fixture else [str(native),str(package)]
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
                def presenter(self,pairs=None):
                    pairs=pairs or self.settled()
                    for q,b in reversed(pairs):
                        result=b["response"]["result"]
                        if q["method"].startswith("presentation.") and isinstance(result,dict) and set(
                            ("campaignId","presentationRevision","status","live","next")).issubset(result):
                            return result
                    raise AssertionError("No complete Presenter status witness")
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
                def local(self,key,label,predicate):
                    before=self.click(key,label)
                    self.observe(predicate,key+" local transition")
                    after=self.settled()
                    assert after[:len(before)]==before
                    assert all(q["method"] in query_methods|{"presentation.heartbeat","recovery.autoCheckpoint"}
                        for q,b in after[len(before):]),(key,after[len(before):])
                def switch(self,wanted):
                    self.observe(lambda r:self.mode(r,"gm" if wanted=="presenter" else "presenter"),
                                 "exact prior shell mode")
                    self.local("shell-mode-"+wanted,"GM workspace" if wanted=="gm" else "Presenter workspace",
                               lambda r:self.mode(r,wanted))
                def present(self,key,name,method,expected_status,live,next_,selection=None):
                    before=self.click(key,name)
                    prior=self.presenter(before)
                    q,b,pairs=self.ack_after(method,before)
                    assert q["params"]["campaignId"]==prior["campaignId"]==self.baseline["id"]
                    assert q["params"]["expectedPresentationRevision"]==prior["presentationRevision"]
                    if selection is not None:assert q["params"]["selection"]==selection
                    result=b["response"]["result"]
                    assert result["presentationRevision"]==prior["presentationRevision"]+1
                    def authoritative():
                        observed=self.pairs()
                        if not observed:return None
                        status=self.presenter(observed)
                        return status if status["campaignId"]==self.baseline["id"] and status["status"]==expected_status and (
                            self.frame_description(status.get("live"))==live and self.frame_description(status.get("next"))==next_) else None
                    status=common.wait(authoritative,self.label+" exact "+method+" public checkpoint",45)
                    assert status["presentationRevision"]>=result["presentationRevision"]
                    return status
                def frame_description(self,frame):
                    if frame is None:return None
                    if frame["kind"]=="blank":return "blank"
                    assert frame["kind"]=="npc" and frame["name"]==IVO,frame
                    assert set(frame)<=set(("kind","name","description","portrait","portraitUrl"))
                    assert "PRIVATE_FIXTURE" not in json.dumps(frame)
                    return frame["description"]
                def workspace_status(self,pairs):
                    statuses=[b["response"]["result"] for q,b in pairs
                              if q["method"] in ("workspace.status","workspace.apply")]
                    return statuses[-1] if statuses else None
                def owner(self,rows,npc,tab_id):
                    # The accepted host focus and actual selected tab—not an
                    # optionally mounted dossier header—identify the record.
                    pairs=self.pairs()
                    if not pairs:return False
                    workspace=self.workspace_status(pairs)
                    if not workspace or workspace["campaignId"]!=self.baseline["id"]:return False
                    state=workspace["state"]
                    working=state["working"];tree=working["tree"]
                    if (state["activeLayout"],working["focusedPane"],tree["kind"],tree["id"],tree["activeTab"])!=(1,2,"pane",2,tab_id):
                        return False
                    tabs=[t for t in tree["tabs"] if t["id"]==tab_id]
                    if len(tabs)!=1 or tabs[0]["destination"]!=dict(kind="record",recordKind="npc",recordId=npc["id"]):
                        return False
                    tab=self.one(rows,f"t-tab-{tab_id}")
                    return bool(tab and tab["name"]==npc["name"] and SELECTED in tab["states"]
                        and sum(r["id"].startswith("t-tab-") and SELECTED in r["states"] for r in rows)==1)
                def read_mode(self,rows,description):
                    edit=self.one(rows,"npc-edit")
                    return (self.mode(rows,"gm") and self.owner(rows,self.ivo,self.ivo_tab)
                        and self.name(rows,"description-read")==description and edit is not None
                        and ENABLED in edit["states"] and ACTION in edit["interfaces"]
                        and self.one(rows,"description-field") is None and PRIVATE_IVO in json.dumps(rows))
                def clean(self,rows):
                    return self.name(rows,"dirty-indicator")=="NATIVE RUNE"
                def frame(self,rows,mode,description):
                    assert self.mode(rows,"presenter")
                    assert self.name(rows,"preview-mode")==mode
                    assert self.name(rows,"gm-preview-name")==IVO
                    assert self.name(rows,"gm-preview-description")==description
                    assert "PRIVATE_FIXTURE_IVO" not in json.dumps(rows)
                    assert not any(r["id"] in ("live-card","next-card") for r in rows)
                    # Actual semantic subtree exposes exactly one name and one
                    # description. If the layout group is accessible, assert its
                    # exact cardinality too; never invent a missing group key.
                    assert sum(r["id"]=="gm-preview-card" for r in rows)<=1
                def public(self,description):
                    def accepted(rows):
                        return self.name(rows,"public-name")==IVO and self.name(rows,"public-description")==description
                    data=self.observe(accepted,"exact public player card","Player preview")
                    assert "PRIVATE_FIXTURE" not in json.dumps(data)
                    assert self.one(data,"private-note") is None and all(EDITABLE not in r["states"] for r in data)
                    return data
                def shot(self,label,rows=None,title="Campaign Manager"):
                    rows=rows or self.observe(lambda r:True,label,title)
                    wid=self.wid if title=="Campaign Manager" else common.wait(lambda:window(title),title)
                    store(label,dict(title=title,actualAtspi=rows))
                    return capture(wid,label)
                def attach_player(self):
                    wid=common.wait(lambda:window("Player preview"),self.label+" actual Player window")
                    common.wait(lambda:self.ref("Player preview"),self.label+" actual Player accessibility window")
                    xdo("windowmove",wid,1700,30);xdo("windowactivate","--sync",self.wid)
                def fixture_ready(self):
                    assert self.fixture
                    def seeded():
                        pairs=self.pairs()
                        if not pairs:return None
                        saves=self.method(pairs,"campaign.save")
                        if not saves:return None
                        assert len(saves)==1
                        return pairs,saves
                    pairs,saves=common.wait(seeded,self.label+" exact fixture Save ACK",45)
                    assert len(saves)==1 and len(self.method(pairs,"campaign.new"))==1
                    assert len(self.method(pairs,"npc.create"))==2 and len(self.method(pairs,"npc.update"))==2
                    baseline=self.result(saves[0][1])
                    assert baseline["path"]==str(self.package) and baseline["dirty"] is False
                    assert baseline["campaign"]["name"]==CAMPAIGN
                    self.baseline=baseline["campaign"];self.base_revision=baseline["revision"]
                    assert [n["name"] for n in self.baseline["npcs"]]==[MIRA,IVO]
                    self.ivo=self.baseline["npcs"][1]
                    assert self.ivo["presentation"]["playerDescription"]==HELD
                    assert PRIVATE_IVO in json.dumps(self.ivo) and PRIVATE_MIRA in json.dumps(self.baseline["npcs"][0])
                    self.selection=dict(kind="npc",npcId=self.ivo["id"])
                    self.expected=copy.deepcopy(self.baseline)
                    self.expected["npcs"][1]["presentation"]["playerDescription"]=NEXT
                    mira=self.baseline["npcs"][0]
                    def fixture_selected(rows):
                        return (self.mode(rows,"gm") and self.name(rows,"campaign-title")==CAMPAIGN and self.clean(rows)
                            and self.name(rows,"status")=="Development fixture saved in a new synthetic package."
                            and self.owner(rows,mira,3))
                    self.observe(fixture_selected,"genuine fixture saved, selected Mira pane 2 tab 3")
                    pairs=self.settled()
                    opens=self.method(pairs,"workspace.apply")
                    assert len(opens)==1
                    q,b=opens[0];ws=b["response"]["result"]
                    assert q["params"]==dict(campaignId=self.baseline["id"],expectedWorkspaceRevision=1,
                        action=dict(kind="open",destination=dict(kind="record",recordKind="npc",recordId=mira["id"]),paneId=None))
                    assert ws["workspaceRevision"]==2
                    witnesses=self.method(pairs,"npc.get")
                    assert witnesses and all(q["params"]==dict(npcId=mira["id"])
                        and b["response"]["result"]==dict(npc=mira,revision=self.base_revision) for q,b in witnesses)
                    store(self.label+"-fixture-baseline",baseline)
                    return fixture_selected
                def prefix(self,lead=""):
                    fixture_selected=self.fixture_ready()
                    before=self.click("npc-1",IVO,fixture_selected)
                    prior=self.workspace_status(before)
                    q,b,pairs=self.ack_after("workspace.apply",before)
                    destination=dict(kind="record",recordKind="npc",recordId=self.ivo["id"])
                    assert q["params"]==dict(campaignId=self.baseline["id"],
                        expectedWorkspaceRevision=prior["workspaceRevision"],
                        action=dict(kind="open",destination=destination,paneId=None))
                    accepted=b["response"]["result"]
                    assert accepted["campaignId"]==self.baseline["id"]
                    assert accepted["workspaceRevision"]==prior["workspaceRevision"]+1
                    tree=accepted["state"]["working"]["tree"]
                    self.ivo_tab=tree["activeTab"]
                    assert self.ivo_tab==prior["state"]["nextId"] and self.ivo_tab!=3
                    assert [t["destination"] for t in tree["tabs"] if t["id"]==self.ivo_tab]==[destination]
                    target=dict(kind="npc",id=self.ivo["id"])
                    def accepted_ivo(rows):
                        if not self.read_mode(rows,HELD):return False
                        pairs=self.pairs()
                        if not pairs:return False
                        assert pairs[:len(before)]==before
                        gets=self.method(pairs[len(before):],"npc.get")
                        lifecycle=self.method(pairs[len(before):],"record.lifecycle.get")
                        return bool(any(q["params"]==dict(npcId=self.ivo["id"])
                            and b["response"]["result"]==dict(npc=self.ivo,revision=self.base_revision) for q,b in gets)
                            and any(q["params"]==dict(target=target) and b["response"]["result"]==dict(
                                revision=self.base_revision,record=dict(target=target,name=IVO,nameTruncated=False,status="active"))
                                for q,b in lifecycle))
                    self.observe(accepted_ivo,"exact accepted Ivo workspace, active lifecycle and enabled read dossier")
                    self.present("stage-npc","Stage saved NPC","presentation.stage","stopped",HELD,HELD,self.selection)
                    self.present("play","Play","presentation.play","live",HELD,HELD)
                    self.attach_player()
                    self.observe(lambda r:self.mode(r,"presenter"),"automatic Presenter after Play")
                    self.present("pause","Pause","presentation.pause","paused",HELD,HELD)
                    self.switch("gm")
                    self.observe(lambda r:self.read_mode(r,HELD),"exact prior GM dossier after pause")
                    held=self.shot(lead+"held-before",self.public(HELD),"Player preview")
                    self.click("npc-edit","Edit NPC")
                    # The exact nonempty existing description is the only text
                    # replaced. One focus, select-all, and physical literal.
                    def field_ready(rows):
                        r=self.one(rows,"description-field")
                        return bool(r and EDITABLE in r["states"] and ENABLED in r["states"]
                                    and TEXT in r["interfaces"] and r.get("text")==HELD
                                    and self.mode(rows,"gm") and self.owner(rows,self.ivo,self.ivo_tab))
                    field_rows=self.observe(field_ready,"exact existing editable Ivo description")
                    field=self.one(field_rows,"description-field")
                    assert common.call(access,tuple(field["ref"]),COMPONENT,"GrabFocus")[0]
                    self.observe(lambda r:field_ready(r) and FOCUSED in self.one(r,"description-field")["states"],
                                 "exact Ivo description focus")
                    assert int(xdo("getwindowfocus"),0)==int(self.wid,0)
                    xdo("key","ctrl+a");xdo("type","--clearmodifiers","--delay","30",NEXT)
                    def exact_draft(rows):
                        r=self.one(rows,"description-field")
                        return bool(r and r.get("text")==NEXT and self.mode(rows,"gm")
                            and self.owner(rows,self.ivo,self.ivo_tab) and self.name(rows,"dirty-indicator")=="UNSAVED CHANGES"
                            and self.name(rows,"presenter-status")=="Paused • Live held")
                    self.observe(exact_draft,"exact local edited description")
                    before=self.click("apply","Apply to campaign",exact_draft)
                    q,b,pairs=self.ack_after("npc.update",before)
                    assert q["params"]["npcId"]==self.ivo["id"]
                    assert q["params"]["expectedRevision"]==self.base_revision
                    applied=b["response"]["result"];assert applied["revision"]==self.base_revision+1
                    assert applied["npc"]==self.expected["npcs"][1]
                    # The worker may report a UI generation mismatch even
                    # after adopting an exact NPC acknowledgement. Do not
                    # accept that footer by itself: independently require the
                    # complete dirty working campaign readback, exact focused
                    # private dossier and no local/recovery/navigation draft.
                    apply_prefix=before
                    def unsaved_accepted(rows):
                        if not (self.read_mode(rows,NEXT)
                            and self.name(rows,"dirty-indicator")=="UNSAVED CHANGES"
                            and self.name(rows,"draft-status")=="Working campaign changed — save before publishing changes"
                            and self.name(rows,"presenter-status")=="Paused • Live held"
                            and self.name(rows,"status") in (
                                "Record applied to working campaign; save before publishing changes.",
                                "Host result adopted with a local edit; review before continuing.")):
                            return False
                        forbidden={"apply","discard","description-field","draft-navigation-confirmation",
                            "draft-nav-save","draft-nav-discard","draft-nav-cancel","pending-save",
                            "pending-discard","pending-cancel","refresh-host","dismiss-recovered-description",
                            "discard-retained-atlas","discard-detached-creature-input",
                            "discard-detached-notes","discard-record-recovery"}
                        if any(r["id"] in forbidden or r["id"].startswith(("detached-note-","detached-beat-title-"))
                               for r in rows):return False
                        pairs=self.pairs()
                        if not pairs:return False
                        assert pairs[:len(apply_prefix)]==apply_prefix
                        tail=pairs[len(apply_prefix):]
                        assert len(self.method(tail,"npc.update"))==1 and not self.method(tail,"campaign.save")
                        reads=self.method(tail,"campaign.inspect")
                        if not reads:return False
                        q_read,b_read=reads[-1]
                        snapshot=self.result(b_read)
                        assert q_read["params"]=={} and snapshot["revision"]==applied["revision"]
                        assert snapshot["dirty"] is True and snapshot["path"]==str(self.package)
                        whole=snapshot["campaign"]
                        assert datetime.fromisoformat(whole["updatedAt"])>=datetime.fromisoformat(self.baseline["updatedAt"])
                        assert whole==dict(self.expected,updatedAt=whole["updatedAt"])
                        receives=self.method(tail,"npc.get")
                        lifecycle=self.method(tail,"record.lifecycle.get")
                        target=dict(kind="npc",id=self.ivo["id"])
                        if not (any(q["params"]==dict(npcId=self.ivo["id"])
                                and b["response"]["result"]==dict(npc=applied["npc"],revision=applied["revision"])
                                for q,b in receives)
                            and any(q["params"]==dict(target=target) and b["response"]["result"]==dict(
                                revision=applied["revision"],record=dict(target=target,name=IVO,nameTruncated=False,status="active"))
                                for q,b in lifecycle)):return False
                        for q,b in self.method(tail,"recovery.autoCheckpoint"):
                            assert q["params"]["draftFields"]==[],q
                        status=self.presenter(pairs)
                        assert status["status"]=="paused" and status["campaignId"]==self.baseline["id"]
                        assert self.frame_description(status["live"])==self.frame_description(status["next"])==HELD
                        return True
                    data=self.observe(unsaved_accepted,"acknowledged exact Ivo edit still unsaved, no retained draft")
                    store(self.label+"-apply-accepted",dict(ack=applied,footer=self.name(data,"status"),
                          readback=self.result(self.method(self.settled()[len(apply_prefix):],"campaign.inspect")[-1][1])))
                    self.shot(lead+"applied-private-gm",data)
                    # One exact Save after revisioned Apply and stable enabled
                    # UI, with the same complete pre-Save readiness predicate.
                    before=self.click("save-campaign","Save",unsaved_accepted)
                    q,b,pairs=self.ack_after("campaign.save",before)
                    assert q["params"]["expectedRevision"]==applied["revision"]
                    saved=self.result(b)
                    assert saved["revision"]==applied["revision"]+1 and not saved["dirty"] and saved["path"]==str(self.package)
                    whole=saved["campaign"]
                    assert datetime.fromisoformat(whole["updatedAt"])>datetime.fromisoformat(self.baseline["updatedAt"])
                    assert whole==dict(self.expected,updatedAt=whole["updatedAt"])
                    self.saved=whole
                    store(self.label+"-save-ack",saved)
                    def next_saved():
                        pairs=self.pairs()
                        if not pairs:return None
                        s=self.presenter(pairs)
                        return s if s["status"]=="paused" and self.frame_description(s["live"])==HELD and self.frame_description(s["next"])==NEXT else None
                    common.wait(next_saved,self.label+" saved-only green Next with old held Live",45)
                    data=self.observe(lambda r:self.read_mode(r,NEXT) and self.clean(r)
                        and self.name(r,"presenter-status")=="Paused • Live held","clean acknowledged Save GM dossier")
                    assert PRIVATE_IVO in json.dumps(data)
                    self.shot(lead+"paused-private-gm",data)
                    self.switch("presenter")
                    data=self.observe(lambda r:self.name(r,"presenter-status")=="Paused • Live held"
                        and self.name(r,"preview-mode")=="NEXT • staged" and self.name(r,"gm-preview-description")==NEXT
                        and self.clean(r),"paused saved Next preview")
                    self.frame(data,"NEXT • staged",NEXT);self.shot(lead+"paused-gm",data)
                    now=self.shot(lead+"paused-player",self.public(HELD),"Player preview")
                    assert common.same_pixels(held,now),"held pixels changed after Save"
                    return held
                def stop(self,old,next_,name="stop"):
                    status=self.present(name,"Stop","presentation.stop","stopped",old,next_)
                    common.wait(lambda:not window("Player preview"),self.label+" Player closed")
                    expected="Stopped • paused checkpoint" if status["checkpointPaused"] else "Stopped • saved checkpoint"
                    self.observe(lambda r:self.mode(r,"gm") and self.name(r,"presenter-status")==expected,
                                 "automatic stopped GM mode")
                def full_tail(self,held):
                    self.local("preview-live","View Live",lambda r:self.name(r,"preview-mode")=="LIVE • checkpoint")
                    data=self.observe(lambda r:self.name(r,"presenter-status")=="Paused • Live held"
                        and self.name(r,"gm-preview-description")==HELD,"held Live preview")
                    self.frame(data,"LIVE • checkpoint",HELD);self.shot("paused-live-gm",data)
                    self.local("preview-next","View Next",lambda r:self.name(r,"preview-mode")=="NEXT • staged")
                    self.present("discard-next","Discard Next","presentation.discard","paused",HELD,HELD)
                    data=self.observe(lambda r:self.name(r,"presenter-status")=="Paused • Live held"
                        and self.name(r,"preview-mode")=="NEXT • staged" and self.name(r,"gm-preview-description")==HELD
                        and "Discarded Next" in (self.name(r,"status") or ""),"discarded Next acknowledgement")
                    self.frame(data,"NEXT • staged",HELD);self.shot("discarded-gm",data)
                    assert common.same_pixels(held,self.shot("held-after-discard",self.public(HELD),"Player preview"))
                    self.switch("gm");self.observe(lambda r:self.read_mode(r,NEXT) and self.clean(r),"saved Ivo GM dossier")
                    self.present("stage-npc","Stage saved NPC","presentation.stage","paused",HELD,NEXT,self.selection)
                    self.switch("presenter")
                    self.present("resume","Resume","presentation.resume","live",NEXT,NEXT)
                    now=self.shot("resumed-player",self.public(NEXT),"Player preview")
                    assert not common.same_pixels(held,now)
                    # Actual OS Player close, not a synthetic Stop click.
                    prior=self.settled();before=self.presenter(prior)
                    player=common.wait(lambda:window("Player preview"),"actual resumed Player window")
                    xdo("windowactivate","--sync",player);assert int(xdo("getwindowfocus"),0)==int(player,0)
                    self.actions.append(dict(action="OS Player close",window=player,beforeWirePairs=len(prior)))
                    store(self.label+"-actions",self.actions)
                    xdo("key","alt+F4")
                    q,b,pairs=self.ack_after("presentation.stop",prior)
                    assert q["params"]["campaignId"]==self.baseline["id"]
                    assert q["params"]["expectedPresentationRevision"]==before["presentationRevision"]
                    common.wait(lambda:not window("Player preview"),"OS close removed Player")
                    xdo("windowactivate","--sync",self.wid)
                    data=self.observe(lambda r:self.mode(r,"gm") and self.name(r,"presenter-status")=="Stopped • saved checkpoint"
                        and "Player window closed. Presentation stopped" in (self.name(r,"status") or ""),"OS closure acknowledged in GM")
                    assert self.one(data,"gm-preview-description") is None
                    self.shot("closed-gm",data)
                    self.switch("presenter")
                    data=self.observe(lambda r:self.name(r,"preview-mode")=="LIVE • checkpoint"
                        and self.name(r,"gm-preview-description")==NEXT,"retained stopped green checkpoint")
                    self.frame(data,"LIVE • checkpoint",NEXT);self.shot("closed-checkpoint",data)
                    self.present("new-presentation","New presentation","presentation.new","stopped","blank","blank")
                    data=self.observe(lambda r:self.name(r,"presenter-status")=="Stopped • saved checkpoint"
                        and self.name(r,"preview-mode")=="LIVE • checkpoint" and self.name(r,"gm-preview-name")=="Blank screen"
                        and "Presenter reset" in (self.name(r,"status") or ""),"reset blank checkpoint")
                    self.shot("reset-gm",data)
                    self.present("play","Play","presentation.play","live","blank","blank")
                    self.attach_player()
                    self.stop("blank","blank")
                    data=self.observe(lambda r:self.mode(r,"gm") and self.name(r,"presenter-status")=="Stopped • saved checkpoint"
                        and "Presentation stopped" in (self.name(r,"status") or ""),"explicit stopped blank output")
                    assert self.one(data,"gm-preview-name") is None
                    self.shot("stopped-gm",data)
                    self.switch("presenter")
                    data=self.observe(lambda r:self.name(r,"gm-preview-name")=="Blank screen","stopped blank preview")
                    self.shot("stopped-blank-gm",data)
                def close(self):
                    xdo("windowactivate","--sync",self.wid);xdo("key","alt+F4")
                    assert self.proc.wait(timeout=30)==0,"normal native exit"
                    common.wait(lambda:not window("Campaign Manager"),"GM window closed")
                    def gone():
                        return not any(Path(f"/proc/{pid}/cmdline").exists() and
                            Path(f"/proc/{pid}/cmdline").read_bytes() for pid in
                            (self.lineage["relayPid"],self.lineage["hostPid"]))
                    common.wait(gone,"exact fixture relay and sibling host exited",30)
                    pairs=self.settled()
                    self.audit(pairs)
                def audit(self,pairs):
                    mutations=mutation_methods
                    methods=[q["method"] for q,b in pairs]
                    allowed={"campaign.new","campaign.open","campaign.close","npc.create","npc.update","campaign.save",
                        "workspace.apply","presentation.stage","presentation.play","presentation.pause","presentation.resume",
                        "presentation.stop","presentation.discard","presentation.new","presentation.heartbeat","recovery.autoCheckpoint"}
                    assert set(methods)&mutations<=allowed,(self.label,set(methods)&mutations-allowed)
                    expected=({"campaign.new":1,"npc.create":2,"npc.update":3,"campaign.save":2,"presentation.pause":1}
                        if self.fixture else {"campaign.open":1,"campaign.new":0,"npc.update":0,"campaign.save":0,
                                              "presentation.stage":0,"presentation.pause":0})
                    expected.update({"presentation.stage":2,"presentation.play":2,"presentation.resume":1,
                        "presentation.stop":2,"presentation.new":1,"presentation.discard":1}
                        if self.label=="full" else {"presentation.stage":1 if self.fixture else 0,
                        "presentation.play":1,"presentation.resume":0,"presentation.stop":1,
                        "presentation.new":0,"presentation.discard":0})
                    for method,count in expected.items():assert methods.count(method)==count,(self.label,method,methods.count(method),count)
                    store(self.label+"-wire-summary",dict(pairCount=len(pairs),counts={m:methods.count(m) for m in set(methods)},actions=self.actions))
                def fresh_readback(self,label,live,next_,paused):
                    opened,inspected,status,endpoint=common.rpc(host,env,[("campaign.open",dict(path=str(self.package),expectedRevision=0)),
                        ("campaign.inspect",{}),("presentation.status",{}),("presentation.live",{})])
                    assert opened["campaign"]==inspected["campaign"]==self.saved and not inspected["dirty"]
                    assert status["status"]=="stopped" and endpoint is None and status["checkpointPaused"]==paused
                    assert self.frame_description(status["live"])==live and self.frame_description(status["next"])==next_
                    store(label,dict(campaign=inspected,status=status,liveEndpoint=endpoint))
                    return status

            active=Journey("full",evidence/"full-fixture.campaign",True)
            held=active.prefix();active.full_tail(held);active.close()
            active.fresh_readback("full-final-readback","blank","blank",False)
            # Independent prefix uses exactly the genuine fixture and original
            # edit/save journey. Stop while paused retains its old Live and
            # green Next; a normal ordinary Open followed by Play restores it.
            active=Journey("paused-prefix",evidence/"restore-fixture.campaign",True)
            prefix_held=active.prefix("restore-prefix-")
            active.stop(HELD,NEXT);active.close()
            active.fresh_readback("paused-prefix-readback",HELD,NEXT,True)
            previous=active
            active=Journey("restored",previous.package,False)
            active.baseline=previous.baseline;active.saved=previous.saved
            active.ivo=previous.ivo;active.selection=previous.selection
            prior=active.click("open-campaign","Open")
            q,b,pairs=active.ack_after("campaign.open",prior)
            assert q["params"]["path"]==str(active.package)
            assert active.result(b)["campaign"]==active.saved
            active.observe(lambda r:active.clean(r) and active.name(r,"campaign-title")==CAMPAIGN
                and active.name(r,"presenter-status")=="Stopped • paused checkpoint","ordinary saved checkpoint opened")
            assert not window("Player preview")
            active.present("play","Play","presentation.play","paused",HELD,NEXT)
            active.attach_player();active.shot("restored-player",active.public(HELD),"Player preview")
            active.stop(HELD,NEXT);active.close()
            active.fresh_readback("restored-final-readback",HELD,NEXT,True)
            report["passed"]=True
        except Exception as error:
            report["passed"]=False;report["error"]=repr(error)
            try:
                if active:
                    if (rows:=active.rows()):store("fixture-failed-gm",rows)
                    if (wid:=window("Campaign Manager")):capture(wid,"fixture-failed-gm")
                    if (wid:=window("Player preview")):capture(wid,"fixture-failed-player")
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
            store("fixture-x11-report",report)
            assert report["candidateAfter"]==hashes
    print("PASS: actual development fixture lifecycle with acknowledged Save and ordinary paused checkpoint restoration")


if __name__=="__main__":
    main()
