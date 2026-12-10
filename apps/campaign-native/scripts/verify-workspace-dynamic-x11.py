#!/usr/bin/env python3
"""Actual private-X11 full synthetic development workspace fixture acceptance.

Run once with an exact sibling development-fixture native + host pair. The
main journey, ordinary fresh reopen, and separate reorder journey must all
pass. No original package, ambient desktop, or fixed-clock semantic replay.
"""
import argparse, hashlib, json, os, select, subprocess, sys, tempfile, time
from pathlib import Path
from gi.repository import Gio, GLib

P=argparse.ArgumentParser()
P.add_argument('out_positional', nargs='?', type=Path)
P.add_argument('--native', type=Path)
P.add_argument('--host', type=Path)
P.add_argument('--source-root', type=Path)
P.add_argument('--out', type=Path)
P.add_argument('--expected-native-sha256')
P.add_argument('--expected-host-sha256')
A=P.parse_args()
SRC=(A.source_root or Path(__file__).resolve().parents[3]).resolve(strict=True)
NATIVE=(A.native or Path(os.environ.get('CAMPAIGN_NATIVE_BIN',SRC/'apps/campaign-native/target/debug/campaign-native'))).resolve(strict=True)
HOST=(A.host or Path(os.environ.get('CAMPAIGN_HOST',SRC/'target/debug/campaign'))).resolve(strict=True)
OUT=(A.out or A.out_positional).resolve()
assert not (A.out and A.out_positional)
assert NATIVE.parent==HOST.parent and NATIVE.is_file() and HOST.is_file()
assert os.access(NATIVE,os.X_OK) and os.access(HOST,os.X_OK)
# The registry pre-creates evidence; accept only an empty directory.
OUT.mkdir(parents=True,exist_ok=True)
assert not any(OUT.iterdir()),OUT

def sha(path):
    h=hashlib.sha256()
    with path.open('rb') as f:
        for block in iter(lambda:f.read(1024*1024),b''):h.update(block)
    return h.hexdigest()

hashes_before={'native':sha(NATIVE),'host':sha(HOST)}
if A.expected_native_sha256:assert hashes_before['native']==A.expected_native_sha256
if A.expected_host_sha256:assert hashes_before['host']==A.expected_host_sha256
(OUT/'binary-hashes-before.json').write_text(json.dumps(hashes_before,indent=2)+'\n')

MIRA,IVO='Mira of the Lantern','Ivo Reed'
MIRA_DESC='A patient cartographer with ink-stained hands and a brass compass.'
IVO_DESC='A cheerful ferryman who knows every bend of the river.'
PRIVATE=('PRIVATE_FIXTURE_MIRA','PRIVATE_FIXTURE_IVO','Draft must remain')
A11Y,ACTION='org.a11y.atspi.Accessible','org.a11y.atspi.Action'
PROPS,DBUS,DBUS_PATH='org.freedesktop.DBus.Properties','org.freedesktop.DBus','/org/freedesktop/DBus'
REGISTRY=('org.a11y.atspi.Registry','/org/a11y/atspi/accessible/root')
ACTIVE,ENABLED,FOCUSED,PRESSED,SELECTED=1,8,12,20,23
EDITABLE,BUTTON,LABEL,TEXT_ROLE=7,43,29,79
TEXT,EDITABLE_TEXT='org.a11y.atspi.Text','org.a11y.atspi.EditableText'

def connect(addr):
    return Gio.DBusConnection.new_for_address_sync(addr,
        Gio.DBusConnectionFlags.AUTHENTICATION_CLIENT | Gio.DBusConnectionFlags.MESSAGE_BUS_CONNECTION,
        None, None)
def rpc(c, ref, iface, method, args=None, timeout=3000):
    return c.call_sync(*ref, iface, method, args, None, Gio.DBusCallFlags.NONE, timeout, None).unpack()
def props(c, ref, iface=A11Y):
    return rpc(c, ref, PROPS, 'GetAll', GLib.Variant('(s)', (iface,)))[0]
def kids(c, ref): return [tuple(x) for x in rpc(c, ref, A11Y, 'GetChildren')[0]]
def states(c, ref):
    # Keep state membership deterministic and JSON serializable for snapshots.
    return sorted(32*i+j for i,w in enumerate(rpc(c,ref,A11Y,'GetState')[0]) for j in range(32) if w&(1<<j))
def node(c, ref):
    q=props(c,ref); interfaces=rpc(c,ref,A11Y,'GetInterfaces')[0]
    row=dict(ref=list(ref),id=q.get('AccessibleId',''),name=q.get('Name',''),description=q.get('Description',''),
             role=rpc(c,ref,A11Y,'GetRole')[0],states=states(c,ref),interfaces=interfaces)
    if ACTION in interfaces:
        n=props(c,ref,ACTION)['NActions']
        row['actions']=[rpc(c,ref,ACTION,'GetName',GLib.Variant('(i)',(i,)))[0] for i in range(n)]
    if 'org.a11y.atspi.Text' in interfaces:
        row['text']=rpc(c,ref,'org.a11y.atspi.Text','GetText',GLib.Variant('(ii)',(0,-1)))[0]
    return row
def walk(c, ref):
    out=[]; stack=[tuple(ref)]; seen=set()
    while stack:
        r=stack.pop()
        if r in seen: raise AssertionError('duplicate AT-SPI ref in tree')
        seen.add(r); q=node(c,r); out.append(q); stack.extend(reversed(kids(c,r)))
        assert len(seen)<3000
    return out
def one(rows,key):
    found=[r for r in rows if r['id']==key]
    assert len(found)==1,(key,found)
    return found[0]
def click(c, rows, key, expected_name=None):
    r=one(rows,key)
    if expected_name is not None: assert r['name']==expected_name,r
    assert r['role'] in (BUTTON,62) and ENABLED in r['states'] and 'click' in r.get('actions',[]),r
    i=r['actions'].index('click')
    assert rpc(c,tuple(r['ref']),ACTION,'DoAction',GLib.Variant('(i)',(i,)))[0],r
def transient_tree_error(error):
    message=str(error)
    return any(name in message for name in (
        'org.freedesktop.DBus.Error.UnknownObject','UnknownObject',
        'org.freedesktop.DBus.Error.UnknownInterface','UnknownInterface',
        'org.freedesktop.DBus.Error.NoReply','NoReply'))
def wait(fn, what, seconds=30):
    end=time.monotonic()+seconds
    while time.monotonic()<end:
        try:
            value=fn()
            if value: return value
        except GLib.Error as error:
            if not transient_tree_error(error):raise
        except (KeyError, IndexError, OSError): pass
        time.sleep(.1)
    raise AssertionError('timed out waiting for '+what)
def get_layout(status, name):
    st=status.get('state',status)
    layouts=st.get('layouts')
    assert isinstance(layouts,list),status
    found=[x for x in layouts if x.get('name')==name]
    assert len(found)==1,(name,layouts)
    return found[0]
def active_name(status):
    st=status.get('state',status); active=st.get('activeLayout')
    found=[x for x in st.get('layouts',[]) if x.get('id')==active]
    assert len(found)==1,(active,st)
    return found[0]['name']

# A separate, explicitly identified read-only baseline query on the actual
# fixture's existing host connection captures full raw data before the first
# user action. It is not forwarded to the UI and not counted as a native
# request. The proxy otherwise forwards every native request unchanged once.
PROXY_SOURCE=r'''#!/usr/bin/env python3
import json,os,subprocess,sys
p=subprocess.Popen([os.environ["REAL_HOST"],"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
fixture=os.environ.get("FIXTURE_BASELINE")
saved=False
captured=False
with open(os.environ["WIRE"],"w",buffering=1) as log:
    for line in sys.stdin:
        q=json.loads(line)
        log.write(json.dumps({"phase":"sent","id":q.get("id"),"method":q["method"],"params":q.get("params",{})})+"\n")
        p.stdin.write(line);p.stdin.flush()
        response=p.stdout.readline()
        if not response:break
        r=json.loads(response)
        assert r.get("id")==q.get("id"), (q,r)
        log.write(json.dumps({"phase":"ack","id":r.get("id"),"method":q["method"],"ok":"result" in r,"result":r.get("result"),"error":r.get("error")})+"\n")
        if q["method"]=="campaign.save" and "result" in r:saved=True
        if fixture and saved and not captured and q["method"]=="state.subscribe" and "result" in r:
            audit={"jsonrpc":"2.0","id":"workspace-fixture-read-only-baseline","method":"campaign.inspect","params":{}}
            p.stdin.write(json.dumps(audit)+"\n");p.stdin.flush()
            read=json.loads(p.stdout.readline())
            assert read.get("id")==audit["id"] and "result" in read
            with open(fixture,"x") as f:json.dump({"request":audit,"reply":read},f,indent=2)
            captured=True
        sys.stdout.write(response);sys.stdout.flush()
p.stdin.close();sys.exit(p.wait())
'''

def fresh_readback(package, directory):
    requests=[('campaign.open',{'path':str(package),'expectedRevision':0}),
              ('campaign.inspect',{}),('workspace.status',{}),
              ('presentation.status',{}),('presentation.live',{}),
              ('system.describe',{})]
    # 'serve' accepts explicit JSON-RPC ids (unlike CLI 'run').
    lines=''.join(json.dumps(dict(jsonrpc='2.0',id=100+i,method=m,params=p))+'\n'
                  for i,(m,p) in enumerate(requests))
    p=subprocess.run([str(HOST),'serve'],input=lines,text=True,capture_output=True,check=True,timeout=45)
    replies=[json.loads(line) for line in p.stdout.splitlines() if line.strip()]
    assert len(replies)==len(requests),p.stdout
    for i,(r,(method,_)) in enumerate(zip(replies,requests)):
        assert r.get('id')==100+i and 'result' in r,(method,r)
    (directory/'fresh-readback.json').write_text(json.dumps(dict(
        requests=[dict(id=100+i,method=m,params=p) for i,(m,p) in enumerate(requests)],
        replies=replies),indent=2,ensure_ascii=False)+'\n')
    return [r['result'] for r in replies]

