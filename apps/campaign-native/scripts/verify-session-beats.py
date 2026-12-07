#!/usr/bin/env python3
"""Real Rune session beat editing and acknowledged-result recovery on synthetic packages only."""
import json,os,subprocess,sys,tempfile,copy,uuid
from pathlib import Path
from workspace_scroll_audit import audit_session_scrolls
app=Path(__file__).resolve().parent.parent
host=os.environ.get("CAMPAIGN_REAL_HOST",os.environ.get("CAMPAIGN_HOST",str(app.parent.parent/"target/debug/campaign")))
if os.environ.get("CAMPAIGN_BEAT_WIRE"):
    child=subprocess.Popen([host,"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
    try:
        with open(os.environ["CAMPAIGN_BEAT_WIRE"],"w",buffering=1) as log:
            for line in sys.stdin:
                req=json.loads(line); method=req["method"]
                log.write(json.dumps({"method":method,"phase":"sent","params":req["params"] if method in {"session.update","workspace.status","workspace.apply"} else None})+"\n")
                child.stdin.write(line);child.stdin.flush()
                response=child.stdout.readline()
                if not response:break
                reply=json.loads(response)
                if method=="session.update" and "result" in reply and os.environ.get("CAMPAIGN_BEAT_BAD_ACK"):
                    reply["result"]={"unsupportedSyntheticAck":True};response=json.dumps(reply)+"\n"
                sys.stdout.write(response);sys.stdout.flush()
                log.write(json.dumps({"method":method,"phase":"ack","ok":"result" in reply,**({"result":reply.get("result")} if method in {"workspace.status","workspace.apply"} else {})})+"\n")
    finally:
        child.stdin.close();child.wait()
    sys.exit()
recovery="--recovery" in sys.argv
binary=os.environ.get("CAMPAIGN_NATIVE_BIN",str(app/"target/debug/campaign-native"))
out=Path(sys.argv[1]).resolve() if len(sys.argv)>1 else Path(tempfile.mkdtemp())
out.mkdir(parents=True,exist_ok=True)
work=Path(tempfile.mkdtemp(prefix="session-beats-",dir=out))
package=work/"Synthetic story.campaign"
p=subprocess.Popen([host,'serve'],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
serial=rev=0
def call(method,**params):
 global serial,rev
 serial+=1
 p.stdin.write(json.dumps(dict(jsonrpc='2.0',id=serial,method=method,params=params))+'\n');p.stdin.flush()
 row=json.loads(p.stdout.readline());assert 'result' in row,row
 r=row['result']
 if isinstance(r,dict):rev=r.get('revision',rev)
 return r
def edit(method,**params):return call(method,expectedRevision=rev,**params)
def note(t):return [{'type':'p','children':[{'text':t}]}]
edit('campaign.new',name='Synthetic session beat editing')
npc=edit('npc.create',name='Lantern Scout')['npc']
npc['presentation']['playerDescription']='Public lantern scout.'
edit('npc.update',npcId=npc['id'],presentation=npc['presentation'])
loc=edit('location.create',name='Harbor')['location']
def session(title,beats):
 return edit('session.create',title=title,whereLeftOff=note('PRIVATE_TOP_LEVEL'),prep=note('Private prep'),happened=note('Private happened'),summary=note('Private summary'),beats=beats,links=[{'kind':'npc','targetId':npc['id'],'label':'PRIVATE_LINK'}])['session']
def beat(i,title,notes):return {'id':i,'title':title,'status':'planned','notes':notes}
a=session('Market day',[beat(' keep ','Retained beat',[{'type':'p','children':[{'text':'PRIVATE_RETAINED','italic':True,'futureMark':{'keep':True}}]},{'type':'customWidget','children':[{'text':'PRIVATE_OPAQUE'}],'future':{'keep':True}}]),beat(' remove ','Reviewed removal',note('PRIVATE_REMOVAL')),beat(' missing ','Historical gone',note('Historical text'))])
b=session('Other session',[beat(' remove ','Different owner',note('Other private'))])
place={'kind':'location','locationId':loc['id']}
edit('session.beat.setPlace',sessionId=a['id'],beatId=' keep ',place=place)
edit('session.visit.record',sessionId=a['id'],place=place,note='PRIVATE_VISIT')
threads=[]
for title,origin,archive in [('Active retained',' remove ',False),('Archived retained',' remove ',True),('Missing historical',' missing ',False)]:
 t=edit('thread.create',title=title)['thread']
 t['originRef']={'kind':'beat','sessionId':a['id'],'beatId':origin}
 t=edit('thread.update',thread=t)['thread'];threads.append(t)
 if archive: edit('record.archive',target={'kind':'thread','id':t['id']})
a=call('session.get',sessionId=a['id'])['session'];a['beats'].pop();a=edit('session.update',session=a)['session']
edit('campaign.save',path=str(package))
def presenter(method,**extra):
 status=call('presentation.status');return call(method,campaignId=status['campaignId'],expectedPresentationRevision=status['presentationRevision'],**extra)
presenter('presentation.stage',selection={'kind':'npc','npcId':npc['id']})
presenter('presentation.play');presenter('presentation.pause')
ws=call('workspace.status')
call('workspace.apply',campaignId=ws['campaignId'],expectedWorkspaceRevision=ws['workspaceRevision'],action={'kind':'open','destination':{'kind':'record','recordKind':'session','recordId':a['id']}})
baseline=call('campaign.inspect')['campaign']; held=call('presentation.status')
(out/'seed.json').write_text(json.dumps({'a':a,'b':b,'threads':threads,'campaign':baseline,'presenter':held},indent=2))
p.stdin.close();assert p.wait()==0
def read_status():
    requests=[("campaign.open",{"path":str(package),"expectedRevision":0}),("presentation.status",{}),("presentation.live",{})]
    rows=[json.loads(l)["result"] for l in subprocess.check_output([host,"run"],input="".join(json.dumps({"method":m,"params":p})+"\n" for m,p in requests),text=True).splitlines()]
    assert rows[1]["status"]=="stopped" and rows[1]["checkpointPaused"] is True and rows[2] is None
    return rows[1]
held=read_status()

e=[];t=.4
def tap(k,wait=.85):
 global t
 e.append(dict(t=round(t,2),type='tap',key=k,hold=.09,window='gm'));t+=wait
def typ(s,wait=.8):
 global t
 e.append(dict(t=round(t,2),type='type',text=s,every=0,window='gm'));t+=wait
def select_all():
 global t
 e.append(dict(t=round(t,2),type='key',name='a',cmd=True,window='gm'));t+=.28
def scroll(d):
 global t
 e.append(dict(t=round(t,2),type='scroll',key='pane-2-viewport',dy=d,dur=.6,window='gm'));t+=1.0
def replace(k,s):
 tap(k,.3);select_all();typ(s)
tap('browse-open',.5);e.append(dict(t=t,type='file-dialog',path=str(package),window='gm'));t+=.6;tap('open-campaign',2.0)
tap('session-edit',1.0);replace('session-title','Market day revised');replace('session-whereLeftOff-leaf-0-c0','PRIVATE_TOP_LEVEL revised')
tap('session-beats-row-0');scroll(-1000);replace('session-beats-title','Retained beat revised');replace('session-beats-notes-leaf-0-c0','PRIVATE_RETAINED revised');tap('session-beats-skipped')
tap('session-beats-add');replace('session-beats-title','New private beat');tap('session-beats-happened');tap('session-beats-notes-structure-toggle');tap('session-beats-notes-select-block-0');scroll(-1000);tap('session-beats-notes-insert-after-heading-0');replace('session-beats-notes-leaf-1-c0','PRIVATE_NEW_HEADING')
scroll(800);tap('session-beats-move-up');tap('session-beats-move-up');tap('session-beats-row-2');tap('session-beats-remove-review')
review=t-.2
tap('save-campaign');tap('workspace-threads');tap('draft-nav-cancel');tap('session-beats-remove-cancel');tap('session-beats-remove-review');tap('session-beats-remove-confirm')
removed=t-.2
scroll(1600);tap('session-apply',2.0)
if recovery:
 tap('refresh-host',2.5);retained=t-.2;tap('discard-record-recovery',1.5)
else:
 tap('story-history-undo',1.5);undone=t-.2;tap('story-history-redo',1.5);redone=t-.2
tap('save-campaign',2.0)

script=work/"events.json";script.write_text(json.dumps({"events":e}))
wire=out/"wire.jsonl"
env=dict(os.environ,CAMPAIGN_HOST=str(Path(__file__).resolve()),CAMPAIGN_REAL_HOST=host,CAMPAIGN_BEAT_WIRE=str(wire))
if recovery:env["CAMPAIGN_BEAT_BAD_ACK"]="1"
checkpoints=[review,removed,retained] if recovery else [review,removed,undone,redone]
args=[binary,"--realtime","--window","gm","--size","1600x2100","--scale","1","--fps","15","--script",str(script),"--at",str(t),"--tree-at",",".join(map(str,checkpoints)),"--tree",str(out/"final.json"),"--snap",str(out/"final.png")]
with (out/"gui.log").open("w") as log:subprocess.run(args,env=env,stdout=log,stderr=subprocess.STDOUT,check=True)
rows=[json.loads(l) for l in wire.read_text().splitlines()]
sent=[r for r in rows if r["phase"]=="sent"]
def count(m):return sum(r["method"]==m for r in sent)
assert count("session.update")==1 and count("campaign.save")==1
assert count("history.undo")==int(not recovery) and count("history.redo")==int(not recovery)
# Discovery allowlist rejects implicit publication, navigation, visibility or movement.
methods=[json.loads(l)["result"] for l in subprocess.check_output([host,"run"],input=json.dumps({"method":"system.describe","params":{}})+"\n",text=True).splitlines()][0]
scrolls=audit_session_scrolls(rows,baseline["id"],a["id"])
allowed=set(methods["queries"])|{"campaign.open","session.update","campaign.save","history.undo","history.redo","workspace.apply","recovery.autoCheckpoint"}
assert all(r["method"] in allowed for r in sent),sent
assert all(r["ok"] for r in rows if r["phase"]=="ack"),rows
params=next(r["params"] for r in sent if r["method"]=="session.update")
submitted=params["session"]
fresh=submitted["beats"][0]["id"];assert str(uuid.UUID(fresh,version=4))==fresh and fresh not in {" keep "," remove "," missing "}
expected=copy.deepcopy(a)
kept=copy.deepcopy(a["beats"][0]);kept["title"]="Retained beat revised";kept["status"]="skipped";kept["notes"][0]["children"][0]["text"]="PRIVATE_RETAINED revised"
expected["title"]="Market day revised";expected["whereLeftOff"][0]["children"][0]["text"]="PRIVATE_TOP_LEVEL revised"
expected["beats"]=[{"id":fresh,"title":"New private beat","status":"happened","place":None,"notes":note("")+[{"type":"h2","children":[{"text":"PRIVATE_NEW_HEADING"}]}]},kept]
assert submitted==expected,(submitted,expected)
requests=[("campaign.open",{"path":str(package),"expectedRevision":0}),("session.get",{"sessionId":a["id"]}),("campaign.inspect",{}),("presentation.status",{}),("presentation.live",{})]
readback=[json.loads(l)["result"] for l in subprocess.check_output([host,"run"],input="".join(json.dumps({"method":m,"params":p})+"\n" for m,p in requests),text=True).splitlines()]
(out/"readback.json").write_text(json.dumps(readback,indent=2))
_,accepted,after,presenter_state,live=readback
assert accepted["session"]==expected
whole=copy.deepcopy(baseline);whole["updatedAt"]=after["campaign"]["updatedAt"]
whole["sessions"]=[expected if s["id"]==a["id"] else s for s in whole["sessions"]]
assert whole==after["campaign"],(whole,after)
for key in ["campaignId","checkpointPaused","live","liveSelection","next","nextSelection"]:
 assert presenter_state[key]==held[key],(key,presenter_state,held)
assert presenter_state["status"]=="stopped" and live is None and "PRIVATE_" not in json.dumps(presenter_state)
def frame(i):return json.loads((out/f"final.{i}.json").read_text())
def texts(i):return {e.get("text") for e in frame(i)["elements"]}
assert "Retained thread origins: 2 · planned place: none" in texts(0) and "PRIVATE_REMOVAL" in texts(0)
if recovery:
 recovered=texts(2);assert any(t and "Retained ordered private beats" in t for t in recovered)
 assert any(t and fresh in t for t in recovered)
 assert "PRIVATE_NEW_HEADING" in recovered and "PRIVATE_RETAINED revised" in recovered
else:
 assert "1. Retained beat · planned ·  keep " in texts(2) and "2. Reviewed removal · planned ·  remove " in texts(2)
 assert f"1. New private beat · happened · {fresh}" in texts(3) and "2. Retained beat revised · skipped ·  keep " in texts(3)
print("PASS", "recovery" if recovery else "normal", f"{scrolls} exact position-only checkpoints", out)
