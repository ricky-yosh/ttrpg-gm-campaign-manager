#!/usr/bin/python3
"""Actual cross-paragraph plain-text selection and clipboard; private synthetic X11 only."""
import hashlib, json, os, select, subprocess, sys, tempfile, time
from pathlib import Path
if os.environ.get("CAMPAIGN_PLAIN_COPY_PROXY"):
    with subprocess.Popen([os.environ["CAMPAIGN_REAL_HOST"],"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True) as child, open(os.environ["CAMPAIGN_PLAIN_COPY_WIRE"],"w",buffering=1) as log:
        try:
            for line in sys.stdin:
                req=json.loads(line)
                log.write(json.dumps(dict(method=req["method"],phase="sent",params=req["params"]))+"\n")
                child.stdin.write(line);child.stdin.flush()
                response=child.stdout.readline()
                if not response:break
                row=json.loads(response)
                log.write(json.dumps(dict(method=req["method"],phase="ack",ok="result" in row,result=row.get("result")))+"\n")
                sys.stdout.write(response);sys.stdout.flush()
        finally:
            child.stdin.close()
    sys.exit()

if os.environ.get("CAMPAIGN_READ_PLAIN_COPY"):
    import gi
    gi.require_version("Gtk", "3.0")
    from gi.repository import Gtk, Gdk
    clipboard=Gtk.Clipboard.get(Gdk.SELECTION_CLIPBOARD)
    success,targets=clipboard.wait_for_targets()
    print(json.dumps(dict(text=clipboard.wait_for_text(),targets=[a.name() for a in targets] if success else [],image=clipboard.wait_is_image_available()),ensure_ascii=False))
    sys.exit()

from gi.repository import Gio, GLib
from presenter_mode_proof import return_gm_after_play

APP=Path(__file__).resolve().parent.parent
HOST=Path(os.environ.get("CAMPAIGN_HOST",APP.parent.parent/"target/debug/campaign")).resolve()
NATIVE=Path(os.environ.get("CAMPAIGN_NATIVE_BIN",APP/"target/debug/campaign-native")).resolve()
OUT=Path(sys.argv[1]).resolve() if len(sys.argv)>1 else Path(tempfile.mkdtemp(prefix="native-plain-copy-"))
OUT.mkdir(parents=True,exist_ok=True)
PACKAGE=Path(tempfile.mkdtemp(prefix="synthetic-",dir=OUT))/"synthetic.campaign"
WIRE=OUT/"wire.jsonl"
HASHES={name:hashlib.file_digest(path.open("rb"),"sha256").hexdigest() for name,path in (("host",HOST),("native",NATIVE))}
FIRST="PRIVATE alpha trail"
SECOND="second βeta finish"
THIRD="PRIVATE third paragraph"
FOURTH="fourth paragraph"
LOCAL_FIRST="PRIVATE changed alpha trail"
OTHER_FIRST="PRIVATE other owner only"
NOTE=[
    {"type":"p","children":[{"text":"PRIVATE ","bold":True},{"text":"alpha trail","italic":True}]},
    {"type":"p","children":[{"text":SECOND,"underline":True,"code":False}]},
    {"type":"p","children":[{"text":"PRIVATE UNKNOWN MARK","future":{"keep":[None,2]}}]},
    {"type":"p","children":[{"text":THIRD,"strikethrough":True}]},
    {"type":"p","children":[{"text":FOURTH}]},
    {"type":"futureWidget","children":[{"text":"PRIVATE OPAQUE"}],"metadata":{"keep":True}},
    {"type":"p","children":[{"text":""}]},
    {"type":"p","children":[{"type":"a","url":"https://example.invalid","children":[{"text":"PRIVATE LINK"}]}]},
    {"type":"p","metadata":{"retained":True},"children":[{"text":"PRIVATE METADATA"}]},
]
OTHER_NOTE=[{"type":"p","children":[{"text":OTHER_FIRST}]},{"type":"p","children":[{"text":"second owner sentence","bold":True}]}]
def seed():
    with subprocess.Popen([HOST,"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True) as p:
        rev=serial=0
        def call(method,**params):
            nonlocal rev,serial
            serial+=1;p.stdin.write(json.dumps(dict(jsonrpc="2.0",id=serial,method=method,params=params))+"\n");p.stdin.flush()
            row=json.loads(p.stdout.readline());assert row["id"]==serial and "result" in row,row
            result=row["result"];rev=result.get("revision",rev) if isinstance(result,dict) else rev;return result
        def edit(method,**params):return call(method,expectedRevision=rev,**params)
        cid=edit("campaign.new",name="Synthetic private range copy")["campaign"]["id"]
        source=edit("npc.create",name="Public copy guide")["npc"]
        other=edit("npc.create",name="Other public guide")["npc"]
        source["presentation"]["playerDescription"]="Public held greeting"
        source["presentation"]["relationships"]=[{"targetId":other["id"],"label":"PRIVATE exact other"}]
        source=edit("npc.update",npcId=source["id"],presentation=source["presentation"],notes=NOTE)["npc"]
        other=edit("npc.update",npcId=other["id"],notes=OTHER_NOTE)["npc"]
        edit("campaign.save",path=str(PACKAGE))
        ws=call("workspace.status")
        def action(action):
            nonlocal ws
            ws=call("workspace.apply",campaignId=cid,expectedWorkspaceRevision=ws["workspaceRevision"],action=action)
        action(dict(kind="open",destination=dict(kind="record",recordKind="npc",recordId=source["id"])))
        pane=ws["state"]["working"]["focusedPane"]
        action(dict(kind="saveLayout"))
        baseline=call("campaign.inspect")["campaign"]
        p.stdin.close();assert p.wait(timeout=10)==0
        return cid,pane,baseline,source,other
CID,PANE,BASELINE,SOURCE,OTHER=seed()
A = "org.a11y.atspi.Accessible"
ACTION = "org.a11y.atspi.Action"
COMPONENT = "org.a11y.atspi.Component"
TEXT = "org.a11y.atspi.Text"
EDITABLE_TEXT = "org.a11y.atspi.EditableText"
PROPERTIES = "org.freedesktop.DBus.Properties"
DBUS_NAME = "org.freedesktop.DBus"
DBUS_PATH = "/org/freedesktop/DBus"
REGISTRY = ("org.a11y.atspi.Registry", "/org/a11y/atspi/accessible/root")
# AT-SPI StateType enum positions, not Rune-specific flags.
EDITABLE, ENABLED, FOCUSABLE, FOCUSED, SENSITIVE = 7, 8, 11, 12, 24
FRAME, LABEL, BUTTON, TEXT_ENTRY = 23, 29, 43, 79
PROCESSES = []
LOGS = []


def connect(address):
    flags = Gio.DBusConnectionFlags.AUTHENTICATION_CLIENT | Gio.DBusConnectionFlags.MESSAGE_BUS_CONNECTION
    return Gio.DBusConnection.new_for_address_sync(address, flags, None, None)


def call(connection, ref, interface, method, args=None, timeout=3000):
    return connection.call_sync(*ref, interface, method, args, None,
                                Gio.DBusCallFlags.NONE, timeout, None).unpack()


def properties(connection, ref, interface):
    return call(connection, ref, PROPERTIES, "GetAll", GLib.Variant("(s)", (interface,)))[0]


def set_property(connection, ref, interface, key, value):
    return call(connection, ref, PROPERTIES, "Set", GLib.Variant("(ssv)", (interface, key, value)))


def children(connection, ref):
    return [tuple(x) for x in call(connection, ref, A, "GetChildren")[0]]


def state(connection, ref):
    words = call(connection, ref, A, "GetState")[0]
    return [32 * w + bit for w, word in enumerate(words) for bit in range(32) if word & (1 << bit)]


def node(connection, ref):
    props = properties(connection, ref, A)
    interfaces = call(connection, ref, A, "GetInterfaces")[0]
    row = dict(ref=list(ref), name=props.get("Name", ""), description=props.get("Description", ""),
               id=props.get("AccessibleId", ""), role=call(connection, ref, A, "GetRole")[0],
               states=state(connection, ref), interfaces=interfaces,
               attributes=call(connection, ref, A, "GetAttributes")[0])
    if ACTION in interfaces:
        n = properties(connection, ref, ACTION)["NActions"]
        assert 0 <= n <= 32, n
        row["actions"] = [call(connection, ref, ACTION, "GetName", GLib.Variant("(i)", (i,)))[0]
                          for i in range(n)]
    if TEXT in interfaces:
        row["text"] = call(connection, ref, TEXT, "GetText", GLib.Variant("(ii)", (0, -1)))[0]
    if "org.a11y.atspi.Value" in interfaces:
        row["value"] = properties(connection, ref, "org.a11y.atspi.Value")
    return row


def pick(rows, accessible_id):
    found = [row for row in rows if row["id"] == accessible_id]
    assert len(found) == 1, (accessible_id, found)
    return found[0]


def do_click(connection, row):
    assert row["name"], row
    assert row["role"] in (BUTTON,37,62) and ENABLED in row["states"] and "click" in row.get("actions", []), row
    index = row["actions"].index("click")
    assert call(connection, tuple(row["ref"]), ACTION, "DoAction", GLib.Variant("(i)", (index,)))[0]


def wait(fn, seconds=15):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        try:
            if value := fn(): return value
        except (GLib.Error, AssertionError, KeyError, IndexError, json.JSONDecodeError): pass
        time.sleep(.1)
    raise AssertionError("Timed out waiting for native accessibility/UI transition")


def wire_count(method, *, sent=False):
    if not WIRE.exists():
        return 0
    return sum(row["method"] == method and
               (row["phase"] == "sent" if sent else row["phase"] == "ack" and row.get("ok"))
               for row in (json.loads(x) for x in WIRE.read_text().splitlines() if x.endswith("}")))


def launch(env, argv, **kwargs):
    p = subprocess.Popen(argv, env=env, **kwargs)
    PROCESSES.append(p)
    return p


def startup_line(process):
    ready, _, _ = select.select([process.stdout], [], [], 10)
    assert ready, f"Startup timed out: {process.args[0]}"
    line = process.stdout.readline().strip()
    assert line, f"Startup output missing: {process.args[0]}"
    return line


def open_log(name):
    f = (OUT / name).open("w")
    LOGS.append(f)
    return f


def run(env, *argv, required=True):
    return subprocess.run([str(a) for a in argv], env=env, text=True, stdout=subprocess.PIPE,
                          stderr=subprocess.DEVNULL, check=required, timeout=15).stdout.strip()


def native_windows(connection, app_ref):
    return {properties(connection, ref, A)["Name"]: ref for ref in children(connection, app_ref)}


def proof():
    # Private temporary XDG dirs and bus; no global accessibility setting or user profile changes.
    with tempfile.TemporaryDirectory(prefix="campaign-a11y-",ignore_cleanup_errors=True) as private:
        runtime = Path(private)
        for name in ("runtime", "cache", "config", "data"):
            (runtime / name).mkdir(mode=0o700)
        env = dict(os.environ, XDG_RUNTIME_DIR=str(runtime / "runtime"),
                   XDG_CACHE_HOME=str(runtime / "cache"), XDG_CONFIG_HOME=str(runtime / "config"),
                   XDG_DATA_HOME=str(runtime / "data"), GSETTINGS_BACKEND="memory", NO_AT_BRIDGE="0")
        for name in ("DISPLAY", "WAYLAND_DISPLAY", "WAYLAND_SOCKET", "XAUTHORITY",
                     "AT_SPI_BUS_ADDRESS", "DBUS_SESSION_BUS_ADDRESS", "DBUS_STARTER_ADDRESS",
                     "DBUS_STARTER_BUS_TYPE", "CAMPAIGN_DEVELOPMENT_FIXTURE_PATH"):
            env.pop(name, None)
        xvfb = os.environ.get("CAMPAIGN_XVFB", "Xvfb")
        xdotool = os.environ.get("CAMPAIGN_XDOTOOL", "xdotool")
        wm = os.environ.get("CAMPAIGN_X11_WM", "xfwm4")

        def xdo(*args, required=True):
            return run(env, xdotool, *args, required=required)

        def window(title):
            return next(iter(xdo("search", "--onlyvisible", "--name", f"^{title}$", required=False).splitlines()), None)

        def capture(wid, name):
            run(env, "import", "-window", wid, str(OUT / (name + ".png")))

        try:
            x = launch(env, [xvfb, "-displayfd", "1", "-screen", "0", "3200x2300x24", "-nolisten", "tcp", "-ac"],
                       stdout=subprocess.PIPE, stderr=open_log("xvfb.log"), text=True)
            display = startup_line(x)
            assert display.isdigit(), "Xvfb did not allocate a private display"
            env["DISPLAY"] = ":" + display
            b = launch(env, ["dbus-daemon", "--session", "--nofork", "--print-address=1"],
                       stdout=subprocess.PIPE, stderr=open_log("dbus.log"), text=True)
            env["DBUS_SESSION_BUS_ADDRESS"] = startup_line(b)
            session = connect(env["DBUS_SESSION_BUS_ADDRESS"])
            bus_ref = ("org.a11y.Bus", "/org/a11y/bus")
            set_property(session, bus_ref, "org.a11y.Status", "IsEnabled", GLib.Variant("b", True))
            env["AT_SPI_BUS_ADDRESS"] = call(session, bus_ref, "org.a11y.Bus", "GetAddress")[0]
            access = connect(env["AT_SPI_BUS_ADDRESS"])
            # Activate the registry before launching the native adapter.
            children(access, REGISTRY)
            launch(env, [wm, "--compositor=off", "--replace"], stdout=open_log("wm.log"), stderr=subprocess.STDOUT)
            wait(lambda: "# 0x" in run(env, "xprop", "-root", "_NET_SUPPORTING_WM_CHECK", required=False))
            env.update(CAMPAIGN_HOST=str(Path(__file__).resolve()), CAMPAIGN_REAL_HOST=str(HOST), CAMPAIGN_PLAIN_COPY_PROXY="1", CAMPAIGN_PLAIN_COPY_WIRE=str(WIRE))
            native = launch(env, [NATIVE, str(PACKAGE)], stdout=open_log("native.log"), stderr=subprocess.STDOUT)
            gm_wid = wait(lambda: window("Campaign Manager"))
            xdo("windowsize", gm_wid, 1900, 2100)
            xdo("windowmove", gm_wid, 10, 10)
            xdo("windowactivate", "--sync", gm_wid)

            def registered():
                # Ignore WM or other helper accessibles; inspect only the exact native process.
                for ref in children(access, REGISTRY):
                    pid = call(access, (DBUS_NAME, DBUS_PATH), DBUS_NAME, "GetConnectionUnixProcessID",
                               GLib.Variant("(s)", (ref[0],)))[0]
                    if pid == native.pid:
                        return ref
                return None

            app_ref = wait(registered)
            gm_ref = wait(lambda: native_windows(access, app_ref).get("Campaign Manager"))
            def light_rows():
                found=[]
                def descend(ref):
                    props=properties(access,ref,A)
                    found.append(dict(ref=ref,id=props.get("AccessibleId",""),name=props.get("Name","")))
                    for child in children(access,ref):descend(child)
                descend(gm_ref)
                return found
            def rows():return wait(light_rows)
            def keyed(key):return wait(lambda:node(access,tuple(pick(rows(),key)["ref"])))
            def click(key):
                r=wait(lambda:r if (r:=keyed(key)) and ENABLED in r["states"] else None)
                do_click(access,r)
            def exists(key): return any(r["id"]==key for r in rows())
            def enabled(key): return exists(key) and ENABLED in keyed(key)["states"]
            def replace(key,value):
                r=keyed(key);assert EDITABLE in r["states"],r
                assert call(access,tuple(r["ref"]),COMPONENT,"GrabFocus")[0]
                wait(lambda:FOCUSED in keyed(key)["states"])
                xdo("key","ctrl+a");time.sleep(.15)
                if value:xdo("type","--clearmodifiers",value)
                else:xdo("key","BackSpace")
                wait(lambda:keyed(key).get("text")==value)
            def public_tree(ref):
                found=[]
                def walk(r):
                    props=properties(access,r,A)
                    info=dict(name=props.get("Name",""),id=props.get("AccessibleId",""),states=state(access,r))
                    interfaces=call(access,r,A,"GetInterfaces")[0]
                    if TEXT in interfaces:info["text"]=call(access,r,TEXT,"GetText",GLib.Variant("(ii)",(0,-1)))[0]
                    found.append(info)
                    for child in children(access,r):walk(child)
                walk(ref)
                return found
            def player_text(ref):
                tree=public_tree(ref)
                assert all(EDITABLE not in r["states"] for r in tree),tree
                content=json.dumps(tree,ensure_ascii=False)
                assert "PRIVATE" not in content,content
                return content
            def read_default():return exists("npc-edit") and not exists("npc-identity-name")
            def gm_text():return " ".join(r.get("name","") for r in rows())
            def no_mutation():
                assert wire_count("npc.update",sent=True)==0 and wire_count("campaign.save",sent=True)==0
            def wire():return [json.loads(x) for x in WIRE.read_text().splitlines() if x.endswith("}")]
            def ws_actions():return [r["params"]["action"] for r in wire() if r["phase"]=="sent" and r["method"]=="workspace.apply"]
            def latest_ws():
                return next(r["result"] for r in reversed(wire()) if r["phase"]=="ack" and r["method"] in ("workspace.status","workspace.apply") and r["ok"])
            def focused():
                ws=latest_ws();root=ws["state"]["working"]["tree"]
                assert root["kind"]=="pane"
                return next(t["destination"] for t in root["tabs"] if t["id"]==root["activeTab"])
            def expect_record(kind,id):
                wait(lambda:focused()==dict(kind="record",recordKind=kind,recordId=id),20)
            clipboard_records=[]
            def board(expected,label):
                read_env=dict(env,CAMPAIGN_READ_PLAIN_COPY="1")
                read_env.pop("CAMPAIGN_PLAIN_COPY_PROXY",None)
                actual=json.loads(run(read_env,"/usr/bin/python3",Path(__file__).resolve()))
                clipboard_records.append(dict(label=label,**actual))
                (OUT/"clipboard.json").write_text(json.dumps(clipboard_records,ensure_ascii=False,indent=2))
                assert actual["text"]==expected,(label,actual,expected)
                assert actual["targets"] and not actual["image"],actual
                assert all("html" not in t.lower() and not t.lower().startswith("image/") and "uri" not in t.lower() for t in actual["targets"]),actual
                return actual
            def prefix_key(prefix):
                return wait(lambda:next((r["id"] for r in rows() if r["id"].startswith(prefix)),None))
            def extents(key):
                r=keyed(key)
                return call(access,tuple(r["ref"]),COMPONENT,"GetExtents",GLib.Variant("(u)",(0,)))[0]
            def point(key,side):
                x,y,w,h=extents(key)
                assert w>10 and h>0,(key,x,y,w,h)
                return int(x+2 if side=="start" else x+w-2),int(y+h/2)
            def drag(a,b):
                xdo("mousemove",*a);xdo("mousedown",1);time.sleep(.15)
                xdo("mousemove",*b);time.sleep(.35);xdo("mouseup",1);time.sleep(.25)
            def physical_at(p):
                xdo("mousemove",*p);xdo("click",1);time.sleep(.15)
            def copy_key():
                xdo("key","ctrl+c");time.sleep(.4)
            def compare(a,b):
                assert subprocess.run(["compare","-metric","AE",str(OUT/(a+".png")),str(OUT/(b+".png")),"null:"],capture_output=True,text=True).returncode==0
            def begin():
                click("npc-edit");wait(lambda:enabled("npc-notes-copy-open"))
            def open_copy():
                click("npc-notes-copy-open")
                wait(lambda:exists("npc-notes-copy-close") and not exists("npc-notes-leaf-0-c0"))
                time.sleep(.3)
                assert exists("npc-notes-copy-close") and not exists("npc-notes-leaf-0-c0")
                return prefix_key("npc-notes-copy-run-0-")
            def close_copy():
                click("npc-notes-copy-close")
                wait(lambda:exists("npc-notes-leaf-0-c0") and not exists("npc-notes-copy-close"))
            wait(lambda:enabled("open-campaign"));click("open-campaign")
            wait(lambda:wire_count("campaign.open")==1 and read_default())
            expect_record("npc",SOURCE["id"])
            assert not exists("npc-notes-copy-open")
            click("stage-npc");wait(lambda:wire_count("presentation.stage")==1)
            click("play");wait(lambda:wire_count("presentation.play")==1)
            player_wid=wait(lambda:window("Player preview"))
            player_ref=wait(lambda:native_windows(access,app_ref).get("Player preview"))
            xdo("windowmove",player_wid,2000,30);xdo("windowactivate","--sync",gm_wid)
            return_gm_after_play(access,gm_ref)
            click("pause");wait(lambda:wire_count("presentation.pause")==1)
            wait(lambda:"Public copy guide" in player_text(player_ref) and "Public held greeting" in player_text(player_ref))
            capture(player_wid,"held-before")
            begin();group=open_copy()
            p0=prefix_key("npc-notes-copy-para-0-");p1=prefix_key("npc-notes-copy-para-1-")
            p3=prefix_key("npc-notes-copy-para-3-");p4=prefix_key("npc-notes-copy-para-4-")
            assert exists(prefix_key("npc-notes-copy-barrier-2-")) and exists(prefix_key("npc-notes-copy-barrier-5-"))
            assert "PRIVATE UNKNOWN MARK" not in gm_text() and "PRIVATE OPAQUE" not in gm_text()
            assert not exists("npc-notes-leaf-0-c0")
            capture(gm_wid,"copy-mode")
            drag(point(p0,"start"),point(p1,"end"));copy_key()
            board(FIRST+"\n"+SECOND,"pointer-full")
            capture(gm_wid,"pointer-selected")
            # Physical keyboard, starting at exact group head, then extending
            # through the first paragraph into the second at interior bytes.
            physical_at(point(p0,"start"))
            xdo("key","ctrl+Home")
            xdo("key","--repeat",8,"Right")
            xdo("key","--repeat",len(FIRST)-8+1+8,"shift+Right")
            copy_key()
            board(FIRST[8:]+"\n"+SECOND[:8],"keyboard-interior")
            capture(gm_wid,"keyboard-interior")
            # Ctrl+A is scoped to one canonical run, not the opaque barrier
            # or any subsequent paragraph. Copy mode cannot paste.
            xdo("key","ctrl+a");copy_key()
            board(FIRST+"\n"+SECOND,"first-run-all")
            xdo("key","ctrl+v");time.sleep(.4)
            copy_key();board(FIRST+"\n"+SECOND,"paste-ignored")
            drag(point(p3,"start"),point(p4,"end"));copy_key()
            board(THIRD+"\n"+FOURTH,"second-run-pointer")
            capture(gm_wid,"second-run-selected")
            # A clean local modal remount retires the selection authority;
            # closing it cannot resurrect the old selection mode.
            click("command-search-open");wait(lambda:exists("palette-input"))
            xdo("key","Escape");wait(lambda:not exists("palette-input"))
            wait(lambda:exists("npc-notes-copy-open") and not exists("npc-notes-copy-close"))
            fresh=open_copy()
            assert fresh!=group
            close_copy()
            replace("npc-notes-leaf-0-c0","PRIVATE changed ")
            group=open_copy();p0=prefix_key("npc-notes-copy-para-0-")
            physical_at(point(p0,"start"));xdo("key","ctrl+a");copy_key()
            board(LOCAL_FIRST+"\n"+SECOND,"local-draft")
            capture(gm_wid,"local-draft-copy")
            close_copy()
            assert keyed("npc-notes-leaf-0-c0")["text"]=="PRIVATE changed "
            click("discard");wait(read_default)
            assert "PRIVATE changed" not in gm_text()
            begin();open_copy()
            # Clean navigation from an open copy surface must retire its
            # selection lease and never mount the old note under another ID.
            prior=wire_count("workspace.apply",sent=True)
            click("npc-link-relationships-0")
            expect_record("npc",OTHER["id"]);wait(read_default)
            assert wire_count("workspace.apply",sent=True)==prior+1
            assert not exists("npc-notes-copy-close")
            begin();open_copy();p0=prefix_key("npc-notes-copy-para-0-")
            physical_at(point(p0,"start"));xdo("key","ctrl+a");copy_key()
            board(OTHER_FIRST+"\nsecond owner sentence","other-owner")
            capture(gm_wid,"other-owner-copy")
            close_copy();click("discard");wait(read_default)
            click("workspace-back");expect_record("npc",SOURCE["id"]);wait(read_default)
            assert not exists("npc-notes-copy-close")
            capture(player_wid,"held-after");compare("held-before","held-after")
            assert "Public copy guide" in player_text(player_ref)
            no_mutation()
            begin();open_copy()
            p0=prefix_key("npc-notes-copy-para-0-")
            physical_at(point(p0,"start"));xdo("key","ctrl+a");copy_key()
            board(FIRST+"\n"+SECOND,"before-stop")
            click("stop");wait(lambda:wire_count("presentation.stop")==1 and not window("Player preview"))
            wait(lambda:not exists("npc-notes-copy-close"))
            board(FIRST+"\n"+SECOND,"after-stop-clipboard-unchanged")
            capture(gm_wid,"stop-revoked")
        except Exception:
            try:
                capture(gm_wid,"failed-state")
                (OUT/"failed-rows.json").write_text(json.dumps(rows(),indent=2))
            except Exception:pass
            raise
        finally:
            for p in reversed(PROCESSES):
                if p.poll() is None:p.terminate()
            for p in reversed(PROCESSES):
                try:p.wait(timeout=8)
                except subprocess.TimeoutExpired:p.kill();p.wait()
            for f in LOGS:f.close()
proof()

def rpc(*queries):
    rows=[json.loads(x) for x in subprocess.check_output([HOST,"run"],text=True,input="".join(json.dumps(dict(method=m,params=p))+"\n" for m,p in queries)).splitlines()]
    assert all("result" in row for row in rows),rows
    return [r["result"] for r in rows]
opened,whole,source,other,public,presenter,live,workspace=rpc(
    ("campaign.open",dict(path=str(PACKAGE),expectedRevision=0)),("campaign.inspect",{}),
    ("npc.get",dict(npcId=SOURCE["id"])),("npc.get",dict(npcId=OTHER["id"])),
    ("presentation.npc",dict(npcId=SOURCE["id"])),("presentation.status",{}),("presentation.live",{}),("workspace.status",{}))
assert whole["campaign"]==BASELINE
assert source["npc"]==SOURCE and other["npc"]==OTHER
assert source["npc"]["notes"]==NOTE and other["npc"]["notes"]==OTHER_NOTE
assert public==dict(kind="npc",name="Public copy guide",description="Public held greeting",portraitUrl=None)
assert presenter["status"]=="stopped" and live is None
root=workspace["state"]["working"]["tree"]
assert root["kind"]=="pane" and next(t["destination"] for t in root["tabs"] if t["id"]==root["activeTab"])==dict(kind="record",recordKind="npc",recordId=SOURCE["id"])
wire=[json.loads(x) for x in WIRE.read_text().splitlines()]
assert len(wire)%2==0
for a,b in zip(wire[::2],wire[1::2]):
    assert a["phase"]=="sent" and b["phase"]=="ack" and a["method"]==b["method"] and b["ok"],(a,b)
sent=wire[::2];calls=[r["method"] for r in sent]
desc,=rpc(("system.describe",{}))
allowed={"campaign.open","workspace.apply","presentation.stage","presentation.play","presentation.pause","presentation.stop","presentation.heartbeat","recovery.autoCheckpoint"}
mutations=[m for m in calls if m in desc["mutations"]]
assert set(mutations)<=allowed,mutations
for method,num in (("campaign.open",1),("presentation.stage",1),("presentation.play",1),("presentation.pause",1),("presentation.stop",1)):
    assert mutations.count(method)==num,(method,mutations)
actions=[r["params"]["action"] for r in sent if r["method"]=="workspace.apply"]
assert actions==[
    dict(kind="open",destination=dict(kind="record",recordKind="npc",recordId=OTHER["id"]),paneId=PANE),
    dict(kind="navigate",direction="back",disposition=None)],actions
(OUT/"report.json").write_text(json.dumps(dict(hashes=HASHES,source=SOURCE["id"],other=OTHER["id"],workspace_actions=actions,wire_methods=calls,clipboard=json.loads((OUT/"clipboard.json").read_text())),ensure_ascii=False,indent=2))
print("PASS actual private plain-text range clipboard, exact marks and unknown barriers, no record writes",OUT)
