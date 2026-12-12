#!/usr/bin/python3
"""Actual native X11/AT-SPI nested recognized-column structure proof."""
import argparse
import copy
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

from gi.repository import Gio, GLib

APP = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(APP / 'scripts'))
COMMON_PATH = APP / 'scripts/verify-optimized-candidate-x11.py'
spec = importlib.util.spec_from_file_location('native_common', COMMON_PATH)
common = importlib.util.module_from_spec(spec)
spec.loader.exec_module(common)
A, ACTION, COMPONENT, TEXT = common.A, common.ACTION, common.COMPONENT, common.TEXT
PROPERTIES, DBUS, REGISTRY = common.PROPERTIES, common.DBUS, common.REGISTRY
EDITABLE, ENABLED, FOCUSED = common.EDITABLE, common.ENABLED, common.FOCUSED
connect, call, props, children = common.connect, common.call, common.props, common.children
states, tree, wait, rpc, digest = common.states, common.tree, common.wait, common.rpc, common.digest

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('stage', type=Path, help='explicit local optimized Linux stage directory')
parser.add_argument('evidence', type=Path, help='new evidence directory outside any campaign')
args = parser.parse_args()
STAGE = args.stage.resolve()
NATIVE = STAGE / 'campaign-native'
HOST = STAGE / 'campaign'
OUT = args.evidence.resolve()
assert NATIVE.is_file() and HOST.is_file() and not NATIVE.is_symlink() and not HOST.is_symlink()
assert not any(p.name.endswith('.campaign') or (p/'campaign.sqlite').exists() for p in (OUT,*OUT.parents))
manifest=json.loads((STAGE/'manifest.json').read_text())
assert manifest['releaseStatus']=='local-staging-only' and manifest['build']['profile']=='release'
assert manifest['build']['features']==[] and not manifest['build']['defaultFeatures']
assert {p.name:digest(p) for p in (NATIVE,HOST)}=={row['name']:row['sha256'] for row in manifest['files'] if row['name'] in {'campaign','campaign-native'}}
OUT.mkdir(parents=True, exist_ok=False)


def note(value):
    return [{"type":"p","children":[{"text":value}]}]


def seed(package, env):
    with subprocess.Popen([HOST,'serve'],env=env,stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True) as p:
        serial=rev=0
        def req(method,**params):
            nonlocal serial,rev
            serial+=1
            p.stdin.write(json.dumps({"jsonrpc":"2.0","id":serial,"method":method,"params":params})+'\n');p.stdin.flush()
            assert select.select([p.stdout],[],[],30)[0],method
            row=json.loads(p.stdout.readline());assert row.get('id')==serial and 'result' in row,row
            result=row['result']
            if isinstance(result,dict):rev=result.get('revision',rev)
            return result
        def edit(method,**params):return req(method,expectedRevision=rev,**params)
        cid=edit('campaign.new',name='Synthetic optimized nested columns')['campaign']['id']
        npc=edit('npc.create',name='Paper scribe')['npc']
        npc['presentation']['playerDescription']='A paper scribe.'
        npc['notes']=[*note('PRIVATE_NPC_ALPHA omega'),
            {"type":"customWidget","children":[{"text":"PRIVATE_OPAQUE"}],"future":{"keep":[1,None]}},
            {"type":"img","url":"data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAQAAAAECAYAAACp8Z5+AAAAFklEQVR4nGOQS9nyH4T/MzCAMQPpAgBxxCGZy1uojAAAAABJRU5ErkJggg==","width":"55%","caption":[{"text":"Keep private caption","italic":True}],"children":[{"text":""}],"future":{"keep":True}}]
        npc=edit('npc.update',npcId=npc['id'],presentation=npc['presentation'],notes=npc['notes'])['npc']
        session=edit('session.create',title='Private session',
            whereLeftOff=[*note('PRIVATE_SESSION_ALPHA'),*note('Remove this explicit safe block'),
                {"type":"customWidget","future":{"keep":True},"children":[{"text":"PRIVATE_SESSION_OPAQUE"}]}],
            prep=note('PRIVATE_PREP_KEEP'),happened=note('PRIVATE_HISTORY_KEEP'),summary=note('PRIVATE_SUMMARY_KEEP'),
            beats=[{"id":"beat","title":"Private beat","notes":note('PRIVATE_BEAT_KEEP'),"status":"planned"}],
            links=[{"kind":"npc","targetId":npc['id'],"label":"PRIVATE_LINK_KEEP"}])['session']
        thread=edit('thread.create',title='Private thread')['thread']
        thread['currentSituation']=[*note('PRIVATE_THREAD_ALPHA'),{"type":"customWidget","children":[{"text":"PRIVATE_THREAD_OPAQUE"}],"future":[1,None]}]
        thread['gmPossibilities']=note('PRIVATE_OTHER_KEEP')
        thread['people']=[{"targetId":npc['id'],"label":"PRIVATE_THREAD_LINK"}]
        thread=edit('thread.update',thread=thread)['thread']
        edit('campaign.save',path=str(package))
        baseline=req('campaign.inspect')['campaign']
        p.stdin.close();assert p.wait(timeout=10)==0
    return cid,npc,session,thread,baseline


