#!/usr/bin/python3
"""Actual explicit Linux launch candidate and local gio launcher, private X11 only."""
import json
import os
from pathlib import Path
import select
import signal
import subprocess
import sys
import tempfile
import time
import uuid

APP = Path(__file__).resolve().parent.parent
ROOT = APP.parent.parent
HOST = Path(os.environ.get("CAMPAIGN_LAUNCH_REAL_HOST", os.environ.get("CAMPAIGN_HOST", ROOT / "target/debug/campaign"))).resolve()
NATIVE = Path(os.environ.get("CAMPAIGN_NATIVE_BIN", APP / "target/debug/campaign-native")).resolve()


def proxy():
    """Exact owned pass-through, synthetic only; retain request identity."""
    wire = Path(os.environ["CAMPAIGN_LAUNCH_WIRE"])
    child = subprocess.Popen([HOST, "serve"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
    try:
        with wire.open("w", buffering=1) as log:
            log.write(json.dumps(dict(phase="spawn", ownerPid=os.getppid(), token=os.environ["CAMPAIGN_LAUNCH_TOKEN"]))+"\n")
            for line in sys.stdin:
                request = json.loads(line)
                method = request["method"]
                log.write(json.dumps(dict(phase="sent", method=method, params=request["params"]), ensure_ascii=False)+"\n")
                child.stdin.write(line)
                child.stdin.flush()
                response = child.stdout.readline()
                if not response:
                    break
                parsed = json.loads(response)
                log.write(json.dumps(dict(phase="ack", method=method, result=parsed.get("result"), ok="result" in parsed), ensure_ascii=False)+"\n")
                sys.stdout.write(response)
                sys.stdout.flush()
    except BrokenPipeError:
        pass
    finally:
        child.stdin.close()
        try:
            child.wait(timeout=5)
        except subprocess.TimeoutExpired:
            child.kill()
            child.wait(timeout=5)


if os.environ.get("CAMPAIGN_LAUNCH_PROXY") == "1":
    proxy()
    sys.exit()

from gi.repository import Gio, GLib

OUT = Path(sys.argv[1]).resolve() if len(sys.argv)>1 else Path(tempfile.mkdtemp(prefix="native-launch-proof-"))
OUT.mkdir(parents=True, exist_ok=True)
WORK = Path(tempfile.mkdtemp(prefix="synthetic-", dir=OUT))
PACKAGE = WORK / (' 旅 "%f" $ ; exact \\ path.campaign')
CALLER = WORK / "caller"
CALLER.mkdir()
NAME = "Explicit launch synthetic"
A = "org.a11y.atspi.Accessible"
ACTION = "org.a11y.atspi.Action"
TEXT = "org.a11y.atspi.Text"
PROPERTIES = "org.freedesktop.DBus.Properties"
REGISTRY = ("org.a11y.atspi.Registry", "/org/a11y/atspi/accessible/root")


def cli(*requests):
    raw = "".join(json.dumps(dict(method=m,params=p), ensure_ascii=False)+"\n" for m,p in requests)
    result = subprocess.run([HOST,"run"],input=raw,text=True,capture_output=True,timeout=30)
    rows = [json.loads(line) for line in result.stdout.splitlines()]
    assert len(rows)==len(requests), result.stderr
    return rows


seed = cli(("campaign.new",dict(name=NAME,expectedRevision=0)),
           ("campaign.save",dict(path=str(PACKAGE),expectedRevision=1)))
assert all("result" in row for row in seed),seed
ORIGINAL = cli(("campaign.open",dict(path=str(PACKAGE),expectedRevision=0)))[0]["result"]["campaign"]


def connect(address):
    flags=Gio.DBusConnectionFlags.AUTHENTICATION_CLIENT | Gio.DBusConnectionFlags.MESSAGE_BUS_CONNECTION
    return Gio.DBusConnection.new_for_address_sync(address,flags,None,None)


def call(connection,ref,interface,method,args=None):
    return connection.call_sync(*ref,interface,method,args,None,Gio.DBusCallFlags.NONE,3000,None).unpack()


def props(connection,ref,interface):
    return call(connection,ref,PROPERTIES,"GetAll",GLib.Variant("(s)",(interface,)))[0]


def children(connection,ref):
    return [tuple(x) for x in call(connection,ref,A,"GetChildren")[0]]


def tree(connection,ref):
    rows=[]
    seen=set()
    def descend(node,depth):
        assert node not in seen and depth<80 and len(seen)<2500
        seen.add(node)
        p=props(connection,node,A)
        interfaces=call(connection,node,A,"GetInterfaces")[0]
        states=call(connection,node,A,"GetState")[0]
        row=dict(ref=list(node),id=p.get("AccessibleId",""),name=p.get("Name",""),
                 states=[32*i+j for i,w in enumerate(states) for j in range(32) if w&(1<<j)],interfaces=interfaces)
        if TEXT in interfaces:
            row["text"]=call(connection,node,TEXT,"GetText",GLib.Variant("(ii)",(0,-1)))[0]
        if ACTION in interfaces:
            row["actions"]=[call(connection,node,ACTION,"GetName",GLib.Variant("(i)",(i,)))[0]
                            for i in range(props(connection,node,ACTION)["NActions"])]
        rows.append(row)
        for child in children(connection,node):
            descend(child,depth+1)
    descend(ref,0)
    return rows


def pick(rows,key):
    found=[r for r in rows if r["id"]==key or r["id"].endswith("/"+key)]
    assert len(found)==1,(key,found)
    return found[0]


def click(connection,row):
    assert 8 in row["states"] and "click" in row["actions"],row
    assert call(connection,tuple(row["ref"]),ACTION,"DoAction",GLib.Variant("(i)",(row["actions"].index("click"),)))[0]


def wait(fn,description,seconds=30):
    deadline=time.monotonic()+seconds
    while time.monotonic()<deadline:
        try:
            value=fn()
            if value:
                return value
        except (GLib.Error,FileNotFoundError,AssertionError,IndexError,KeyError,json.JSONDecodeError):
            pass
        time.sleep(.1)
    raise AssertionError(f"Timed out: {description}")


def read_wire(path):
    if not path.exists():
        return []
    return [json.loads(line) for line in path.read_text().splitlines() if line.endswith("}")]


def sent(rows,method):
    return [r for r in rows if r.get("phase")=="sent" and r.get("method")==method]


def startup_line(process):
    assert select.select([process.stdout],[],[],12)[0],process.args
    line=process.stdout.readline().strip()
    assert line,process.args
    return line


PROCESSES=[]
LOGS=[]
OWNED_PIDFDS=[]


def log(name):
    handle=(OUT/name).open("w")
    LOGS.append(handle)
    return handle


def spawn(env,args,**kwargs):
    p=subprocess.Popen(args,env=env,**kwargs)
    PROCESSES.append(p)
    return p


def run(env,*args,required=True):
    return subprocess.run([str(a) for a in args],env=env,text=True,stdout=subprocess.PIPE,
                          stderr=subprocess.DEVNULL,check=required,timeout=15).stdout.strip()


# A fresh XDG environment, not the user's desktop.
with tempfile.TemporaryDirectory(prefix="campaign-launch-x11-") as private:
    private=Path(private)
    env=dict(os.environ,GSETTINGS_BACKEND="memory",NO_AT_BRIDGE="0")
    for key in ("DISPLAY","WAYLAND_DISPLAY","WAYLAND_SOCKET","XAUTHORITY","DBUS_SESSION_BUS_ADDRESS",
                "AT_SPI_BUS_ADDRESS","DESKTOP_STARTUP_ID","XDG_ACTIVATION_TOKEN","CAMPAIGN_DEVELOPMENT_FIXTURE_PATH"):
        env.pop(key,None)
    for name in ("runtime","cache","config","data"):
        d=private/name;d.mkdir(mode=0o700)
        env["XDG_"+("RUNTIME_DIR" if name=="runtime" else name.upper()+"_HOME")]=str(d)
    xvfb=os.environ.get("CAMPAIGN_XVFB","Xvfb")
    xdotool=os.environ.get("CAMPAIGN_XDOTOOL","xdotool")
    wm=os.environ.get("CAMPAIGN_X11_WM","xfwm4")

    def xdo(*args,required=True):
        return run(env,xdotool,*args,required=required)

    def window(title):
        return next(iter(xdo("search","--onlyvisible","--name",f"^{title}$",required=False).splitlines()),None)

    def case_env(label):
        wire=OUT/(label+"-wire.jsonl")
        token=str(uuid.uuid4())
        return dict(env,CAMPAIGN_HOST=str(Path(__file__).resolve()),CAMPAIGN_LAUNCH_REAL_HOST=str(HOST),
                    CAMPAIGN_LAUNCH_PROXY="1",CAMPAIGN_LAUNCH_WIRE=str(wire),CAMPAIGN_LAUNCH_TOKEN=token),wire,token

    def native_identity(wire,token,binary):
        row=next((r for r in read_wire(wire) if r.get("phase")=="spawn"),None)
        if row is None:
            return None
        assert row["token"]==token
        pid=row["ownerPid"]
        assert os.path.samefile(f"/proc/{pid}/exe",binary)
        assert ("CAMPAIGN_LAUNCH_TOKEN="+token).encode() in Path(f"/proc/{pid}/environ").read_bytes().split(b"\0")
        return pid

    def register_owned(pid,token,binary):
        fd=os.pidfd_open(pid)
        try:
            # Verify the exact synthetic identity again after obtaining the
            # stable pidfd. Never signal a process on a guessed PID.
            assert os.path.samefile(f"/proc/{pid}/exe",binary)
            assert ("CAMPAIGN_LAUNCH_TOKEN="+token).encode() in Path(f"/proc/{pid}/environ").read_bytes().split(b"\0")
        except BaseException:
            os.close(fd)
            raise
        OWNED_PIDFDS.append(fd)
        return fd

    def register_owned_window_if_present(token,binary):
        wid=window("Campaign Manager")
        if not wid:
            return False
        raw=run(env,"xprop","-id",wid,"_NET_WM_PID",required=False)
        try:
            pid=int(raw.split("=")[-1].strip())
            register_owned(pid,token,binary)
            return True
        except (ValueError,FileNotFoundError,ProcessLookupError,AssertionError):
            return False

    def registered(access,pid):
        for ref in children(access,REGISTRY):
            try:
                actual=call(access,("org.freedesktop.DBus","/org/freedesktop/DBus"),"org.freedesktop.DBus",
                            "GetConnectionUnixProcessID",GLib.Variant("(s)",(ref[0],)))[0]
                if actual==pid:
                    return ref
            except GLib.Error:
                pass
        return None

    def run_case(label,binary,args,cwd,expected,via_gio=False,fixture=None,should_open=True):
        case,wire,token=case_env(label)
        if fixture is not None:
            case["CAMPAIGN_DEVELOPMENT_FIXTURE_PATH"]=str(fixture)
        if via_gio:
            launcher=WORK/"local.desktop"
            result=subprocess.run([sys.executable, ROOT/"scripts/generate-linux-launcher.py",
                                  "--executable",binary,"--output",launcher],env=case,check=True,text=True,capture_output=True)
            assert "Not installed" in result.stdout
            subprocess.run(["desktop-file-validate",launcher],check=True)
            entry=launcher.read_text()
            assert "MimeType=" not in entry and "DBusActivatable=" not in entry and " %F\n" in entry
            launch=spawn(case,["gio","launch",launcher,*args],cwd=cwd,stdout=log(label+".log"),stderr=subprocess.STDOUT,start_new_session=True)
            assert launch.wait(timeout=10)==0
        else:
            launch=spawn(case,[binary,*args],cwd=cwd,stdout=log(label+".log"),stderr=subprocess.STDOUT,start_new_session=True)
        try:
            pid=wait(lambda:native_identity(wire,token,binary),"actual owned native process")
        except AssertionError:
            # A detached gio child might show a window even if host startup
            # failed. Register only an exact matching synthetic window owner.
            if via_gio:
                register_owned_window_if_present(token,binary)
            raise
        pidfd=register_owned(pid,token,binary)
        wid=wait(lambda:window("Campaign Manager"),"native GM window")
        assert not window("Player preview")
        xdo("windowsize",wid,1400,950)
        xdo("windowactivate","--sync",wid)
        app=wait(lambda:registered(access,pid),"owned AT-SPI app")
        gm=wait(lambda:next((ref for ref in children(access,app) if props(access,ref,A)["Name"]=="Campaign Manager"),None),"GM accessibility tree")

        last=[]
        def ready():
            rows=tree(access,gm)
            last[:]=rows
            entry=pick(rows,"open-path")
            if entry.get("text","")!=expected or (should_open and 8 not in pick(rows,"open-campaign")["states"]):
                return None
            if not should_open and not any(r["id"]=="check-host-state" or r["id"].endswith("/check-host-state") for r in rows):
                return None
            return rows
        try:
            initial=wait(ready,"exact candidate and verified initial host")
        except AssertionError:
            (OUT/(label+"-waiting.json")).write_text(json.dumps(last,ensure_ascii=False,indent=2))
            raise
        (OUT/(label+"-prefill.json")).write_text(json.dumps(initial,ensure_ascii=False,indent=2))
        assert "No campaign open" in pick(initial,"campaign-title")["name"],initial
        rows=read_wire(wire)
        assert [r["method"] for r in rows if r.get("phase")=="sent"]==["state.subscribe","campaign.inspect","presentation.live","state.subscribe"],rows
        assert all(r["result"] is None for r in rows if r.get("phase")=="ack" and r.get("method")=="presentation.live")
        # Independent CLI can acquire and release the writer lock BEFORE Open.
        before=cli(("campaign.open",dict(path=str(PACKAGE),expectedRevision=0)),("presentation.live",{}))
        assert before[0]["result"]["campaign"]==ORIGINAL and before[1]["result"] is None
        if fixture is not None:
            assert not fixture.exists()
        run(env,"import","-window",wid,OUT/(label+"-prefill.png"))
        if should_open:
            click(access,pick(initial,"open-campaign"))
            wait(lambda:any(r.get("phase")=="ack" and r.get("method")=="campaign.open" and r.get("ok") for r in read_wire(wire)),"explicit Open ack")
            opened=wait(lambda:(r if NAME in pick(r,"campaign-title")["name"] else None) if (r:=tree(access,gm)) else None,"opened campaign title")
            (OUT/(label+"-opened.json")).write_text(json.dumps(opened,ensure_ascii=False,indent=2))
            requests=sent(read_wire(wire),"campaign.open")
            assert len(requests)==1 and requests[0]["params"]["path"]==expected,requests
            locked=cli(("campaign.open",dict(path=str(PACKAGE),expectedRevision=0)))[0]
            assert locked["error"]["data"]["code"]=="storage" and "Campaign is busy or cannot be locked" in locked["error"]["message"],locked
            assert not window("Player preview")
            run(env,"import","-window",wid,OUT/(label+"-opened.png"))
            click(access,pick(opened,"close-campaign"))
            wait(lambda:any(r.get("phase")=="ack" and r.get("method")=="campaign.close" and r.get("ok") for r in read_wire(wire)),"explicit Close ack")
            wait(lambda:"No campaign open" in pick(tree(access,gm),"campaign-title")["name"],"closed campaign title")
        # The verifier owns this process by its exact pidfd, executable and
        # synthetic token. Close the package explicitly before cleanup; no
        # assertion about OS window-close behavior is made here.
        signal.pidfd_send_signal(pidfd,signal.SIGTERM)
        wait(lambda:select.select([pidfd],[],[],0)[0],"owned native process exit")
        if not via_gio:
            launch.wait(timeout=5)
        after=cli(("campaign.open",dict(path=str(PACKAGE),expectedRevision=0)),("presentation.live",{}))
        assert after[0]["result"]["campaign"]==ORIGINAL and after[1]["result"] is None
        final=read_wire(wire)
        methods=[r["method"] for r in final if r.get("phase")=="sent"]
        allowed=["state.subscribe","campaign.inspect","presentation.live","state.subscribe"]
        if should_open:
            allowed += ["campaign.open","presentation.status","presentation.live","map.list","workspace.status","campaign.close"]
        assert methods==allowed,(methods,allowed)
        assert all(r["ok"] for r in final if r.get("phase")=="ack")
        assert all(r["result"] is None for r in final if r.get("phase")=="ack" and r.get("method")=="presentation.live")
        if fixture is not None:
            assert not fixture.exists()

    try:
        x=spawn(env,[xvfb,"-displayfd","1","-screen","0","1600x1200x24","-nolisten","tcp","-ac"],
                stdout=subprocess.PIPE,stderr=log("xvfb.log"),text=True)
        display=startup_line(x)
        assert display.isdigit()
        env["DISPLAY"]=":"+display
        bus=spawn(env,["dbus-daemon","--session","--nofork","--print-address=1"],
                  stdout=subprocess.PIPE,stderr=log("dbus.log"),text=True)
        env["DBUS_SESSION_BUS_ADDRESS"]=startup_line(bus)
        session=connect(env["DBUS_SESSION_BUS_ADDRESS"])
        bus_ref=("org.a11y.Bus","/org/a11y/bus")
        call(session,bus_ref,PROPERTIES,"Set",GLib.Variant("(ssv)",("org.a11y.Status","IsEnabled",GLib.Variant("b",True))))
        env["AT_SPI_BUS_ADDRESS"]=call(session,bus_ref,"org.a11y.Bus","GetAddress")[0]
        access=connect(env["AT_SPI_BUS_ADDRESS"])
        children(access,REGISTRY)
        spawn(env,[wm,"--compositor=off","--replace"],stdout=log("wm.log"),stderr=subprocess.STDOUT)
        wait(lambda:"# 0x" in run(env,"xprop","-root","_NET_SUPPORTING_WM_CHECK",required=False),"private WM")

        # Invalid ordinary launch grammar must fail before host/window.
        invalid=[[str(PACKAGE),str(PACKAGE)],["file://"+str(PACKAGE)], [str(PACKAGE/"campaign.sqlite")],
                 ["--open"],["/tmp/control\nname.campaign"],[b"/tmp/nonutf-\xff.campaign"]]
        for i,args in enumerate(invalid):
            case,wire,_=case_env(f"invalid-{i}")
            result=subprocess.run([NATIVE,*args],env=case,capture_output=True,timeout=10)
            assert result.returncode==2 and b"Campaign Manager:" in result.stderr,result.stderr
            assert not wire.exists() and not window("Campaign Manager")
        # Real explicit relative path with a leading ../ preserved in UI and RPC.
        relative="../"+PACKAGE.name
        run_case("direct-relative",NATIVE,["--open",relative],CALLER,str(CALLER)+"/"+relative)
        run_case("gio-literal",NATIVE,[str(PACKAGE)],CALLER,str(PACKAGE),via_gio=True)
        second=WORK/"second.campaign";second.mkdir()
        case,wire,token=case_env("gio-multiple")
        multiple=spawn(case,["gio","launch",WORK/"local.desktop",PACKAGE,second],cwd=CALLER,
                       stdout=log("gio-multiple.log"),stderr=subprocess.STDOUT,start_new_session=True)
        assert multiple.wait(timeout=10)==0
        def multiple_rejected():
            pid=native_identity(wire,token,NATIVE)
            if pid is not None:
                register_owned(pid,token,NATIVE)
                raise RuntimeError("Multiple launch unexpectedly started an owned host")
            if register_owned_window_if_present(token,NATIVE):
                raise RuntimeError("Multiple launch unexpectedly showed an owned window")
            return "Launch accepts one campaign folder" in (OUT/"gio-multiple.log").read_text()
        wait(multiple_rejected,"GIO multiple candidate rejection")
        assert not wire.exists() and not window("Campaign Manager")
        # Actual real-window Rune tooling must not treat its input filename as
        # a launch path. No Open click here.
        script=WORK/"tooling-input.campaign"
        script.write_text(json.dumps(dict(events=[dict(t=.5,type="move",x=20,y=20,window="gm")])))
        run_case("window-tooling",NATIVE,["--window-script",str(script)],CALLER,"",should_open=False)
        fixture_binary=os.environ.get("CAMPAIGN_LAUNCH_FIXTURE_NATIVE")
        if fixture_binary:
            run_case("development-fixture-suppressed",Path(fixture_binary).resolve(),[str(PACKAGE)],CALLER,str(PACKAGE),
                     fixture=WORK/"must-not-seed.campaign")
        # Actual headless Rune developer input filename ending .campaign, no
        # candidate or implicit Open. Release parser gating has unit coverage.
        case,wire,_=case_env("headless-tooling")
        for key in ("DISPLAY","AT_SPI_BUS_ADDRESS","DBUS_SESSION_BUS_ADDRESS"):
            case.pop(key,None)
        target=OUT/"headless-tooling.json"
        subprocess.run([NATIVE,"--realtime","--window","gm","--script",script,"--at","1.5","--tree",target],
                       env=case,stdout=log("headless-tooling.log"),stderr=subprocess.STDOUT,check=True,timeout=45)
        rows=json.loads(target.read_text())["elements"]
        assert any(e.get("key")=="open-path" and e.get("text")=="" for e in rows)
        assert not sent(read_wire(wire),"campaign.open")
        assert not any(private.rglob("mimeapps.list"))
    finally:
        for fd in reversed(OWNED_PIDFDS):
            if not select.select([fd],[],[],0)[0]:
                try:
                    signal.pidfd_send_signal(fd,signal.SIGTERM)
                except ProcessLookupError:
                    pass
                if not select.select([fd],[],[],5)[0]:
                    try:
                        signal.pidfd_send_signal(fd,signal.SIGKILL)
                    except ProcessLookupError:
                        pass
            os.close(fd)
        for p in reversed(PROCESSES):
            if p.poll() is None:
                p.terminate()
        for p in reversed(PROCESSES):
            try:
                p.wait(timeout=8)
            except subprocess.TimeoutExpired:
                p.kill()
                p.wait()
        for handle in LOGS:
            handle.close()

print("Actual private X11/AT-SPI explicit launch candidate and local gio launcher verified:",OUT)
