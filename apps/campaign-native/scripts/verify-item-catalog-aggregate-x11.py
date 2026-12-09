#!/usr/bin/python3
"""Direct AT-SPI catalog preferences, selection, docking and scroll proof.

Uses one disposable synthetic campaign, a private X11 session and an exact
native/host pair. No scripted application taps or development fixtures.
"""
from importlib.util import spec_from_file_location, module_from_spec
from pathlib import Path
from gi.repository import Gio, GLib
import argparse, hashlib, json, os, select, subprocess, tempfile, time

spec = spec_from_file_location("catalog_common", Path(__file__).with_name("verify-optimized-candidate-x11.py"))
common = module_from_spec(spec)
spec.loader.exec_module(common)
A, ACTION, COMPONENT, TEXT = common.A, common.ACTION, common.COMPONENT, common.TEXT
PROPERTIES, DBUS, REGISTRY = common.PROPERTIES, common.DBUS, common.REGISTRY
ENABLED, EDITABLE, FOCUSED = common.ENABLED, common.EDITABLE, common.FOCUSED
digest, connect, call, props = common.digest, common.connect, common.call, common.props
children, states, tree, wait, rpc = common.children, common.states, common.tree, common.wait, common.rpc

CAMPAIGN = "Synthetic Item Catalog Aggregate"
NAMES = ["Amber Amulet", "Bronze Bell", "Cobalt Wand", "Dusty Tome", "Emerald Ring",
         "Faded Map", "Gilded Key", "Hidden Archived"]
VALUES = [(25, 4, "fine"), (5, 1, "plain"), (40, 3, "fine"), (10, 8, "plain"),
          (30, 2, "fine"), (2, 9, "plain"), (15, 5, "fine"), (99, 1, "fine")]
