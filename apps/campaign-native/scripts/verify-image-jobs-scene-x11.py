#!/usr/bin/python3
"""Private synthetic X11/AT-SPI Scene prepare-cancel admission proof."""
import json, os, select, subprocess, sys, tempfile, time
from pathlib import Path
from gi.repository import Gio, GLib

out, package, artwork, wire = map(Path, sys.argv[1:5])
binary=Path(os.environ['CAMPAIGN_NATIVE_BIN']).resolve()
host=Path(os.environ['CAMPAIGN_REAL_HOST']).resolve()
proxy=Path(os.environ['IMAGE_JOB_PROXY_SCRIPT']).resolve()
release=out/'release-scene-start'
assert not wire.exists() and not release.exists()
A='org.a11y.atspi.Accessible'; ACTION='org.a11y.atspi.Action'; PROPERTIES='org.freedesktop.DBus.Properties'
DBUS='org.freedesktop.DBus'; DBUS_PATH='/org/freedesktop/DBus'; REGISTRY=('org.a11y.atspi.Registry','/org/a11y/atspi/accessible/root')
ENABLED, FOCUSED=8,12; BUTTON=43
procs=[]; logs=[]
def launch(env,args,**kw):
 p=subprocess.Popen(args,env=env,**kw);procs.append(p);return p
def log(path):
 f=path.open('w');logs.append(f);return f
def startup(p):
 assert select.select([p.stdout],[],[],10)[0], 'service startup timed out'
 return p.stdout.readline().strip()
def connect(addr):
 flags=Gio.DBusConnectionFlags.AUTHENTICATION_CLIENT|Gio.DBusConnectionFlags.MESSAGE_BUS_CONNECTION
 return Gio.DBusConnection.new_for_address_sync(addr,flags,None,None)
def call(c,ref,iface,m,args=None,timeout=3000):return c.call_sync(*ref,iface,m,args,None,Gio.DBusCallFlags.NONE,timeout,None).unpack()
def props(c,ref,iface):return call(c,ref,PROPERTIES,'GetAll',GLib.Variant('(s)',(iface,)))[0]
def kids(c,ref):return [tuple(x) for x in call(c,ref,A,'GetChildren')[0]]
def states(c,ref):
 words=call(c,ref,A,'GetState')[0]
 return [32*w+b for w,x in enumerate(words) for b in range(32) if x&(1<<b)]
def node(c,ref):
 p=props(c,ref,A); ints=call(c,ref,A,'GetInterfaces')[0]
 row={'ref':ref,'id':p.get('AccessibleId',''),'name':p.get('Name',''),'role':call(c,ref,A,'GetRole')[0],'states':states(c,ref),'interfaces':ints}
 if ACTION in ints:
  n=props(c,ref,ACTION)['NActions'];row['actions']=[call(c,ref,ACTION,'GetName',GLib.Variant('(i)',(i,)))[0] for i in range(n)]
 if 'org.a11y.atspi.Text' in ints:row['text']=call(c,ref,'org.a11y.atspi.Text','GetText',GLib.Variant('(ii)',(0,-1)))[0]
 return row
def walk(c,ref):
 rs=[];seen=set()
 def rec(r,d):
  assert r not in seen and d<80 and len(seen)<2500
  seen.add(r);rs.append(node(c,r))
  for k in kids(c,r):rec(k,d+1)
 rec(ref,0);return rs
def wait(fn,what,seconds=20):
 end=time.monotonic()+seconds
 while time.monotonic()<end:
  try:
   v=fn()
   if v:return v
  except (GLib.Error,AssertionError,KeyError,IndexError,StopIteration):pass
  time.sleep(.08)
 raise AssertionError('timeout: '+what)
def action(c,r):
 assert r['role'] in (BUTTON,37,62) and ENABLED in r['states'] and r.get('actions',[]).count('click')==1,r
 i=r['actions'].index('click');assert call(c,r['ref'],ACTION,'DoAction',GLib.Variant('(i)',(i,)))[0]