def readback(package,ids,env):
    requests=[('campaign.open',dict(path=str(package),expectedRevision=0)),('campaign.inspect',{}),
        ('npc.get',dict(npcId=ids['npc'])),('session.get',dict(sessionId=ids['session'])),
        ('thread.get',dict(threadId=ids['thread'])),('presentation.status',{}),('presentation.live',{})]
    return rpc(HOST,env,requests)


def write_proxy(path):
    path.write_text('''#!/usr/bin/python3\nimport json,os,subprocess,sys\nhost=os.environ["NATIVE_REAL_HOST"];wire=os.environ["NATIVE_WIRE"]\nchild=subprocess.Popen([host,"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)\ntry:\n with open(wire,"w",buffering=1) as log:\n  for line in sys.stdin:\n   req=json.loads(line);log.write(json.dumps({"phase":"sent","method":req["method"],"params":req["params"]})+"\\n")\n   child.stdin.write(line);child.stdin.flush();response=child.stdout.readline()\n   if not response:break\n   row=json.loads(response);log.write(json.dumps({"phase":"ack","method":req["method"],"ok":"result" in row,"result":row.get("result"),"error":row.get("error")})+"\\n")\n   sys.stdout.write(response);sys.stdout.flush()\nfinally:\n child.stdin.close()\n try:child.wait(timeout=8)\n except subprocess.TimeoutExpired:child.kill();child.wait()\n''')
    path.chmod(0o700)


