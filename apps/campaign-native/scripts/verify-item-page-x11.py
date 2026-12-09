#!/usr/bin/python3
"""Actual item dossier read/edit, compound receipt, separate projection and Undo; private synthetic X11 only."""
import hashlib, json, os, re, select, subprocess, sys, tempfile, time
from pathlib import Path
from compact_evidence import capture_full_readback, exact_result
if os.environ.get("CAMPAIGN_ITEM_PAGE_PROXY"):
    with subprocess.Popen([os.environ["CAMPAIGN_REAL_HOST"],"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True) as child, open(os.environ["CAMPAIGN_ITEM_PAGE_WIRE"],"w",buffering=1) as log:
        try:
            for line in sys.stdin:
                req=json.loads(line)
                log.write(json.dumps(dict(id=req.get("id"),method=req["method"],phase="sent",params=req["params"]))+"\n")
                child.stdin.write(line);child.stdin.flush()
                response=child.stdout.readline()
                if not response:break
                row=json.loads(response)
                log.write(json.dumps(dict(id=row.get("id"),method=req["method"],phase="ack",ok="result" in row,result=row.get("result"),error=row.get("error"),
                    **capture_full_readback(child, req, row, ('campaign.save',))))+"\n")
                sys.stdout.write(response);sys.stdout.flush()
        finally:
            child.stdin.close()
    sys.exit()

from gi.repository import Gio, GLib
from presenter_mode_proof import return_gm_after_play

APP=Path(__file__).resolve().parent.parent
HOST=Path(os.environ.get("CAMPAIGN_HOST",APP.parent.parent/"target/debug/campaign")).resolve()
NATIVE=Path(os.environ.get("CAMPAIGN_NATIVE_BIN",APP/"target/debug/campaign-native")).resolve()
OUT=Path(sys.argv[1]).resolve() if len(sys.argv)>1 else Path(tempfile.mkdtemp(prefix="native-item-page-"))
OUT.mkdir(parents=True,exist_ok=True)
NEW_ONLY="--new-only" in sys.argv[2:]
PACKAGE=Path(tempfile.mkdtemp(prefix="synthetic-",dir=OUT))/"synthetic.campaign"
WIRE=OUT/"wire.jsonl"
HASHES={name:hashlib.file_digest(path.open("rb"),"sha256").hexdigest() for name,path in (("host",HOST),("native",NATIVE))}
FIELDS=[
    dict(id="cost",label="Cost",kind="number",options=[]),
    dict(id="charged",label="Charged",kind="checkbox",options=[]),
    dict(id="quality",label="Quality",kind="choice",options=[dict(id="plain",label="Plain"),dict(id="fine",label="Fine")]),
    dict(id="inscription",label="Inscription",kind="text",options=[]),
    dict(id="optional",label="Optional",kind="text",options=[]),
]
CARD=dict(title="Public relic card",description="Public approved text")
def seed():
    with subprocess.Popen([HOST,"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True) as p:
        rev=serial=0
        def call(method,**params):
            nonlocal rev,serial
            serial+=1;p.stdin.write(json.dumps(dict(jsonrpc="2.0",id=serial,method=method,params=params))+"\n");p.stdin.flush()
            row=json.loads(p.stdout.readline());assert row["id"]==serial and "result" in row,row
            result=row["result"];rev=result.get("revision",rev) if isinstance(result,dict) else rev;return result
        def edit(method,**params):return call(method,expectedRevision=rev,**params)
        cid=edit("campaign.new",name="Synthetic item page")["campaign"]["id"]
        item=edit("item.create",name="PRIVATE relic")["item"]
        item.update(description="Private original description",gmNotes="PRIVATE ORIGINAL",values=dict(cost=0,charged=False,quality="plain",inscription=""))
        item=edit("item.update",item=item,newFields=FIELDS)["item"]
        target=dict(kind="item",id=item["id"])
        edit("record.publicCard.set",target=target,card=CARD)
        edit("record.publicCard.reveal",target=target,revealed=True)
        item=call("item.get",itemId=item["id"])["item"]
        edit("item.create",name="PRIVATE relic")
        edit("campaign.save",path=str(PACKAGE))
        ws=call("workspace.status")
        def action(action):
            nonlocal ws
            ws=call("workspace.apply",campaignId=cid,expectedWorkspaceRevision=ws["workspaceRevision"],action=action)
        action(dict(kind="open",destination=dict(kind="record",recordKind="item",recordId=item["id"])))
        tab=ws["state"]["working"]["tree"]["activeTab"]
        action(dict(kind="saveLayout"))
        baseline=call("campaign.inspect")["campaign"]
        p.stdin.close();assert p.wait(timeout=10)==0
        return cid,tab,item,baseline
CID,TAB,ORIGINAL,BASELINE=seed()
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


def wire_rows_closed_successfully():
    if not WIRE.exists():
        return None
    content=WIRE.read_text()
    if not content.endswith("\n"):
        return None
    try:
        rows=[json.loads(line) for line in content.splitlines()]
    except json.JSONDecodeError:
        return None
    if len(rows)%2:
        return None
    for sent,ack in zip(rows[::2],rows[1::2]):
        if (sent.get("phase")!="sent" or ack.get("phase")!="ack"
                or sent.get("id") is None or ack.get("id")!=sent.get("id")
                or sent.get("method")!=ack.get("method") or ack.get("ok") is not True
                or ack.get("error") is not None):
            return None
    return rows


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
            x = launch(env, [xvfb, "-displayfd", "1", "-screen", "0", "3200x2700x24", "-nolisten", "tcp", "-ac"],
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
            env.update(CAMPAIGN_HOST=str(Path(__file__).resolve()), CAMPAIGN_REAL_HOST=str(HOST), CAMPAIGN_ITEM_PAGE_PROXY="1", CAMPAIGN_ITEM_PAGE_WIRE=str(WIRE))
            native = launch(env, [NATIVE, str(PACKAGE)], stdout=open_log("native.log"), stderr=subprocess.STDOUT)
            gm_wid = wait(lambda: window("Campaign Manager"))
            xdo("windowsize", gm_wid, 1600, 2450)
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
            def go_top():
                xdo("mousemove","--window",gm_wid,650,700)
                xdo("click","--repeat",18,4);time.sleep(.8)
            def owner_button(key):
                go_top()
                # Wait for a successful elapsed checkpoint before a singular
                # physical action, rather than retrying an owner write.
                count=wire_count("presentation.heartbeat")
                wait(lambda:wire_count("presentation.heartbeat")>count,12)
                time.sleep(.25)
                if wire_count("presentation.play") and not wire_count("presentation.stop"):
                    hb=wire_count("presentation.heartbeat")
                    wait(lambda:wire_count("presentation.heartbeat")>hb and wire_count("presentation.heartbeat",sent=True)==wire_count("presentation.heartbeat"),15)
                wait(lambda:wire_count("recovery.autoCheckpoint",sent=True)==wire_count("recovery.autoCheckpoint"),10)
                r=wait(lambda:r if (r:=keyed(key)) and ENABLED in r["states"] else None)
                x,y,w,h=call(access,tuple(r["ref"]),COMPONENT,"GetExtents",GLib.Variant("(u)",(0,)))[0]
                assert w>0 and h>0,(key,x,y,w,h)
                xdo("mousemove",int(x+w/2),int(y+h/2));time.sleep(.1)
                assert enabled(key)
                xdo("click",1)
            def read_default():
                return enabled("item-edit") and not exists("item-name") and exists("item-read-field-0-value")
            def read_text():
                return " ".join(r.get("name","") for r in rows())
            def begin():
                owner_button("item-edit");wait(lambda:enabled("item-name"))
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
            def no_item_write():
                assert wire_count("item.update",sent=True)==0
            def compare(a,b):
                assert subprocess.run(["compare","-metric","AE",str(OUT/(a+".png")),str(OUT/(b+".png")),"null:"],
                                      capture_output=True,text=True).returncode==0
            def assert_original_read():
                assert read_default()
                for i,v in enumerate(("0","No","Plain","Set (empty text)","Unset")):
                    row=keyed(f"item-read-field-{i}-value")
                    assert v in (row.get("name"),row.get("text")),row
            wait(lambda:enabled("open-campaign"));click("open-campaign")
            wait(lambda:wire_count("campaign.open")==1 and read_default())
            assert_original_read()
            if NEW_ONLY:
                click("workspace-items")
                wait(lambda:enabled("new-item-name"))
                replace("new-item-name","New name only")
                click("create-item")
                wait(lambda:wire_count("item.create")==1 and enabled("item-name"))
                assert keyed("item-name").get("text")=="New name only"
                replace("item-description","Canceled after creation")
                go_top()
                click("item-discard")
                wait(read_default)
                assert not exists("item-read-description")
                no_item_write()
                capture(gm_wid,"new-item-read")
                click("save-campaign");wait(lambda:wire_count("campaign.save")==1)
                (OUT/"proof.json").write_text(json.dumps(dict(**HASHES),indent=2))
                return
            capture(gm_wid,"item-read")
            click("stage-item-card");wait(lambda:wire_count("presentation.stage")==1)
            click("play");wait(lambda:wire_count("presentation.play")==1)
            player_wid=wait(lambda:window("Player preview"))
            player_ref=wait(lambda:native_windows(access,app_ref).get("Player preview"))
            xdo("windowmove",player_wid,1700,30);xdo("windowactivate","--sync",gm_wid)
            return_gm_after_play(access,gm_ref)
            click("pause");wait(lambda:wire_count("presentation.pause")==1)
            wait(lambda:CARD["title"] in player_text(player_ref))
            capture(player_wid,"held-before")
            begin()
            assert not enabled("public-card-open") and not enabled("artwork-open-panel")
            replace("item-description","Canceled private draft")
            replace("item-field-0-value","99")
            click("item-field-1-true")
            click("item-field-2-choice-1")
            replace("item-new-label","Canceled field")
            click("item-new-kind-checkbox")
            click("item-stage")
            click("item-field-5-set")
            capture(gm_wid,"item-cancel-draft")
            owner_button("item-discard");wait(read_default);no_item_write()
            assert_original_read()
            begin()
            replace("item-name","PRIVATE revised relic")
            replace("item-description","Updated private description")
            replace("item-gm-notes","PRIVATE UPDATED")
            replace("item-field-0-value","7")
            click("item-field-1-true")
            click("item-field-2-choice-1")
            click("item-field-3-unset")
            click("item-field-4-set")
            replace("item-field-4-value","New private value")
            replace("item-new-label","Attuned")
            click("item-new-kind-checkbox")
            click("item-stage")
            click("item-field-5-set")
            click("save-campaign")
            wait(lambda:"whole dossier draft before Save" in read_text())
            assert wire_count("campaign.save",sent=True)==0
            pending=wire_count("workspace.apply",sent=True)
            click("workspace-inventory");wait(lambda:enabled("draft-nav-cancel"))
            click("draft-nav-cancel");wait(lambda:not exists("draft-nav-cancel"))
            time.sleep(.5);no_item_write()
            assert exists("item-apply") and wire_count("workspace.apply",sent=True)==pending
            capture(gm_wid,"item-edit")
            owner_button("item-apply");wait(lambda:wire_count("item.update")==1 and read_default())
            assert wire_count("campaign.save",sent=True)==0
            capture(player_wid,"held-after-apply");compare("held-before","held-after-apply")
            click("save-campaign");wait(lambda:wire_count("campaign.save")==1)
            capture(player_wid,"held-after-save");compare("held-before","held-after-save")
            click("resume");wait(lambda:wire_count("presentation.resume")==1)
            wait(lambda:CARD["title"] in player_text(player_ref))
            capture(player_wid,"resumed");compare("held-before","resumed")
            owner_button("item-undo");wait(lambda:wire_count("history.undo")==1 and read_default())
            assert_original_read()
            # The prior Save restored the edited dossier; this Save persists the
            # exact Undo. Require a fresh host heartbeat plus stable, exact UI
            # admission before one physical click. Never retry this write.
            heartbeat_before=wire_count("presentation.heartbeat")
            def fresh_heartbeat_matches_label():
                trace=wire_rows_closed_successfully()
                if trace is None:
                    return None
                heartbeats=[r for r in trace[1::2] if r["method"]=="presentation.heartbeat"]
                if len(heartbeats)<=heartbeat_before:
                    return None
                ack=heartbeats[-1]
                result=ack.get("result")
                if (not isinstance(result,dict) or result.get("campaignId")!=CID
                        or result.get("checkpointed") is not True
                        or not isinstance(result.get("elapsedMs"),int)):
                    return None
                label=keyed("presenter-elapsed")["name"]
                match=re.fullmatch(r"(?:Live )?Checkpoint elapsed: ([0-9]+) s",label)
                if not match or int(match.group(1))!=result["elapsedMs"]//1000:
                    return None
                return dict(id=ack["id"],elapsedMs=result["elapsedMs"],renderedLabel=label)
            wait(fresh_heartbeat_matches_label,15)
            wait(lambda:wire_rows_closed_successfully() is not None
                 and wire_count("recovery.autoCheckpoint",sent=True)==wire_count("recovery.autoCheckpoint"),10)
            def undo_save_admission():
                if wire_rows_closed_successfully() is None:
                    return None
                heartbeat=fresh_heartbeat_matches_label()
                if heartbeat is None:
                    return None
                row=keyed("save-campaign")
                if (row["name"]!="Save" or row["role"] not in (BUTTON,37,62)
                        or ENABLED not in row["states"] or ACTION not in row["interfaces"]
                        or row.get("actions",[]).count("click")!=1
                        or wire_count("campaign.save",sent=True)!=1 or wire_count("campaign.save")!=1
                        or not read_default()):
                    return None
                if (keyed("dirty-indicator")["name"]!="UNSAVED CHANGES"
                        or keyed("status")["name"]!="Undid: Rename item. Save to persist; Presenter unchanged."
                        or keyed("presenter-status")["name"]!="Live"
                        or keyed(f"t-tab-{TAB}")["name"]!="PRIVATE relic"
                        or keyed("item-read-description")["name"]!="Private original description"
                        or keyed("item-read-gm-notes")["name"]!="PRIVATE ORIGINAL"):
                    return None
                assert_original_read()
                first_ref=tuple(row["ref"])
                first_actions=list(row["actions"])
                time.sleep(.2)
                current=keyed("save-campaign")
                if (tuple(current["ref"])!=first_ref or current["name"]!="Save"
                        or current["role"] not in (BUTTON,37,62) or ENABLED not in current["states"]
                        or ACTION not in current["interfaces"] or current.get("actions",[])!=first_actions
                        or current["actions"].count("click")!=1
                        or keyed("dirty-indicator")["name"]!="UNSAVED CHANGES"
                        or keyed("status")["name"]!="Undid: Rename item. Save to persist; Presenter unchanged."
                        or keyed("presenter-status")["name"]!="Live"
                        or keyed(f"t-tab-{TAB}")["name"]!="PRIVATE relic"
                        or keyed("item-read-description")["name"]!="Private original description"
                        or keyed("item-read-gm-notes")["name"]!="PRIVATE ORIGINAL"
                        or not read_default()):
                    return None
                assert_original_read()
                x,y,w,h=call(access,tuple(current["ref"]),COMPONENT,"GetExtents",GLib.Variant("(u)",(0,)))[0]
                assert w>0 and h>0,(x,y,w,h)
                return dict(ref=list(first_ref),name=current["name"],actions=first_actions,
                            screenExtents=[x,y,w,h],heartbeatBefore=heartbeat_before,
                            heartbeatAfter=wire_count("presentation.heartbeat"),heartbeat=heartbeat,
                            singleDispatch=True)
            admitted=wait(undo_save_admission,15)
            x,y,w,h=admitted["screenExtents"]
            xdo("mousemove",int(x+w/2),int(y+h/2));time.sleep(.1)
            def final_undo_save_admission():
                if wire_rows_closed_successfully() is None:
                    return None
                current=keyed("save-campaign")
                if (tuple(current["ref"])!=tuple(admitted["ref"]) or current["name"]!="Save"
                        or ENABLED not in current["states"] or current.get("actions",[]).count("click")!=1
                        or keyed("dirty-indicator")["name"]!="UNSAVED CHANGES"
                        or keyed("status")["name"]!="Undid: Rename item. Save to persist; Presenter unchanged."
                        or not read_default()):
                    return None
                assert_original_read()
                x2,y2,w2,h2=call(access,tuple(current["ref"]),COMPONENT,"GetExtents",GLib.Variant("(u)",(0,)))[0]
                if [x2,y2,w2,h2]!=admitted["screenExtents"]:
                    return None
                return fresh_heartbeat_matches_label()
            heartbeat=wait(final_undo_save_admission,15)
            admitted["heartbeat"]=heartbeat
            (OUT/"undo-save-admission.json").write_text(json.dumps(admitted,indent=2))
            xdo("click",1)
            wait(lambda:wire_count("campaign.save")==2)
            capture(player_wid,"live-restored");compare("held-before","live-restored")
            click("stop");wait(lambda:wire_count("presentation.stop")==1 and not window("Player preview"))
            capture(gm_wid,"item-restored")
            (OUT/"proof.json").write_text(json.dumps(dict(**HASHES,tab=TAB),indent=2))
        except Exception:
            # Failure evidence only; never retry an action or weaken assertions.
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
if NEW_ONLY:
    opened,whole=rpc(("campaign.open",dict(path=str(PACKAGE),expectedRevision=0)),("campaign.inspect",{}))
    wire=[json.loads(x) for x in WIRE.read_text().splitlines()]
    assert len(wire)%2==0
    assert all(a["phase"]=="sent" and b["phase"]=="ack" and b["ok"] and b.get("error") is None
               and a["id"] is not None and a["id"]==b["id"] and a["method"]==b["method"]
               for a,b in zip(wire[::2],wire[1::2]))
    created=next(r["result"]["item"] for r in wire if r["phase"]=="ack" and r["method"]=="item.create")
    assert created["name"]=="New name only" and not created["description"] and not created["gmNotes"] and created["values"]=={} and created["image"] is None
    assert whole["campaign"]==dict(BASELINE,items=BASELINE["items"]+[created],updatedAt=whole["campaign"]["updatedAt"])
    assert wire_count("item.create")==1 and wire_count("item.update",sent=True)==0 and wire_count("campaign.save")==1
    print("PASS actual new item automatic Edit then Cancel preserves exact name-only record",OUT)
    sys.exit()
opened,whole,item,listing,inventory,presenter,live=rpc(("campaign.open",dict(path=str(PACKAGE),expectedRevision=0)),
    ("campaign.inspect",{}),("item.get",dict(itemId=ORIGINAL["id"])),("item.list",{}),("inventory.get",{}),("presentation.status",{}),("presentation.live",{}))
from datetime import datetime
assert datetime.fromisoformat(whole["campaign"]["updatedAt"])>datetime.fromisoformat(BASELINE["updatedAt"])
assert whole["campaign"]==dict(BASELINE,updatedAt=whole["campaign"]["updatedAt"])
assert item["item"]==ORIGINAL and listing["itemFields"]==FIELDS and inventory["inventory"]==BASELINE["inventory"]
assert presenter["status"]=="stopped" and live is None
wire=[json.loads(x) for x in WIRE.read_text().splitlines()]
assert len(wire)%2==0
assert all(a["phase"]=="sent" and b["phase"]=="ack" and b["ok"] and b.get("error") is None
           and a["id"] is not None and a["id"]==b["id"] and a["method"]==b["method"]
           for a,b in zip(wire[::2],wire[1::2]))
sent=wire[::2]
calls=[r["method"] for r in sent]
desc,=rpc(("system.describe",{}))
mutations=[m for m in calls if m in desc["mutations"]]
allowed={"campaign.open","workspace.apply","item.update","campaign.save","history.undo","presentation.stage","presentation.play","presentation.pause","presentation.resume","presentation.stop","presentation.heartbeat","recovery.autoCheckpoint"}
assert set(mutations)<=allowed,mutations
for method,num in (("campaign.open",1),("item.update",1),("campaign.save",2),("history.undo",1),("presentation.stage",1),("presentation.play",1),("presentation.pause",1),("presentation.resume",1),("presentation.stop",1)):
    assert mutations.count(method)==num,mutations
update=next(r["params"] for r in sent if r["method"]=="item.update")
newfield=update["newFields"]
assert len(newfield)==1 and newfield[0]==dict(id=newfield[0]["id"],label="Attuned",kind="checkbox",options=[]),newfield
updated=dict(ORIGINAL,name="PRIVATE revised relic",description="Updated private description",gmNotes="PRIVATE UPDATED",
             values=dict(cost=7,charged=True,quality="fine",optional="New private value",**{newfield[0]["id"]:False}))
assert update["item"]==updated,update
assert update["expectedRevision"]==next(r["result"]["revision"] for r in wire if r["phase"]=="ack" and r["method"]=="campaign.open")
i=calls.index("item.update")
assert calls[i-1]=="campaign.inspect" and calls[i+1:i+3]==["item.get","campaign.inspect"],calls
assert wire[2*(i+1)+1]["result"]["item"]==updated
new_items=[updated if x["id"]==updated["id"] else x for x in BASELINE["items"]]
save_rows=[exact_result(r)["campaign"] for r in wire if r["phase"]=="ack" and r["method"]=="campaign.save"]
assert save_rows[0]==dict(BASELINE,items=new_items,itemFields=FIELDS+newfield,updatedAt=save_rows[0]["updatedAt"])
assert save_rows[1]==dict(BASELINE,updatedAt=save_rows[1]["updatedAt"])
states=[r["result"] for r in wire if r["phase"]=="ack" and r["method"]=="presentation.status" and r["result"]["status"]=="paused"]
assert states and all(r["live"]==states[0]["live"] and r["next"]==states[0]["next"] for r in states),states
assert CARD["title"] in json.dumps(states[0]["live"]) and "PRIVATE" not in json.dumps(states[0]["live"])
for r in sent:
    if r["method"]!="workspace.apply":continue
    action=r["params"]["action"]
    assert action["kind"]=="setPosition" and action["tabId"]==TAB and r["params"]["campaignId"]==CID,action
print("PASS actual item read/Edit/cancel, one whole accepted compound update, independent held card, Undo and fresh CLI",OUT)