EXPECTED = ["Emerald Ring", "Amber Amulet", "Gilded Key", "Dusty Tome", "Bronze Bell", "Faded Map",
           *[f"Relic e {index:02}" for index in range(24)]]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("native", type=Path)
    parser.add_argument("evidence", type=Path)
    args = parser.parse_args()
    native = args.native.absolute()
    host = native.with_name("campaign")
    assert native.name == "campaign-native" and native.is_file() and host.is_file()
    assert not native.is_symlink() and not host.is_symlink()
    out = args.evidence.absolute()
    out.mkdir(parents=True, exist_ok=False)
    work = out / "work"
    work.mkdir(mode=0o700)
    package = out / "aggregate.campaign"
    wire_paths = []
    wire_by_launch = {}
    hashes = {str(p): digest(p) for p in (native, host)}
    processes, streams, events = [], [], []
    report = dict(candidate=hashes, script=digest(Path(__file__)), helper=digest(Path(common.__file__)),
                  launches=[], scope="private X11 AT-SPI; not physical display certification")

    # A transparent worker recorder keeps complete requests and replies for
    # exact action attribution while forwarding every request once unchanged.
    recorder = work / "host-recorder.py"
    recorder.write_text("""#!/usr/bin/python3
import json, os, subprocess, sys
child=subprocess.Popen([os.environ['CAMPAIGN_REAL_HOST'],'serve'],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
try:
 with open(os.environ['CAMPAIGN_CATALOG_WIRE'],'w',buffering=1) as log:
  for line in sys.stdin:
   request=json.loads(line);log.write(json.dumps({'phase':'sent','request':request})+'\\n')
   child.stdin.write(line);child.stdin.flush();response=child.stdout.readline()
   if not response:break
   reply=json.loads(response);log.write(json.dumps({'phase':'ack','request':request,'reply':reply})+'\\n')
   sys.stdout.write(response);sys.stdout.flush()
finally:
 child.stdin.close();child.wait()
""")
    recorder.chmod(0o700)

    def seed():
        with subprocess.Popen([str(host), "serve"], env=env, stdin=subprocess.PIPE,
                              stdout=subprocess.PIPE, text=True) as p:
            revision = serial = 0
            def request(method, **params):
                nonlocal revision, serial
                serial += 1
                p.stdin.write(json.dumps(dict(jsonrpc="2.0", id=serial, method=method, params=params))+"\n")
                p.stdin.flush()
                assert select.select([p.stdout], [], [], 30)[0], method
                reply = json.loads(p.stdout.readline())
                assert reply.get("id") == serial and "result" in reply, reply
                result = reply["result"]
                if isinstance(result, dict): revision = result.get("revision", revision)
                return result
            def edit(method, **params): return request(method, expectedRevision=revision, **params)
            edit("campaign.new", name=CAMPAIGN)
            definitions = [
                dict(id="cost", label="Cost", kind="number", options=[]),
                dict(id="stock", label="Stock", kind="number", options=[]),
                dict(id="quality", label="Quality", kind="choice", options=[
                    dict(id="plain", label="Plain"), dict(id="fine", label="Fine")]),
            ]
            ids = {}
            for index, (name, (cost, stock, quality)) in enumerate(zip(NAMES, VALUES)):
                item = edit("item.create", name=name)["item"]
                item["values"] = dict(cost=cost, stock=stock, quality=quality)
                item = edit("item.update", item=item, newFields=definitions if index == 0 else [])["item"]
                ids[name] = item["id"]
                if name == "Hidden Archived":
                    edit("record.archive", target=dict(kind="item", id=item["id"]))
            for index in range(24):
                item = edit("item.create", name=f"Relic e {index:02}")["item"]
                item["values"] = dict(cost=0, stock=index, quality="plain")
                edit("item.update", item=item, newFields=[])
            edit("campaign.save", path=str(package))
            baseline = request("campaign.inspect")["campaign"]
            p.stdin.close()
            assert p.wait(timeout=30) == 0
            return ids, baseline

    # Create all session state privately, stripping inherited app/debug flags.
    env = {k: v for k, v in os.environ.items() if not k.startswith("CAMPAIGN_")}
    for key in ("DISPLAY", "WAYLAND_DISPLAY", "WAYLAND_SOCKET", "XAUTHORITY", "AT_SPI_BUS_ADDRESS",
                "DBUS_SESSION_BUS_ADDRESS", "DBUS_STARTER_ADDRESS", "DBUS_STARTER_BUS_TYPE",
                "DESKTOP_STARTUP_ID", "XDG_ACTIVATION_TOKEN"):
        env.pop(key, None)
    xvfb = os.environ.get("CAMPAIGN_XVFB", "Xvfb")
    xdotool = os.environ.get("CAMPAIGN_XDOTOOL", "xdotool")
    wm = os.environ.get("CAMPAIGN_X11_WM", "xfwm4")

    def log(name):
        stream = (out / name).open("w")
        streams.append(stream)
        return stream
    def launch(argv, **kwargs):
        process = subprocess.Popen(argv, env=env, **kwargs)
        processes.append(process)
        return process
    def run(*argv, required=True):
        return subprocess.run([str(v) for v in argv], env=env, text=True, capture_output=True,
                              check=required, timeout=20).stdout.strip()
    def xdo(*argv, required=True): return run(xdotool, *argv, required=required)
    def window(title):
        found = xdo("search", "--onlyvisible", "--name", f"^{title}$", required=False).splitlines()
        assert len(found) <= 1, (title, found)
        return found[0] if found else None
    def capture(wid, name): run("import", "-window", wid, out / f"{name}.png")
    def store(name, value): (out / f"{name}.json").write_text(json.dumps(value, indent=2, ensure_ascii=False)+"\n")
    def firstline(process):
        assert select.select([process.stdout], [], [], 15)[0], process.args
        value = process.stdout.readline().strip()
        assert value, process.args
        return value

    try:
        private = Path(tempfile.mkdtemp(prefix="catalog-aggregate-x11-"))
        for name in ("runtime", "cache", "config", "data", "state", "home", "caller"):
            (private / name).mkdir(mode=0o700)
        env.update(XDG_RUNTIME_DIR=str(private/"runtime"), XDG_CACHE_HOME=str(private/"cache"),
                   XDG_CONFIG_HOME=str(private/"config"), XDG_DATA_HOME=str(private/"data"),
                   XDG_STATE_HOME=str(private/"state"), HOME=str(private/"home"),
                   GSETTINGS_BACKEND="memory", NO_AT_BRIDGE="0", CAMPAIGN_REAL_HOST=str(host),
                   CAMPAIGN_HOST=str(recorder))
        display = launch([xvfb, "-displayfd", "1", "-screen", "0", "2500x1640x24", "-nolisten", "tcp", "-ac"],
                         stdout=subprocess.PIPE, stderr=log("xvfb.log"), text=True)
        number = firstline(display); assert number.isdigit(); env["DISPLAY"] = ":" + number
        bus = launch(["dbus-daemon", "--session", "--nofork", "--print-address=1"],
                     stdout=subprocess.PIPE, stderr=log("dbus.log"), text=True)
        env["DBUS_SESSION_BUS_ADDRESS"] = firstline(bus)
        session = connect(env["DBUS_SESSION_BUS_ADDRESS"])
        bus_ref = ("org.a11y.Bus", "/org/a11y/bus")
        call(session, bus_ref, PROPERTIES, "Set", GLib.Variant("(ssv)",
             ("org.a11y.Status", "IsEnabled", GLib.Variant("b", True))))
        env["AT_SPI_BUS_ADDRESS"] = call(session, bus_ref, "org.a11y.Bus", "GetAddress")[0]
        access = connect(env["AT_SPI_BUS_ADDRESS"]); children(access, REGISTRY)
        launch([wm, "--compositor=off", "--replace"], stdout=log("wm.log"), stderr=subprocess.STDOUT)
        wait(lambda: "# 0x" in run("xprop", "-root", "_NET_SUPPORTING_WM_CHECK", required=False), "private WM")

        ids, baseline = seed()
        def wire_rows(label=None):
            paths = [wire_by_launch[label]] if label else wire_paths
            return [json.loads(line) for path in paths if path.exists()
                    for line in path.read_text().splitlines(keepends=True) if line.endswith("\n") and line.strip()]
        def settled_wire(label):
            path = wire_by_launch[label]
            if not path.exists(): return False
            before = path.read_bytes()
            if not before.endswith(b"\n"): return False
            time.sleep(.2)
            return before == path.read_bytes()
        def sent(method): return [r["request"] for r in wire_rows() if r["phase"] == "sent" and r["request"]["method"] == method]
        def acked(method): return [r["reply"] for r in wire_rows() if r["phase"] == "ack" and r["request"]["method"] == method]

        def assert_closed_read_workspace_trace(label):
            # Only the exact existing campaign open, read-only queries and
            # private workspace operations are permitted in this journey.
            # Require complete ordered request/receipt pairs; no campaign
            # authoring or public presentation mutation can hide in the trace.
            allowed = {
                "campaign.open", "campaign.inspect", "workspace.apply", "workspace.status",
                "state.subscribe", "map.list", "item.list", "item.get",
                "presentation.live", "presentation.status", "record.publicCard.get",
                "record.lifecycle.get",
            }
            trace = wire_rows(label)
            assert len(trace) % 2 == 0 and trace, (label, trace)
            request_ids = set()
            opened = 0
            for sent_row, ack_row in zip(trace[::2], trace[1::2]):
                request = sent_row["request"]
                assert sent_row["phase"] == "sent" and ack_row["phase"] == "ack"
                assert request == ack_row["request"] and request["id"] == ack_row["reply"]["id"]
                assert request["id"] not in request_ids and "result" in ack_row["reply"]
                request_ids.add(request["id"])
                assert request["method"] in allowed, (label, request["method"])
                opened += request["method"] == "campaign.open"
            assert opened == 1, (label, opened)
            return trace

        def start(label, size):
            wire_path = out / f"{label}-wire.jsonl"
            wire_paths.append(wire_path)
            wire_by_launch[label] = wire_path
            env["CAMPAIGN_CATALOG_WIRE"] = str(wire_path)
            p = launch([str(native), str(package)], cwd=private/"caller", stdout=log(label+".log"), stderr=subprocess.STDOUT)
            assert os.path.samefile(f"/proc/{p.pid}/exe", native)
            report["launches"].append(dict(label=label, pid=p.pid, argv=[str(native), str(package)], wire=str(wire_path)))
            wid = wait(lambda: window("Campaign Manager"), "GM window")
            xdo("windowsize", wid, *size.split("x")); xdo("windowmove", wid, 10, 10); xdo("windowactivate", "--sync", wid)
            def registered():
                for ref in children(access, REGISTRY):
                    pid = call(access, (DBUS, "/org/freedesktop/DBus"), DBUS, "GetConnectionUnixProcessID", GLib.Variant("(s)", (ref[0],)))[0]
                    if pid == p.pid: return ref
            app_ref = wait(registered, "exact native app")
            def native_window_ref():
                found = [c for c in children(access, app_ref) if props(access, c).get("Name") == "Campaign Manager"]
                assert len(found) <= 1, found
                return found[0] if found else None
            gm = wait(native_window_ref, "exact GM accessible window")
            def rows(full=False): return tree(access, gm, full)
            def matches(key): return [r for r in rows() if r["id"] == key]
            def keyed(key):
                found = matches(key); assert len(found) <= 1, (key, found)
                return found[0] if found else None
            def enabled(key):
                row = keyed(key)
                return bool(row and ENABLED in states(access, tuple(row["ref"])))
            def click(key):
                def actionable():
                    row = keyed(key)
                    if not row: return None
                    ref = tuple(row["ref"])
                    if ENABLED not in states(access, ref): return None
                    interfaces = call(access, ref, A, "GetInterfaces")[0]
                    if ACTION not in interfaces: return None
                    return row, ref
                first = wait(actionable, key+" exact enabled Action identity")
                time.sleep(.18)
                second = wait(actionable, key+" admitted Action identity")
                assert first[1] == second[1], (key, first[1], second[1])
                ref = second[1]
                names = [call(access, ref, ACTION, "GetName", GLib.Variant("(i)", (i,)))[0]
                         for i in range(props(access, ref, ACTION)["NActions"])]
                assert "click" in names, (key, names)
                before = len(sent("workspace.apply"))
                assert call(access, ref, ACTION, "DoAction", GLib.Variant("(i)", (names.index("click"),)))[0], key
                events.append(dict(kind="click", key=key, ref=list(ref), action="click", actions=names))
                return before
            def replace(key, value):
                row = wait(lambda: keyed(key) if enabled(key) else None, key+" enabled")
                ref = tuple(row["ref"])
                assert EDITABLE in states(access, ref), (key, row)
                interfaces = call(access, ref, A, "GetInterfaces")[0]
                assert COMPONENT in interfaces, (key, interfaces)
                assert call(access, ref, COMPONENT, "GrabFocus")[0]
                focused = wait(lambda: r if (r := keyed(key)) and tuple(r["ref"]) == ref
                               and FOCUSED in states(access, ref) else None, key+" exact focused")
                assert tuple(focused["ref"]) == ref
                xdo("key", "ctrl+a"); xdo("type", "--clearmodifiers", value)
                def exact_text():
                    if ref not in [tuple(r["ref"]) for r in rows() if r["id"] == key]: return None
                    if TEXT not in call(access, ref, A, "GetInterfaces")[0]: return None
                    return call(access, ref, TEXT, "GetText", GLib.Variant("(ii)", (0, -1)))[0] == value
                wait(exact_text, key+" exact text on same accessible")
                events.append(dict(kind="type", key=key, ref=list(ref), exact=value))
            def close(p, wid):
                xdo("windowactivate", "--sync", wid); xdo("key", "alt+F4")
                assert p.wait(timeout=30) == 0
                wait(lambda: not window("Campaign Manager"), "GM closed")
            def active_destination():
                replies = [r["reply"] for r in wire_rows() if r["phase"] == "ack"
                           and r["request"]["method"] == "workspace.apply" and "result" in r["reply"]]
                assert replies, "No accepted workspace action"
                state = replies[-1]["result"]["state"]["working"]
                focused = state["focusedPane"]
                def find(node):
                    if node["kind"] == "pane":
                        return node if node["id"] == focused else None
                    return find(node["first"]) or find(node["second"])
                pane = find(state["tree"]); assert pane
                active = [t for t in pane["tabs"] if t["id"] == pane["activeTab"]]
                assert len(active) == 1, active
                return active[0]["destination"]
            return p, wid, gm, rows, matches, keyed, enabled, click, replace, close, active_destination

        p, wid, gm, rows, matches, keyed, enabled, click, replace, close, active_destination = start("catalog-main", "1000x1000")
        wait(lambda: enabled("open-campaign"), "campaign open enabled")
        click("open-campaign")
        wait(lambda: enabled("workspace-items"), "campaign loaded")
        click("workspace-items")
        wait(lambda: enabled("catalog-column-2"), "catalog ready")
        click("catalog-column-2")
        wait(lambda: keyed("catalog-column-2") and props(access, tuple(keyed("catalog-column-2")["ref"])).get("Name") == "✓ Quality",
             "Quality selected")
        click("catalog-sort-0")
        wait(lambda: keyed("catalog-sort-0") and props(access, tuple(keyed("catalog-sort-0")["ref"])).get("Name") == "Cost ↑",
             "cost ascending")
        click("catalog-sort-0")
        wait(lambda: keyed("catalog-sort-0") and props(access, tuple(keyed("catalog-sort-0")["ref"])).get("Name") == "Cost ↓",
             "cost descending")
        replace("catalog-filter", "e")
        click("catalog-filter-apply")
        def catalog_rows():
            rs = rows()
            row_keys = [r for r in rs if r["id"].startswith("directory-") and "-item-" in r["id"]]
            indexes = [int(r["id"].rsplit("-", 1)[1]) for r in row_keys]
            assert len(indexes) == len(set(indexes)), indexes
            return sorted(row_keys, key=lambda r:int(r["id"].rsplit("-", 1)[1]))
        def assert_catalog_order(current):
            indexes = [int(r["id"].rsplit("-", 1)[1]) for r in current]
            names = [r["name"] for r in current]
            assert len(current) >= 4 and indexes == list(range(indexes[0], indexes[0]+len(current))), (indexes, names)
            assert names == [EXPECTED[index] for index in indexes], (names, indexes)
            assert "Hidden Archived" not in names
        def first_rows_ready():
            current = catalog_rows()
            indexes = [int(r["id"].rsplit("-", 1)[1]) for r in current]
            return current if len(current) >= 4 and indexes[0] == 0 \
                and indexes == list(range(len(current))) else None
        wait(first_rows_ready, "exact first filtered/sorted rows")
        assert_catalog_order(catalog_rows())
        def item_key(index):
            found = [r["id"] for r in catalog_rows() if r["id"].rsplit("-", 1)[1] == str(index)]
            assert len(found) == 1, (index, found)
            return found[0]
        click(item_key(0))
        wait(lambda: keyed("item-edit"), "first item detail mounted")
        wait(lambda: active_destination() == {"kind":"record", "recordKind":"item", "recordId":ids["Emerald Ring"]},
             "first selected item active")
        click("workspace-items")
        wait(lambda: active_destination() == {"kind":"directory", "directory":"items"}
             and len(catalog_rows()) >= 4, "catalog returned and active")
        assert_catalog_order(catalog_rows())
        click(item_key(1))
        wait(lambda: active_destination() == {"kind":"record", "recordKind":"item", "recordId":ids["Amber Amulet"]},
             "second selected item active")
        click("workspace-items")
        wait(lambda: active_destination() == {"kind":"directory", "directory":"items"}
             and len(catalog_rows()) >= 4, "catalog focused and active")
        assert_catalog_order(catalog_rows())

        def viewport():
            found = [r for r in rows() if r["id"].startswith("catalog-table-")]
            assert len(found) == 1, found
            ext = call(access, tuple(found[0]["ref"]), COMPONENT, "GetExtents", GLib.Variant("(u)", (0,)))[0]
            x, y, w, h = ext
            assert w > 0 and h > 0 and x >= 0 and y >= 0
            return tuple(map(int, ext))
        view0 = viewport()
        capture(wid, "catalog-before-scroll")
        def rect(key):
            row = keyed(key); assert row, key
            return tuple(call(access, tuple(row["ref"]), COMPONENT, "GetExtents", GLib.Variant("(u)", (0,)))[0])
        name_before, cost_before = rect("catalog-sort-name"), rect("catalog-sort-0")
        def catalog_position():
            replies = [r["reply"] for r in wire_rows() if r["phase"] == "ack"
                       and r["request"]["method"] == "workspace.apply" and "result" in r["reply"]]
            assert replies, "No successful workspace.apply acknowledgement"
            root = replies[-1]["result"]["state"]["working"]["tree"]
            def find(node):
                if node["kind"] == "pane":
                    for tab in node["tabs"]:
                        if tab["destination"] == {"kind":"directory", "directory":"items"}: return tab["position"]
                    return None
                return find(node["first"]) or find(node["second"])
            position = find(root); assert position is not None
            return position
        # Actual X11 Shift+wheel events over the exact catalog viewport. X11
        # button 6 is not consistently translated by Rune; Shift+button 5 is.
        x, y, w, h = view0
        xdo("mousemove", x+w//2, y+h//2)
        xdo("keydown", "Shift_L")
        try: xdo("click", "--repeat", 6, "--delay", 45, 5)
        finally: xdo("keyup", "Shift_L")
        wait(lambda: catalog_position()["scrollX"] > 10, "horizontal wheel checkpoint")
        time.sleep(.35)
        after_x = viewport()
        assert after_x[0] == view0[0], (view0, after_x)
        # Name stays put; Cost moves under the pinned Name column.
        name_after_x, cost_after_x = rect("catalog-sort-name"), rect("catalog-sort-0")
        assert abs(name_after_x[0]-name_before[0]) < 2, (name_before, name_after_x)
        assert cost_before[0]-cost_after_x[0] > 10, (cost_before, cost_after_x)
        capture(wid, "catalog-horizontal")
        indexes_before_y = [int(r["id"].rsplit("-", 1)[1]) for r in catalog_rows()]
        assert indexes_before_y[0] == 0
        x, y, w, h = viewport()
        xdo("mousemove", x+w//2, y+h//2)
        xdo("click", "--repeat", 2, "--delay", 45, 5)
        wait(lambda: catalog_position()["scrollY"] > 10, "vertical wheel checkpoint")
        first_vertical_y = catalog_position()["scrollY"]
        first_scrolled_rows = catalog_rows()
        assert_catalog_order(first_scrolled_rows)
        first_scrolled_indexes = [int(r["id"].rsplit("-", 1)[1]) for r in first_scrolled_rows]
        assert first_scrolled_indexes[0] > indexes_before_y[0], (indexes_before_y, first_scrolled_indexes)
        # Continue to the exact indexed row 20. The table heading is above
        # this vertical viewport, so its pinning is checked in the horizontal
        # capture before scrolling vertically.
        x, y, w, h = viewport()
        xdo("mousemove", x+w//2, y+h//2)
        xdo("click", 5)
        wait(lambda: catalog_position()["scrollY"] > first_vertical_y
             and 20 in [int(r["id"].rsplit("-", 1)[1]) for r in catalog_rows()], "row 20 mounted after scroll")
        time.sleep(.45)
        rows_after_y = catalog_rows()
        assert_catalog_order(rows_after_y)
        scrolled_indexes = [int(r["id"].rsplit("-", 1)[1]) for r in rows_after_y]
        assert 20 in scrolled_indexes, scrolled_indexes
        capture(wid, "catalog-scrolled")
        scrolled_viewport = viewport()
        assert all(abs(a-b) < 2 for a, b in zip(scrolled_viewport, after_x)), (scrolled_viewport, after_x)
        row_after_y = rect(item_key(20))
        events.append(dict(kind="scroll", axis="horizontal", delta=6, viewport=list(view0), position=catalog_position()))
        events.append(dict(kind="scroll", axis="vertical", delta=13, viewport=list(viewport()), position=catalog_position()))
        store("atspi-actions", events)
        close(p, wid)
        wait(lambda: settled_wire("catalog-main"), "main worker trace closed")

        # Independent fresh host readback after the native writer lock closes.
        opened, status, listing, raw = rpc(host, env, [
            ("campaign.open", dict(path=str(package), expectedRevision=0)),
            ("workspace.status", {}), ("item.list", {}), ("campaign.inspect", {})])
        assert opened["campaign"] == baseline and raw["campaign"] == baseline, "raw source changed"
        assert not raw["dirty"]
        assert not any(i["name"] == "Hidden Archived" for i in listing["items"])
        tree_tabs = []
        def walk_tabs(node):
            if node["kind"] == "pane": return [(node["id"], tab) for tab in node["tabs"]]
            return walk_tabs(node["first"]) + walk_tabs(node["second"])
        tree_tabs = walk_tabs(status["state"]["working"]["tree"])
        item_tabs = [(pane, tab) for pane, tab in tree_tabs
                     if tab["destination"].get("kind") == "record" and tab["destination"].get("recordKind") == "item"]
        expected_ids = {ids["Emerald Ring"], ids["Amber Amulet"]}
        assert {tab["destination"]["recordId"] for _, tab in item_tabs} == expected_ids, item_tabs
        assert len(item_tabs) == 2 and len({pane for pane, _ in item_tabs}) == 1, item_tabs
        catalog = [(pane, tab) for pane, tab in tree_tabs if tab["destination"] == {"kind":"directory", "directory":"items"}]
        assert len(catalog) == 1, catalog
        catalog_pane, catalog_tab = catalog[0]
        assert catalog_tab["position"]["filter"] == "e"
        assert catalog_tab["position"]["catalog"] == dict(columnIds=["cost", "stock", "quality"], sortKey="cost", descending=True)
        assert catalog_tab["position"]["selectedRecordId"] == ids["Amber Amulet"]
        assert catalog_tab["position"]["scrollX"] > 10 and catalog_tab["position"]["scrollY"] > 10
        assert catalog_pane != item_tabs[0][0]
        root = status["state"]["working"]["tree"]
        def has_dest(node, destination):
            if node["kind"] == "pane": return any(t["destination"] == destination for t in node["tabs"])
            return has_dest(node["first"], destination) or has_dest(node["second"], destination)
        splits=[]
        def collect(node):
            if node["kind"] != "pane": splits.append(node); collect(node["first"]); collect(node["second"])
        collect(root)
        assert any(s.get("axis") == "horizontal"
                   and has_dest(s["first"], {"kind":"directory", "directory":"items"})
                   and has_dest(s["second"], {"kind":"record", "recordKind":"item", "recordId":ids["Emerald Ring"]})
                   for s in splits), root
        main_wire = assert_closed_read_workspace_trace("catalog-main")
        actions = [r["request"] for r in main_wire if r["phase"] == "sent" and r["request"]["method"] == "workspace.apply"]
        assert actions and all(r["params"].get("action") for r in actions), actions
        assert any(a["params"]["action"].get("kind") == "setPosition" for a in actions)
        assert all("result" in r["reply"] and r["reply"].get("id") == r["request"].get("id")
                   for r in main_wire if r["phase"] == "ack" and r["request"]["method"] == "workspace.apply"), main_wire
        assert not any(r["phase"] == "sent" and r["request"]["method"] == "campaign.save" for r in main_wire)
        store("readback", dict(opened=opened, status=status, listing=listing, inspection=raw,
                                workspaceActions=actions, baseline=baseline, ids=ids))

        # Fresh native reopen independently validates persisted scroll, filter,
        # sort, columns, selected ID, and visual pinning.
        p, wid, gm, rows, matches, keyed, enabled, click, replace, close, active_destination = start("catalog-reopen", "1000x1000")
        wait(lambda: enabled("open-campaign"), "fresh open ready")
        click("open-campaign")
        wait(lambda: enabled("workspace-items"), "fresh campaign loaded")
        click("workspace-items")
        wait(lambda: keyed("catalog-filter") and call(access, tuple(keyed("catalog-filter")["ref"]), TEXT,
             "GetText", GLib.Variant("(ii)", (0, -1)))[0] == "e", "filter restored")
        assert_catalog_order(catalog_rows())
        restored_viewport = viewport()
        assert all(abs(a-b) < 2 for a, b in zip(restored_viewport, scrolled_viewport)), (restored_viewport, scrolled_viewport)
        restored_row20 = rect(item_key(20))
        assert all(abs(a-b) < 2 for a, b in zip(restored_row20, row_after_y)), (restored_row20, row_after_y)
        reopened_receipts = [r["reply"]["result"] for r in wire_rows("catalog-reopen")
                             if r["phase"] == "ack" and r["request"]["method"] in ("workspace.status", "workspace.apply")
                             and "result" in r["reply"]]
        assert reopened_receipts, "Fresh launch has no accepted workspace receipt"
        reopened_state = reopened_receipts[-1]["state"]
        reopened_tabs = walk_tabs(reopened_state["working"]["tree"])
        reopened_catalogs = [(pane, tab) for pane, tab in reopened_tabs
                             if tab["destination"] == {"kind":"directory", "directory":"items"}]
        assert len(reopened_catalogs) == 1, reopened_catalogs
        reopened_position = reopened_catalogs[0][1]["position"]
        assert reopened_position["selectedRecordId"] == ids["Amber Amulet"], reopened_position
        assert reopened_position["filter"] == "e"
        assert reopened_position["catalog"] == dict(columnIds=["cost", "stock", "quality"], sortKey="cost", descending=True)
        assert reopened_position == catalog_tab["position"], (reopened_position, catalog_tab["position"])
        capture(wid, "catalog-reopened")
        close(p, wid)
        wait(lambda: settled_wire("catalog-reopen"), "reopen worker trace closed")
        assert_closed_read_workspace_trace("catalog-reopen")
        report["candidateAfter"] = {str(path): digest(path) for path in (native, host)}
        assert report["candidateAfter"] == hashes
        report["wireRows"] = {label: len(wire_rows(label)) for label in wire_by_launch}
        report["passed"] = True
    except Exception as error:
        report["passed"] = False; report["error"] = repr(error)
        try:
            if wid := window("Campaign Manager"): capture(wid, "failed-gm")
        except Exception: pass
        try:
            if "rows" in locals(): store("failed-tree", rows(True))
        except Exception: pass
        raise
    finally:
        for p in reversed(processes):
            if p.poll() is None: p.terminate()
        for p in reversed(processes):
            try: p.wait(timeout=8)
            except subprocess.TimeoutExpired: p.kill(); p.wait()
        for stream in streams: stream.close()
        if out.exists():
            report["wireSha256"] = {label: digest(path) for label, path in wire_by_launch.items() if path.exists()}
            report["images"] = {p.name:digest(p) for p in sorted(out.glob("*.png"))}
            store("report", report)
    print("PASS: actual X11 Item catalog filter/sort/scroll, pinned Name, stable selection, docking and reopen")


if __name__ == "__main__": main()