def run(env,*args,required=True):return subprocess.run([str(a) for a in args],env=env,text=True,stdout=subprocess.PIPE,stderr=subprocess.DEVNULL,check=required,timeout=15).stdout.strip()
def main():
 with tempfile.TemporaryDirectory(prefix='image-job-private-x11-') as td:
  root=Path(td)
  for n in ('runtime','cache','config','data','state','home'):(root/n).mkdir(mode=0o700)
  env=dict(os.environ,XDG_RUNTIME_DIR=str(root/'runtime'),XDG_CACHE_HOME=str(root/'cache'),XDG_CONFIG_HOME=str(root/'config'),XDG_DATA_HOME=str(root/'data'),XDG_STATE_HOME=str(root/'state'),HOME=str(root/'home'),GSETTINGS_BACKEND='memory',NO_AT_BRIDGE='0')
  for n in ('DISPLAY','WAYLAND_DISPLAY','WAYLAND_SOCKET','XAUTHORITY','AT_SPI_BUS_ADDRESS','DBUS_SESSION_BUS_ADDRESS','DBUS_STARTER_ADDRESS','DBUS_STARTER_BUS_TYPE','CAMPAIGN_DEVELOPMENT_FIXTURE_PATH'):env.pop(n,None)
  xdo_bin=os.environ.get('CAMPAIGN_XDOTOOL','xdotool')
  def xdo(*a,required=True):return run(env,xdo_bin,*a,required=required)
  def window(title):return next(iter(xdo('search','--onlyvisible','--name',f'^{title}$',required=False).splitlines()),None)
  try:
   xv=launch(env,[os.environ.get('CAMPAIGN_XVFB','Xvfb'),'-displayfd','1','-screen','0','2200x1500x24','-nolisten','tcp','-ac'],stdout=subprocess.PIPE,stderr=log(out/'scene-xvfb.log'),text=True)
   d=startup(xv);assert d.isdigit(),d;env['DISPLAY']=':'+d
   db=launch(env,['dbus-daemon','--session','--nofork','--print-address=1'],stdout=subprocess.PIPE,stderr=log(out/'scene-dbus.log'),text=True);env['DBUS_SESSION_BUS_ADDRESS']=startup(db)
   session=connect(env['DBUS_SESSION_BUS_ADDRESS']);bus=('org.a11y.Bus','/org/a11y/bus')
   call(session,bus,PROPERTIES,'Set',GLib.Variant('(ssv)',('org.a11y.Status','IsEnabled',GLib.Variant('b',True))))
   env['AT_SPI_BUS_ADDRESS']=call(session,bus,'org.a11y.Bus','GetAddress')[0];access=connect(env['AT_SPI_BUS_ADDRESS']);kids(access,REGISTRY)
   wm=launch(env,[os.environ.get('CAMPAIGN_X11_WM','xfwm4'),'--compositor=off','--replace'],stdout=log(out/'scene-wm.log'),stderr=subprocess.STDOUT)
   wait(lambda:'# 0x' in run(env,'xprop','-root','_NET_SUPPORTING_WM_CHECK',required=False),'window manager')
   env.update(CAMPAIGN_HOST=str(proxy),CAMPAIGN_REAL_HOST=str(host),IMAGE_JOB_PROXY_MODE='scene-cancel-start',IMAGE_JOB_WIRE=str(wire),IMAGE_JOB_RELEASE=str(release))
   native=launch(env,[binary,str(package)],stdout=log(out/'scene-native.log'),stderr=subprocess.STDOUT)
   gm=wait(lambda:window('Campaign Manager'),'GM window');xdo('windowsize',gm,1700,1400);xdo('windowmove',gm,10,10);xdo('windowactivate','--sync',gm)
   def appref():
    for r in kids(access,REGISTRY):
     pid=call(access,(DBUS,DBUS_PATH),DBUS,'GetConnectionUnixProcessID',GLib.Variant('(s)',(r[0],)))[0]
     if pid==native.pid:return r
   app=wait(appref,'exact native process AT-SPI registration')
   def gmref():
    for r in kids(access,app):
     if props(access,r,A).get('Name')=='Campaign Manager':return r
   gmroot=wait(gmref,'GM accessibility tree')
   def rows():return walk(access,gmroot)
   def keyed(k):
    found=[r for r in rows() if r['id']==k];assert len(found)==1,(k,found);return found[0]
   def text(k):
    r=keyed(k);return r.get('text') or r['name']
   def click(k,predicate=lambda:True):
    def admitted():
     if not predicate():return None
     first=keyed(k)
     if ENABLED not in first['states'] or first.get('actions',[]).count('click')!=1:return None
     current=keyed(k)
     if current['ref']!=first['ref'] or ENABLED not in current['states'] or current.get('actions')!=first.get('actions') or not predicate():return None
     return current
    r=wait(admitted,'exact current enabled '+k)
    action(access,r) # single dispatch; only read-only admission is retryable
    admissions.append(dict(key=k,ref=list(r['ref']),actionIndex=r['actions'].index('click'),singleDispatch=True))
   admissions=[]
   def wire_rows():return [json.loads(s) for s in wire.read_text().splitlines() if s.endswith('}')] if wire.exists() else []
   def count(m,p='sent'):return sum(r['method']==m and r['phase']==p for r in wire_rows())
   click('open-campaign');click('workspace-scenes');click('scene-library-new')
   def editable_field(key):
    row=keyed(key)
    return row if 7 in row['states'] and ENABLED in row['states'] and 'org.a11y.atspi.Component' in row['interfaces'] else None
   r=wait(lambda:editable_field('scene-name'),'current editable Scene name')
   assert call(access,r['ref'],'org.a11y.atspi.Component','GrabFocus')[0]
   wait(lambda:FOCUSED in keyed('scene-name')['states'],'scene name focused')
   xdo('key','ctrl+a');xdo('type','--clearmodifiers','--delay',5,'PRIVATE_SCENE_CUE')
   wait(lambda:text('scene-name')=='PRIVATE_SCENE_CUE','exact private scene name')
   # This case isolates image-job cancellation. Other registered Scene
   # and artwork journeys exercise the actual picker; type this explicit
   # synthetic path directly into the current editable Scene field.
   path_field=wait(lambda:editable_field('scene-path'),'editable Scene image path')
   assert call(access,path_field['ref'],'org.a11y.atspi.Component','GrabFocus')[0]
   wait(lambda:FOCUSED in keyed('scene-path')['states'],'Scene image path focused')
   xdo('key','ctrl+a');xdo('type','--clearmodifiers','--delay',5,str(artwork))
   wait(lambda:text('scene-path')==str(artwork),'exact explicit Scene image path')
   assert text('scene-name')=='PRIVATE_SCENE_CUE'
   pre=rows();assert any('No prepared image' in r.get('text','') or 'No prepared image' in r['name'] for r in pre)
   # Exactly one Prepare, after exact path and accessible enabled admission.
   click('scene-prepare',lambda:text('scene-name')=='PRIVATE_SCENE_CUE' and text('scene-path')==str(artwork))
   wait(lambda:count('operation.start','sent')==1 and count('operation.start','delayed')==1,'held successful operation.start',30)
   # Exactly one Cancel only once local control is enabled while Start ACK is held.
   def has_text(value):return any((r.get('text') or r['name'])==value for r in rows())
   click('scene-cancel-prepare',lambda:count('operation.start','ack')==0
         and has_text('Preparing image… no record or asset has changed.'))
   wait(lambda:has_text('Discard requested; waiting for codec/slot to finish.'),'exact local discard-pending status')
   assert count('operation.start','ack')==0 and count('operation.cancel','sent')==0
   release.touch(exist_ok=False)
   wait(lambda:count('operation.start','ack')==1 and count('operation.cancel','sent')==1 and count('operation.cancel','ack')==1,'exact Start/Cancel ACKs',30)
   wait(lambda:has_text('Image preparation discarded; no asset or record changed.') and has_text('No prepared image'),'exact discarded preparation status')
   final=rows();assert text('scene-name')=='PRIVATE_SCENE_CUE' and text('scene-path')==str(artwork)
   assert not any('PRIVATE_SCENE_CUE' in r.get('text','') for r in final if r['id']!='scene-name')
   (out/'scene-admissions.json').write_text(json.dumps(admissions,indent=2)+'\n')
   (out/'scene-final-atspi.json').write_text(json.dumps(final,indent=2,ensure_ascii=False)+'\n')
   tree={'elements':[{'text':r.get('text') or r['name']} for r in final if r.get('text') or r['name']]}
   (out/'scene-cancel-start.json').write_text(json.dumps(tree,indent=2,ensure_ascii=False)+'\n')
   run(env,'import','-window',gm,str(out/'scene-final.png'))
   native.terminate();native.wait(timeout=10);assert native.returncode in (-15,0),native.returncode
  except Exception:
   try:
    (out/'scene-failed-atspi.json').write_text(json.dumps(rows(),indent=2,ensure_ascii=False)+'\n')
    run(env,'import','-window',gm,str(out/'scene-failed.png'))
   except Exception:pass
   raise
  finally:
   if not release.exists():
    # On a failed admission close the synthetic native process before
    # unblocking a potentially held proxy reply. Never let a failed
    # proof resume live input or dispatch another action.
    pending_native=locals().get('native')
    if pending_native is not None and pending_native.poll() is None:
     pending_native.terminate()
     try:pending_native.wait(timeout=5)
     except subprocess.TimeoutExpired:pending_native.kill();pending_native.wait()
    release.touch()
   for p in reversed(procs):
    if p.poll() is None:p.terminate()
   for p in reversed(procs):
    try:p.wait(timeout=8)
    except subprocess.TimeoutExpired:p.kill();p.wait()
   for f in logs:f.close()
 trace=[json.loads(s) for s in wire.read_text().splitlines()]
 assert sum(x['method']=='operation.start' and x['phase']=='sent' for x in trace)==1,trace
 assert sum(x['method']=='operation.start' and x['phase']=='ack' for x in trace)==1,trace
 assert sum(x['method']=='operation.cancel' and x['phase']=='sent' for x in trace)==1,trace
 assert sum(x['method']=='operation.cancel' and x['phase']=='ack' for x in trace)==1,trace
 identity=next(x['identity'] for x in trace if x['method']=='operation.start' and x['phase']=='ack')
 assert identity and all(x['identity']==identity for x in trace if x['method'] in ('operation.status','operation.cancel','operation.takeResult') and x['phase'] in ('sent','ack')),trace
 assert not any(x['method'] in ('asset.prepareImage','scene.create','campaign.save') and x['phase']=='sent' for x in trace),trace
 assert any((x.get('text') or x['name'])=='Image preparation discarded; no asset or record changed.' for x in final),final
 print('Scene X11/AT-SPI proof PASS')
main()