def main():
    package=OUT/'nested-columns.campaign'
    private=OUT/'private-runtime'
    private.mkdir(mode=0o700)
    env={k:v for k,v in os.environ.items() if not k.startswith('CAMPAIGN_')}
    for key in ('DISPLAY','WAYLAND_DISPLAY','WAYLAND_SOCKET','XAUTHORITY','AT_SPI_BUS_ADDRESS','DBUS_SESSION_BUS_ADDRESS','DBUS_STARTER_ADDRESS','DBUS_STARTER_BUS_TYPE','DESKTOP_STARTUP_ID','XDG_ACTIVATION_TOKEN'):
        env.pop(key,None)
    for key in ('runtime','cache','config','data','state','home','caller'):(private/key).mkdir(mode=0o700)
    env.update(XDG_RUNTIME_DIR=str(private/'runtime'),XDG_CACHE_HOME=str(private/'cache'),XDG_CONFIG_HOME=str(private/'config'),XDG_DATA_HOME=str(private/'data'),XDG_STATE_HOME=str(private/'state'),HOME=str(private/'home'),GSETTINGS_BACKEND='memory',NO_AT_BRIDGE='0')
    proxy=OUT/'host-proxy.py';wire=OUT/'wire.jsonl';write_proxy(proxy)
    env.update(CAMPAIGN_HOST=str(proxy),NATIVE_REAL_HOST=str(HOST),NATIVE_WIRE=str(wire))
    cid,npc,session,thread,baseline=seed(package,env)
    ids=dict(campaign=cid,npc=npc['id'],session=session['id'],thread=thread['id'])
    expected_session=copy.deepcopy(session)
    expected_session['whereLeftOff'].insert(1,{"type":"column_group","children":[
        {"type":"column","width":"50%","children":[*note(""),{"type":"column_group","children":[
            {"type":"column","width":"50%","children":note("PRIVATE_NESTED_COLUMN")},
            {"type":"column","width":"50%","children":note("")}]}]},
        {"type":"column","width":"50%","children":note("")}]})
    processes=[];logs=[];report={"passed":False,"candidate":{"native":digest(NATIVE),"host":digest(HOST)},"stageManifest":json.loads((STAGE/'manifest.json').read_text()),"verifierSha256":digest(Path(__file__).resolve()),"proxySha256":digest(proxy),"package":str(package),"ids":ids,"journey":"native X11/AT-SPI only; no --script or --realtime flags","privateX11":True}
    def log(name):
        f=(OUT/name).open('w');logs.append(f);return f
    def launch(argv,**kw):
        proc=subprocess.Popen(argv,env=env,**kw);processes.append(proc);return proc
    def firstline(proc):
        assert select.select([proc.stdout],[],[],15)[0],proc.args
        line=proc.stdout.readline().strip();assert line,proc.args;return line
    def run(*argv,required=True):
        return subprocess.run([str(x) for x in argv],env=env,text=True,capture_output=True,check=required,timeout=20).stdout.strip()
    def xdo(*argv,required=True):return run(os.environ.get('CAMPAIGN_XDOTOOL','xdotool'),*argv,required=required)
    def window(title):
        found=run(os.environ.get('CAMPAIGN_XDOTOOL','xdotool'),'search','--onlyvisible','--name',f'^{title}$',required=False).splitlines()
        return found[0] if found else None
    def capture(wid,name):run('import','-window',wid,OUT/(name+'.png'))
    def registry_app(access,pid):
        for ref in children(access,REGISTRY):
            owner=call(access,(DBUS,'/org/freedesktop/DBus'),DBUS,'GetConnectionUnixProcessID',GLib.Variant('(s)',(ref[0],)))[0]
            if owner==pid:return ref
    try:
        xvfb=launch([os.environ.get('CAMPAIGN_XVFB','Xvfb'),'-displayfd','1','-screen','0','2600x2200x24','-nolisten','tcp','-ac'],stdout=subprocess.PIPE,stderr=log('xvfb.log'),text=True)
        display=firstline(xvfb);env['DISPLAY']=':'+display
        bus=launch(['dbus-daemon','--session','--nofork','--print-address=1'],stdout=subprocess.PIPE,stderr=log('dbus.log'),text=True)
        env['DBUS_SESSION_BUS_ADDRESS']=firstline(bus);session_bus=connect(env['DBUS_SESSION_BUS_ADDRESS'])
        busref=('org.a11y.Bus','/org/a11y/bus')
        call(session_bus,busref,PROPERTIES,'Set',GLib.Variant('(ssv)',('org.a11y.Status','IsEnabled',GLib.Variant('b',True))))
        env['AT_SPI_BUS_ADDRESS']=call(session_bus,busref,'org.a11y.Bus','GetAddress')[0]
        access=connect(env['AT_SPI_BUS_ADDRESS']);children(access,REGISTRY)
        wm=launch([os.environ.get('CAMPAIGN_X11_WM','xfwm4'),'--compositor=off','--replace'],stdout=log('wm.log'),stderr=subprocess.STDOUT)
        wait(lambda:'# 0x' in run('xprop','-root','_NET_SUPPORTING_WM_CHECK',required=False),'private X11 window manager')
        argv=[str(NATIVE),str(package)]
        app=launch(argv,cwd=private/'caller',stdout=log('native.log'),stderr=subprocess.STDOUT)
        assert os.path.samefile(f'/proc/{app.pid}/exe',NATIVE)
        gm_wid=wait(lambda:window('Campaign Manager'),'GM window')
        xdo('windowsize',gm_wid,2200,2050);xdo('windowmove',gm_wid,10,10);xdo('windowactivate','--sync',gm_wid)
        appref=wait(lambda:registry_app(access,app.pid),'exact native AT-SPI registration')
        def native_window(title):
            found=[c for c in children(access,appref) if props(access,c).get('Name')==title]
            return found[0] if len(found)==1 else None
        gm=wait(lambda:native_window('Campaign Manager'),'GM accessibility tree')
        def rows():return tree(access,gm,True)
        def keyed(key):
            matches=[r for r in rows() if r['id']==key]
            assert len(matches)<=1,(key,matches)
            return matches[0] if matches else None
        def enabled(key):
            item=keyed(key);return bool(item and ENABLED in item['states'])
        def click(key,ready=None):
            def admitted():
                if ready and not ready():return None
                item=keyed(key)
                if not item or ENABLED not in item['states'] or ACTION not in item['interfaces']:return None
                ref=tuple(item['ref'])
                names=[call(access,ref,ACTION,'GetName',GLib.Variant('(i)',(i,)))[0] for i in range(props(access,ref,ACTION)['NActions'])]
                return (ref,names.index('click')) if 'click' in names else None
            ref,index=wait(admitted,key+' exact enabled click action')
            assert call(access,ref,ACTION,'DoAction',GLib.Variant('(i)',(index,)))[0],key
        def text_value(key):
            item=keyed(key)
            if not item:return None
            ref=tuple(item['ref'])
            if TEXT not in item['interfaces']:return item['name']
            return call(access,ref,TEXT,'GetText',GLib.Variant('(ii)',(0,-1)))[0]
        def focus_type(key,value):
            item=wait(lambda:i if (i:=keyed(key)) and {EDITABLE,ENABLED}.issubset(i['states']) and COMPONENT in i['interfaces'] else None,key+' exact editable field')
            ref=tuple(item['ref']);assert call(access,ref,COMPONENT,'GrabFocus')[0]
            wait(lambda:FOCUSED in states(access,tuple(keyed(key)['ref'])),key+' focused')
            item=keyed(key)
            assert item['name']=='Note text leaf',item
            if TEXT in item['interfaces']:
                assert text_value(key)==''
            xdo('type','--clearmodifiers','--delay','50',value)
            wait(lambda:(item:=keyed(key)) and TEXT in item['interfaces'] and FOCUSED in item['states'] and text_value(key)==value,key+' exact typed value')
        def exists(key):return keyed(key) is not None
        def save_wire():
            return [json.loads(line) for line in wire.read_text().splitlines() if line.endswith('}')]
        def rpc_count(method,phase='sent'):
            return sum(r['method']==method and r['phase']==phase for r in save_wire())
        # Initial open is observed through the actual named native control.
        wait(lambda:enabled('open-campaign'),'initial open campaign control')
        click('open-campaign')
        wait(lambda:enabled('workspace-sessions'),'sessions workspace control')
        click('workspace-sessions')
        wait(lambda:enabled('directory-2-story-0'),'synthetic session directory row')
        click('directory-2-story-0')
        wait(lambda:enabled('session-edit'),'session edit control')
        click('session-edit')
        prefix='session-whereLeftOff'
        wait(lambda:enabled(prefix+'-structure-toggle'),'where-left-off structure toggle')
        click(prefix+'-structure-toggle')
        wait(lambda:enabled(prefix+'-select-block-0'),'first canonical root block selector')
        click(prefix+'-select-block-0')
        wait(lambda:enabled(prefix+'-insert-after-columns-0'),'canonical two-column insert at root')
        click(prefix+'-insert-after-columns-0')
        wait(lambda:enabled(prefix+'-select-block-1-c0-c0'),'first new column paragraph selector')
        capture(gm_wid,'outer-columns-inserted')
        click(prefix+'-select-block-1-c0-c0')
        wait(lambda:enabled(prefix+'-insert-after-columns-1-c0-c0'),'recognized column nested insertion control')
        click(prefix+'-insert-after-columns-1-c0-c0')
        nested_selector=prefix+'-select-block-1-c0-c1'
        wait(lambda:enabled(nested_selector),'nested two-column group selected sibling')
        capture(gm_wid,'nested-columns-inserted')
        assert enabled(prefix+'-structure-undo')
        click(prefix+'-structure-undo')
        wait(lambda:enabled(prefix+'-structure-redo') and not exists(nested_selector),'Undo removes only the nested group')
        capture(gm_wid,'nested-columns-undone')
        click(prefix+'-structure-redo')
        wait(lambda:enabled(prefix+'-structure-undo') and enabled(nested_selector),'Redo restores exact nested group')
        capture(gm_wid,'nested-columns-redone')
        leaf=prefix+'-leaf-1-c0-c1-c0-c0-c0'
        focus_type(leaf,'PRIVATE_NESTED_COLUMN')
        capture(gm_wid,'nested-private-text')
        click('save-campaign')
        wait(lambda:rpc_count('session.update')==1 and rpc_count('session.update','ack')==1 and rpc_count('campaign.save')==1 and rpc_count('campaign.save','ack')==1,'one acknowledged session update and explicit save')
        assert rpc_count('session.update')==rpc_count('session.update','ack')==1
        assert rpc_count('campaign.save')==rpc_count('campaign.save','ack')==1
        forbidden={'presentation.stage','presentation.play','presentation.layers.apply','presentation.tabs.apply'}
        assert not any(r['phase']=='sent' and r['method'] in forbidden for r in save_wire())
        capture(gm_wid,'nested-columns-saved')
        # Close cleanly, then independently read the saved package.
        xdo('windowactivate','--sync',gm_wid);xdo('key','alt+F4')
        assert app.wait(timeout=30)==0,'normal native exit after explicit save'
        final=readback(package,ids,env)
        _,whole,npc_after,session_after,thread_after,status,live=final
        expected_campaign=copy.deepcopy(baseline)
        expected_campaign['sessions']=[expected_session if s['id']==ids['session'] else s for s in expected_campaign['sessions']]
        expected_campaign['updatedAt']=whole['campaign']['updatedAt']
        assert whole['campaign']==expected_campaign,(whole['campaign'],expected_campaign)
        assert npc_after['npc']==npc and thread_after['thread']==thread
        assert session_after['session']==expected_session,(session_after['session'],expected_session)
        assert status['status']=='stopped' and live is None,(status,live)
        wire_rows=[json.loads(line) for line in wire.read_text().splitlines()]
        assert len(wire_rows)%2==0
        for i in range(0,len(wire_rows),2):
            request,ack=wire_rows[i:i+2]
            assert request['phase']=='sent' and ack['phase']=='ack' and request['method']==ack['method'] and ack['ok'],(request,ack)
        exact=[(r['phase'],r['method'],r.get('ok')) for r in wire_rows if r['method'] in {'session.update','campaign.save'}]
        assert exact==[('sent','session.update',None),('ack','session.update',True),('sent','campaign.save',None),('ack','campaign.save',True)]
        sent=[r for r in wire_rows if r['phase']=='sent']
        methods=[r['method'] for r in sent]
        assert methods.count('session.update')==1 and methods.count('campaign.save')==1,methods
        updates=[r['params'] for r in sent if r['method']=='session.update']
        assert updates[0]['session']==expected_session,updates
        assert not any('PRIVATE_NESTED_COLUMN' in json.dumps(r.get('result') or r.get('params')) for r in wire_rows if r['method'].startswith('presentation.'))
        report.update(passed=True,finalSha256={'native':digest(NATIVE),'host':digest(HOST)},methods=methods,rawEquality=True,undoRedoExact=True,live=None)
    except Exception as e:
        report['error']=repr(e)
        for title,name in (('Campaign Manager','failed-gm'),):
            if wid:=window(title):
                try:capture(wid,name)
                except Exception:pass
        raise
    finally:
        for proc in reversed(processes):
            if proc.poll() is None:proc.terminate()
        for proc in reversed(processes):
            try:proc.wait(timeout=8)
            except subprocess.TimeoutExpired:proc.kill();proc.wait()
        for f in logs:f.close()
        report['finalSha256']={'native':digest(NATIVE),'host':digest(HOST)}
        assert report['finalSha256']==report['candidate']
        report['screenshots']={p.name:digest(p) for p in sorted(OUT.glob('*.png'))}
        report['wireSha256']=digest(wire) if wire.exists() else None
        (OUT/'report.json').write_text(json.dumps(report,ensure_ascii=False,indent=2)+'\n')

if __name__=='__main__':main()
