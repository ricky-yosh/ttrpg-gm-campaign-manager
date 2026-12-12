#!/usr/bin/python3
"""Actual native acknowledged rich clipboard Cut; private synthetic X11 only."""
import hashlib, json, os, select, signal, subprocess, sys, tempfile, time
from pathlib import Path
if os.environ.get("CAMPAIGN_RANGE_CUT_PROXY"):
    with subprocess.Popen([os.environ["CAMPAIGN_REAL_HOST"],"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True) as child, open(os.environ["CAMPAIGN_RANGE_CUT_WIRE"],"w",buffering=1) as log:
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

if os.environ.get("CAMPAIGN_SYNTHETIC_RANGE_CLIPBOARD"):
    import gi
    gi.require_version("Gtk", "3.0")
    from gi.repository import Gtk, Gdk, GdkPixbuf
    clipboard=Gtk.Clipboard.get(Gdk.SELECTION_CLIPBOARD)
    mode,value=sys.argv[1:]
    if mode=="read":
        def contents(target):
            data=clipboard.wait_for_contents(Gdk.Atom.intern(target,False))
            return bytes(data.get_data()).decode("utf-8") if data is not None and data.get_length()>0 else None
        print(json.dumps({"plain":clipboard.wait_for_text(),"rich":contents("application/x-campaign-private-note-fragment+json"),"html":contents("text/html")},ensure_ascii=False),flush=True)
        sys.exit()
    if mode=="image":
        image=GdkPixbuf.Pixbuf.new(GdkPixbuf.Colorspace.RGB,True,8,16,16)
        image.fill(0x9999eeff);clipboard.set_image(image)
    else:
        clipboard.set_text(value,-1)
    Gdk.Display.get_default().sync()
    print("ready",flush=True)
    Gtk.main()
    sys.exit()

from gi.repository import Gio, GLib
from presenter_mode_proof import return_gm_after_play

APP=Path(__file__).resolve().parent.parent
HOST=Path(os.environ.get("CAMPAIGN_HOST",APP.parent.parent/"target/debug/campaign")).resolve()
NATIVE=Path(os.environ.get("CAMPAIGN_NATIVE_BIN",APP/"target/debug/campaign-native")).resolve()
OUT=Path(sys.argv[1]).resolve() if len(sys.argv)>1 else Path(tempfile.mkdtemp(prefix="native-range-cut-"))
OUT.mkdir(parents=True,exist_ok=True)
state_home=OUT/"private-recovery-state"
state_home.mkdir(mode=0o700)
os.environ["XDG_STATE_HOME"]=str(state_home)
PACKAGE=Path(tempfile.mkdtemp(prefix="synthetic-",dir=OUT))/"synthetic.campaign"
WIRE=OUT/"wire.jsonl"
HASHES={name:hashlib.file_digest(path.open("rb"),"sha256").hexdigest() for name,path in (("host",HOST),("native",NATIVE))}
START_PREFIX="left α"
END_PREFIX="END β"
REMOVED="XSTART\nMIDDLE\nEND β"
RESULT="left α tail kept"
FRAGMENT=[
    {"type":"p","children":[{"text":"X","bold":True},{"text":"START","italic":False}]},
    {"type":"p","children":[{"text":"MIDDLE","code":True}]},
    {"type":"p","children":[{"text":"END β","underline":True}]},
]
SENTINEL="synthetic prior clipboard"
NOTE=[
    {"type":"futureWidget","children":[{"text":"PRIVATE OPAQUE BEFORE"}],"metadata":{"keep":[None,7]}},
    {"type":"p","children":[{"text":"left αX","bold":True},{"text":"START","italic":False}]},
    {"type":"p","children":[{"text":"MIDDLE","code":True}]},
    {"type":"p","children":[{"text":"END β tail","underline":True},{"text":" kept","code":False}]},
    {"type":"p","children":[{"text":"PRIVATE UNKNOWN MARK","future":{"keep":[None,2]}}]},
    {"type":"p","children":[{"text":"PRIVATE separate later paragraph","italic":True}]},
    {"type":"futureWidget","children":[{"text":"PRIVATE OPAQUE AFTER"}],"future":{"keep":True}},
]
EXPECTED_NOTE=[
    NOTE[0],
    {"type":"p","children":[{"text":"left α","bold":True},{"text":" tail","underline":True},{"text":" kept","code":False}]},
    *NOTE[4:],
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
        cid=edit("campaign.new",name="Synthetic private rich cut")["campaign"]["id"]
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
            env.update(CAMPAIGN_HOST=str(Path(__file__).resolve()), CAMPAIGN_REAL_HOST=str(HOST), CAMPAIGN_RANGE_CUT_PROXY="1", CAMPAIGN_RANGE_CUT_WIRE=str(WIRE))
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
            def own(mode,value):
                clipenv=dict(env,CAMPAIGN_SYNTHETIC_RANGE_CLIPBOARD="1")
                clipenv.pop("CAMPAIGN_RANGE_CUT_PROXY",None)
                p=launch(clipenv,[sys.executable,str(Path(__file__).resolve()),mode,value],
                         stdout=subprocess.PIPE,stderr=open_log("clipboard-"+mode+"-"+str(len(PROCESSES))+".log"),text=True)
                assert startup_line(p)=="ready"
                return p
            def stop_clip(p):
                p.terminate();assert p.wait(timeout=8) in (-15,0)
            def prefix_key(prefix):
                return wait(lambda:next((r["id"] for r in rows() if r["id"].startswith(prefix)),None))
            def compare(a,b):
                assert subprocess.run(["compare","-metric","AE",str(OUT/(a+".png")),str(OUT/(b+".png")),"null:"],capture_output=True,text=True).returncode==0
            KEY="npc-notes-"
            def nclick(suffix):click(KEY+suffix)
            def nkey(suffix):return keyed(KEY+suffix)
            def text_content(suffix):
                r=nkey(suffix)
                return r.get("text",r["name"])
            def no_write():
                assert wire_count("npc.update",sent=True)==0 and wire_count("campaign.save",sent=True)==0 and wire_count("workspace.apply",sent=True)==0
            def exact_original_leaves():
                expected={"leaf-1-c0":"left αX","leaf-1-c1":"START","leaf-2-c0":"MIDDLE","leaf-3-c0":"END β tail","leaf-3-c1":" kept","leaf-4-c0":"PRIVATE UNKNOWN MARK","leaf-5-c0":"PRIVATE separate later paragraph"}
                return all(exists(KEY+k) and text_content(k)==v for k,v in expected.items())
            def exact_cut_leaves():
                expected={"leaf-1-c0":"left α","leaf-1-c1":" tail","leaf-1-c2":" kept","leaf-2-c0":"PRIVATE UNKNOWN MARK","leaf-3-c0":"PRIVATE separate later paragraph"}
                return all(exists(KEY+k) and text_content(k)==v for k,v in expected.items())
            def exact_middle_cut_leaves():
                expected={"leaf-1-c0":"left αX","leaf-1-c1":"START","leaf-3-c0":"END β tail","leaf-3-c1":" kept","leaf-4-c0":"PRIVATE UNKNOWN MARK","leaf-5-c0":"PRIVATE separate later paragraph"}
                current=rows()
                resolved={}
                for suffix,value in expected.items():
                    matches=[row for row in current if row["id"]==KEY+suffix]
                    if len(matches)!=1:
                        return False
                    leaf=node(access,tuple(matches[0]["ref"]))
                    if TEXT not in leaf["interfaces"] or leaf.get("text")!=value:
                        return False
                    resolved[suffix]=leaf
                middle_rows=[row for row in current if row["id"]==KEY+"leaf-2-c0"]
                if len(middle_rows)!=1:
                    return False
                middle=node(access,tuple(middle_rows[0]["ref"]))
                neighbor=resolved["leaf-3-c0"]
                if (middle["id"]!=KEY+"leaf-2-c0" or middle["name"]!="Note text leaf"
                        or middle["role"]!=neighbor["role"] or EDITABLE not in middle["states"]):
                    return False
                interfaces=set(middle["interfaces"])
                if TEXT in interfaces:
                    if EDITABLE_TEXT not in interfaces or middle.get("text")!="":
                        return False
                elif EDITABLE_TEXT in interfaces or "text" in middle:
                    return False
                for row in current:
                    if row["id"].startswith(KEY+"leaf-"):
                        leaf=node(access,tuple(row["ref"]))
                        if TEXT in leaf["interfaces"] and "MIDDLE" in leaf.get("text",""):
                            return False
                return True
            def exact_middle_recovery_checkpoint():
                if not WIRE.exists():
                    return None
                wire=[json.loads(line) for line in WIRE.read_text().splitlines() if line.endswith("}")]
                expected_note=json.loads(json.dumps(NOTE))
                expected_note[2]={"type":"p","children":[{"text":""}]}
                note_label=f'Npc {{ id: "{SOURCE["id"]}" }}: NPC private note (local document JSON)'
                # The proxy intentionally records method-only sent/ACK rows;
                # correlate the adjacent pair without adding IDs or changing scopes.
                for sent,ack in zip(wire[::2],wire[1::2]):
                    if (sent.get("phase")!="sent" or ack.get("phase")!="ack"
                            or sent.get("method")!="recovery.autoCheckpoint"
                            or ack.get("method")!="recovery.autoCheckpoint" or not ack.get("ok")):
                        continue
                    fields=sent.get("params",{}).get("draftFields",[])
                    note_values=[value for label,value in fields if label==note_label]
                    if len(note_values)!=1:
                        continue
                    try:
                        if json.loads(note_values[0])!=expected_note:
                            continue
                    except (TypeError,json.JSONDecodeError):
                        continue
                    result=ack.get("result",{})
                    if (result.get("campaignId")!=CID
                            or result.get("capturedRevision")!=sent.get("params",{}).get("expectedRevision")):
                        continue
                    checkpoint_path=Path(result.get("path",""))
                    try:
                        checkpoint_path.resolve().relative_to(state_home.resolve())
                    except ValueError:
                        continue
                    if not checkpoint_path.is_file():
                        continue
                    checkpoint=json.loads(checkpoint_path.read_text()).get("data",{})
                    stored_fields=checkpoint.get("draftFields",[])
                    stored_notes=[value for label,value in stored_fields if label==note_label]
                    if len(stored_notes)!=1 or json.loads(stored_notes[0])!=expected_note:
                        continue
                    return dict(request=sent,result=result,path=str(checkpoint_path),note=expected_note)
                return None
            def read_clipboard():
                clipenv=dict(env,CAMPAIGN_SYNTHETIC_RANGE_CLIPBOARD="1")
                clipenv.pop("CAMPAIGN_RANGE_CUT_PROXY",None)
                return json.loads(run(clipenv,sys.executable,str(Path(__file__).resolve()),"read",""))
            def begin():
                click("npc-edit");wait(lambda:enabled(KEY+"copy-open"))
            def open_range(index):
                nclick("copy-open");wait(lambda:enabled(KEY+f"range-open-{index}"))
                assert exists(KEY+"range-open-1") and exists(KEY+"range-open-5")
                nclick(f"range-open-{index}");wait(lambda:exists(KEY+"range-discard"))
                assert not exists(KEY+"copy-close") and not exists(KEY+"leaf-1-c0")
            def caret(side,prefix,index,*,check_highlight=False):
                key=prefix_key(KEY+f"range-{side}-caret-")
                row=keyed(key);assert EDITABLE not in row["states"],row
                ref=tuple(row["ref"])
                assert call(access,ref,COMPONENT,"GrabFocus")[0]
                wait(lambda:FOCUSED in state(access,ref))
                xdo("key","ctrl+Home")
                if prefix:xdo("key","--repeat",len(prefix),"Right")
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
                    xdo("key","ctrl+Home")
                    if prefix:xdo("key","--repeat",len(prefix),"Right")
                    wait(lambda:properties(access,ref,TEXT)["CaretOffset"]==len(prefix),4)
                nclick(f"range-{side}-set")
                expected=f"{side.capitalize()} set: paragraph {index} · UTF-8 byte {len(prefix.encode('utf-8'))}"
                wait(lambda:expected in text_content(f"range-{side}-chosen"))
            def select_source(check_highlight=False):
                caret("start",START_PREFIX,2,check_highlight=check_highlight)
                nclick("range-end-next")
                caret("end",END_PREFIX,4)
                assert enabled(KEY+"range-review-cut")
            def picker_index(side):
                matches=[r["id"] for r in rows()
                         if r["id"].startswith(KEY+f"range-{side}-caret-")]
                assert len(matches)==1,(side,matches)
                return int(matches[0].rsplit("-",1)[1])
            def advance_picker_to_middle(side):
                assert picker_index(side)==0,(side,picker_index(side))
                control=keyed(KEY+f"range-{side}-next")
                assert control["name"]=="Next paragraph" and ENABLED in control["states"],control
                nclick(f"range-{side}-next")
                wait(lambda:picker_index(side)==1)
            def select_middle():
                # begin_range initializes End at run-local paragraph 1 when
                # the run has multiple paragraphs; only Start needs advancing.
                advance_picker_to_middle("start")
                assert picker_index("end")==1,("end",picker_index("end"))
                caret("start","",3)
                caret("end","MIDDLE",3)
                assert enabled(KEY+"range-review-cut")
            def reviewed():
                nclick("range-review-cut")
                wait(lambda:exists(KEY+"range-confirm-cut"))
                assert text_content("range-removed")==REMOVED
                assert text_content("range-result")==RESULT
                assert json.loads(text_content("range-cut-fragment"))==FRAGMENT
                assert not exists(KEY+"range-confirm-delete")
                no_write()
            def review_middle_cut():
                nclick("range-review-cut")
                wait(lambda:exists(KEY+"range-confirm-cut"))
                assert text_content("range-removed")=="MIDDLE"
                assert json.loads(text_content("range-cut-fragment"))==[
                    {"type":"p","children":[{"text":"MIDDLE","code":True}]}
                ]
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
            begin();wait(exact_original_leaves);capture(gm_wid,"original-edit")
            # Review is local and cannot change the existing clipboard or note.
            own("text",SENTINEL)
            open_range(1);select_source(check_highlight=True)
            reviewed();capture(gm_wid,"cut-review")
            assert read_clipboard()=={"plain":SENTINEL,"rich":None,"html":None}
            nclick("range-discard");wait(exact_original_leaves)
            assert read_clipboard()=={"plain":SENTINEL,"rich":None,"html":None};no_write()
            capture(gm_wid,"cancelled-cut")
            # Exercise a successful supported-only Cut HTML offer from the
            # third paragraph in the run rooted at paragraph 1, then restore
            # the exact original note with local Undo before the
            # existing explicit-false Cut/acknowledgement proof below.
            open_range(1);select_middle();review_middle_cut()
            nclick("range-confirm-cut");wait(exact_middle_cut_leaves,20)
            middle_checkpoint=wait(exact_middle_recovery_checkpoint,60)
            (OUT/"middle-cut-recovery-witness.json").write_text(
                json.dumps(middle_checkpoint,ensure_ascii=False,indent=2)+"\n")
            copied=read_clipboard()
            assert copied["plain"]=="MIDDLE" and json.loads(copied["rich"])==[
                {"type":"p","children":[{"text":"MIDDLE","code":True}]}
            ] and copied["html"]=="<p><code>MIDDLE</code></p>",copied
            no_write();nclick("structure-undo");wait(exact_original_leaves);no_write()
            # Confirm writes exact native/plain formats plus safe optional
            # HTML, then ACK permits the original local deletion.
            open_range(1);select_source();reviewed()
            nclick("range-confirm-cut");wait(exact_cut_leaves,20)
            copied=read_clipboard()
            assert copied["plain"]==REMOVED and json.loads(copied["rich"])==FRAGMENT,copied
            assert copied["html"] is None,copied
            (OUT/"clipboard.json").write_text(json.dumps(copied,ensure_ascii=False,indent=2))
            no_write();capture(gm_wid,"confirmed-local-cut")
            nclick("structure-undo");wait(exact_original_leaves);no_write()
            nclick("structure-redo");wait(exact_cut_leaves);no_write()
            capture(gm_wid,"local-redo")
            click("apply");wait(lambda:wire_count("npc.update")==1 and read_default(),25)
            capture(player_wid,"held-after-apply");compare("held-before","held-after-apply")
            assert wire_count("campaign.save",sent=True)==0
            click("save-campaign");wait(lambda:wire_count("campaign.save")==1,25)
            capture(player_wid,"held-after-save");compare("held-before","held-after-save")
            assert "Public range guide" in player_text(player_ref)
            click("stop");wait(lambda:wire_count("presentation.stop")==1 and not window("Player preview"))
            # Fresh native process reads the persisted exact private owner.
            native.terminate();native.wait(timeout=8)
            env.pop("CAMPAIGN_RANGE_CUT_PROXY",None);env["CAMPAIGN_HOST"]=str(HOST)
            native=launch(env,[NATIVE,str(PACKAGE)],stdout=open_log("reopen.log"),stderr=subprocess.STDOUT)
            gm_wid=wait(lambda:window("Campaign Manager"))
            xdo("windowsize",gm_wid,1900,2550);xdo("windowmove",gm_wid,10,10)
            xdo("windowactivate","--sync",gm_wid)
            app_ref=wait(registered);gm_ref=wait(lambda:native_windows(access,app_ref).get("Campaign Manager"))
            wait(lambda:enabled("open-campaign"));click("open-campaign")
            wait(lambda:read_default() and "later paragraph" in gm_text() and "PRIVATE UNKNOWN MARK" in gm_text(),20)
            capture(gm_wid,"fresh-reopened")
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
    assert a["phase"]=="sent" and b["phase"]=="ack" and a["method"]==b["method"] and b["ok"],(a,b)
    if a["method"]=="recovery.autoCheckpoint":
        assert b["result"]["capturedRevision"]==a["params"]["expectedRevision"]
        assert b["result"]["campaignId"]==CID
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
(OUT/"report.json").write_text(json.dumps(dict(hashes=HASHES,source=SOURCE["id"],other=OTHER["id"],expected_note=EXPECTED_NOTE,wire_methods=calls,clipboard=FRAGMENT,removed=REMOVED,result=RESULT),ensure_ascii=False,indent=2))
print("PASS actual native rich Cut dual-format clipboard acknowledgement, local exact Undo/Redo, one owner update/save",OUT)
