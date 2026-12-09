#!/usr/bin/python3
"""Actual story thread read/edit, exact origin/rich notes and separate projection/Undo; private synthetic X11 only."""
import hashlib, json, os, select, subprocess, sys, tempfile, time
from pathlib import Path
from compact_evidence import capture_full_readback, exact_result
if os.environ.get("CAMPAIGN_THREAD_PAGE_PROXY"):
    with subprocess.Popen([os.environ["CAMPAIGN_REAL_HOST"],"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True) as child, open(os.environ["CAMPAIGN_THREAD_PAGE_WIRE"],"w",buffering=1) as log:
        try:
            for line in sys.stdin:
                req=json.loads(line)
                log.write(json.dumps(dict(method=req["method"],phase="sent",params=req["params"]))+"\n")
                child.stdin.write(line);child.stdin.flush()
                response=child.stdout.readline()
                if not response:break
                row=json.loads(response)
                log.write(json.dumps(dict(method=req["method"],phase="ack",ok="result" in row,result=row.get("result"),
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
OUT=Path(sys.argv[1]).resolve() if len(sys.argv)>1 else Path(tempfile.mkdtemp(prefix="native-thread-page-"))
OUT.mkdir(parents=True,exist_ok=True)
PACKAGE=Path(tempfile.mkdtemp(prefix="synthetic-",dir=OUT))/"synthetic.campaign"
WIRE=OUT/"wire.jsonl"
HASHES={name:hashlib.file_digest(path.open("rb"),"sha256").hexdigest() for name,path in (("host",HOST),("native",NATIVE))}
CARD=dict(title="Public thread card",description="Explicit approved public text")
def note(text):return [{"type":"p","children":[{"text":text}]}]
def seed():
    with subprocess.Popen([HOST,"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True) as p:
        rev=serial=0
        def call(method,**params):
            nonlocal rev,serial
            serial+=1;p.stdin.write(json.dumps(dict(jsonrpc="2.0",id=serial,method=method,params=params))+"\n");p.stdin.flush()
            row=json.loads(p.stdout.readline());assert row["id"]==serial and "result" in row,row
            result=row["result"];rev=result.get("revision",rev) if isinstance(result,dict) else rev;return result
        def edit(method,**params):return call(method,expectedRevision=rev,**params)
        cid=edit("campaign.new",name="Synthetic thread page")["campaign"]["id"]
        def session(title):
            return edit("session.create",title=title,beats=[dict(id="same-beat",title="Same beat title",status="planned",notes=note("PRIVATE BEAT"))])["session"]
        a=session("Same session title");b=session("Same session title");c=session("Historical session")
        npc=edit("npc.create",name="PRIVATE Witness")["npc"]
        thread=edit("thread.create",title="PRIVATE thread")["thread"]
        thread.update(status="idea",playerReminder="PRIVATE reminder",origin="PRIVATE written origin",sourceLabel="Rumor",
            originRef=dict(kind="beat",sessionId=c["id"],beatId="same-beat"),
            currentSituation=[{"type":"p","children":[{"text":"PRIVATE current note","bold":True}]},{"type":"customWidget","children":[{"text":"PRIVATE OPAQUE"}]}],
            gmPossibilities=[{"type":"p","children":[{"text":"PRIVATE possibilities","italic":True}]}],
            people=[dict(targetId=npc["id"],label="Private witness context")])
        thread=edit("thread.update",thread=thread)["thread"]
        target=dict(kind="thread",id=thread["id"])
        edit("record.publicCard.set",target=target,card=CARD)
        edit("record.publicCard.reveal",target=target,revealed=True)
        thread=call("thread.get",threadId=thread["id"])["thread"]
        edit("record.archive",target=dict(kind="session",id=c["id"]))
        edit("thread.create",title="PRIVATE thread")
        edit("campaign.save",path=str(PACKAGE))
        ws=call("workspace.status")
        def action(action):
            nonlocal ws
            ws=call("workspace.apply",campaignId=cid,expectedWorkspaceRevision=ws["workspaceRevision"],action=action)
        action(dict(kind="open",destination=dict(kind="record",recordKind="thread",recordId=thread["id"])))
        tab=ws["state"]["working"]["tree"]["activeTab"]
        action(dict(kind="saveLayout"))
        baseline=call("campaign.inspect")["campaign"]
        p.stdin.close();assert p.wait(timeout=10)==0
        return cid,tab,thread,baseline,a,b,c
CID,TAB,ORIGINAL,BASELINE,A_SESSION,B_SESSION,HISTORICAL=seed()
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
            env.update(CAMPAIGN_HOST=str(Path(__file__).resolve()), CAMPAIGN_REAL_HOST=str(HOST), CAMPAIGN_THREAD_PAGE_PROXY="1", CAMPAIGN_THREAD_PAGE_WIRE=str(WIRE))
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
            def final_save_once():
                # Do not let an earlier enabled observation race a heartbeat or
                # automatic recovery checkpoint. No click is retried.
                heartbeat_before=wire_count("presentation.heartbeat")
                wait(lambda:wire_count("presentation.heartbeat")>heartbeat_before
                     and wire_count("presentation.heartbeat",sent=True)==wire_count("presentation.heartbeat"),12)
                def latest_elapsed_ack():
                    acks=[json.loads(line) for line in WIRE.read_text().splitlines() if line]
                    acks=[row for row in acks if row.get("method")=="presentation.heartbeat"
                          and row.get("phase")=="ack" and row.get("ok")]
                    if not acks:return None
                    elapsed=acks[-1].get("result",{}).get("elapsedMs")
                    if type(elapsed) is not int:return None
                    expected=f"Checkpoint elapsed: {elapsed//1000} s"
                    current=keyed("presenter-elapsed")
                    if current["name"]==expected:return (elapsed,expected)
                    return None
                elapsed,expected_label=wait(latest_elapsed_ack,12)
                def settled_methods():
                    counts={method:(wire_count(method,sent=True),wire_count(method)) for method in (
                        "presentation.heartbeat","recovery.autoCheckpoint","campaign.save")}
                    if any(sent!=ack for sent,ack in counts.values()):return None
                    if counts["campaign.save"]!=(1,1):return None
                    return counts
                stable=wait(settled_methods,12)
                time.sleep(.2)
                assert settled_methods()==stable,(stable,settled_methods())
                # Re-read the same exact Action ref immediately before the one
                # dispatch, after heartbeat/checkpoint traffic has settled.
                save=keyed("save-campaign")
                ref=save["ref"]
                current=node(access,tuple(ref))
                assert current["id"]=="save-campaign" and current["ref"]==ref,(current,ref)
                assert ENABLED in current["states"] and current["actions"].count("click")==1,current
                before=wire_count("campaign.save",sent=True)
                assert before==1,(before,wire_count("campaign.save"))
                assert settled_methods()==stable,(stable,settled_methods())
                do_click(access,current)
                wait(lambda:wire_count("campaign.save",sent=True)==before+1
                     and wire_count("campaign.save")==before+1,20)
                return dict(elapsedMs=elapsed,elapsedLabel=expected_label,quiescent=stable)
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
                return enabled("thread-edit") and not exists("thread-title") and exists("thread-read-origin-link")
            def read_text():
                return " ".join(r.get("name","") for r in rows())
            def begin():
                owner_button("thread-edit");wait(lambda:enabled("thread-title"))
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
            def no_thread_write():
                assert wire_count("thread.update",sent=True)==0
            def compare(a,b):
                assert subprocess.run(["compare","-metric","AE",str(OUT/(a+".png")),str(OUT/(b+".png")),"null:"],
                                      capture_output=True,text=True).returncode==0
            def assert_original_read():
                assert read_default()
                assert "PRIVATE reminder" in read_text() and "PRIVATE written origin" in read_text()
                origin=keyed("thread-read-origin-link")
                assert "Historical session" in origin["name"] and "archived" in origin["name"] and HISTORICAL["id"] in origin["name"] and "same-beat" in origin["name"],origin
                assert "PRIVATE current note" in read_text() and "PRIVATE possibilities" in read_text()
                assert "Private witness context" in read_text()
            def choose(session):
                replace("thread-origin-link-session-search",session["id"])
                def unique():
                    candidates=[r for r in rows() if r["id"].startswith("thread-origin-link-browse-")]
                    return candidates[0]["id"] if len(candidates)==1 else None
                key=wait(unique)
                click(key);click("thread-origin-link-link-beat-0")
            wait(lambda:enabled("open-campaign"));click("open-campaign")
            wait(lambda:wire_count("campaign.open")==1 and read_default())
            assert_original_read()
            wait(lambda:exists("thread-read-wide"))
            capture(gm_wid,"thread-read")
            xdo("windowsize",gm_wid,1080,2450)
            wait(lambda:exists("thread-read-narrow"))
            assert_original_read()
            capture(gm_wid,"thread-read-narrow")
            xdo("windowsize",gm_wid,1600,2450)
            wait(lambda:exists("thread-read-wide"))
            click("stage-thread-card");wait(lambda:wire_count("presentation.stage")==1)
            click("play");wait(lambda:wire_count("presentation.play")==1)
            player_wid=wait(lambda:window("Player preview"))
            player_ref=wait(lambda:native_windows(access,app_ref).get("Player preview"))
            xdo("windowmove",player_wid,1700,30);xdo("windowactivate","--sync",gm_wid)
            return_gm_after_play(access,gm_ref)
            click("pause");wait(lambda:wire_count("presentation.pause")==1)
            wait(lambda:CARD["title"] in player_text(player_ref))
            capture(player_wid,"held-before")
            begin()
            assert not enabled("public-card-open") and not enabled("relationship-open") and not exists("connected-sessions-panel")
            replace("thread-title","Canceled thread title")
            click("thread-status-active")
            choose(A_SESSION)
            replace("thread-current-leaf-0-c0","Canceled private note")
            capture(gm_wid,"thread-cancel-draft")
            owner_button("thread-discard");wait(read_default);no_thread_write()
            assert_original_read()
            begin()
            replace("thread-title","PRIVATE revised thread")
            click("thread-status-onHold")
            replace("thread-player-reminder","PRIVATE revised reminder")
            replace("thread-origin","PRIVATE revised written origin")
            replace("thread-source-label","Witness")
            choose(B_SESSION)
            replace("thread-current-leaf-0-c0","PRIVATE current revised")
            replace("thread-possibilities-leaf-0-c0","PRIVATE possibility revised")
            click("save-campaign")
            wait(lambda:"whole dossier draft before Save" in read_text())
            assert wire_count("campaign.save",sent=True)==0
            pending=wire_count("workspace.apply",sent=True)
            click("workspace-inventory");wait(lambda:enabled("draft-nav-cancel"))
            click("draft-nav-cancel");wait(lambda:not exists("draft-nav-cancel"))
            time.sleep(.5);no_thread_write()
            assert exists("thread-apply") and wire_count("workspace.apply",sent=True)==pending
            capture(gm_wid,"thread-edit")
            owner_button("thread-apply");wait(lambda:wire_count("thread.update")==1 and read_default())
            assert wire_count("campaign.save",sent=True)==0
            origin=keyed("thread-read-origin-link")
            assert B_SESSION["id"] in origin["name"] and A_SESSION["id"] not in origin["name"],origin
            capture(player_wid,"held-after-apply");compare("held-before","held-after-apply")
            click("save-campaign");wait(lambda:wire_count("campaign.save")==1)
            capture(player_wid,"held-after-save");compare("held-before","held-after-save")
            click("resume");wait(lambda:wire_count("presentation.resume")==1)
            wait(lambda:CARD["title"] in player_text(player_ref))
            capture(player_wid,"resumed");compare("held-before","resumed")
            owner_button("story-history-undo");wait(lambda:wire_count("history.undo")==1 and read_default())
            assert_original_read()
            save_admission=final_save_once();wait(lambda:wire_count("campaign.save")==2)
            (OUT/"final-save-admission.json").write_text(json.dumps(save_admission,indent=2)+"\n")
            capture(player_wid,"live-restored");compare("held-before","live-restored")
            click("stop");wait(lambda:wire_count("presentation.stop")==1 and not window("Player preview"))
            capture(gm_wid,"thread-restored")
            (OUT/"proof.json").write_text(json.dumps(dict(**HASHES,tab=TAB,originA=A_SESSION["id"],originB=B_SESSION["id"],historical=HISTORICAL["id"]),indent=2))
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
opened,whole,thread,presenter,live=rpc(("campaign.open",dict(path=str(PACKAGE),expectedRevision=0)),
    ("campaign.inspect",{}),("thread.get",dict(threadId=ORIGINAL["id"])),("presentation.status",{}),("presentation.live",{}))
from datetime import datetime
assert datetime.fromisoformat(whole["campaign"]["updatedAt"])>datetime.fromisoformat(BASELINE["updatedAt"])
assert whole["campaign"]==dict(BASELINE,updatedAt=whole["campaign"]["updatedAt"])
assert thread["thread"]==ORIGINAL and presenter["status"]=="stopped" and live is None
wire=[json.loads(x) for x in WIRE.read_text().splitlines()]
assert len(wire)%2==0 and all(a["phase"]=="sent" and b["phase"]=="ack" and b["ok"] and a["method"]==b["method"] for a,b in zip(wire[::2],wire[1::2]))
sent=wire[::2];calls=[r["method"] for r in sent]
desc,=rpc(("system.describe",{}))
mutations=[m for m in calls if m in desc["mutations"]]
allowed={"campaign.open","workspace.apply","thread.update","campaign.save","history.undo","presentation.stage","presentation.play","presentation.pause","presentation.resume","presentation.stop","presentation.heartbeat","recovery.autoCheckpoint"}
assert set(mutations)<=allowed,mutations
for method,num in (("campaign.open",1),("thread.update",1),("campaign.save",2),("history.undo",1),("presentation.stage",1),("presentation.play",1),("presentation.pause",1),("presentation.resume",1),("presentation.stop",1)):
    assert mutations.count(method)==num,mutations
update=next(r["params"] for r in sent if r["method"]=="thread.update")
updated=json.loads(json.dumps(ORIGINAL))
updated.update(title="PRIVATE revised thread",status="onHold",playerReminder="PRIVATE revised reminder",origin="PRIVATE revised written origin",sourceLabel="Witness",
    originRef=dict(kind="beat",sessionId=B_SESSION["id"],beatId="same-beat"))
updated["currentSituation"][0]["children"][0]["text"]="PRIVATE current revised"
updated["gmPossibilities"][0]["children"][0]["text"]="PRIVATE possibility revised"
assert update["thread"]==updated,update
assert update["expectedRevision"]==next(r["result"]["revision"] for r in wire if r["phase"]=="ack" and r["method"]=="campaign.open")
i=calls.index("thread.update")
assert calls[i-1]=="campaign.inspect" and calls[i+1:i+3]==["thread.get","campaign.inspect"],calls
assert wire[2*(i+1)+1]["result"]["thread"]==updated
new_threads=[updated if x["id"]==updated["id"] else x for x in BASELINE["threads"]]
save_rows=[exact_result(r)["campaign"] for r in wire if r["phase"]=="ack" and r["method"]=="campaign.save"]
assert save_rows[0]==dict(BASELINE,threads=new_threads,updatedAt=save_rows[0]["updatedAt"])
assert save_rows[1]==dict(BASELINE,updatedAt=save_rows[1]["updatedAt"])
states=[r["result"] for r in wire if r["phase"]=="ack" and r["method"]=="presentation.status" and r["result"]["status"]=="paused"]
assert states and all(r["live"]==states[0]["live"] and r["next"]==states[0]["next"] for r in states)
assert CARD["title"] in json.dumps(states[0]["live"]) and "PRIVATE" not in json.dumps(states[0]["live"])
for r in sent:
    if r["method"]!="workspace.apply":continue
    action=r["params"]["action"]
    assert action["kind"]=="setPosition" and action["tabId"]==TAB and r["params"]["campaignId"]==CID,action
print("PASS actual thread read/Edit/cancel, exact composite origin and rich notes, independent held card, Undo and fresh CLI",OUT)