def layout_tree(status):
    return status['state']['working']['tree']

def pane_ids(tree):
    return {tree['id']} if tree['kind']=='pane' else pane_ids(tree['first'])|pane_ids(tree['second'])

def pane(tree, ident):
    if tree['kind']=='pane':
        return tree if tree['id']==ident else None
    return pane(tree['first'],ident) or pane(tree['second'],ident)

def tab_in(status,pane_id,tab_id,record_id=None):
    owner=pane(layout_tree(status),pane_id)
    assert owner, (pane_id,status)
    tab=next(t for t in owner['tabs'] if t['id']==tab_id)
    if record_id is not None:
        assert tab['destination']==dict(kind='record',recordKind='npc',recordId=record_id),tab
    return tab

def focused(status,pane_id,tab_id):
    assert status['state']['working']['focusedPane']==pane_id,status
    assert pane(layout_tree(status),pane_id)['activeTab']==tab_id,status

class Journey:
    def __init__(self,directory,package,fixture):
        self.directory=directory;directory.mkdir()
        self.package=package
        self.fixture=fixture
        self.procs=[];self.logs=[];self.rejections=[];self.dispatches=[]
        self.wire_path=directory/'wire.jsonl'
        self.baseline_path=directory/'fixture-baseline.json'
        self.private=tempfile.TemporaryDirectory(prefix='private-x11-',dir=directory)
        root=Path(self.private.name)
        dirs={k:root/k for k in ('home','cache','config','data','state','runtime')}
        for d in dirs.values():d.mkdir(mode=0o700)
        self.env=dict(os.environ,HOME=str(dirs['home']),XDG_CACHE_HOME=str(dirs['cache']),
                      XDG_CONFIG_HOME=str(dirs['config']),XDG_DATA_HOME=str(dirs['data']),
                      XDG_STATE_HOME=str(dirs['state']),XDG_RUNTIME_DIR=str(dirs['runtime']),
                      GSETTINGS_BACKEND='memory',NO_AT_BRIDGE='0')
        for key in ('DISPLAY','WAYLAND_DISPLAY','WAYLAND_SOCKET','XAUTHORITY','AT_SPI_BUS_ADDRESS',
                    'DBUS_SESSION_BUS_ADDRESS','DBUS_STARTER_ADDRESS','DBUS_STARTER_BUS_TYPE',
                    'CAMPAIGN_DEVELOPMENT_FIXTURE_PATH','FIXTURE_BASELINE'):
            self.env.pop(key,None)
        if fixture:
            assert not package.exists(),package
            self.env.update(CAMPAIGN_DEVELOPMENT_FIXTURE_PATH=str(package),FIXTURE_BASELINE=str(self.baseline_path))
        else:
            assert package.is_dir(),package
        proxy=directory/'host-proxy.py';proxy.write_text(PROXY_SOURCE);proxy.chmod(0o700)
        self.env.update(REAL_HOST=str(HOST),WIRE=str(self.wire_path),
                        CAMPAIGN_HOST=str(proxy),CAMPAIGN_NATIVE_BIN=str(NATIVE))
    def run(self,*args,required=True):
        return subprocess.run([str(a) for a in args],env=self.env,text=True,capture_output=True,
                              check=required,timeout=20).stdout.strip()
    def xdo(self,*args,**kw):
        return self.run(os.environ.get('CAMPAIGN_XDOTOOL','xdotool'),*args,**kw)
    def launch(self,args,stdout=None,stderr=None):
        p=subprocess.Popen(args,env=self.env,stdout=stdout,stderr=stderr,text=True)
        self.procs.append(p);return p
    def startup(self,p):
        ready,_,_=select.select([p.stdout],[],[],12);assert ready
        value=p.stdout.readline().strip();assert value;return value
    def start(self):
        # Match original GM dimensions while keeping independent Player on a
        # separate, nonoverlapping area of the actual private X11 display.
        xf=self.launch([os.environ.get('CAMPAIGN_XVFB','Xvfb'),'-displayfd','1','-screen','0',
                        '2400x2100x24','-nolisten','tcp','-ac'],stdout=subprocess.PIPE,stderr=subprocess.DEVNULL)
        self.env['DISPLAY']=':'+self.startup(xf)
        bus=self.launch(['dbus-daemon','--session','--nofork','--print-address=1'],stdout=subprocess.PIPE,stderr=subprocess.DEVNULL)
        self.env['DBUS_SESSION_BUS_ADDRESS']=self.startup(bus)
        session=connect(self.env['DBUS_SESSION_BUS_ADDRESS'])
        busref=('org.a11y.Bus','/org/a11y/bus')
        rpc(session,busref,PROPS,'Set',GLib.Variant('(ssv)',('org.a11y.Status','IsEnabled',GLib.Variant('b',True))))
        self.env['AT_SPI_BUS_ADDRESS']=rpc(session,busref,'org.a11y.Bus','GetAddress')[0]
        self.access=connect(self.env['AT_SPI_BUS_ADDRESS']);kids(self.access,REGISTRY)
        self.launch([os.environ.get('CAMPAIGN_X11_WM','xfwm4'),'--compositor=off','--replace'],
                    stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
        wait(lambda:'# 0x' in self.run('xprop','-root','_NET_SUPPORTING_WM_CHECK',required=False),'private WM')
        f=(self.directory/'native.log').open('w');self.logs.append(f)
        # No launch path argument: the genuine feature-enabled native owns
        # the synthetic development fixture creation for fixture journeys.
        self.native=self.launch([str(NATIVE)],stdout=f,stderr=subprocess.STDOUT)
        assert os.path.samefile('/proc/'+str(self.native.pid)+'/exe',NATIVE)
        def sibling():
            children=self.run('ps','-o','pid=','--ppid',self.native.pid,required=False).split()
            for child in children:
                try:
                    cmd=Path('/proc/'+child+'/cmdline').read_bytes().split(b'\0')
                    if os.fsencode(str(self.directory/'host-proxy.py')) not in cmd:continue
                    for candidate in self.run('ps','-o','pid=','--ppid',child,required=False).split():
                        if os.path.samefile('/proc/'+candidate+'/exe',HOST):
                            exe_cmd=Path('/proc/'+candidate+'/cmdline').read_bytes().split(b'\0')
                            assert exe_cmd[:2]==[os.fsencode(str(HOST)),b'serve']
                            return dict(nativePid=self.native.pid,proxyPid=int(child),hostPid=int(candidate),
                                        native=str(NATIVE),host=str(HOST))
                except FileNotFoundError:continue
            return None
        lineage=wait(sibling,'actual exact sibling native→relay→host process lineage')
        (self.directory/'process-lineage.json').write_text(json.dumps(lineage,indent=2)+'\n')
        self.gm=wait(lambda:self.window('Campaign Manager'),'native GM window')
        self.xdo('windowsize',self.gm,1200,1800);self.xdo('windowmove',self.gm,10,10)
        self.activate_gm()
        if self.fixture:
            self.baseline=wait(self.read_baseline,'exact fixture startup and full raw baseline',60)
            assert self.package.is_dir()
            initial=self.workspace()
            focused(initial,2,3)
            ids=self.npc_ids(self.baseline)
            tab_in(initial,2,3,ids[MIRA]);assert active_name(initial)=='Default'
            # Fixture bootstrap adopts workspace and NPC but may not perform
            # lifecycle.get until the first ordinary worker-driven navigation.
            # Exact accepted focus and actual selected tab are the startup
            # evidence, not an editor that must fail closed without lifecycle.
            rows=self.assert_focused_tab(MIRA,2,3,ids[MIRA])
            assert one(rows,'campaign-title')['name']=='Lantern Crossing (synthetic)'
            assert one(rows,'active-path')['name']==str(self.package)
            assert one(rows,'presenter-status')['name']=='Stopped • saved checkpoint'
            assert PRESSED in one(rows,'shell-mode-gm')['states']
            dossier=[r for r in rows if r['id']=='selected-npc']
            if dossier:assert len(dossier)==1 and dossier[0]['name']==MIRA
            else:
                assert any(r['name']=='Record status unavailable; refresh before editing.' for r in rows)
                assert not any(r['id']=='npc-edit' for r in rows)
            self.snapshot('fixture-start')
            startup=self.pairs()
            methods=[q['method'] for q,r in startup]
            assert methods.count('campaign.new')==1 and methods.count('campaign.save')==1
            assert methods.count('npc.create')==2 and methods.count('npc.update')==2
            assert methods.count('workspace.apply')==1 and 'campaign.open' not in methods
            assert self.records('workspace.apply','sent')[0]['params']['action']==dict(kind='open',destination=dict(kind='record',recordKind='npc',recordId=ids[MIRA]),paneId=None)
            self.fixture_prefix=len(startup)
    def read_baseline(self):
        if not self.baseline_path.is_file():return None
        try:value=json.loads(self.baseline_path.read_text())
        except json.JSONDecodeError:return None
        assert value['request']=={'jsonrpc':'2.0','id':'workspace-fixture-read-only-baseline','method':'campaign.inspect','params':{}}
        assert value['reply']['id']==value['request']['id']
        data=value['reply']['result']
        assert data['path']==str(self.package) and not data['dirty']
        assert data.get('view','full')!='overview'
        raw=data['campaign'];assert raw['name']=='Lantern Crossing (synthetic)'
        assert self.npc_ids(raw)
        text=json.dumps(raw);assert all(x in text for x in PRIVATE[:2])
        return raw
    @staticmethod
    def npc_ids(raw):
        npcs=raw['npcs'];assert len(npcs)==2
        assert [n['name'] for n in npcs]==[MIRA,IVO]
        for n,desc in zip(npcs,(MIRA_DESC,IVO_DESC)):
            assert n['presentation']['playerDescription']==desc,n
        return {n['name']:n['id'] for n in npcs}
    def window(self,title):
        ids=self.xdo('search','--onlyvisible','--name','^'+title+'$',required=False).splitlines()
        assert len(ids)<=1,(title,ids)
        return ids[0] if ids else None
    def focused_window(self):
        return int(self.xdo('getwindowfocus'),0)
    def activate_gm(self):
        self.xdo('windowactivate','--sync',self.gm)
        wait(lambda:self.focused_window()==int(self.gm,0),'exact GM X focus')
    def rows(self,title='Campaign Manager'):
        # Reacquire a complete tree from the exact native PID each time. Never
        # substitute a partial tree or stale action refs for a remount.
        if self.native.poll() is not None:
            raise AssertionError(('native exited',self.native.returncode))
        apps=[]
        for ref in kids(self.access,REGISTRY):
            pid=rpc(self.access,(DBUS,DBUS_PATH),DBUS,'GetConnectionUnixProcessID',GLib.Variant('(s)',(ref[0],)))[0]
            if pid==self.native.pid:apps.append(ref)
        if len(apps)!=1:return None
        windows=[w for w in kids(self.access,apps[0]) if props(self.access,w).get('Name')==title]
        if len(windows)!=1:return None
        return walk(self.access,windows[0])
    def row(self,key,title='Campaign Manager'):
        rows=self.rows(title)
        if rows is None:return None
        matches=[r for r in rows if r['id']==key]
        assert len(matches)<=1,(key,matches)
        return matches[0] if matches else None
    def snapshot(self,name,title='Campaign Manager'):
        rows=wait(lambda:self.rows(title),'complete '+title+' snapshot '+name)
        filename=self.directory/(name+'.json')
        filename.write_text(json.dumps(rows,indent=2,ensure_ascii=False)+'\n')
        wid=wait(lambda:self.window(title),title+' X window')
        self.run('import','-window',wid,self.directory/(name+'.png'))
        assert (self.directory/(name+'.png')).read_bytes().startswith(b'\x89PNG\r\n\x1a\n')
        return rows
    def wire(self):
        if not self.wire_path.exists():return []
        try:return [json.loads(line) for line in self.wire_path.read_text().splitlines() if line.strip()]
        except json.JSONDecodeError:return None
    def pairs(self):
        wire=self.wire()
        if not wire or len(wire)%2:return None
        pairs=list(zip(wire[::2],wire[1::2],strict=True));seen=set()
        for q,r in pairs:
            assert q['phase']=='sent' and r['phase']=='ack' and q['id']==r['id'] and q['method']==r['method']
            assert q['id'] not in seen;seen.add(q['id'])
            assert r['ok']==(r['error'] is None),(q,r)
            assert r['ok'] or q['id'] in self.rejections,(q,r)
        return pairs
    def records(self,method,phase):
        rows=self.wire() or []
        return [r for r in rows if r['phase']==phase and r['method']==method]
    def count(self,method):
        return len(self.records(method,'sent'))
    def workspace(self):
        candidates=[r['result'] for r in (self.wire() or [])
                    if r['phase']=='ack' and r['method'] in ('workspace.apply','workspace.status') and r['ok']]
        assert candidates and 'state' in candidates[-1],candidates
        return candidates[-1]
    def admission(self,key,name=None,role=None,condition=None,geometry=False):
        self.activate_gm()
        previous=[None,0]
        def stable():
            try:
                first=self.pairs()
                if first is None:previous[:]=[None,0];return None
                rows=self.rows()
                if rows is None:previous[:]=[None,0];return None
                found=[r for r in rows if r['id']==key]
                assert len(found)<=1,(key,found)
                if not found:previous[:]=[None,0];return None
                row=found[0]
                if name is not None and row['name']!=name:previous[:]=[None,0];return None
                if ENABLED not in row['states']:previous[:]=[None,0];return None
                if role is not None and row['role'] not in role:previous[:]=[None,0];return None
                if condition is not None and not condition(rows):previous[:]=[None,0];return None
                if geometry:
                    box=rpc(self.access,tuple(row['ref']),'org.a11y.atspi.Component','GetExtents',GLib.Variant('(u)',(0,)))[0]
                    if not box[2] or not box[3]:previous[:]=[None,0];return None
                    row=dict(row,box=list(box))
                second=self.pairs()
                if second is None or second!=first or self.focused_window()!=int(self.gm,0):previous[:]=[None,0];return None
                signature=(tuple(row['ref']),row['name'],row['role'],tuple(row.get('actions',())),
                           tuple(row['states']),tuple(row.get('box',())),len(second))
                if previous[0]==signature:previous[1]+=1
                else:previous[:]=[signature,1]
                return row if previous[1]>=2 else None
            except GLib.Error as e:
                if not transient_tree_error(e):raise
                previous[:]=[None,0];return None
        return wait(stable,'two settled enabled observations '+key,45)
    def click(self,key,name=None,condition=None):
        row=self.admission(key,name,(37,) if key.startswith('t-tab-') else (BUTTON,62),condition)
        assert row.get('actions',[]).count('click')==1,row
        self.dispatches.append(dict(kind='click',key=key,row=row,beforeWire=len(self.wire())))
        (self.directory/'dispatches.json').write_text(json.dumps(self.dispatches,indent=2,ensure_ascii=False)+'\n')
        # Single dispatch. Never replay if the subsequent exact receipt fails.
        assert rpc(self.access,tuple(row['ref']),ACTION,'DoAction',GLib.Variant('(i)',(row['actions'].index('click'),)))[0],row
    def type_field(self,key,name,old,new):
        def admitted(rows):
            row=one(rows,key);interfaces=set(row['interfaces'])
            exact_text=row.get('text','')==old
            return EDITABLE in row['states'] and exact_text and (
                {TEXT,EDITABLE_TEXT}<=interfaces or old=='' and not ({TEXT,EDITABLE_TEXT}&interfaces))
        row=self.admission(key,name,(TEXT_ROLE,),admitted)
        assert rpc(self.access,tuple(row['ref']),'org.a11y.atspi.Component','GrabFocus')[0]
        def focus():
            rows=self.rows()
            if rows is None:return None
            r=one(rows,key)
            return r if admitted(rows) and FOCUSED in r['states'] and self.focused_window()==int(self.gm,0) else None
        wait(focus,'exact field focus '+key)
        self.xdo('key','--clearmodifiers','ctrl+a')
        self.xdo('type','--clearmodifiers','--delay',50,new)
        def typed():
            r=self.row(key)
            return r if r and r.get('text')==new and {TEXT,EDITABLE_TEXT}<=set(r['interfaces']) else None
        exact=wait(typed,'exact typed value '+key)
        self.dispatches.append(dict(kind='type',key=key,before=old,after=new,field=exact))
    def next_receipt(self,method,before,expected=None,rejected=False):
        # Read-only wire polling. A second semantic dispatch is never used to
        # overcome delayed acknowledgement or a missed control.
        sent=wait(lambda:r if len((r:=self.records(method,'sent')))>=before+1 else None,
                  method+' request')[-1]
        assert self.count(method)==before+1,(method,self.records(method,'sent'))
        if expected is not None:assert sent['params']['action']==expected,(expected,sent)
        ack=wait(lambda:next((r for r in self.records(method,'ack') if r['id']==sent['id']),None),method+' exact ACK')
        assert (not ack['ok'])==rejected,(sent,ack)
        if rejected:
            assert method=='workspace.apply' and 'unsaved changes' in json.dumps(ack['error']).lower(),ack
            self.rejections.append(sent['id'])
        else:assert ack['error'] is None
        return sent,ack
    def action(self,key,name,expected):
        before=self.count('workspace.apply');prior=self.workspace()
        self.click(key,name)
        sent,ack=self.next_receipt('workspace.apply',before,expected)
        assert sent['params']['campaignId']==prior['campaignId']
        assert sent['params']['expectedWorkspaceRevision']==prior['workspaceRevision']
        result=ack['result'];assert result['workspaceRevision']>=prior['workspaceRevision']
        return result
    def reopen_closed_tab(self,closed,mira_id,ivo_id):
        # The old v2 actual run admitted the button near an elapsed-only
        # checkpoint boundary: DoAction returned true but no Reopen request
        # reached the host. A closed wire alone is not proof the UI has
        # adopted it, or that enough time remains before the next checkpoint.
        # Qualify a new observed heartbeat, its exact adopted elapsed label,
        # current clean closed-tab scope, and a short bounded physical action
        # window. Never replay a semantic action that has been dispatched.
        focused(closed,2,3);tab_in(closed,2,3,mira_id)
        assert pane_ids(layout_tree(closed))=={2}
        assert [t['id'] for t in layout_tree(closed)['tabs']]==[3]
        recently=closed['state']['recentlyClosed']
        assert len(recently)==1 and recently[0]['tab']['id']==4
        assert recently[0]['tab']['destination']==dict(kind='record',recordKind='npc',recordId=ivo_id)
        self.activate_gm()
        prefix=wait(self.pairs,'closed exact wire before Reopen qualification')
        before=sum(q['method']=='workspace.apply' for q,r in prefix)
        floor={q['id'] for q,r in prefix if q['method']=='presentation.heartbeat'}
        evidence=dict(beforeWorkspaceRevision=closed['workspaceRevision'],heartbeatAttempts=[],dispatched=False)
        evidence_path=self.directory/'reopen-admission.json'
        def store():
            evidence_path.write_text(json.dumps(evidence,indent=2,ensure_ascii=False)+'\n')
        store()
        deadline=time.monotonic()+45
        qualified=None
        # A missed admission window has no semantic dispatch. Wait for the
        # next actual checkpoint, not another click. At most four periods.
        for attempt in range(4):
            def new_heartbeat():
                pairs=self.pairs()
                if not pairs:return None
                assert pairs[:len(prefix)]==prefix
                found=[(q,r) for q,r in pairs if q['method']=='presentation.heartbeat' and q['id'] not in floor]
                if not found:return None
                return found[-1]
            remaining=deadline-time.monotonic()
            if remaining<=0:break
            heartbeat,ack=wait(new_heartbeat,'fresh elapsed-only heartbeat before Reopen',min(12,remaining))
            observed_at=time.monotonic()
            floor.update(q['id'] for q in self.records('presentation.heartbeat','sent'))
            result=ack['result']
            assert ack['ok'] and result['campaignId']==closed['campaignId']==heartbeat['params']['campaignId']
            assert result['presentationRevision']==heartbeat['params']['expectedPresentationRevision']
            assert set(result)=={'campaignId','presentationRevision','checkpointed','elapsedMs'}
            expected_elapsed=f"Checkpoint elapsed: {result['elapsedMs']//1000} s"
            observation=dict(id=heartbeat['id'],ack=ack,expectedElapsed=expected_elapsed)
            evidence['heartbeatAttempts'].append(observation);store()
            # Native scheduler's 5-second next-attempt delay starts on
            # *adoption*, not send. An exact elapsed label is positive proof
            # of adoption. Use at most 2.5s since earliest observed ACK.
            limit=min(deadline,observed_at+2.5)
            while time.monotonic()<limit:
                try:
                    pairs=self.pairs()
                    if not pairs:
                        # A new in-flight operation means this is no longer
                        # the exact closed admission interval.
                        break
                    if any(q['method']=='presentation.heartbeat' and q['id']>heartbeat['id'] for q,r in pairs):
                        break
                    assert self.workspace()==closed
                    assert sum(q['method']=='workspace.apply' for q,r in pairs)==before
                    rows=self.rows()
                    if rows is None:continue
                    by_key={}
                    for row in rows:
                        if row['id']:
                            assert row['id'] not in by_key,row['id']
                            by_key[row['id']]=row
                    required={'workspace-reopen','presenter-elapsed','presenter-status','shell-mode-gm',
                              'dirty-indicator','draft-status','selected-npc','npc-edit','t-tab-3','pane-2-focus-state'}
                    if not required<=by_key.keys():continue
                    if any(k in by_key for k in ('t-tab-4','description-field','draft-navigation-confirmation','workspace-confirmation')):continue
                    r=by_key['workspace-reopen'];elapsed=by_key['presenter-elapsed']
                    if elapsed['name']!=expected_elapsed:continue
                    if (by_key['presenter-status']['name']!='Live'
                        or by_key['dirty-indicator']['name']!='NATIVE RUNE'
                        or by_key['draft-status']['name']!='Read-only NPC dossier'
                        or by_key['selected-npc']['name']!=MIRA
                        or by_key['pane-2-focus-state']['name']!='Focused pane'
                        or SELECTED not in by_key['t-tab-3']['states']
                        or PRESSED not in by_key['shell-mode-gm']['states']
                        or ENABLED not in by_key['npc-edit']['states']):continue
                    if r['name']!='Reopen closed tab' or r['role']!=BUTTON or ENABLED not in r['states'] or r.get('actions')!=['click']:continue
                    ref=tuple(r['ref'])
                    box=rpc(self.access,ref,'org.a11y.atspi.Component','GetExtents',GLib.Variant('(u)',(0,)))[0]
                    x,y,w,h=box
                    assert w>0 and h>0,box
                    window=dict(line.split('=',1) for line in self.xdo('getwindowgeometry','--shell',self.gm).splitlines() if '=' in line)
                    gx,gy,gw,gh=(int(window[k]) for k in ('X','Y','WIDTH','HEIGHT'))
                    assert gx<=x+w*.5<=gx+gw and gy<=y+h*.5<=gy+gh,(box,window)
                    if self.pairs()!=pairs or self.focused_window()!=int(self.gm,0) or time.monotonic()>=limit:continue
                    self.xdo('mousemove',round(x+w*.5),round(y+h*.5))
                    # Second live observation of the exact mounted control
                    # and elapsed witness, after real pointer positioning.
                    again=node(self.access,ref)
                    elapsed_again=node(self.access,tuple(elapsed['ref']))
                    box_again=rpc(self.access,ref,'org.a11y.atspi.Component','GetExtents',GLib.Variant('(u)',(0,)))[0]
                    if (again['id']!='workspace-reopen' or again['name']!=r['name'] or again['role']!=BUTTON
                        or ENABLED not in again['states'] or again.get('actions')!=['click']
                        or elapsed_again['name']!=expected_elapsed or box_again!=box
                        or self.pairs()!=pairs or self.focused_window()!=int(self.gm,0)
                        or time.monotonic()>=limit):continue
                    age=time.monotonic()-observed_at
                    observation.update(admitted=True,ageSeconds=age,box=list(box),row=again,elapsedRow=elapsed_again,
                                       wirePairs=len(pairs))
                    qualified=(again,pairs)
                    store()
                    break
                except GLib.Error as error:
                    if not transient_tree_error(error):raise
                time.sleep(.05)
            if qualified:break
            observation['admitted']=False
            store()
        assert qualified is not None,'no sufficiently fresh adopted heartbeat window; no Reopen dispatched'
        r,pairs=qualified
        # Exactly one actual physical click. The only pointer movement above
        # is nonsemantic and may be repeated before dispatch.
        assert self.pairs()==pairs and self.focused_window()==int(self.gm,0)
        assert time.monotonic()<limit,'Reopen admission expired before dispatch'
        evidence['dispatched']=True
        self.dispatches.append(dict(kind='physical-click',key='workspace-reopen',row=r,beforeWire=2*len(pairs)))
        store()
        (self.directory/'dispatches.json').write_text(json.dumps(self.dispatches,indent=2,ensure_ascii=False)+'\n')
        self.xdo('click',1)
        try:
            sent,ack=self.next_receipt('workspace.apply',before,dict(kind='reopen',disposition=None))
        except Exception:
            # Preserve the actual post-dispatch tree/status this v2 failure
            # lacked. Never click again even if the host request was absent.
            try:self.snapshot('reopen-failed')
            except Exception:pass
            evidence['failureWire']=self.wire()
            store()
            raise
        assert sent['params']['campaignId']==closed['campaignId']
        assert sent['params']['expectedWorkspaceRevision']==closed['workspaceRevision']
        assert ack['result']['workspaceRevision']==closed['workspaceRevision']+1
        evidence['request']=sent;evidence['ack']=ack;store()
        return ack['result']

    def focus_named_layout_background_tab(self,run,mira_id,ivo_id):
        # Save as replaces the clean layout identity and remounts the tab
        # strip. The previous DoAction was accepted locally immediately
        # before a heartbeat, but emitted no Focus RPC. Qualify a newly
        # adopted heartbeat and exact current background tab; dispatch once.
        assert active_name(run)=='Session Run' and run['state']['activeLayout']==9 and not run['layoutDirty']
        assert pane_ids(layout_tree(run))=={2,7} and layout_tree(run)['axis']=='vertical'
        focused(run,7,4);tab_in(run,2,3,mira_id);tab_in(run,7,4,ivo_id)
        assert get_layout(run,'Session Run')['saved']==run['state']['working']
        self.activate_gm()
        prefix=wait(self.pairs,'closed exact wire before named-layout Focus')
        before=sum(q['method']=='workspace.apply' for q,r in prefix)
        floor={q['id'] for q,r in prefix if q['method']=='presentation.heartbeat'}
        evidence=dict(beforeWorkspaceRevision=run['workspaceRevision'],heartbeatAttempts=[],dispatched=False)
        path=self.directory/'named-layout-focus-admission.json'
        def store():
            path.write_text(json.dumps(evidence,indent=2,ensure_ascii=False)+'\n')
        store()
        qualified=None;deadline=time.monotonic()+45
        for attempt in range(4):
            def current_heartbeat():
                pairs=self.pairs()
                if not pairs:return None
                assert pairs[:len(prefix)]==prefix
                q,r=pairs[-1]
                return (q,r) if q['method']=='presentation.heartbeat' and q['id'] not in floor else None
            remaining=deadline-time.monotonic()
            if remaining<=0:break
            heartbeat,ack=wait(current_heartbeat,'fresh elapsed-only heartbeat before named-layout Focus',min(12,remaining))
            observed_at=time.monotonic()
            floor.update(q['id'] for q in self.records('presentation.heartbeat','sent'))
            result=ack['result']
            assert ack['ok'] and result['campaignId']==run['campaignId']==heartbeat['params']['campaignId']
            assert result['presentationRevision']==heartbeat['params']['expectedPresentationRevision']
            assert set(result)=={'campaignId','presentationRevision','checkpointed','elapsedMs'} and result['checkpointed']
            expected_elapsed=f"Checkpoint elapsed: {result['elapsedMs']//1000} s"
            observation=dict(id=heartbeat['id'],ack=ack,expectedElapsed=expected_elapsed)
            evidence['heartbeatAttempts'].append(observation);store()
            limit=min(deadline,observed_at+2.5)
            while time.monotonic()<limit:
                try:
                    pairs=self.pairs()
                    if not pairs or pairs[-1][0]['id']!=heartbeat['id']:break
                    assert self.workspace()==run
                    assert sum(q['method']=='workspace.apply' for q,r in pairs)==before
                    rows=self.rows()
                    if rows is None:continue
                    required=('t-tab-3','t-tab-4','pane-2-tabs','pane-2-focus-state','pane-7-focus-state',
                              'presenter-elapsed','presenter-status','shell-mode-gm','dirty-indicator','draft-status',
                              'selected-npc','npc-edit','layout-9','layout-switcher-open','active-path')
                    if not set(required)<={r['id'] for r in rows}:continue
                    by_key={k:one(rows,k) for k in required}
                    if any(r['id'] in ('description-field','draft-navigation-confirmation','workspace-confirmation') for r in rows):continue
                    b=by_key['t-tab-3'];other=by_key['t-tab-4'];elapsed=by_key['presenter-elapsed'];strip=by_key['pane-2-tabs']
                    if (b['name']!=MIRA or b['role']!=37 or ENABLED not in b['states'] or SELECTED in b['states'] or b.get('actions')!=['click']
                        or other['name']!=IVO or SELECTED not in other['states']
                        or by_key['pane-2-focus-state']['name']!='Background pane' or by_key['pane-7-focus-state']['name']!='Focused pane'
                        or elapsed['name']!=expected_elapsed or by_key['presenter-status']['name']!='Live'
                        or PRESSED not in by_key['shell-mode-gm']['states'] or by_key['dirty-indicator']['name']!='NATIVE RUNE'
                        or by_key['draft-status']['name']!='Read-only NPC dossier' or by_key['selected-npc']['name']!=IVO
                        or ENABLED not in by_key['npc-edit']['states'] or by_key['layout-9']['name']!='Session Run'
                        or not by_key['layout-switcher-open']['name'].startswith('Session Run')
                        or by_key['active-path']['name']!=str(self.package)):continue
                    ref=tuple(b['ref']);stripref=tuple(strip['ref'])
                    def extents(r):
                        return rpc(self.access,r,'org.a11y.atspi.Component','GetExtents',GLib.Variant('(u)',(0,)))[0]
                    box=extents(ref);stripbox=extents(stripref)
                    x,y,w,h=box;sx,sy,sw,sh=stripbox
                    assert w>0 and h>0 and sw>0 and sh>0
                    window=dict(line.split('=',1) for line in self.xdo('getwindowgeometry','--shell',self.gm).splitlines() if '=' in line)
                    gx,gy,gw,gh=(int(window[k]) for k in ('X','Y','WIDTH','HEIGHT'))
                    if not (sx<=x and x+w<=sx+sw and sy<=y and y+h<=sy+sh
                            and gx<=x and x+w<=gx+gw and gy<=y and y+h<=gy+gh):continue
                    if self.pairs()!=pairs or self.focused_window()!=int(self.gm,0) or time.monotonic()>=limit:continue
                    self.xdo('mousemove',round(x+w*.5),round(y+h*.5))
                    # Re-read exact current tab, owner/focus witnesses and
                    # geometry after positioning, never re-use a remounted ref.
                    direct_keys=('t-tab-3','t-tab-4','pane-2-focus-state','pane-7-focus-state','presenter-elapsed','shell-mode-gm','selected-npc','npc-edit')
                    again={k:node(self.access,tuple(by_key[k]['ref'])) for k in direct_keys}
                    def identity(r):return (tuple(r['ref']),r['id'],r['name'],r['role'],tuple(r.get('actions',())))
                    if any(identity(by_key[k])!=identity(again[k]) for k in direct_keys):continue
                    if (ENABLED not in again['t-tab-3']['states'] or SELECTED in again['t-tab-3']['states']
                        or SELECTED not in again['t-tab-4']['states'] or PRESSED not in again['shell-mode-gm']['states']
                        or ENABLED not in again['npc-edit']['states'] or extents(ref)!=box or extents(stripref)!=stripbox
                        or self.pairs()!=pairs or self.focused_window()!=int(self.gm,0) or time.monotonic()>=limit):continue
                    observation.update(admitted=True,ageSeconds=time.monotonic()-observed_at,box=list(box),stripBox=list(stripbox),
                                       first=by_key,second=again,wirePairs=len(pairs))
                    qualified=(again['t-tab-3'],pairs)
                    store();break
                except GLib.Error as error:
                    if not transient_tree_error(error):raise
                time.sleep(.05)
            if qualified:break
            observation['admitted']=False;store()
        assert qualified is not None,'no sufficiently fresh adopted heartbeat interval; no Focus dispatched'
        r,pairs=qualified
        assert self.pairs()==pairs and self.focused_window()==int(self.gm,0)
        assert time.monotonic()<limit,'named-layout Focus admission expired before dispatch'
        evidence['dispatched']=True;store()
        self.dispatches.append(dict(kind='physical-click',key='t-tab-3',row=r,beforeWire=2*len(pairs)))
        (self.directory/'dispatches.json').write_text(json.dumps(self.dispatches,indent=2,ensure_ascii=False)+'\n')
        self.xdo('click',1)
        try:
            sent,ack=self.next_receipt('workspace.apply',before,dict(kind='focus',tabId=3))
        except Exception:
            try:self.snapshot('named-layout-focus-failed')
            except Exception:pass
            evidence['failureWire']=self.wire();store();raise
        assert sent['params']['campaignId']==run['campaignId'] and sent['params']['expectedWorkspaceRevision']==run['workspaceRevision']
        assert ack['result']['workspaceRevision']==run['workspaceRevision']+1
        evidence['request']=sent;evidence['ack']=ack;store()
        return ack['result']

    def presentation(self,key,name,method):
        before=self.count(method);self.click(key,name)
        sent,ack=self.next_receipt(method,before)
        assert sent['params']['campaignId']==self.workspace()['campaignId']
        return ack['result']
    def mode(self,expected,dispatch=True):
        if dispatch:self.click('shell-mode-'+expected,('GM workspace' if expected=='gm' else 'Presenter workspace'))
        opposite='presenter' if expected=='gm' else 'gm'
        def good():
            rows=self.rows()
            if rows is None:return None
            a=[r for r in rows if r['id']=='shell-mode-'+expected]
            b=[r for r in rows if r['id']=='shell-mode-'+opposite]
            return rows if len(a)==len(b)==1 and PRESSED in a[0]['states'] and PRESSED not in b[0]['states'] else None
        return wait(good,'exact '+expected+' mode')
    def assert_focused_tab(self,name,pane_id,tab_id,record_id):
        accepted=self.workspace()
        focused(accepted,pane_id,tab_id)
        tab_in(accepted,pane_id,tab_id,record_id)
        def good():
            rows=self.rows()
            if rows is None:return None
            tab=[r for r in rows if r['id']==f't-tab-{tab_id}']
            focus=[r for r in rows if r['id']==f'pane-{pane_id}-focus-state']
            panes=[r for r in rows if r['id']==f'workspace-pane-{pane_id}']
            if len(tab)!=1 or tab[0]['name']!=name or SELECTED not in tab[0]['states']:return None
            if len(focus)!=1 or focus[0]['name']!='Focused pane' or len(panes)!=1:return None
            return rows
        return wait(good,'exact selected tab and focused pane '+name)
    def assert_selected(self,name,pane_id=None):
        accepted=self.workspace()
        pane_id=pane_id if pane_id is not None else accepted['state']['working']['focusedPane']
        tab_id=pane(layout_tree(accepted),pane_id)['activeTab']
        ids=self.npc_ids(self.baseline)
        self.assert_focused_tab(name,pane_id,tab_id,ids[name])
        def good():
            rows=self.rows()
            if rows is None:return None
            selected=[r for r in rows if r['id']=='selected-npc']
            edit=[r for r in rows if r['id']=='npc-edit']
            tab=[r for r in rows if r['id']==f't-tab-{tab_id}']
            focus=[r for r in rows if r['id']==f'pane-{pane_id}-focus-state']
            if len(selected)!=1 or selected[0]['name']!=name:return None
            if len(tab)!=1 or SELECTED not in tab[0]['states'] or tab[0]['name']!=name:return None
            if len(focus)!=1 or focus[0]['name']!='Focused pane':return None
            if len(edit)!=1 or edit[0]['name']!='Edit NPC' or ENABLED not in edit[0]['states']:return None
            return rows
        return wait(good,'exact selected editable dossier '+name)
    def assert_panes(self,want):
        def good():
            rows=self.rows()
            if rows is None:return None
            got={r['id'] for r in rows if r['id'].startswith('workspace-pane-') and r['id'].split('-')[-1].isdigit()}
            return rows if got=={f'workspace-pane-{i}' for i in want} else None
        return wait(good,'exact visible panes '+str(want))
    def drag_contract(self):
        # Separate read-only capability query on the exact sibling before
        # any pointer gesture. Do not guess an unknown method is a query.
        request=dict(jsonrpc='2.0',id='workspace-drag-contract',method='system.describe',params={})
        child=subprocess.run([str(HOST),'serve'],input=json.dumps(request)+'\n',env=self.env,
                             capture_output=True,text=True,check=True,timeout=30)
        replies=[json.loads(line) for line in child.stdout.splitlines() if line.strip()]
        assert len(replies)==1
        reply=replies[0]
        assert reply['jsonrpc']=='2.0' and reply['id']==request['id'] and 'result' in reply and 'error' not in reply
        queries=set(reply['result']['queries']);mutations=set(reply['result']['mutations'])
        assert 'workspace.status' in queries and 'workspace.apply' in mutations
        assert 'presentation.heartbeat' in mutations and not queries&mutations
        (self.directory/'drag-contract.json').write_text(json.dumps(dict(request=request,reply=reply),indent=2)+'\n')
        return queries|{'presentation.heartbeat'}

    def drag(self,source,dx=None,target=None):
        assert (dx is None)!=(target is None)
        # The original physical horizontal resize is +60 px; the original
        # real tab drag moves Mira from first to last in same strip.
        src=self.admission(source,geometry=True)
        if target:
            dest=self.admission(target,geometry=True)
            src2=self.admission(source,geometry=True)
            assert src2['box']==src['box'] and src2['ref']==src['ref'],(src,src2)
        x,y,w,h=src['box'];start=(round(x+w*.45),round(y+h*.5))
        if dx is not None:end=(start[0]+dx,start[1])
        else:
            x,y,w,h=dest['box'];end=(round(x+w*.90),round(y+h*.5))
        allowed_during_hold=self.drag_contract()
        # Re-admit after the isolated contract query, then bind the exact
        # complete closed native wire prefix and accepted workspace.
        src_now=self.admission(source,geometry=True)
        assert src_now['box']==src['box'] and src_now['ref']==src['ref'],(src,src_now)
        prefix=wait(self.pairs,'exact closed native wire before held gesture')
        prefix_wire=[r for pair in prefix for r in pair]
        before=sum(q['method']=='workspace.apply' for q,r in prefix)
        prior=self.workspace()
        evidence=dict(kind='physical-drag',source=source,target=target,start=start,end=end,
                      sourceBox=src['box'],beforeWirePairs=len(prefix),
                      beforeWorkspaceRevision=prior['workspaceRevision'],checkpoints=[],released=False)
        self.dispatches.append(evidence)
        evidence_path=self.directory/'held-gesture.json'
        def save_evidence():
            evidence_path.write_text(json.dumps(evidence,indent=2,ensure_ascii=False)+'\n')
            (self.directory/'dispatches.json').write_text(json.dumps(self.dispatches,indent=2,ensure_ascii=False)+'\n')
        def assert_held_wire():
            wire=self.wire()
            if wire is None:return None
            assert wire[:len(prefix_wire)]==prefix_wire,'pre-gesture wire changed'
            tail=wire[len(prefix_wire):]
            evidence['observedBeforeReleaseWire']=tail
            save_evidence()
            unexpected=[r for r in tail if r['phase']=='sent' and r['method'] not in allowed_during_hold]
            assert not unexpected,('held pointer emitted an authoritative mutation',source,unexpected)
            assert not any(r['phase']=='ack' and not r['ok'] for r in tail),tail
            assert self.workspace()==prior,'accepted workspace changed while pointer held'
            return tail if tail else []
        def held_preview(fraction):
            # Real native accessibility bounds are a positive local visual
            # witness, rather than inferring preview from xdotool delivery.
            expected_move=round(dx*fraction)
            def moved():
                if assert_held_wire() is None:return None
                row=self.row(source)
                if not row:return None
                box=list(rpc(self.access,tuple(row['ref']),'org.a11y.atspi.Component','GetExtents',
                             GLib.Variant('(u)',(0,)))[0])
                if abs((box[0]-src['box'][0])-expected_move)>4:return None
                return dict(box=box,expectedDelta=expected_move)
            observed=wait(moved,'actual local divider movement while still held',15)
            evidence['checkpoints'].append(dict(kind='local-preview',fraction=fraction,**observed))
            save_evidence()
        save_evidence()
        self.xdo('mousemove',*start);self.xdo('mousedown',1)
        try:
            for f in (.2,.4,.6,.8,1.):
                self.xdo('mousemove',round(start[0]+(end[0]-start[0])*f),round(start[1]+(end[1]-start[1])*f))
                if dx is not None and f in (.2,1.):
                    held_preview(f)
                    # The first (12px) movement exposed the old product
                    # bug: debounce 0.15s emitted a resize before button-up.
                    # Deliberately stay quiet while still physically held
                    # for much longer, at both initial and final positions.
                    quiet_start=time.monotonic()
                    while time.monotonic()-quiet_start<.50:
                        assert_held_wire()
                        time.sleep(.05)
                    held_elapsed=time.monotonic()-quiet_start
                    assert held_elapsed>=.45
                    evidence['checkpoints'].append(dict(kind='quiet-held',fraction=f,elapsedSeconds=held_elapsed))
                    save_evidence()
                else:
                    time.sleep(.08)
                    assert_held_wire()
            # Require a fully successful closed prefix while still held.
            # The entire held window is independently classified by the
            # exact sibling's queries and optional elapsed-only heartbeat.
            def complete_hold():
                if assert_held_wire() is None:return None
                pairs=self.pairs()
                if not pairs:return None
                wire=[r for pair in pairs for r in pair]
                if wire!=self.wire():return None
                assert wire[:len(prefix_wire)]==prefix_wire
                assert all(q['method'] in allowed_during_hold and r['ok'] for q,r in pairs[len(prefix):])
                for q,r in pairs[len(prefix):]:
                    if q['method']=='presentation.heartbeat':
                        # Elapsed-only, no publication or revision transition.
                        params=q['params'];result=r['result']
                        assert params['campaignId']==prior['campaignId']==result['campaignId']
                        assert result['presentationRevision']==params['expectedPresentationRevision']
                        assert set(result)=={'campaignId','checkpointed','elapsedMs','presentationRevision'}
                assert self.workspace()==prior and self.count('workspace.apply')==before
                return wire
            held_wire=wait(complete_hold,'closed no-mutation wire while still physically held',15)
            evidence['beforeReleaseWire']=held_wire[len(prefix_wire):]
            evidence['beforeReleaseWirePairs']=len(held_wire)//2
            evidence['qualifiedRelease']=True
            save_evidence()
        finally:
            # Always relinquish our physical pointer even on a failure; label
            # that cleanup distinctly from the admitted semantic release.
            evidence['releaseKind']='qualified' if evidence.get('qualifiedRelease') else 'cleanup-after-failure'
            save_evidence()
            self.xdo('mouseup',1)
            evidence['released']=True
            save_evidence()
        sent,ack=self.next_receipt('workspace.apply',before)
        assert sent['params']['campaignId']==prior['campaignId']
        assert sent['params']['expectedWorkspaceRevision']==prior['workspaceRevision']
        assert ack['result']['workspaceRevision']==prior['workspaceRevision']+1
        if dx is not None:
            assert sent['params']['action']['kind']=='resize'
            assert sent['params']['action']['splitId']==int(source.rsplit('-',1)[1])
        evidence['releaseRequest']=sent
        evidence['releaseAck']=ack
        save_evidence()
        return sent,ack
    def stop_close(self):
        self.presentation('stop','Stop','presentation.stop')
        wait(lambda:not self.window('Player preview'),'Player closes on Stop')
        self.close_campaign()
    def close_campaign(self):
        before=self.count('campaign.close');self.click('close-campaign','Close campaign')
        self.next_receipt('campaign.close',before)
        wait(lambda:r if (r:=self.row('open-campaign')) and ENABLED in r['states'] else None,'campaign closed')
        assert self.pairs()
    def audit_wire(self,allowed):
        pairs=wait(self.pairs,'closed exact request/ack wire')
        assert [q['id'] for q,r in pairs if not r['ok']]==self.rejections
        for q,r in pairs:
            assert q['method'] in allowed or q['method'] not in self.mutations,q
        (self.directory/'dispatches.json').write_text(json.dumps(self.dispatches,indent=2,ensure_ascii=False)+'\n')
        return pairs
    def cleanup(self):
        for p in reversed(self.procs):
            if p.poll() is None:p.terminate()
        for p in reversed(self.procs):
            if p.poll() is None:
                try:p.wait(timeout=5)
                except subprocess.TimeoutExpired:p.kill();p.wait(timeout=5)
        for f in self.logs:f.close()
        self.private.cleanup()

def click_no_workspace(g,key,name):
    before=g.count('workspace.apply')
    g.click(key,name)
    return before

def hold_tree_normalized(g,rows):
    assert rows[0]['name']=='Player preview' and rows[0]['role']==23,rows[0]
    ref=rows[0]['ref']
    pid=rpc(g.access,(DBUS,DBUS_PATH),DBUS,'GetConnectionUnixProcessID',GLib.Variant('(s)',(ref[0],)))[0]
    assert pid==g.native.pid
    copy=json.loads(json.dumps(rows));copy[0]['states']=[x for x in copy[0]['states'] if x not in (ACTIVE,FOCUSED)]
    return copy

def assert_ivo_public(rows,ids):
    assert one(rows,'public-name')['name']==IVO
    assert one(rows,'public-description')['name']==IVO_DESC
    assert not any(s in json.dumps(rows,ensure_ascii=False) for s in PRIVATE+tuple(ids.values()))

def horizontal_prefix(g):
    g.start();ids=g.npc_ids(g.baseline)
    initial=g.workspace();assert not g.window('Player preview')
    opened=g.action('npc-1',IVO,dict(kind='open',destination=dict(kind='record',recordKind='npc',recordId=ids[IVO]),paneId=None))
    focused(opened,2,4);tab_in(opened,2,4,ids[IVO]);g.assert_selected(IVO,2)
    stage=g.presentation('stage-npc','Stage saved NPC','presentation.stage')
    assert g.records('presentation.stage','sent')[-1]['params']['selection']==dict(kind='npc',npcId=ids[IVO])
    g.presentation('play','Play','presentation.play')
    pw=wait(lambda:g.window('Player preview'),'real independent Player window')
    g.xdo('windowmove',pw,1290,30)
    player_before=g.snapshot('player-held-before','Player preview');assert_ivo_public(player_before,ids)
    assert int(g.run('identify','-format','%k',g.directory/'player-held-before.png'))>16
    g.mode('presenter',dispatch=False);g.mode('gm')
    assert one(g.assert_selected(IVO,2),'presenter-status')['name']=='Live'

    split=g.action('split-right-2','Split →',dict(kind='split',tabId=4,targetPaneId=2,axis='horizontal',side='after'))
    assert pane_ids(layout_tree(split))=={2,5}
    assert layout_tree(split)['axis']=='horizontal' and layout_tree(split)['id']==6
    focused(split,5,4);tab_in(split,2,3,ids[MIRA]);tab_in(split,5,4,ids[IVO])
    g.assert_panes({2,5});g.assert_selected(IVO,5)
    sent,ack=g.drag('split-handle-6',dx=60)
    resize=sent['params']['action'];horizontal=ack['result']
    assert resize['kind']=='resize' and resize['splitId']==6
    assert sent['params']['expectedWorkspaceRevision']==split['workspaceRevision']
    assert layout_tree(horizontal)['axis']=='horizontal' and .56<layout_tree(horizontal)['ratio']<.67
    assert abs(layout_tree(horizontal)['ratio']-resize['ratio'])<1e-6
    focused(horizontal,5,4);g.assert_selected(IVO,5);g.snapshot('horizontal')
    # Keep the exact intermediate host receipt for the original horizontal
    # split ratio witness (the final working layout will be changed later).
    (g.directory/'horizontal-ack.json').write_text(json.dumps(horizontal,indent=2)+'\n')
    return ids,pw,player_before,horizontal

def proof_horizontal():
    package=OUT/'horizontal.campaign';g=Journey(OUT/'horizontal',package,True)
    try:
        ids,pw,player_before,horizontal=horizontal_prefix(g)
        g.stop_close()
        assert g.count('workspace.apply')==4 and g.count('campaign.save')==1 and g.count('npc.update')==2
    finally:g.cleanup()
    _,raw,saved,presentation,live,describe=fresh_readback(package,g.directory)
    assert saved['persisted'] and saved['state']==horizontal['state']
    assert layout_tree(saved)['axis']=='horizontal' and .56<layout_tree(saved)['ratio']<.67
    assert raw['campaign']==g.baseline and live is None and presentation['status']=='stopped'
    g.mutations=set(describe['mutations'])
    g.audit_wire({'campaign.new','npc.create','npc.update','campaign.save','workspace.apply',
                  'presentation.stage','presentation.play','presentation.heartbeat','presentation.stop',
                  'recovery.autoCheckpoint','campaign.close'})

def proof_main():
    package=OUT/'workspace.campaign';g=Journey(OUT/'main',package,True)
    try:
        ids,pw,player_before,horizontal=horizontal_prefix(g)
        selected=g.action('t-tab-3',MIRA,dict(kind='focus',tabId=3))
        focused(selected,2,3);g.assert_selected(MIRA,2)
        back=g.action('workspace-back','Back',dict(kind='navigate',direction='back',disposition=None))
        focused(back,5,4);g.assert_selected(IVO,5);g.snapshot('back')
        forward=g.action('workspace-forward','Forward',dict(kind='navigate',direction='forward',disposition=None))
        focused(forward,2,3);g.assert_selected(MIRA,2);g.snapshot('forward')

        g.click('npc-edit','Edit NPC')
        g.type_field('description-field','Description for Players',MIRA_DESC,'Draft must remain')
        # Dirty navigation presents all three explicit dispositions; the
        # original journey deliberately discards, never authors this draft.
        before=g.count('workspace.apply');g.click('t-tab-4',IVO)
        def draft_prompt():
            rows=g.rows()
            if rows is None:return None
            keys={r['id']:r for r in rows}
            if not {'draft-nav-save','draft-nav-discard','draft-nav-cancel','draft-navigation-confirmation'}<=keys.keys():return None
            assert keys['selected-npc']['name']==MIRA
            assert keys['description-field'].get('text')=='Draft must remain'
            assert keys['draft-nav-save']['name']=='Save and continue'
            assert keys['draft-nav-discard']['name']=='Discard and continue'
            assert keys['draft-nav-cancel']['name']=='Cancel'
            assert 'draft' in keys['status']['name'].lower()
            return rows
        prompt=wait(draft_prompt,'exact protected local dirty navigation prompt')
        assert g.count('workspace.apply')==before;g.snapshot('draft-guard')
        # Demonstrate explicit Cancel preserving draft and no host request.
        g.click('draft-nav-cancel','Cancel')
        wait(lambda:r if (r:=g.row('description-field')) and r.get('text')=='Draft must remain'
             and not g.row('draft-navigation-confirmation') else None,'Cancel retains draft')
        assert g.count('workspace.apply')==before
        # Separate deliberate user intent after explicit Cancel. Discard
        # performs its own captured navigation; no redundant tab replay.
        g.click('t-tab-4',IVO)
        wait(draft_prompt,'second deliberate guarded navigation')
        assert g.count('workspace.apply')==before
        g.click('draft-nav-discard','Discard and continue')
        sent,ack=g.next_receipt('workspace.apply',before,dict(kind='focus',tabId=4))
        assert sent['params']['expectedWorkspaceRevision']==forward['workspaceRevision'] and sent['params']['campaignId']==forward['campaignId']
        discarded=ack['result'];focused(discarded,5,4)
        assert g.assert_selected(IVO,5)
        assert not any(r['id']=='description-field' for r in g.rows())
        assert 'Draft must remain' not in json.dumps(g.rows(),ensure_ascii=False)
        closed=g.action('close-tab-4','Close',dict(kind='close',tabId=4))
        assert pane_ids(layout_tree(closed))=={2};focused(closed,2,3)
        assert any(x['tab']['id']==4 for x in closed['state']['recentlyClosed']),closed
        g.assert_selected(MIRA,2);g.assert_panes({2});g.snapshot('closed')
        reopened=g.reopen_closed_tab(closed,ids[MIRA],ids[IVO])
        assert pane_ids(layout_tree(reopened))=={2};focused(reopened,2,4);tab_in(reopened,2,4,ids[IVO])
        assert [t['id'] for t in layout_tree(reopened)['tabs']]==[3,4]
        assert reopened['state']['recentlyClosed']==[]
        g.assert_selected(IVO,2);g.assert_panes({2});g.snapshot('reopened-tab')
        vertical=g.action('split-down-2','Split ↓',dict(kind='split',tabId=4,targetPaneId=2,axis='vertical',side='after'))
        assert pane_ids(layout_tree(vertical))=={2,7} and layout_tree(vertical)['id']==8
        assert layout_tree(vertical)['axis']=='vertical';focused(vertical,7,4)
        tab_in(vertical,2,3,ids[MIRA]);tab_in(vertical,7,4,ids[IVO]);g.assert_selected(IVO,7)
        g.assert_panes({2,7})

        before=click_no_workspace(g,'save-layout','Save layout')
        modal=wait(lambda:r if (r:=g.rows()) and {'workspace-confirmation','layout-confirm-confirm','layout-confirm-cancel'}<={x['id'] for x in r} else None,'explicit replace named layout confirmation')
        assert 'Replace this named layout with the working arrangement?' in json.dumps(modal,ensure_ascii=False)
        assert g.count('workspace.apply')==before;g.snapshot('save-layout-confirmation')
        g.click('layout-confirm-confirm','Confirm')
        sent,ack=g.next_receipt('workspace.apply',before,dict(kind='saveLayout'))
        assert sent['params']['expectedWorkspaceRevision']==vertical['workspaceRevision']
        saved=ack['result'];assert active_name(saved)=='Default' and not saved['layoutDirty']
        assert get_layout(saved,'Default')['saved']==saved['state']['working']
        wait(lambda:not g.row('workspace-confirmation') and g.row('layout-name'),'save prompt closed')
        # Current a568047 toolbar fix retains this local input through exact
        # passive checkpoints. One literal only; exact before/after proof.
        g.type_field('layout-name','Layout name','','Session Run')
        before=g.count('workspace.apply')
        g.click('save-layout-as','Save as',lambda r:one(r,'layout-name').get('text')=='Session Run')
        sent,ack=g.next_receipt('workspace.apply',before,dict(kind='saveLayoutAs',name='Session Run'))
        assert sent['params']['expectedWorkspaceRevision']==saved['workspaceRevision']
        run=ack['result'];assert active_name(run)=='Session Run' and not run['layoutDirty']
        assert run['state']['activeLayout']==9 and get_layout(run,'Session Run')['saved']==run['state']['working']
        assert {l['name'] for l in run['state']['layouts']}=={'Default','Session Run'}
        g.assert_selected(IVO,7);g.snapshot('layout-confirmation.0')
        assert g.row('layout-9')['name']=='Session Run' and g.row('layout-switcher-open')['name'].startswith('Session Run')
        dirty=g.focus_named_layout_background_tab(run,ids[MIRA],ids[IVO]);assert dirty['layoutDirty'];focused(dirty,2,3)
        def rejected_switch():
            before=g.count('workspace.apply');g.click('layout-1','Default')
            sent,ack=g.next_receipt('workspace.apply',before,dict(kind='switchLayout',layoutId=1,disposition=None),rejected=True)
            assert sent['params']['expectedWorkspaceRevision']==dirty['workspaceRevision']
            def ready():
                rows=g.rows()
                if rows is None:return None
                return rows if {'workspace-confirmation','layout-pending-cancel','layout-pending-save','layout-pending-discard'}<={r['id'] for r in rows} else None
            modal=wait(ready,'exact pending named layout decision')
            assert one(modal,'layout-pending-cancel')['name']=='Keep editing'
            assert one(modal,'layout-pending-save')['name']=='Save and switch'
            return sent
        rejected_switch();g.snapshot('layout-confirmation.1');g.snapshot('layout-confirmation')
        before=g.count('workspace.apply');g.click('layout-pending-cancel','Keep editing')
        sent,ack=g.next_receipt('workspace.apply',before,dict(kind='switchLayout',layoutId=1,disposition='keepEditing'))
        assert sent['params']['expectedWorkspaceRevision']==dirty['workspaceRevision']
        assert ack['result']==dirty,'Keep editing changed working, saved or history state'
        wait(lambda:not g.row('workspace-confirmation') and g.row('layout-1'),'Keep editing closes decision')
        assert g.row('layout-switcher-open')['name'].startswith('Session Run *')
        rejected_switch()
        before=g.count('workspace.apply');g.click('layout-pending-save','Save and switch')
        sent,ack=g.next_receipt('workspace.apply',before,dict(kind='switchLayout',layoutId=1,disposition='save'))
        assert sent['params']['expectedWorkspaceRevision']==dirty['workspaceRevision']
        default=ack['result'];assert active_name(default)=='Default' and not default['layoutDirty']
        assert get_layout(default,'Session Run')['saved']==dirty['state']['working']
        reselected=g.action('layout-9','Session Run',dict(kind='switchLayout',layoutId=9,disposition=None))
        assert active_name(reselected)=='Session Run' and not reselected['layoutDirty']
        focused(reselected,2,3)
        side=reselected['state']['working']['sidebar']
        assert side['open']
        final=g.action('workspace-sidebar','Hide sidebar',dict(kind='setSidebar',open=False,width=side['width']))
        assert final['persisted'] and final['layoutDirty'] and final['state']['activeLayout']==9
        assert final['state']['working']['sidebar']['open'] is False and layout_tree(final)['axis']=='vertical'
        assert pane_ids(layout_tree(final))=={2,7};focused(final,2,3)
        assert {l['name'] for l in final['state']['layouts']}=={'Default','Session Run'}
        final_rows=g.assert_selected(MIRA,2);assert one(final_rows,'presenter-status')['name']=='Live'
        assert not any(r['id']=='gm-preview-name' for r in final_rows)
        assert one(final_rows,'layout-9')['name']=='Session Run'
        assert one(final_rows,'workspace-sidebar')['name']=='Show sidebar'
        g.assert_panes({2,7});g.snapshot('final')

        player_after=g.snapshot('player-held-after','Player preview');assert_ivo_public(player_after,ids)
        assert g.window('Player preview')==pw
        assert hold_tree_normalized(g,player_before)==hold_tree_normalized(g,player_after)
        assert sha(g.directory/'player-held-before.png')==sha(g.directory/'player-held-after.png')
        g.mode('presenter')
        def preview():
            rows=g.rows()
            if rows is None:return None
            found=[r for r in rows if r['id']=='gm-preview-name']
            return rows if len(found)==1 and found[0]['name']==IVO else None
        preview_rows=wait(preview,'actual Presenter preview unchanged Ivo')
        assert not any(p in json.dumps(preview_rows,ensure_ascii=False) for p in PRIVATE)
        g.snapshot('final-preview')
        g.stop_close()
        assert g.count('campaign.save')==1 and g.count('npc.update')==2 # genuine fixture setup only
        assert g.count('presentation.stage')==g.count('presentation.play')==g.count('presentation.stop')==1
        assert g.count('campaign.close')==1 and len(g.rejections)==2
        # Every workspace operation is pinned to its exact semantic receipt
        # by the action helpers above; the only permitted failures are the
        # two explicit dirty-layout selector requests.
        assert g.count('workspace.apply')==20,g.records('workspace.apply','sent')
    finally:g.cleanup()
    _,raw,restored,presentation,live,describe=fresh_readback(package,g.directory)
    assert raw['campaign']==g.baseline and not raw['dirty'],'campaign raw changed during workspace-only authoring'
    assert restored['state']==final['state'] and restored['layoutDirty']==final['layoutDirty']
    assert restored['persisted'] and active_name(restored)=='Session Run'
    assert presentation['status']=='stopped' and live is None
    g.mutations=set(describe['mutations'])
    g.audit_wire({'campaign.new','npc.create','npc.update','campaign.save','workspace.apply',
                  'presentation.stage','presentation.play','presentation.heartbeat','presentation.stop',
                  'recovery.autoCheckpoint','campaign.close'})
    return package,g.baseline,restored,ids

def proof_restore(package,baseline,workspace,ids):
    g=Journey(OUT/'ordinary-reopen',package,False)
    try:
        g.start();g.baseline=baseline
        assert not g.window('Player preview')
        g.type_field('open-path','Package folder path','',str(package))
        before=g.count('campaign.open');g.click('open-campaign','Open')
        sent,ack=g.next_receipt('campaign.open',before)
        assert sent['params']['path']==str(package)
        rows=g.assert_selected(MIRA,2)
        assert one(rows,'presenter-status')['name']=='Stopped • saved checkpoint'
        assert one(rows,'workspace-sidebar')['name']=='Show sidebar'
        assert one(rows,'layout-9')['name']=='Session Run'
        g.assert_panes({2,7})
        assert not g.window('Player preview') and g.count('presentation.play')==0
        current=g.workspace()
        assert current['state']==workspace['state'] and current['layoutDirty']==workspace['layoutDirty']
        g.snapshot('restore')
        g.close_campaign()
        assert g.count('campaign.open')==1 and g.count('campaign.close')==1
        assert g.count('campaign.save')==g.count('workspace.apply')==0
    finally:g.cleanup()
    _,raw,after,presentation,live,describe=fresh_readback(package,g.directory)
    assert raw['campaign']==baseline and after['state']==workspace['state']
    assert presentation['status']=='stopped' and live is None
    g.mutations=set(describe['mutations'])
    g.audit_wire({'campaign.open','campaign.close'})

def proof_reorder():
    package=OUT/'reorder.campaign';g=Journey(OUT/'reorder',package,True)
    try:
        g.start();ids=g.npc_ids(g.baseline)
        opened=g.action('npc-1',IVO,dict(kind='open',destination=dict(kind='record',recordKind='npc',recordId=ids[IVO]),paneId=None))
        focused(opened,2,4)
        directory=g.action('workspace-characters','Characters',dict(kind='open',destination=dict(kind='directory',directory='characters'),paneId=None))
        assert [t['id'] for t in layout_tree(directory)['tabs']]==[3,4,5]
        focused(directory,2,5)
        sent,ack=g.drag('t-tab-3',target='t-tab-5')
        assert sent['params']['action']==dict(kind='move',tabId=3,paneId=2,index=2),sent
        assert sent['params']['expectedWorkspaceRevision']==directory['workspaceRevision']
        reordered=ack['result'];assert [t['id'] for t in layout_tree(reordered)['tabs']]==[4,5,3]
        focused(reordered,2,3);g.assert_selected(MIRA,2);g.snapshot('reorder')
        assert not g.window('Player preview');g.close_campaign()
        assert g.count('workspace.apply')==4 and g.count('campaign.save')==1
    finally:g.cleanup()
    _,raw,final,presentation,live,describe=fresh_readback(package,g.directory)
    assert raw['campaign']==g.baseline and final['state']==reordered['state']
    assert [t['id'] for t in layout_tree(final)['tabs']]==[4,5,3]
    assert layout_tree(final)['activeTab']==3 and presentation['status']=='stopped' and live is None
    g.mutations=set(describe['mutations'])
    g.audit_wire({'campaign.new','npc.create','npc.update','campaign.save','workspace.apply','campaign.close'})

def main():
    proof_horizontal() # independent committed horizontal reopen, not merely its intermediate ACK
    package,baseline,workspace,ids=proof_main()
    proof_restore(package,baseline,workspace,ids)
    proof_reorder()
    hashes_after={'native':sha(NATIVE),'host':sha(HOST)}
    (OUT/'binary-hashes-after.json').write_text(json.dumps(hashes_after,indent=2)+'\n')
    assert hashes_after==hashes_before
    (OUT/'report.json').write_text(json.dumps(dict(result='PASS',source='actual-X11 genuine synthetic development fixture',
        originalScope=dict(horizontalSplit=True,slowHeldReleaseOnly=True,backForward=True,draftGuard=True,closeReopen=True,adoptedHeartbeatReopen=True,
        verticalSplit=True,namedLayoutDecisions=True,sidebar=True,livePlayerPrivacy=True,
        ordinaryFreshReopen=True,physicalReorder=True),
        horizontal='horizontal',main='main',restore='ordinary-reopen',reorder='reorder',binaryHashes=hashes_after),indent=2)+'\n')
    print('Native workspace and persisted reopen verified: '+str(OUT))

if __name__=='__main__':main()
