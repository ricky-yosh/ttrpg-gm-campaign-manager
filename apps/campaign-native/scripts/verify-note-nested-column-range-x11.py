#!/usr/bin/python3
"""Actual explicit same-nested-column range replacement and deletion; private synthetic X11 only."""
import hashlib, json, os, select, subprocess, sys, tempfile, time
from pathlib import Path
if os.environ.get("CAMPAIGN_RANGE_DELETE_PROXY"):
    with subprocess.Popen([os.environ["CAMPAIGN_REAL_HOST"],"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True) as child, open(os.environ["CAMPAIGN_RANGE_DELETE_WIRE"],"w",buffering=1) as log:
        try:
            for line in sys.stdin:
                req=json.loads(line)
                log.write(json.dumps(dict(id=req.get("id"),method=req["method"],phase="sent",params=req["params"]))+"\n")
                child.stdin.write(line);child.stdin.flush()
                response=child.stdout.readline()
                if not response:break
                row=json.loads(response)
                log.write(json.dumps(dict(id=row.get("id"),method=req["method"],phase="ack",ok="result" in row,result=row.get("result"),error=row.get("error")))+"\n")
                sys.stdout.write(response);sys.stdout.flush()
        finally:
            child.stdin.close()
    sys.exit()

if os.environ.get("CAMPAIGN_SYNTHETIC_DELETE_CLIPBOARD"):
    import gi
    gi.require_version("Gtk","3.0")
    from gi.repository import Gtk,Gdk
    clipboard=Gtk.Clipboard.get(Gdk.SELECTION_CLIPBOARD)
    clipboard.set_text(sys.argv[1],-1)
    Gdk.Display.get_default().sync()
    print("ready",flush=True)
    Gtk.main()
    sys.exit()

if os.environ.get("CAMPAIGN_READ_DELETE_CLIPBOARD"):
    import gi
    gi.require_version("Gtk","3.0")
    from gi.repository import Gtk,Gdk
    clipboard=Gtk.Clipboard.get(Gdk.SELECTION_CLIPBOARD)
    success,targets=clipboard.wait_for_targets()
    print(json.dumps(dict(text=clipboard.wait_for_text(),targets=sorted(a.name() for a in targets) if success else [],image=clipboard.wait_is_image_available()),ensure_ascii=False))
    sys.exit()

from gi.repository import Gio, GLib
APP=Path(os.environ.get("CAMPAIGN_NATIVE_APP", Path(__file__).resolve().parents[1])).resolve()
sys.path.insert(0, str(APP / "scripts"))
from presenter_mode_proof import return_gm_after_play
HOST=Path(os.environ.get("CAMPAIGN_HOST",APP.parent.parent/"target/debug/campaign")).resolve()
NATIVE=Path(os.environ.get("CAMPAIGN_NATIVE_BIN",APP/"target/debug/campaign-native")).resolve()
OUT=Path(sys.argv[1]).resolve() if len(sys.argv)>1 else Path(tempfile.mkdtemp(prefix="native-nested-column-range-"))
OUT.mkdir(parents=True,exist_ok=True)
PACKAGE=Path(tempfile.mkdtemp(prefix="synthetic-",dir=OUT))/"synthetic.campaign"
WIRE=OUT/"wire.jsonl"
HASHES={name:hashlib.file_digest(path.open("rb"),"sha256").hexdigest() for name,path in (("host",HOST),("native",NATIVE))}
VERIFIER=Path(__file__).resolve()
VERIFIER_SHA256=hashlib.file_digest(VERIFIER.open("rb"),"sha256").hexdigest()
PATHS={"host":str(HOST),"native":str(NATIVE),"verifier":str(VERIFIER)}
START_PREFIX="left α"
END_PREFIX="END β"
SENTINEL="SYNTHETIC clipboard retained α"
REMOVED="XCUT\nEND β"
RESULT="left α tail kept"
NESTED_PARENT_LABEL="Block 2 / Column 1 / Block 2 / Column 1"
NOTE=[
    {"type":"p","children":[{"text":"PRIVATE root before"}]},
    {"type":"column_group","metadata":{"keep":[None,7]},"gap":13,"children":[
        {"type":"column","width":"41%","extra":{"left":True},"children":[
            {"type":"p","children":[{"text":"PRIVATE outer left before"}]},
            {"type":"columnGroup","nested":{"retain":["private",None]},"spacing":9,"children":[
                {"type":"column","width":"37%","inner":{"left":True},"children":[
                    {"type":"p","children":[{"text":"left αX","bold":True},{"text":"CUT","italic":False}]},
                    {"type":"p","children":[{"text":"END β tail","underline":True},{"text":" kept","code":False}]},
                    {"type":"futureBlock","children":[{"text":"PRIVATE nested opaque barrier"}],"future":{"stay":True}},
                    {"type":"p","children":[{"text":"PRIVATE nested after barrier"}]}
                ]},
                {"type":"column","width":"63%","inner":{"right":[None,"retain"]},"children":[
                    {"type":"p","children":[{"text":"PRIVATE nested right sentinel"}]}
                ]}
            ]},
            {"type":"p","children":[{"text":"PRIVATE outer left after"}]}
        ]},
        {"type":"column","width":"59%","extra":{"right":[None,"retain"]},"children":[
            {"type":"p","children":[{"text":"PRIVATE outer right sentinel"}]}
        ]}
    ]},
    {"type":"p","children":[{"text":"PRIVATE root after"}]}
]
EXPECTED_NOTE=[
    NOTE[0],
    {"type":"column_group","metadata":{"keep":[None,7]},"gap":13,"children":[
        {"type":"column","width":"41%","extra":{"left":True},"children":[
            NOTE[1]["children"][0]["children"][0],
            {"type":"columnGroup","nested":{"retain":["private",None]},"spacing":9,"children":[
                {"type":"column","width":"37%","inner":{"left":True},"children":[
                    {"type":"p","children":[{"text":"left α","bold":True},{"text":" tail","underline":True},{"text":" kept","code":False}]},
                    NOTE[1]["children"][0]["children"][1]["children"][0]["children"][2],
                    NOTE[1]["children"][0]["children"][1]["children"][0]["children"][3]
                ]},
                NOTE[1]["children"][0]["children"][1]["children"][1]
            ]},
            NOTE[1]["children"][0]["children"][2]
        ]},
        NOTE[1]["children"][1]
    ]},
    NOTE[2]
]
OTHER_NOTE=[{"type":"p","children":[{"text":"PRIVATE other owner only","bold":True}]},{"type":"p","children":[{"text":"second owner sentence"}]}]
def seed():
    with subprocess.Popen([HOST,"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True) as p:
        rev=serial=0
        def call(method,**params):
            nonlocal rev,serial
            serial+=1;p.stdin.write(json.dumps(dict(jsonrpc="2.0",id=serial,method=method,params=params))+"\n");p.stdin.flush()
            row=json.loads(p.stdout.readline());assert row["id"]==serial and "result" in row,row
            result=row["result"];rev=result.get("revision",rev) if isinstance(result,dict) else rev;return result
        def edit(method,**params):return call(method,expectedRevision=rev,**params)
        cid=edit("campaign.new",name="Synthetic private range deletion")["campaign"]["id"]
        source=edit("npc.create",name="Public range guide")["npc"]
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
            x = launch(env, [xvfb, "-displayfd", "1", "-screen", "0", "3200x2800x24", "-nolisten", "tcp", "-ac"],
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
            env.update(CAMPAIGN_HOST=str(Path(__file__).resolve()), CAMPAIGN_REAL_HOST=str(HOST), CAMPAIGN_RANGE_DELETE_PROXY="1", CAMPAIGN_RANGE_DELETE_WIRE=str(WIRE))
            native = launch(env, [NATIVE, str(PACKAGE)], stdout=open_log("native.log"), stderr=subprocess.STDOUT)
            gm_wid = wait(lambda: window("Campaign Manager"))
            xdo("windowsize", gm_wid, 1900, 2550)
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
                # Reacquire the unique exact control immediately before every
                # dispatch; do_click rechecks its live enabled/action state.
                r=wait(lambda:r if (r:=keyed(key)) and ENABLED in r["states"] else None)
                assert r["id"]==key and r["name"],r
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
            def own():
                clipenv=dict(env,CAMPAIGN_SYNTHETIC_DELETE_CLIPBOARD="1")
                clipenv.pop("CAMPAIGN_RANGE_DELETE_PROXY",None)
                p=launch(clipenv,[sys.executable,str(Path(__file__).resolve()),SENTINEL],
                         stdout=subprocess.PIPE,stderr=open_log("clipboard-owner.log"),text=True)
                assert startup_line(p)=="ready"
                return p
            def clipboard_read():
                clipenv=dict(env,CAMPAIGN_READ_DELETE_CLIPBOARD="1")
                clipenv.pop("CAMPAIGN_RANGE_DELETE_PROXY",None)
                return json.loads(subprocess.check_output([sys.executable,str(Path(__file__).resolve())],env=clipenv,text=True,timeout=10))
            clipboard_records={}
            def unchanged_clipboard(label):
                actual=clipboard_read()
                assert actual["text"]==SENTINEL and actual["targets"] and not actual["image"],actual
                if clipboard_records:assert actual==next(iter(clipboard_records.values())),(actual,clipboard_records)
                clipboard_records[label]=actual
                (OUT/"clipboard.json").write_text(json.dumps(clipboard_records,ensure_ascii=False,indent=2))
            def prefix_key(prefix):
                return wait(lambda:next((r["id"] for r in rows() if r["id"].startswith(prefix)),None))
            def compare(a,b):
                assert subprocess.run(["compare","-metric","AE",str(OUT/(a+".png")),str(OUT/(b+".png")),"null:"],capture_output=True,text=True).returncode==0
            KEY="npc-notes-"
            def fresh_ack():
                before=wire_count("presentation.heartbeat")
                wait(lambda:wire_count("presentation.heartbeat")>before and
                     wire_count("presentation.heartbeat",sent=True)==wire_count("presentation.heartbeat"),12)
            def nclick(suffix):
                fresh_ack()
                click(KEY+suffix)
            def nkey(suffix):return keyed(KEY+suffix)
            def text_content(suffix):
                r=nkey(suffix)
                return r.get("text",r["name"])
            def no_write():
                assert wire_count("npc.update",sent=True)==0 and wire_count("campaign.save",sent=True)==0 and wire_count("workspace.apply",sent=True)==0
            def exact_original_leaves():
                expected={
                    "leaf-0-c0":"PRIVATE root before",
                    "leaf-1-c0-c0-c0":"PRIVATE outer left before",
                    "leaf-1-c0-c1-c0-c0-c0":"left αX",
                    "leaf-1-c0-c1-c0-c0-c1":"CUT",
                    "leaf-1-c0-c1-c0-c1-c0":"END β tail",
                    "leaf-1-c0-c1-c0-c1-c1":" kept",
                    "leaf-1-c0-c1-c0-c3-c0":"PRIVATE nested after barrier",
                    "leaf-1-c0-c1-c1-c0-c0":"PRIVATE nested right sentinel",
                    "leaf-1-c0-c2-c0":"PRIVATE outer left after",
                    "leaf-1-c1-c0-c0":"PRIVATE outer right sentinel",
                    "leaf-2-c0":"PRIVATE root after",
                }
                return all(exists(KEY+k) and text_content(k)==v for k,v in expected.items())
            def exact_replaced_leaves():
                expected={
                    "leaf-0-c0":"PRIVATE root before",
                    "leaf-1-c0-c0-c0":"PRIVATE outer left before",
                    "leaf-1-c0-c1-c0-c0-c0":"left α",
                    "leaf-1-c0-c1-c0-c0-c1":SENTINEL,
                    "leaf-1-c0-c1-c0-c0-c2":" tail",
                    "leaf-1-c0-c1-c0-c0-c3":" kept",
                    "leaf-1-c0-c1-c0-c2-c0":"PRIVATE nested after barrier",
                    "leaf-1-c0-c1-c1-c0-c0":"PRIVATE nested right sentinel",
                    "leaf-1-c0-c2-c0":"PRIVATE outer left after",
                    "leaf-1-c1-c0-c0":"PRIVATE outer right sentinel",
                    "leaf-2-c0":"PRIVATE root after",
                }
                return all(exists(KEY+k) and text_content(k)==v for k,v in expected.items())
            def exact_deleted_leaves():
                expected={
                    "leaf-0-c0":"PRIVATE root before",
                    "leaf-1-c0-c0-c0":"PRIVATE outer left before",
                    "leaf-1-c0-c1-c0-c0-c0":"left α",
                    "leaf-1-c0-c1-c0-c0-c1":" tail",
                    "leaf-1-c0-c1-c0-c0-c2":" kept",
                    "leaf-1-c0-c1-c0-c2-c0":"PRIVATE nested after barrier",
                    "leaf-1-c0-c1-c1-c0-c0":"PRIVATE nested right sentinel",
                    "leaf-1-c0-c2-c0":"PRIVATE outer left after",
                    "leaf-1-c1-c0-c0":"PRIVATE outer right sentinel",
                    "leaf-2-c0":"PRIVATE root after",
                }
                return (all(exists(KEY+k) and text_content(k)==v for k,v in expected.items())
                    and (read_default() or exists(KEY+"node-body-1-c0-c1-c0-c1"))
                    and not exists(KEY+"leaf-1-c0-c1-c0-c1-c0")
                    and any(r["name"]=="Unsupported content: futureBlock (UnknownNodeType) · retained unchanged" for r in rows()))
            def begin():
                click("npc-edit");wait(lambda:enabled(KEY+"copy-open"))
            COLUMN_RUN="range-open-1-0-1-0-0"
            def open_range():
                nclick("copy-open");wait(lambda:enabled(KEY+COLUMN_RUN))
                assert exists(KEY+"range-open-1-0-1-1-0"),"nested right column remains a distinct parent run"
                assert exists(KEY+"range-open-1-0-2"),"outer sibling run remains a distinct parent"
                assert exists(KEY+"range-open-1-1-0"),"outer right column remains a distinct parent"
                assert prefix_key(KEY+"copy-barrier-1-"),"opaque outer column group remains a root barrier"
                assert prefix_key(KEY+"copy-barrier-1-0-1-0-2-"),"nested opaque block remains a barrier in the exact inner column"
                nclick(COLUMN_RUN);wait(lambda:exists(KEY+"range-discard"))
                assert not exists(KEY+"copy-close") and not exists(KEY+"leaf-1-c0-c1-c0-c0-c0")
            def caret(side,prefix,index,*,check_highlight=False):
                key=prefix_key(KEY+f"range-{side}-caret-")
                row=keyed(key);assert EDITABLE not in row["states"],row
                ref=tuple(row["ref"])
                assert call(access,ref,COMPONENT,"GrabFocus")[0]
                wait(lambda:FOCUSED in state(access,ref))
                xdo("key","ctrl+Home")
                xdo("key","--repeat",len(prefix),"Right")
                wait(lambda:properties(access,ref,TEXT)["CaretOffset"]==len(prefix),4)
                if check_highlight:
                    xdo("key","shift+Right")
                    wait(lambda:call(access,ref,TEXT,"GetNSelections")[0]==1,4)
                    # Explicit noncollapsed endpoint must be refused, not
                    # silently guessed from the copied range.
                    nclick(f"range-{side}-set")
                    wait(lambda:exists(KEY+"structure-error"))
                    assert "collapsed caret" in text_content("structure-error")
                    row=keyed(key);ref=tuple(row["ref"])
                    assert call(access,ref,COMPONENT,"GrabFocus")[0]
                    wait(lambda:FOCUSED in state(access,ref))
                    xdo("key","ctrl+Home");xdo("key","--repeat",len(prefix),"Right")
                    wait(lambda:properties(access,ref,TEXT)["CaretOffset"]==len(prefix),4)
                nclick(f"range-{side}-set")
                expected=f"{side.capitalize()} set: {NESTED_PARENT_LABEL} / paragraph {index} · UTF-8 byte {len(prefix.encode('utf-8'))}"
                wait(lambda:expected in text_content(f"range-{side}-chosen"))
            def choose(check_highlight=False):
                caret("start",START_PREFIX,1,check_highlight=check_highlight)
                # This exact two-paragraph run initially selects its second
                # paragraph for End. The opaque following sibling is a barrier.
                end_key=prefix_key(KEY+"range-end-caret-")
                assert end_key.endswith("-1") and exists(KEY+"range-end-next") and not enabled(KEY+"range-end-next")
                caret("end",END_PREFIX,2)
                assert enabled(KEY+"range-review-delete")
            def reviewed():
                assert not exists(KEY+"range-replacement")
                nclick("range-review-delete")
                wait(lambda:exists(KEY+"range-confirm-delete"))
                assert not exists(KEY+"range-confirm") and exists(KEY+"range-delete-review")
                assert text_content("range-removed")==REMOVED,(text_content("range-removed"),REMOVED)
                assert text_content("range-result")==RESULT,(text_content("range-result"),RESULT)
                no_write()
            wait(lambda:enabled("open-campaign"));click("open-campaign")
            wait(lambda:wire_count("campaign.open")==1 and read_default())
            expect_record("npc",SOURCE["id"])
            click("stage-npc");wait(lambda:wire_count("presentation.stage")==1)
            click("play");wait(lambda:wire_count("presentation.play")==1)
            player_wid=wait(lambda:window("Player preview"))
            player_ref=wait(lambda:native_windows(access,app_ref).get("Player preview"))
            xdo("windowmove",player_wid,2000,30);xdo("windowactivate","--sync",gm_wid)
            return_gm_after_play(access,gm_ref)
            click("pause");wait(lambda:wire_count("presentation.pause")==1)
            wait(lambda:"Public range guide" in player_text(player_ref) and "Public held greeting" in player_text(player_ref))
            capture(player_wid,"held-before")
            helper=own()
            unchanged_clipboard("before")
            begin();wait(exact_original_leaves);capture(gm_wid,"original-edit")
            open_range();choose(check_highlight=True)
            capture(gm_wid,"exact-endpoints")
            assert not exists(KEY+"range-confirm-delete")
            # Paste the synthetic clipboard payload into this exact nested range,
            # inspect the complete candidate, then exercise local Apply/Undo/Redo.
            nclick("range-paste")
            wait(lambda:exists(KEY+"range-replacement") and text_content("range-replacement")==SENTINEL)
            nclick("range-review");wait(lambda:exists(KEY+"range-confirm"))
            assert text_content("range-removed")==REMOVED
            replaced_result="left α"+SENTINEL+" tail kept"
            assert text_content("range-result")==replaced_result,text_content("range-result")
            no_write();unchanged_clipboard("replace-review")
            nclick("range-confirm");wait(lambda:exact_replaced_leaves())
            no_write();capture(gm_wid,"replacement-local")
            nclick("structure-undo");wait(exact_original_leaves);no_write()
            nclick("structure-redo");wait(exact_replaced_leaves);no_write()
            nclick("structure-undo");wait(exact_original_leaves);no_write()
            capture(gm_wid,"replacement-undone")
            wait(lambda:enabled(KEY+"copy-open"))
            open_range();choose()
            assert not exists(KEY+"range-confirm-delete")
            reviewed()
            unchanged_clipboard("review")
            capture(gm_wid,"review-canceled")
            # Prove the unresolved range gate at the actual Apply control.
            # If it remains enabled, dispatch once and require the same exact
            # review to remain with no owner/save/workspace mutation.
            assert exists("apply"),"owner Apply control remains visible"
            before_updates=wire_count("npc.update",sent=True)
            before_saves=wire_count("campaign.save",sent=True)
            before_workspace=wire_count("workspace.apply",sent=True)
            if enabled("apply"):
                fresh_ack();click("apply")
                wait(lambda:exists(KEY+"range-confirm-delete"),20)
            else:
                assert ENABLED not in keyed("apply")["states"],"Apply is explicitly disabled by pending review"
            assert exists(KEY+"range-confirm-delete")
            no_write()
            assert (wire_count("npc.update",sent=True),wire_count("campaign.save",sent=True),wire_count("workspace.apply",sent=True))==(before_updates,before_saves,before_workspace)
            nclick("range-discard");wait(exact_original_leaves);no_write()
            unchanged_clipboard("discarded")
            open_range();choose();reviewed()
            capture(gm_wid,"review-before-confirm")
            nclick("range-confirm-delete");wait(exact_deleted_leaves)
            no_write();unchanged_clipboard("confirmed-local")
            capture(gm_wid,"confirmed-local")
            nclick("structure-undo");wait(exact_original_leaves);no_write()
            unchanged_clipboard("local-undo");capture(gm_wid,"local-undo")
            nclick("structure-redo");wait(exact_deleted_leaves);no_write()
            unchanged_clipboard("local-redo");capture(gm_wid,"local-redo")
            fresh_ack();click("apply");wait(lambda:wire_count("npc.update")==1 and read_default(),25)
            unchanged_clipboard("after-apply")
            capture(player_wid,"held-after-apply");compare("held-before","held-after-apply")
            assert wire_count("campaign.save",sent=True)==0
            fresh_ack();click("save-campaign");wait(lambda:wire_count("campaign.save")==1,25)
            unchanged_clipboard("after-save")
            capture(player_wid,"held-after-save");compare("held-before","held-after-save")
            assert "Public range guide" in player_text(player_ref)
            click("stop");wait(lambda:wire_count("presentation.stop")==1 and not window("Player preview"))
            unchanged_clipboard("stopped")
            # Fresh native process reads the persisted exact private owner.
            native.terminate();native.wait(timeout=8)
            env.pop("CAMPAIGN_RANGE_DELETE_PROXY",None);env["CAMPAIGN_HOST"]=str(HOST)
            native=launch(env,[NATIVE,str(PACKAGE)],stdout=open_log("reopen.log"),stderr=subprocess.STDOUT)
            gm_wid=wait(lambda:window("Campaign Manager"))
            xdo("windowsize",gm_wid,1900,2550);xdo("windowmove",gm_wid,10,10)
            xdo("windowactivate","--sync",gm_wid)
            app_ref=wait(registered);gm_ref=wait(lambda:native_windows(access,app_ref).get("Campaign Manager"))
            wait(lambda:enabled("open-campaign"));click("open-campaign")
            wait(lambda:read_default() and exact_deleted_leaves(),20)
            unchanged_clipboard("fresh-reopened")
            capture(gm_wid,"fresh-reopened")
            assert helper.poll() is None,"original clipboard owner remains alive"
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
expected_owner=dict(SOURCE,notes=EXPECTED_NOTE)
expected_campaign=json.loads(json.dumps(BASELINE))
expected_campaign["npcs"]=[expected_owner if n["id"]==SOURCE["id"] else n for n in expected_campaign["npcs"]]
expected_campaign["updatedAt"]=whole["campaign"]["updatedAt"]
assert whole["campaign"]==expected_campaign,(whole["campaign"],expected_campaign)
assert source["npc"]==expected_owner and other["npc"]==OTHER
assert source["npc"]["notes"]==EXPECTED_NOTE and other["npc"]["notes"]==OTHER_NOTE
assert public==dict(kind="npc",name="Public range guide",description="Public held greeting",portraitUrl=None)
assert presenter["status"]=="stopped" and live is None
root=workspace["state"]["working"]["tree"]
assert root["kind"]=="pane" and next(t["destination"] for t in root["tabs"] if t["id"]==root["activeTab"])==dict(kind="record",recordKind="npc",recordId=SOURCE["id"])
wire=[json.loads(x) for x in WIRE.read_text().splitlines()]
assert len(wire)%2==0
for a,b in zip(wire[::2],wire[1::2]):
    assert (a["phase"]=="sent" and b["phase"]=="ack" and a["id"] is not None
            and b["id"]==a["id"] and a["method"]==b["method"]
            and b["ok"] and b.get("error") is None),(a,b)
sent=wire[::2];calls=[r["method"] for r in sent]
desc,=rpc(("system.describe",{}))
allowed={"campaign.open","npc.update","campaign.save","presentation.stage","presentation.play","presentation.pause","presentation.stop","presentation.heartbeat","recovery.autoCheckpoint"}
mutations=[m for m in calls if m in desc["mutations"]]
assert set(mutations)<=allowed,mutations
for method,num in (("campaign.open",1),("npc.update",1),("campaign.save",1),("presentation.stage",1),("presentation.play",1),("presentation.pause",1),("presentation.stop",1)):
    assert mutations.count(method)==num,(method,mutations)
assert calls.count("workspace.apply")==0
update=next(r["params"] for r in sent if r["method"]=="npc.update")
assert update["npcId"]==SOURCE["id"] and update["notes"]==EXPECTED_NOTE
assert update.get("presentation",SOURCE["presentation"])==SOURCE["presentation"] and update.get("name",SOURCE["name"])==SOURCE["name"]
(OUT/"report.json").write_text(json.dumps(dict(paths=PATHS,hashes=HASHES,verifier_sha256=VERIFIER_SHA256,source=SOURCE["id"],other=OTHER["id"],nested_parent=[1,0,1,0],expected_note=EXPECTED_NOTE,wire_methods=calls,clipboard=json.loads((OUT/"clipboard.json").read_text()),removed=REMOVED,replacement=SENTINEL,replacement_result="left α"+SENTINEL+" tail kept",delete_result=RESULT),ensure_ascii=False,indent=2))
print("PASS actual nested same-column UTF-8 range replacement/delete, exact parent paths/raw metadata, opaque/sibling retention, local Undo/Redo and one owner update/save",OUT)
