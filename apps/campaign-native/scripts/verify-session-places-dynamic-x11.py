#!/usr/bin/python3
"""Dynamic AT-SPI Session Places journey; synthetic fixture, no timed input script.

Usage: verify-session-places-dynamic-x11.py /path/campaign-native /evidence-dir
Uses a private X11/Vulkan setup and synthetic campaign only.
"""
import argparse, copy, hashlib, json, os, select, subprocess, sys, tempfile, time
from datetime import datetime
from pathlib import Path
from importlib.util import spec_from_file_location, module_from_spec

# Pass-through proxy logs exact request and response envelopes and forwards
# each JSON-RPC line once.
if os.environ.get('CAMPAIGN_PLACES_PROXY'):
    real=os.environ['CAMPAIGN_PLACES_REAL_HOST']; path=Path(os.environ['CAMPAIGN_PLACES_WIRE'])
    child=subprocess.Popen([real,'serve'],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
    try:
        with path.open('w',buffering=1) as log:
            for line in sys.stdin:
                req=json.loads(line); log.write(json.dumps({'phase':'sent','request':req},ensure_ascii=False)+'\n')
                child.stdin.write(line); child.stdin.flush(); response=child.stdout.readline()
                if not response: break
                ack=json.loads(response); assert ack.get('id')==req.get('id'),(req,ack)
                log.write(json.dumps({'phase':'ack','id':ack.get('id'),'method':req.get('method'),'ok':'result' in ack,'response':ack},ensure_ascii=False)+'\n')
                sys.stdout.write(response); sys.stdout.flush()
    finally:
        child.stdin.close(); child.wait(timeout=10)
    raise SystemExit(0)

from gi.repository import Gio, GLib

SCRIPTS = Path(os.environ.get('CAMPAIGN_NATIVE_SCRIPTS', Path(__file__).resolve().parent))
spec = spec_from_file_location('x11_common', SCRIPTS/'verify-optimized-candidate-x11.py')
common = module_from_spec(spec); spec.loader.exec_module(common)
mode_spec = spec_from_file_location('presenter_mode_proof', SCRIPTS/'presenter_mode_proof.py')
mode_helper = module_from_spec(mode_spec); mode_spec.loader.exec_module(mode_helper)
return_gm_after_play = mode_helper.return_gm_after_play
A,ACTION,COMPONENT,TEXT = common.A,common.ACTION,common.COMPONENT,common.TEXT
PROPERTIES,DBUS,REGISTRY = common.PROPERTIES,common.DBUS,common.REGISTRY
EDITABLE,ENABLED,FOCUSED = common.EDITABLE,common.ENABLED,common.FOCUSED
digest,connect,call,props = common.digest,common.connect,common.call,common.props
children,states,tree,wait = common.children,common.states,common.tree,common.wait

PRIVATE='PRIVATE_'
LITERAL='  PRIVATE_NEW_VISIT <img> literal  '
CORRECTED='  PRIVATE_NOTE_ONLY literal  '
PUBLIC='A patient scout.'
NAME='Lantern Scout'

def note(s): return [{'type':'p','children':[{'text':s}]}]
def loc(i): return {'kind':'location','locationId':i}
def pin(i): return {'kind':'pin','mapId':i,'pinId':'same pin'}

def seed(host, package):
    p=subprocess.Popen([str(host),'serve'],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
    rev=serial=0
    def req(method,fail=False,**params):
        nonlocal rev,serial
        serial+=1; p.stdin.write(json.dumps(dict(jsonrpc='2.0',id=serial,method=method,params=params))+'\n'); p.stdin.flush()
        assert select.select([p.stdout],[],[],30)[0],method
        row=json.loads(p.stdout.readline())
        if fail: assert 'error' in row,row; return row['error']
        assert row.get('id')==serial and 'result' in row,row
        result=row['result']
        if isinstance(result,dict): rev=result.get('revision',rev)
        return result
    def edit(method,**params): return req(method,expectedRevision=rev,**params)
    edit('campaign.new',name='Synthetic historical session places')
    npc=edit('npc.create',name=NAME)['npc']; npc['presentation']['playerDescription']=PUBLIC
    edit('npc.update',npcId=npc['id'],presentation=npc['presentation'])
    old=edit('location.create',name='Old quay')['location']; now=edit('location.create',name='Current quay')['location']
    archived=edit('location.create',name='Archived secret location')['location']
    image={'type':'img','url':'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAQAAAAECAYAAACp8Z5+AAAAFklEQVR4nGOQS9nyH4T/MzCAMQPpAgBxxCGZy1uojAAAAABJRU5ErkJggg=='}
    def make_map(name,location):
        return edit('map.create',name=name,kind='Dungeon',image=image,width=4,height=4,
          pins=[{'id':'same pin','label':'Dock marker','locationId':location['id'],'x':.5,'y':.5,'destinationMapId':None}],party={'x':.25,'y':.75})['map']
    a=make_map('Map A',old); b=make_map('Map B',old); c=make_map('Archived secret map',archived)
    s=edit('session.create',title='Market day',prep=note('PRIVATE_PREP_CANARY'),
      happened=[{'type':'p','children':[{'text':'PRIVATE_HISTORY','bold':True}]},{'type':'futureWidget','opaque':{'keep':True},'children':[{'text':'PRIVATE_OPAQUE'}]}],
      whereLeftOff=note('Prior events'),summary=note('Private GM recap'),
      beats=[{'id':'beat','title':'Meet the courier','status':'planned','notes':note('PRIVATE_BEAT_CANARY')}],
      links=[{'kind':'npc','targetId':npc['id'],'label':'PRIVATE_LINK'}])['session']; sid=s['id']
    edit('session.beat.setPlace',sessionId=sid,beatId='beat',place=pin(a['id']))
    first=edit('session.visit.record',sessionId=sid,place=pin(a['id']),note='PRIVATE_OLD_HISTORICAL')['session']['visits'][0]
    second=edit('session.visit.record',sessionId=sid,place=loc(now['id']),note='Temporary removable visit')['session']['visits'][1]
    a['pins'][0]['locationId']=now['id']; a=edit('map.update',map=a)['map']
    edit('record.archive',target={'kind':'location','id':archived['id']}); edit('record.archive',target={'kind':'map','id':c['id']})
    archived_session=edit('session.create',title='Archived session')['session']
    edit('record.archive',target={'kind':'session','id':archived_session['id']})
    before=req('campaign.inspect'); history=req('history.status')
    req('session.visit.record',fail=True,sessionId=archived_session['id'],place=loc(old['id']),expectedRevision=rev)
    req('session.visit.record',fail=True,sessionId=sid,place=loc(archived['id']),expectedRevision=rev)
    req('session.beat.setPlace',fail=True,sessionId=sid,beatId='beat',place=pin(c['id']),expectedRevision=rev)
    req('session.visit.record',fail=True,sessionId=sid,place=pin(a['id']),expectedRevision=rev-1)
    assert req('campaign.inspect')==before and req('history.status')==history
    s=req('session.get',sessionId=sid)['session']
    edit('campaign.save',path=str(package)); baseline=req('campaign.inspect')['campaign']
    ws=req('workspace.status')
    ws=req('workspace.apply',campaignId=ws['campaignId'],expectedWorkspaceRevision=ws['workspaceRevision'],action={'kind':'open','destination':{'kind':'record','recordKind':'npc','recordId':npc['id']}})
    ws=req('workspace.status')
    ws=req('workspace.apply',campaignId=ws['campaignId'],expectedWorkspaceRevision=ws['workspaceRevision'],action={'kind':'open','destination':{'kind':'record','recordKind':'session','recordId':sid}})
    tabs=ws['state']['working']['tree']['tabs']
    npc_tab=next(t['id'] for t in tabs if t['destination']=={'kind':'record','recordKind':'npc','recordId':npc['id']})
    session_tab=next(t['id'] for t in tabs if t['destination']=={'kind':'record','recordKind':'session','recordId':sid})
    p.stdin.close(); assert p.wait(timeout=10)==0
    session=s
    return locals()

def main():
    ap=argparse.ArgumentParser(description=__doc__); ap.add_argument('native',type=Path); ap.add_argument('evidence',type=Path); args=ap.parse_args()
    native=args.native.absolute(); host=native.with_name('campaign'); assert native.name=='campaign-native' and native.is_file() and host.is_file()
    assert not native.is_symlink() and not host.is_symlink() and os.access(native,os.X_OK) and os.access(host,os.X_OK)
    out=args.evidence.absolute(); out.mkdir(parents=True,exist_ok=False); package=out/'synthetic.campaign'; wire=out/'wire.jsonl'
    hashes={str(p):digest(p) for p in (native,host)}; env={k:v for k,v in os.environ.items() if not k.startswith('CAMPAIGN_')}
    for k in ('DISPLAY','WAYLAND_DISPLAY','WAYLAND_SOCKET','XAUTHORITY','AT_SPI_BUS_ADDRESS','DBUS_SESSION_BUS_ADDRESS','DBUS_STARTER_ADDRESS','DBUS_STARTER_BUS_TYPE','DESKTOP_STARTUP_ID','XDG_ACTIVATION_TOKEN'): env.pop(k,None)
    procs=[]; streams=[]; report={'candidate':hashes,'script':digest(Path(__file__)),'helper':digest(Path(common.__file__)),'launches':[],'scope':'private X11; synthetic campaign; pass-through host wire'}
    def log(n):
        f=(out/n).open('w'); streams.append(f); return f
    def launch(argv,**kw): p=subprocess.Popen(argv,env=env,**kw); procs.append(p); return p
    def run(*argv,check=True): return subprocess.run([str(x) for x in argv],env=env,text=True,capture_output=True,check=check,timeout=30).stdout.strip()
    def xdo(*argv): return run(os.environ.get('CAMPAIGN_XDOTOOL','xdotool'),*argv)
    def win(title):
        found=xdo('search','--onlyvisible','--name',f'^{title}$') if False else subprocess.run([os.environ.get('CAMPAIGN_XDOTOOL','xdotool'),'search','--onlyvisible','--name',f'^{title}$'],env=env,text=True,capture_output=True).stdout.splitlines()
        return found[0] if len(found)==1 else None
    def snap(wid,label): run('import','-window',wid,out/(label+'.png'))
    def first(p): assert select.select([p.stdout],[],[],15)[0]; return p.stdout.readline().strip()
    with tempfile.TemporaryDirectory(prefix='session-places-x11-') as td:
        private=Path(td)
        for n in ('runtime','cache','config','data','state','home','caller'): (private/n).mkdir(mode=0o700)
        env.update(XDG_RUNTIME_DIR=str(private/'runtime'),XDG_CACHE_HOME=str(private/'cache'),XDG_CONFIG_HOME=str(private/'config'),XDG_DATA_HOME=str(private/'data'),XDG_STATE_HOME=str(private/'state'),HOME=str(private/'home'),GSETTINGS_BACKEND='memory',NO_AT_BRIDGE='0')
        env.update(CAMPAIGN_HOST=str(Path(__file__).resolve()),CAMPAIGN_PLACES_PROXY='1',CAMPAIGN_PLACES_REAL_HOST=str(host),CAMPAIGN_PLACES_WIRE=str(wire))
        try:
            seeded=seed(host,package); npc,old,now,a,b,first_visit,second_visit,sid,baseline,npc_tab,session_tab=[seeded[k] for k in ('npc','old','now','a','b','first','second','sid','baseline','npc_tab','session_tab')]
            xv=launch([os.environ.get('CAMPAIGN_XVFB','Xvfb'),'-displayfd','1','-screen','0','3200x2300x24','-nolisten','tcp','-ac'],stdout=subprocess.PIPE,stderr=log('xvfb.log'),text=True); env['DISPLAY']=':'+first(xv)
            bus=launch(['dbus-daemon','--session','--nofork','--print-address=1'],stdout=subprocess.PIPE,stderr=log('dbus.log'),text=True); env['DBUS_SESSION_BUS_ADDRESS']=first(bus)
            session=connect(env['DBUS_SESSION_BUS_ADDRESS']); bref=('org.a11y.Bus','/org/a11y/bus')
            call(session,bref,PROPERTIES,'Set',GLib.Variant('(ssv)',('org.a11y.Status','IsEnabled',GLib.Variant('b',True))))
            env['AT_SPI_BUS_ADDRESS']=call(session,bref,'org.a11y.Bus','GetAddress')[0]; access=connect(env['AT_SPI_BUS_ADDRESS']); children(access,REGISTRY)
            launch([os.environ.get('CAMPAIGN_X11_WM','xfwm4'),'--compositor=off','--replace'],stdout=log('wm.log'),stderr=subprocess.STDOUT)
            wait(lambda:'# 0x' in run('xprop','-root','_NET_SUPPORTING_WM_CHECK',check=False),'window manager')
            argv=[str(native),str(package)]; p=launch(argv,cwd=private/'caller',stdout=log('native.log'),stderr=subprocess.STDOUT); assert os.path.samefile(f'/proc/{p.pid}/exe',native)
            report['launches'].append({'argv':argv,'pid':p.pid}); wid=wait(lambda:win('Campaign Manager'),'GM window'); xdo('windowsize',wid,1900,2100); xdo('windowmove',wid,10,10); xdo('windowactivate','--sync',wid)
            def registered():
                for ref in children(access,REGISTRY):
                    pid=call(access,('org.freedesktop.DBus','/org/freedesktop/DBus'),DBUS,'GetConnectionUnixProcessID',GLib.Variant('(s)',(ref[0],)))[0]
                    if pid==p.pid:return ref
            app=wait(registered,'native app registration'); gm=wait(lambda:next((c for c in children(access,app) if props(access,c).get('Name')=='Campaign Manager'),None),'GM accessibility root')
            def rows(full=False): return tree(access,gm,full)
            def ref(key):
                found=[r for r in rows() if r['id']==key]; assert len(found)<=1,(key,found); return tuple(found[0]['ref']) if found else None
            def txt(key):
                r=ref(key)
                return call(access,r,TEXT,'GetText',GLib.Variant('(ii)',(0,-1)))[0] if r and TEXT in call(access,r,A,'GetInterfaces')[0] else None
            def ready(key,need_enabled=True):
                r=ref(key)
                if not r or (need_enabled and ENABLED not in states(access,r)): return None
                if ACTION not in call(access,r,A,'GetInterfaces')[0]: return None
                names=[call(access,r,ACTION,'GetName',GLib.Variant('(i)',(i,)))[0] for i in range(props(access,r,ACTION)['NActions'])]
                return (r,names.index('click')) if names.count('click')==1 else None
            def click(key,pred=lambda:True):
                # Only read-only admission is retried; no click is replayed.
                def admitted():
                    if not pred(): return None
                    first=ready(key)
                    if first is None or ready(key)!=first or not pred(): return None
                    return first
                r,i=wait(admitted,key+' exact stable enabled click')
                assert call(access,r,ACTION,'DoAction',GLib.Variant('(i)',(i,)))[0]
                report.setdefault('actions',[]).append(dict(key=key,ref=list(r),actionIndex=i,singleDispatch=True))
            def value(key):
                r=ref(key); return props(access,r).get('Name') if r else None
            def focus(key):
                r=wait(lambda:(ref(key) if ref(key) and {EDITABLE,ENABLED}.issubset(states(access,ref(key))) and COMPONENT in call(access,ref(key),A,'GetInterfaces')[0] else None),key+' editable field')
                assert call(access,r,COMPONENT,'GrabFocus')[0]; wait(lambda:FOCUSED in states(access,ref(key)),key+' focus')
            def type_text(key,text,replace=False):
                focus(key)
                if replace: xdo('key','ctrl+a')
                xdo('type','--clearmodifiers','--delay','25',text)
                wait(lambda:txt(key)==text,key+' exact literal text')
            def wire_rows(): return [json.loads(x) for x in wire.read_text().splitlines() if x]
            def sent(): return [r['request'] for r in wire_rows() if r['phase']=='sent']
            def acks(): return [r for r in wire_rows() if r['phase']=='ack']
            def mutation(method,before):
                def done():
                    s=[x for x in sent() if x.get('method')==method]; acks_m=[x for x in acks() if x.get('method')==method]
                    return len(s)==before+1 and len(acks_m)==before+1 and acks_m[-1].get('id')==s[-1].get('id') and acks_m[-1].get('ok')
                wait(done,method+' exactly one acknowledged request')
            def complete_pairs():
                raw=wire.read_text()
                if not raw or not raw.endswith('\n'):return None
                trace=[json.loads(line) for line in raw.splitlines()]
                if len(trace)%2:return None
                pairs=list(zip(trace[::2],trace[1::2],strict=True))
                assert all(q['phase']=='sent' and a['phase']=='ack' and
                           q['request']['id']==a['id'] and q['request']['method']==a['method'] and a['ok']
                           for q,a in pairs)
                return [(q['request'],a['response']['result']) for q,a in pairs]
            def click_review(summary,note_text=None):
                wait(lambda:ref('session-places-review-panel') and (summary in json.dumps(rows(True))) and (note_text is None or txt('session-places-review-note')==note_text),'exact reviewed draft and summary')
                click('session-places-confirm',lambda:ref('session-places-review-panel') is not None)
            def expect_text(*values): wait(lambda:all(v in json.dumps(rows(True),ensure_ascii=False) for v in values),'accepted semantic UI state '+repr(values))

            # Open package first. The saved paused checkpoint is stopped on
            # reopen; select its NPC workspace tab, then stage/play/pause.
            click('open-campaign'); wait(lambda:ref(f't-tab-{npc_tab}') is not None,'campaign workspace with NPC tab')
            click(f't-tab-{npc_tab}'); wait(lambda:23 in states(access,ref(f't-tab-{npc_tab}')),'NPC workspace tab selected')
            click('stage-npc'); wait(lambda:ready('play') is not None,'staged synthetic public NPC')
            click('play'); player_wid=wait(lambda:win('Player preview'),'actual player window')
            player=wait(lambda:next((c for c in children(access,app) if props(access,c).get('Name')=='Player preview'),None),'player AT-SPI window')
            xdo('windowmove',player_wid,2000,30); xdo('windowactivate','--sync',wid); return_gm_after_play(access,gm)
            def player_capture(label):
                data=tree(access,player,True); assert all(EDITABLE not in row['states'] for row in data),data
                encoded=json.dumps(data,ensure_ascii=False); assert PRIVATE not in encoded and NAME in encoded and PUBLIC in encoded,encoded
                (out/(label+'-player-tree.json')).write_text(json.dumps(data,indent=2,ensure_ascii=False)+'\n')
                snap(player_wid,label); return out/(label+'.png')
            wait(lambda:PUBLIC in json.dumps(tree(access,player,True)) and NAME in json.dumps(tree(access,player,True)),'public player card')
            wait(lambda:value('presenter-status')=='Live' and ready('pause') is not None,'live synthetic public checkpoint')
            click('pause',lambda:value('presenter-status')=='Live')
            wait(lambda:ready('resume') is not None and ready('pause') is None,'paused synthetic public checkpoint')
            held_before=player_capture('held-before')
            click(f't-tab-{session_tab}'); wait(lambda:23 in states(access,ref(f't-tab-{session_tab}')) and ref('session-places-open') is not None,'Session workspace tab selected')
            click('session-places-open'); wait(lambda:ref('session-places-new-visit') is not None,'Session Places pane')
            # New visit: note and exact Map B / same-pin selection.
            click('session-places-new-visit'); wait(lambda:ref('session-places-note') is not None,'new visit form')
            type_text('session-places-note',LITERAL)
            choice_rows=[r for r in rows(True) if r['id'].startswith('session-places-choice-')]
            assert len(choice_rows)==4 and all('Archived secret' not in r['name'] for r in choice_rows),choice_rows
            assert any('Map A' in r['name'] and 'same pin' in r['name'] for r in choice_rows),choice_rows
            assert any('Map B' in r['name'] and 'same pin' in r['name'] for r in choice_rows),choice_rows
            selected='session-places-choice-3'
            wait(lambda:ref(selected) and ENABLED in states(access,ref(selected)) and 'Map B' in props(access,ref(selected)).get('Name','') and 'same pin' in props(access,ref(selected)).get('Name',''),'exact active Map B pin choice')
            click(selected)
            # A selected fill is not required if not exposed through AT-SPI: Review must become enabled and its review panel must name the exact target.
            wait(lambda:ready('session-places-review') is not None,'selected choice enabled Review')
            click('session-places-review')
            record_target=f'Record one historical visit at Map [{b["id"]}] / Pin [same pin]'
            wait(lambda:ref('session-places-review-panel') and txt('session-places-review-note')==LITERAL and record_target in json.dumps(rows(True)),'review exact new visit target')
            # Preserve the pending draft navigation guard and blocked Save.
            click('workspace-threads'); wait(lambda:ref('draft-navigation-confirmation') is not None,'pending draft navigation guard')
            authored_before=[r for r in sent() if r.get('method') in ('workspace.apply','session.visit.record','session.visit.update','session.beat.setPlace','campaign.save')]
            click('draft-nav-cancel')
            wait(lambda:not ref('draft-navigation-confirmation') and ref('session-places-review-panel') is not None
                 and txt('session-places-review-note')==LITERAL,'completed Cancel retains exact pending review')
            assert [r for r in sent() if r.get('method') in ('workspace.apply','session.visit.record','session.visit.update','session.beat.setPlace','campaign.save')]==authored_before,'cancel navigation sent author/workspace mutation'
            saves_before=len([r for r in sent() if r.get('method')=='campaign.save'])
            click('save-campaign')
            wait(lambda:ref('session-places-review-panel') is not None and value('status')==
                 'Confirm or cancel the session place draft explicitly before Save, Apply or switching.','blocked Save status and exact pending review')
            assert len([r for r in sent() if r.get('method')=='campaign.save'])==saves_before,'Save dispatched while review pending'
            old_record=len([x for x in sent() if x.get('method')=='session.visit.record']); click('session-places-confirm')
            mutation('session.visit.record',old_record); expect_text(LITERAL,'Map B','same pin')
            record_ack=next(x for x in acks() if x.get('method')=='session.visit.record')
            created=record_ack['response']['result']['session']['visits'][-1]
            pin_record={'mapId':b['id'],'pinId':'same pin'}
            assert created['id'] not in (first_visit['id'],second_visit['id']) and created['note']==LITERAL and created['locationId']==old['id'] and created['pin']==pin_record,created
            # Note-only historical correction; it must preserve place/source.
            click('session-places-visit-0-edit'); wait(lambda:ref('session-places-note') is not None,'edit historical visit form')
            type_text('session-places-note',CORRECTED,True); click('session-places-review')
            note_target=f'Edit visit [{first_visit["id"]}]: retain recorded place/provenance; update literal note'
            wait(lambda:ref('session-places-review-panel') and txt('session-places-review-note')==CORRECTED and note_target in json.dumps(rows(True)),'review exact note-only correction')
            # Confirm is authoritative; an AT-SPI DoAction accepted between a
            # tree walk and the start of an automatic checkpoint/heartbeat
            # may be intentionally ignored by the current busy/owner guard.
            # Qualify this exact pending note-only review after the previous
            # accepted record and readbacks, automatic recovery and a fresh
            # paused heartbeat have settled. Repeat read-only observations,
            # never repeat the input, and require the exact one sent request.
            def accepted_note_owner():
                pairs=complete_pairs()
                if pairs is None:return None
                records=[(q,r) for q,r in pairs if q['method']=='session.visit.record']
                assert len(records)==1 and not any(q['method']=='session.visit.update' for q,r in pairs)
                q,r=records[0]; rev=r['revision']; session=r['session']
                assert q['params']==dict(expectedRevision=rev-1,sessionId=sid,place=pin(b['id']),note=LITERAL)
                assert session['id']==sid and session['visits'][0]==first_visit and session['visits'][-1]==created
                reads={q2['method']:(q2,r2) for q2,r2 in pairs if q2['id']>q['id'] and q2['method'] in
                       ('campaign.inspect','session.get','session.places','record.lifecycle.get')}
                if len(reads)!=4:return None
                inspect=reads['campaign.inspect'][1]; loaded=reads['session.get'][1]; places=reads['session.places'][1]; life=reads['record.lifecycle.get'][1]
                assert inspect['revision']==loaded['revision']==places['revision']==life['revision']==rev
                assert inspect['path']==str(package) and inspect['dirty'] and loaded['session']==session
                assert places['sessionId']==sid and places['visits'][0]['visit']==first_visit and not places['visits'][0]['pin']['matchesRecordedLocation']
                assert life['record']['target']==dict(kind='session',id=sid) and life['record']['status']=='active'
                focus=[(t,u) for t,u in pairs if t['method']=='workspace.apply']
                t,u=focus[-1]; w=u['state']['working']; pane=w['tree']
                assert t['params']['action']==dict(kind='focus',tabId=session_tab) and pane['kind']=='pane' and pane['id']==w['focusedPane'] and pane['activeTab']==session_tab
                assert next(x['destination'] for x in pane['tabs'] if x['id']==session_tab)==dict(kind='record',recordKind='session',recordId=sid)
                cid=inspect['campaign']['id']; assert t['params']['campaignId']==u['campaignId']==cid
                paused=[result for req,result in pairs if req['method']=='presentation.pause']
                assert len(paused)==1 and paused[0]['campaignId']==cid and paused[0]['status']=='paused' and paused[0]['checkpointPaused']
                readback_ids={method:pair[0]['id'] for method,pair in reads.items()}
                recovery=[(t,u) for t,u in pairs if t['id']>max(readback_ids.values()) and t['method']=='recovery.autoCheckpoint' and t['params']['expectedRevision']==rev]
                if not recovery:return None
                t,u=recovery[-1]
                assert u['campaignId']==cid and u['capturedRevision']==rev and u['source']['packagePath']==str(package)
                return dict(revision=rev,campaignId=cid,recordId=q['id'],readbackIds=readback_ids,
                            recoveryId=t['id'],presentationRevision=paused[0]['presentationRevision'],
                            heartbeatFloor=pairs[-1][0]['id'])
            note_owner=wait(accepted_note_owner,'exact accepted note-only correction owner and recovery checkpoint')
            def idle_note_wire():
                pairs=complete_pairs()
                if pairs is None:return None
                assert not any(q['id']>max(note_owner['readbackIds'].values()) and q['method'] not in ('recovery.autoCheckpoint','presentation.heartbeat') for q,r in pairs)
                q,r=pairs[-1]
                if q['id']<=note_owner['heartbeatFloor'] or q['method']!='presentation.heartbeat':return None
                assert q['params']==dict(campaignId=note_owner['campaignId'],expectedPresentationRevision=note_owner['presentationRevision'])
                assert r['campaignId']==note_owner['campaignId'] and r['presentationRevision']==note_owner['presentationRevision'] and r['checkpointed']
                return (q['id'],r['elapsedMs'],pairs)
            def sample_note_confirm(beat):
                current=rows(True); tab_key=f't-tab-{session_tab}'
                keys=('session-places-panel','session-places-review-panel','session-places-review-note','session-places-confirm',
                      'session-places-visit-note-0','presenter-status','presenter-elapsed','active-path','dirty-indicator',tab_key)
                matches={k:[r for r in current if r['id']==k] for k in keys}
                if not all(len(v)==1 for v in matches.values()):return None
                found={k:v[0] for k,v in matches.items()}
                summaries=[r for r in current if r['name']==note_target]
                if len(summaries)!=1 or any(r['id'] in ('session-places-form','draft-navigation-confirmation') for r in current):return None
                found['summary']=summaries[0]
                if not (found[tab_key]['name']=='Market day' and 23 in found[tab_key]['states'] and
                        sum(r['id'].startswith('t-tab-') and 23 in r['states'] for r in current)==1 and
                        found['active-path']['name']==str(package) and found['dirty-indicator']['name']=='UNSAVED CHANGES' and
                        found['presenter-status']['name']=='Paused • Live held' and
                        found['presenter-elapsed']['name']==f'Checkpoint elapsed: {beat[1]//1000} s' and
                        found['session-places-visit-note-0'].get('text')==first_visit['note'] and
                        found['session-places-review-note'].get('text')==CORRECTED and
                        EDITABLE not in found['session-places-review-note']['states']):return None
                panel=tuple(found['session-places-review-panel']['ref']); confirm=found['session-places-confirm']; r=tuple(confirm['ref'])
                # Verify the review is mounted under this Session Places
                # panel and owns the exact summary, note and Confirm.
                if panel not in children(access,tuple(found['session-places-panel']['ref'])):return None
                descendants=set(); frontier=[panel]
                while frontier:
                    parent=frontier.pop()
                    direct=children(access,parent)
                    if any(c in descendants for c in direct) or len(descendants)+len(direct)>24:return None
                    descendants.update(direct); frontier.extend(direct)
                if not {r,tuple(found['summary']['ref']),tuple(found['session-places-review-note']['ref'])}.issubset(descendants):return None
                if (confirm['name']!='Confirm one edit' or not {ENABLED,24}.issubset(confirm['states']) or
                        ACTION not in confirm['interfaces'] or call(access,r,A,'GetRole')[0]!=43):return None
                actions=[call(access,r,ACTION,'GetName',GLib.Variant('(i)',(i,)))[0] for i in range(props(access,r,ACTION)['NActions'])]
                if actions.count('click')!=1:return None
                return found,(r,actions.index('click'))
            def qualified_note_confirm():
                beat=idle_note_wire()
                if beat is None:return None
                first=sample_note_confirm(beat); second=sample_note_confirm(beat) if first else None
                if second is None or first!=second or idle_note_wire()!=beat:return None
                return beat,first,second
            beat,first,second=wait(qualified_note_confirm,'two exact current note-only Confirm observations after fresh paused heartbeat')
            r,i=second[1]
            receipt=dict(owner=note_owner,heartbeatId=beat[0],elapsedMs=beat[1],first=first,second=second,
                         wireRows=2*len(beat[2]),dispatchAttempted=True,dispatchAcknowledged=False)
            try:
                assert call(access,r,ACTION,'DoAction',GLib.Variant('(i)',(i,)))[0]
                receipt['dispatchAcknowledged']=True
                report.setdefault('actions',[]).append(dict(key='session-places-confirm',ref=list(r),actionIndex=i,singleDispatch=True))
            finally:
                (out/'note-only-qualified-confirm.json').write_text(json.dumps(receipt,indent=2,ensure_ascii=False)+'\n')
            mutation('session.visit.update',0)
            admitted_pairs=wait(complete_pairs,'closed wire after exact note-only Confirm')
            assert admitted_pairs[:len(beat[2])]==beat[2]
            updates=[(q,r) for q,r in admitted_pairs if q['method']=='session.visit.update']
            assert len(updates)==1
            q,r=updates[0]; expected_visit=copy.deepcopy(first_visit); expected_visit['note']=CORRECTED
            assert q['params']==dict(expectedRevision=note_owner['revision'],sessionId=sid,visitId=first_visit['id'],note=CORRECTED)
            assert r['revision']==note_owner['revision']+1 and r['session']['id']==sid and r['session']['visits'][0]==expected_visit
            expect_text(CORRECTED,'Source unavailable or relinked; historical location retained.')
            # Correct the exact map source to Map A; accept only after UI shows it resolved to the recorded current location.
            # Admit the newly opened historical visit form before choosing
            # the corrected source; bind its single choice dispatch to that
            # exact owner and wait for the resulting reviewed value.
            visit_form_baseline=rows(True)
            assert not any(r.get('id')=='session-places-form' or
                           r.get('id','').startswith('session-places-choice-')
                           for r in visit_form_baseline),visit_form_baseline
            prior_visit_form_refs={tuple(r['ref']) for r in visit_form_baseline
                                   if r.get('id')=='session-places-form' or
                                   r.get('id','').startswith('session-places-choice-')}
            map_a_caption=(f'Map A / Dock marker → Current quay · Map [{a["id"]}] / Pin [same pin]')
            click('session-places-visit-0-edit')
            def new_visit_edit_form():
                current=rows(True)
                forms=[r for r in current if r.get('id')=='session-places-form']
                choices=[r for r in current if r.get('id')=='session-places-choice-2']
                reviews=[r for r in current if r.get('id')=='session-places-review']
                names=[r.get('name','') for r in current]
                if (len(forms)!=1 or len(choices)!=1 or len(reviews)!=1
                        or tuple(forms[0]['ref']) in prior_visit_form_refs
                        or tuple(choices[0]['ref']) in prior_visit_form_refs
                        or 'Edit historical visit' not in names
                        or 'Recorded place and exact source preserved (default).' not in names
                        or choices[0].get('name')!=map_a_caption
                        or ENABLED not in choices[0].get('states',[])
                        or ENABLED in reviews[0].get('states',[])):
                    return None
                return (tuple(forms[0]['ref']),tuple(choices[0]['ref']))
            visit_form_owner,visit_choice_ref=wait(new_visit_edit_form,'exact newly admitted historical visit form and Map A choice')
            def same_visit_edit_owner():
                admitted=new_visit_edit_form()
                return admitted is not None and admitted==(visit_form_owner,visit_choice_ref)
            click('session-places-choice-2',same_visit_edit_owner)
            map_a_draft=f'Draft: Map [{a["id"]}] / Pin [same pin]'
            def selected_map_a_visit():
                current=rows(True)
                forms=[r for r in current if r.get('id')=='session-places-form']
                choices=[r for r in current if r.get('id')=='session-places-choice-2']
                reviews=[r for r in current if r.get('id')=='session-places-review']
                names=[r.get('name','') for r in current]
                return (len(forms)==1 and tuple(forms[0]['ref'])==visit_form_owner
                        and len(choices)==1 and choices[0].get('name')==map_a_caption
                        and ENABLED in choices[0].get('states',[])
                        and len(reviews)==1 and ENABLED in reviews[0].get('states',[])
                        and map_a_draft in names)
            wait(selected_map_a_visit,'exact selected Map A visit draft and enabled Review')
            map_a_target=f'Edit visit [{first_visit["id"]}]: Map [{a["id"]}] / Pin [same pin]; retain note'
            click('session-places-review',selected_map_a_visit)
            wait(lambda:ref('session-places-review-panel') and map_a_target in json.dumps(rows(True)),'review exact Map A correction')
            n=len([x for x in sent() if x.get('method')=='session.visit.update']); click('session-places-confirm'); mutation('session.visit.update',n)
            expect_text('Source still resolves to recorded location.',CORRECTED)
            # Clear then set the planned beat, with separate one-shot reviewed actions.
            click('session-places-beat-0'); click('session-places-clear-beat')
            # Clear has one local action. Admit Review only after the exact
            # accepted Session owner, clear draft, auto-checkpoint and fresh
            # paused heartbeat have all settled; never replay Clear or Review.
            def accepted_clear_owner():
                pairs=complete_pairs()
                if pairs is None:return None
                corrections=[(q,r) for q,r in pairs if q['method']=='session.visit.update']
                assert len(corrections)==2
                q,r=corrections[-1]; rev=r['revision']
                assert q['params']==dict(expectedRevision=rev-1,sessionId=sid,visitId=first_visit['id'],place=pin(a['id']))
                assert r['session']['id']==sid and r['session']['beats'][0]['place']==pin(a['id'])
                reads={q2['method']:(q2,r2) for q2,r2 in pairs if q2['id']>q['id'] and q2['method'] in
                       ('campaign.inspect','session.get','session.places','record.lifecycle.get')}
                if len(reads)!=4:return None
                inspect=reads['campaign.inspect'][1]; session=reads['session.get'][1]; places=reads['session.places'][1]; life=reads['record.lifecycle.get'][1]
                assert inspect['revision']==session['revision']==places['revision']==life['revision']==rev
                assert inspect['path']==str(package) and inspect['dirty'] and session['session']==r['session']
                assert places['sessionId']==sid and len(places['planned'])==1 and places['planned'][0]['beatId']=='beat' and places['planned'][0]['place']['place']==pin(a['id'])
                assert life['record']['target']==dict(kind='session',id=sid) and life['record']['status']=='active'
                focus=[(t,u) for t,u in pairs if t['method']=='workspace.apply']
                t,u=focus[-1]; w=u['state']['working']; tree=w['tree']
                assert t['params']['action']==dict(kind='focus',tabId=session_tab) and tree['kind']=='pane' and tree['id']==w['focusedPane'] and tree['activeTab']==session_tab
                assert next(x['destination'] for x in tree['tabs'] if x['id']==session_tab)==dict(kind='record',recordKind='session',recordId=sid)
                cid=inspect['campaign']['id']
                assert t['params']['campaignId']==u['campaignId']==cid
                paused=[result for req,result in pairs if req['method']=='presentation.pause']
                assert len(paused)==1 and paused[0]['campaignId']==cid and paused[0]['status']=='paused' and paused[0]['checkpointPaused']
                return dict(revision=rev,campaignId=cid,focusId=t['id'],correctionId=q['id'],
                            readbackIds={method:pair[0]['id'] for method,pair in reads.items()},
                            presentationRevision=paused[0]['presentationRevision'])
            owner=wait(accepted_clear_owner,'exact accepted clear-Beat Session owner')
            def recovery_receipt():
                pairs=complete_pairs()
                if pairs is None:return None
                for q,r in pairs:
                    if q['id']<=max(owner['readbackIds'].values()) or q['method']!='recovery.autoCheckpoint':continue
                    if q['params']['expectedRevision']==owner['revision']:
                        assert r['campaignId']==owner['campaignId'] and r['capturedRevision']==owner['revision'] and r['source']['packagePath']==str(package)
                        return q['id']
                return None
            recovery=wait(recovery_receipt,'exact dirty clear-Beat accepted-owner automatic checkpoint')
            heartbeat_floor=max(recovery,max(q['id'] for q in sent()))
            allowed_background={'recovery.autoCheckpoint','presentation.heartbeat'}
            def idle_heartbeat():
                pairs=complete_pairs()
                if pairs is None:return None
                assert not any(q['id']>max(owner['readbackIds'].values()) and q['method'] not in allowed_background for q,r in pairs)
                q,r=pairs[-1]
                if q['id']<=heartbeat_floor or q['method']!='presentation.heartbeat':return None
                assert q['params']==dict(campaignId=owner['campaignId'],expectedPresentationRevision=owner['presentationRevision'])
                assert r['campaignId']==owner['campaignId'] and r['presentationRevision']==owner['presentationRevision'] and r['checkpointed']
                return (q['id'],r['elapsedMs'])
            tab_key=f't-tab-{session_tab}'
            keys=('session-places-panel','session-places-form','session-places-clear-beat','session-places-review',
                  'session-places-beat-row-0','presenter-status','presenter-elapsed','active-path','dirty-indicator',tab_key)
            def sample_clear(beat):
                current=rows(True)
                matches={k:[r for r in current if r['id']==k] for k in keys}
                if not all(len(v)==1 for v in matches.values()):return None
                found={k:v[0] for k,v in matches.items()}
                names=[r['name'] for r in current]
                if not ('Plan beat place' in names and 'Draft: clear planned place.' in names and
                        'Meet the courier · [beat] · planned' in names and
                        not any(r['id']=='session-places-review-panel' for r in current)):return None
                if not (found[tab_key]['name']=='Market day' and 23 in found[tab_key]['states'] and
                        sum(r['id'].startswith('t-tab-') and 23 in r['states'] for r in current)==1 and
                        found['active-path']['name']==str(package) and found['dirty-indicator']['name']=='UNSAVED CHANGES' and
                        found['presenter-status']['name']=='Paused • Live held' and
                        found['presenter-elapsed']['name']==f'Checkpoint elapsed: {beat[1]//1000} s'):return None
                for key,caption in (('session-places-clear-beat','Clear planned place'),('session-places-review','Review one edit')):
                    row=found[key]
                    if row['name']!=caption or ENABLED not in row['states'] or ACTION not in row['interfaces']:return None
                review_ref=tuple(found['session-places-review']['ref'])
                actions=[call(access,review_ref,ACTION,'GetName',GLib.Variant('(i)',(i,)))[0] for i in range(props(access,review_ref,ACTION)['NActions'])]
                if actions.count('click')!=1:return None
                return found,(review_ref,actions.index('click'))
            def qualified_review():
                beat=idle_heartbeat()
                if beat is None:return None
                first=sample_clear(beat); second=sample_clear(beat) if first else None
                if second is None or first!=second or idle_heartbeat()!=beat:return None
                return beat,first,second
            beat,first,second=wait(qualified_review,'two exact current clear-Beat Review observations after fresh paused heartbeat')
            r,i=second[1]
            assert ready('session-places-review')==(r,i) and idle_heartbeat()==beat
            receipt=dict(owner=owner,recoveryId=recovery,heartbeatId=beat[0],elapsedMs=beat[1],first=first,second=second)
            try:
                assert call(access,r,ACTION,'DoAction',GLib.Variant('(i)',(i,)))[0]
                report.setdefault('actions',[]).append(dict(key='session-places-review',ref=list(r),actionIndex=i,singleDispatch=True))
            finally:
                (out/'clear-beat-qualified-review.json').write_text(json.dumps(receipt,indent=2,ensure_ascii=False)+'\n')
            wait(lambda:ref('session-places-review-panel') and 'Clear planned place for beat [beat]' in json.dumps(rows(True)),'review clear beat')
            n=len([x for x in sent() if x.get('method')=='session.beat.setPlace']); click('session-places-confirm'); mutation('session.beat.setPlace',n); expect_text('No planned place')
            # Admit a fresh Beat form before its one-shot choice dispatch.
            # The cleared-form acceptance must be visible with no owner or
            # choices mounted; stale Rune callbacks from the prior form are
            # allowed to be rejected by the product guard.
            beat_baseline=rows(True)
            assert not any(r.get('id')=='session-places-form' or
                           r.get('id','').startswith('session-places-choice-')
                           for r in beat_baseline),beat_baseline
            prior_place_refs={tuple(r['ref']) for r in beat_baseline
                              if r.get('id')=='session-places-form' or
                              r.get('id','').startswith('session-places-choice-')}
            beat_choice_caption=(f'Map B / Dock marker → Old quay · Map [{b["id"]}] / Pin [same pin]')
            click('session-places-beat-0')
            def new_beat_form():
                current=rows(True)
                forms=[r for r in current if r.get('id')=='session-places-form']
                choices=[r for r in current if r.get('id')=='session-places-choice-3']
                reviews=[r for r in current if r.get('id')=='session-places-review']
                names=[r.get('name','') for r in current]
                if (len(forms)!=1 or len(choices)!=1 or len(reviews)!=1
                        or tuple(forms[0]['ref']) in prior_place_refs
                        or tuple(choices[0]['ref']) in prior_place_refs
                        or 'Plan beat place' not in names
                        or 'No explicit place chosen.' not in names
                        or choices[0].get('name')!=beat_choice_caption
                        or ENABLED not in choices[0].get('states',[])
                        or ENABLED in reviews[0].get('states',[])):
                    return None
                return (tuple(forms[0]['ref']),tuple(choices[0]['ref']))
            beat_owner,beat_choice_ref=wait(new_beat_form,'exact newly admitted empty beat form and Map B choice')
            def same_empty_beat_owner():
                admitted=new_beat_form()
                return admitted is not None and admitted[0]==beat_owner and admitted[1]==beat_choice_ref
            click('session-places-choice-3',same_empty_beat_owner)
            beat_draft=f'Draft: Map [{b["id"]}] / Pin [same pin]'
            def selected_beat_form():
                current=rows(True)
                forms=[r for r in current if r.get('id')=='session-places-form']
                choices=[r for r in current if r.get('id')=='session-places-choice-3']
                reviews=[r for r in current if r.get('id')=='session-places-review']
                names=[r.get('name','') for r in current]
                return (len(forms)==1 and tuple(forms[0]['ref'])==beat_owner
                        and len(choices)==1 and choices[0].get('name')==beat_choice_caption
                        and ENABLED in choices[0].get('states',[])
                        and len(reviews)==1 and ENABLED in reviews[0].get('states',[])
                        and beat_draft in names)
            wait(selected_beat_form,'exact selected Map B beat draft and enabled Review')
            click('session-places-review',selected_beat_form)
            wait(lambda:ref('session-places-review-panel') and
                 f'Map [{b["id"]}] / Pin [same pin] for beat [beat]' in json.dumps(rows(True)),
                 'review exact set beat')
            n=len([x for x in sent() if x.get('method')=='session.beat.setPlace']); click('session-places-confirm'); mutation('session.beat.setPlace',n); expect_text('Map B','same pin')
            # Recalculate row indices after the acknowledged reorder; never replay an action.
            expect_text(f'Historical visit ID [{created["id"]}]',f'Historical visit ID [{second_visit["id"]}]')
            click('session-places-visit-2-up'); wait(lambda:ref('session-places-review-panel') is not None and f'Move historical visit [{created["id"]}] to position 2' in json.dumps(rows(True)),'exact reorder review')
            click('session-places-confirm'); mutation('session.visit.reorder',0)
            expect_text(f'Historical visit ID [{created["id"]}]',f'Historical visit ID [{second_visit["id"]}]')
            click('session-places-visit-2-remove'); wait(lambda:ref('session-places-review-panel') is not None and f'Remove historical visit [{second_visit["id"]}]' in json.dumps(rows(True)),'exact remove review')
            click('session-places-confirm'); mutation('session.visit.remove',0)
            click('story-history-undo'); wait(lambda:len([x for x in sent() if x.get('method')=='history.undo'])==1 and len([x for x in acks() if x.get('method')=='history.undo'])==1,'undo ACK')
            click('story-history-redo'); wait(lambda:len([x for x in sent() if x.get('method')=='history.redo'])==1 and len([x for x in acks() if x.get('method')=='history.redo'])==1,'redo ACK')
            click('save-campaign'); wait(lambda:len([x for x in sent() if x.get('method')=='campaign.save'])==1 and len([x for x in acks() if x.get('method')=='campaign.save'])==1,'explicit campaign save ACK')
            assert common.same_pixels(held_before,player_capture('held-after-save')),'paused public frame changed during GM-only place edits'
            click('stop'); wait(lambda:win('Player preview') is None and ready('play') is not None,'stop presenter output')
            # Full closed request/ACK wire and exact mutation counts.
            wr=wire_rows(); sr=[x['request'] for x in wr if x['phase']=='sent']; ar=[x for x in wr if x['phase']=='ack']
            assert [x.get('id') for x in sr]==[x.get('id') for x in ar] and all(x.get('ok') for x in ar),(sr,ar)
            for method,count in [('session.visit.record',1),('session.visit.update',2),('session.beat.setPlace',2),('session.visit.reorder',1),('session.visit.remove',1),('history.undo',1),('history.redo',1),('campaign.save',1)]: assert sum(x.get('method')==method for x in sr)==count,(method,sr)
            for method in ('presentation.stage','presentation.play','presentation.pause','presentation.stop'): assert sum(x.get('method')==method for x in sr)==1,(method,sr)
            stage_req=next(x['params'] for x in sr if x.get('method')=='presentation.stage')
            assert stage_req.get('selection')=={'kind':'npc','npcId':npc['id']},stage_req
            expected_mutations=['session.visit.record','session.visit.update','session.visit.update','session.beat.setPlace','session.beat.setPlace','session.visit.reorder','session.visit.remove','history.undo','history.redo','campaign.save']
            assert [x.get('method') for x in sr if x.get('method') in set(expected_mutations)]==expected_mutations,sr
            assert not any(x.get('method') in ('session.update','session.capture') for x in sr),sr
            assert all('PRIVATE_' not in json.dumps(x,ensure_ascii=False) for x in sr if x.get('method','').startswith('presentation.'))
            rec_req=next(x for x in sr if x.get('method')=='session.visit.record')['params']
            assert rec_req['sessionId']==sid and rec_req['place']==pin(b['id']) and rec_req['note']==LITERAL,rec_req
            upd=[x['params'] for x in sr if x.get('method')=='session.visit.update']
            assert [x['visitId'] for x in upd]==[first_visit['id'],first_visit['id']] and upd[0]['note']==CORRECTED and upd[0].get('place') is None and upd[1]['place']==pin(a['id']) and 'note' not in upd[1],upd
            beats=[x['params'] for x in sr if x.get('method')=='session.beat.setPlace']
            assert [x['place'] for x in beats]==[None,pin(b['id'])] and all(x['sessionId']==sid and x['beatId']=='beat' for x in beats),beats
            reorder=next(x['params'] for x in sr if x.get('method')=='session.visit.reorder'); remove=next(x['params'] for x in sr if x.get('method')=='session.visit.remove')
            assert reorder['sessionId']==sid and reorder['visitId']==created['id'] and reorder['index']==1,reorder
            assert remove['sessionId']==sid and remove['visitId']==second_visit['id'],remove
            snap(wid,'final-session-places'); report['wireRows']=len(wr)
            # Close normally; independent package readback checks all data and privacy.
            xdo('windowactivate','--sync',wid); xdo('key','alt+F4'); assert p.wait(timeout=30)==0
            # Stop can complete subsequent read-only refreshes during close.
            # Freeze the exact closed original wire only after child teardown.
            final_original=wire_rows()
            final_s=[x['request'] for x in final_original if x['phase']=='sent']
            final_a=[x for x in final_original if x['phase']=='ack']
            assert len(final_original)==2*len(final_s) and [x.get('id') for x in final_s]==[x.get('id') for x in final_a]
            assert all(x.get('ok') for x in final_a)
            assert final_s[:len(sr)]==sr
            assert not any(x.get('method') in set(expected_mutations)|{'session.update','session.capture','workspace.apply'} for x in final_s[len(sr):])
            report['wireRows']=len(final_original)
            raw=''.join(json.dumps({'method':m,'params':params})+'\n' for m,params in [('campaign.open',{'path':str(package),'expectedRevision':0}),('campaign.inspect',{}),('session.get',{'sessionId':sid}),('session.places',{'sessionId':sid}),('presentation.status',{}),('presentation.live',{})])
            result=subprocess.run([str(host),'run'],input=raw,text=True,capture_output=True,check=True,timeout=60); replies=[json.loads(x) for x in result.stdout.splitlines()]; assert len(replies)==6 and all('result' in r for r in replies),replies
            opened,campaign,session_row,places,pstatus,live=[r['result'] for r in replies]; actual=session_row['session']
            expected=copy.deepcopy(seeded['session']); expected['visits'][0]['note']=CORRECTED; expected['visits'][0]['locationId']=now['id']
            newv=actual['visits'][1]; assert newv['id'] not in (first_visit['id'],second_visit['id'])
            assert newv=={'id':newv['id'],'locationId':old['id'],'pin':{'mapId':b['id'],'pinId':'same pin'},'note':LITERAL}
            expected['visits']=[expected['visits'][0],newv]; expected['beats'][0]['place']=pin(b['id']); assert actual==expected,(actual,expected)
            compare=copy.deepcopy(opened['campaign']); compare['sessions']=baseline['sessions']; compare['updatedAt']=baseline['updatedAt']; assert compare==baseline
            assert pstatus['status']=='stopped' and live is None and PRIVATE not in json.dumps(pstatus)
            assert pstatus['checkpointPaused'] is True and pstatus['live']['kind']=='npc'
            assert pstatus['live']['description']==PUBLIC and pstatus['live']['name']==NAME
            assert places['visits'][0]['pin']['matchesRecordedLocation'] is True and places['planned'][0]['place']['place']==pin(b['id'])
            report['readback']={'campaign':campaign,'session':actual,'places':places,'presentation':pstatus,'live':live}
            assert pstatus['status']=='stopped' and live is None
            # A second native launch proves the saved package presents the accepted Session data.
            wire=out/'reopen-wire.jsonl'
            env.update(CAMPAIGN_HOST=str(Path(__file__).resolve()),CAMPAIGN_PLACES_PROXY='1',
                       CAMPAIGN_PLACES_REAL_HOST=str(host),CAMPAIGN_PLACES_WIRE=str(wire))
            argv2=[str(native),str(package)]; p2=launch(argv2,cwd=private/'caller',stdout=log('reopen.log'),stderr=subprocess.STDOUT)
            assert os.path.samefile(f'/proc/{p2.pid}/exe',native)
            report['launches'].append({'argv':argv2,'pid':p2.pid})
            wid2=wait(lambda:win('Campaign Manager'),'reopened GM window'); xdo('windowsize',wid2,1900,2100); xdo('windowactivate','--sync',wid2)
            def app2():
                for candidate in children(access,REGISTRY):
                    pid=call(access,('org.freedesktop.DBus','/org/freedesktop/DBus'),DBUS,'GetConnectionUnixProcessID',GLib.Variant('(s)',(candidate[0],)))[0]
                    if pid==p2.pid:return candidate
            refapp=wait(app2,'reopened native app'); gm=wait(lambda:next((c for c in children(access,refapp) if props(access,c).get('Name')=='Campaign Manager'),None),'reopened GM tree')
            click('open-campaign'); wait(lambda:ref('session-places-open') is not None,'reopened session workspace')
            click('session-places-open'); expect_text(CORRECTED,LITERAL,'Source still resolves to recorded location.','Map B')
            assert win('Player preview') is None
            snap(wid2,'fresh-reopen-session-places')
            xdo('windowactivate','--sync',wid2); xdo('key','alt+F4'); assert p2.wait(timeout=30)==0
            reopened_wire=wire_rows()
            reopened_s=[x['request'] for x in reopened_wire if x['phase']=='sent']
            reopened_a=[x for x in reopened_wire if x['phase']=='ack']
            assert len(reopened_wire)==2*len(reopened_s) and [x.get('id') for x in reopened_s]==[x.get('id') for x in reopened_a]
            assert all(x.get('ok') for x in reopened_a)
            assert sum(x.get('method')=='campaign.open' for x in reopened_s)==1
            assert not any(x.get('method') in set(expected_mutations)|{'session.update','session.capture','workspace.apply','presentation.play','presentation.stage','presentation.pause','presentation.resume'} for x in reopened_s)
            report['reopenWireRows']=len(reopened_wire); report['passed']=True
        except Exception as exc:
            report.update(passed=False,error=repr(exc))
            try:
                if wid: snap(wid,'failed-gm')
                (out/'failed-tree.json').write_text(json.dumps(rows(True),indent=2,ensure_ascii=False))
            except Exception: pass
            raise
        finally:
            for proc in reversed(procs):
                if proc.poll() is None: proc.terminate()
            for proc in reversed(procs):
                try: proc.wait(timeout=8)
                except subprocess.TimeoutExpired: proc.kill(); proc.wait()
            for f in streams: f.close()
            report['candidateAfter']={str(x):digest(x) for x in (native,host)}
            report['images']={x.name:digest(x) for x in sorted(out.glob('*.png'))}
            (out/'report.json').write_text(json.dumps(report,indent=2,ensure_ascii=False)+'\n')
            assert report['candidateAfter']==hashes
    print('PASS: dynamic AT-SPI Session Places synthetic journey')

if __name__=='__main__': main()
