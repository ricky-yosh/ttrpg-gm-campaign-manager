"""J1-S.5 and J1-S.6 exercise closed packages exclusively."""

from contextlib import closing
import json
import shutil
import sqlite3
import subprocess
import sys

from host import DB, SIDECARS, TIMEOUT, compact, digest, inventory, seed


def creators(t):
    # Release both real create commands from a pipe barrier. The vault fault
    # harness separately places a second barrier at the OS rename boundary.
    launch = "import os,sys;sys.stdin.buffer.read(1);os.execv(sys.argv[1],sys.argv[1:])"
    args = [sys.executable, "-B", "-c", launch, t.cli, "--json", "create", t.path]
    children = []
    try:
        for _ in range(2):
            children.append(subprocess.Popen(args, env=t.env, stdin=subprocess.PIPE,
                                             stdout=subprocess.PIPE, stderr=subprocess.PIPE))
        for child in children:
            t.record("creator", pid=child.pid)
            child.stdin.write(b"G")
            child.stdin.flush()
        successes = 0
        for child in children:
            out, _ = child.communicate(timeout=TIMEOUT)
            value = json.loads(out)
            t.record("created", pid=child.pid, code=child.returncode, result=value)
            if child.returncode == 0:
                assert value == {"ok": True}
                successes += 1
            else:
                assert child.returncode > 0 and value["error"]["data"]["kind"] == "storage.write_failed"
        assert successes == 1
    finally:
        for child in children:
            if child.poll() is None:
                child.kill()
            child.wait(timeout=TIMEOUT)
    before = inventory(t.path)
    t.offline("create", t.path, error=("storage.write_failed",))
    assert inventory(t.path) == before
    empty = t.folder / "empty.campaign"
    empty.mkdir(mode=0o700)
    untouched = inventory(empty)
    t.offline("create", empty, error=("storage.write_failed",))
    assert inventory(empty) == untouched
    state = t.check()
    assert state["head"] == state["baseline"] == "0"
    assert not any(state[k] for k in ("rows", "journal", "receipts"))
    with t.live() as peer:
        assert peer.head == dict(campaign=state["campaign"], epoch=state["epoch"],
                                 revision="0", cutoff="0")


def invalid_package(t, case):
    t.offline("create", t.path)
    manifest = t.path / "manifest.json"
    contents = json.loads(manifest.read_text())
    outside = t.folder / "other.db"
    outside.write_bytes(b"outside")
    kind = "package.invalid"
    if case in ("future-manifest", "future-no-lock"):
        contents["format"] = 2
    if case in ("current-no-lock", "future-no-lock"):
        (t.path / "owner.lock").unlink()
        kind = "ipc.identity"
    elif case == "foreign":
        contents["database"] = "campaign.sqlite"
        (t.path / DB).rename(t.path / "campaign.sqlite")
    elif case == "escape":
        contents["database"] = "../other.db"
    elif case == "symlink":
        (t.path / DB).unlink()
        (t.path / DB).symlink_to(outside)
    elif case == "identity":
        contents["campaign"] = "another"
    elif case == "sidecar":
        (t.path / "campaign.db-mj123").write_bytes(b"unsupported")
    manifest.write_text(compact(contents))
    t.reject(t.path, kind)
    assert outside.read_bytes() == b"outside"


def wal_only(t):
    # Use an independent fixture producer. Preserve its committed frames before
    # SQLite closes the last connection and checkpoints the journal.
    seed(t)
    writer = t.folder / "producer"
    shutil.copytree(t.path, writer)
    with closing(sqlite3.connect(writer / DB)) as db:
        db.execute("PRAGMA wal_autocheckpoint=0")
        assert db.execute("PRAGMA user_version").fetchall() == [(1,)]
        assert db.execute("PRAGMA wal_checkpoint(TRUNCATE)").fetchone()[0] == 0
        db.execute("PRAGMA user_version=2")
        db.commit()
        for suffix in SIDECARS:
            (t.path / (DB + suffix)).unlink(missing_ok=True)
        shutil.copyfile(writer / DB, t.path / DB)
        control = t.folder / "control.campaign"
        shutil.copytree(t.path, control)
        shutil.copyfile(writer / (DB + "-wal"), t.path / (DB + "-wal"))
    assert int.from_bytes((t.path / DB).read_bytes()[60:64], "big") == 1
    with t.live(control) as peer:
        assert peer.head["revision"] == "1"
    oracle = t.folder / "oracle"
    shutil.copytree(t.path, oracle)
    with closing(sqlite3.connect(oracle / DB)) as db:
        assert db.execute("PRAGMA user_version").fetchall() == [(2,)]
    t.record("schema", main=1, with_wal=2)
    t.reject(t.path, "storage.corrupt")


def alter_database(path, sql, params=()):
    with closing(sqlite3.connect(path / DB)) as db:
        change = db.execute(sql, params)
        assert change.rowcount != 0
        db.commit()
        assert db.execute("PRAGMA integrity_check").fetchall() == [("ok",)]


def duplicate_record(path):
    # A legal SQL INSERT cannot bypass the primary key. Alter one cell of this
    # detached synthetic table leaf, leaving its unique index inconsistent.
    main = path / DB
    with closing(sqlite3.connect(main)) as db:
        assert db.execute("PRAGMA wal_checkpoint(TRUNCATE)").fetchone()[0] == 0
        page = db.execute("SELECT rootpage FROM sqlite_schema WHERE name='records'").fetchone()[0]
        size = db.execute("PRAGMA page_size").fetchone()[0]
    offset = (page - 1) * size
    with main.open("r+b") as file:
        file.seek(offset)
        leaf = file.read(size)
        assert leaf[0] == 13 and leaf.count(b"npc:sage") == 1
        file.seek(offset)
        file.write(leaf.replace(b"npc:sage", b"npc:hero"))
    with closing(sqlite3.connect(main)) as db:
        ids = [row[0] for row in db.execute("SELECT id FROM records NOT INDEXED")]
        assert ids.count("npc:hero") == 2 and "npc:sage" not in ids
        assert db.execute("PRAGMA integrity_check").fetchall() != [("ok",)]


def corrupt(t, case):
    state = seed(t)
    path = t.path
    asset = path / "assets" / state["rows"]["map:tile"]["body"]["image"]
    if case == "header":
        with (path / DB).open("r+b") as db:
            db.write(b"invalid database")
    elif case == "duplicate-record-id":
        duplicate_record(path)
    elif case == "non-wal":
        with closing(sqlite3.connect(path / DB)) as db:
            assert db.execute("PRAGMA journal_mode=DELETE").fetchone() == ("delete",)
            assert db.execute("PRAGMA integrity_check").fetchall() == [("ok",)]
    elif case == "missing-receipt":
        alter_database(path, "DELETE FROM receipts WHERE op='seed'")
        before = inventory(path)
        result = subprocess.run([t.cli, "--package", path, "rpc", "state.head", "{}"],
                                env=t.env, capture_output=True, timeout=TIMEOUT)
        problem = json.loads(result.stdout)["error"]["data"]
        assert result.returncode != 0 and problem["kind"] == "storage.corrupt", problem
        assert inventory(path) == before
    elif case == "malformed-receipt":
        alter_database(path, "UPDATE receipts SET digest=x'00' WHERE op='seed'")
    elif case == "missing-journal":
        alter_database(path, "DELETE FROM journal")
    elif case == "duplicate-journal-id":
        group = state["journal"]["1"]
        group["changes"][1] = group["changes"][0]
        alter_database(path, "UPDATE journal SET entry=?", (compact(group),))
    elif case == "mismatched-row":
        alter_database(path, "UPDATE records SET body='{}' WHERE id='npc:hero'")
    elif case == "unknown-schema":
        alter_database(path, "CREATE TABLE unsupported (x TEXT)")
    elif case == "missing-image":
        asset.unlink()
    elif case == "bad-hash":
        asset.write_bytes(b"tampered")
    elif case == "damaged-backup":
        backup = t.folder / "backup.campaign"
        t.offline("backup", path, backup)
        (backup / "assets" / asset.name).write_bytes(b"tampered")
        t.reject(backup, "storage.corrupt", "restore")
        assert t.check() == state
        return
    else:
        # Isolate domain validation. The restored baseline has no old journal
        # or receipts whose mismatch could independently cause rejection.
        path = t.folder / "baseline.campaign"
        t.offline("restore", t.path, path)
        row_id = "note:prep" if case == "broken-link" else "map:tile"
        body = state["rows"][row_id]["body"]
        if case == "broken-link":
            body["session"] = "session:missing"
        elif case == "malformed-image":
            data = b"invalid PPM"
            body["image"] = digest(data)
            file = path / "assets" / body["image"]
            file.touch(mode=0o600)
            file.write_bytes(data)
        else:
            assert case == "wrong-geometry"
            body["width"] += 1
        alter_database(path, "UPDATE records SET body=? WHERE id=?", (compact(body), row_id))
        assert t.check(path)["rows"][row_id]["body"] == body
    t.reject(path, "storage.corrupt")


def restore(t):
    state = seed(t)
    source = inventory(t.path)
    backup, fresh = t.folder / "backup.campaign", t.folder / "restored.campaign"
    t.offline("backup", t.path, backup)
    assert t.check(backup) == state and inventory(t.path) == source
    saved = inventory(backup)
    # A backup may tighten permissions and must have independent inodes.
    assert saved.keys() == source.keys()
    for name, entry in source.items():
        assert saved[name]["inode"] != entry["inode"]
        if "sha256" in entry:
            assert saved[name]["sha256"] == entry["sha256"]
    t.offline("restore", backup, fresh)
    baseline = t.check(fresh)
    assert baseline["campaign"] == state["campaign"] and baseline["epoch"] != state["epoch"]
    assert all(baseline[k] == state["head"] for k in ("baseline", "cutoff", "head", "pruned"))
    assert not baseline["journal"] and not baseline["receipts"]
    assert baseline["rows"] == state["rows"]
    with t.live(fresh) as peer:
        assert peer.head["epoch"] == baseline["epoch"]
        assert peer.call("receipt.get", {"key": "seed"}) == {"receipt": None}
        assert peer.call("history.status") == {"undo": [], "redo": []}
        assert peer.call("activity.list")["groups"] == []
        edit = peer.mutation("next", {"npc:sage": "1"},
                             rows=[{"id": "npc:sage", "body": {"name": "After"}}])
        peer.call("campaign.edit", edit | {"epoch": state["epoch"]}, error="access.denied")
        assert peer.call("state.head") == peer.head
        receipt = peer.call("campaign.edit", edit)
        assert receipt["revision"] == "2" and peer.call("campaign.edit", edit) == receipt
    after = t.check(fresh)
    assert after["head"] == "2" and after["receipts"] == {"next": receipt}
    assert after["rows"]["npc:sage"]["body"]["name"] == "After"
    assert inventory(backup) == saved and inventory(t.path) == source


CASES = {"J1-S.5-creators": creators, "J1-S.5-future-wal": wal_only, "J1-S.6-restore": restore}
for label in ("future-manifest", "future-no-lock", "current-no-lock", "foreign", "escape",
              "symlink", "identity", "sidecar"):
    CASES[f"J1-S.5-{label}"] = lambda t, case=label: invalid_package(t, case)
for label in ("header", "missing-receipt", "malformed-receipt", "missing-journal",
              "duplicate-journal-id", "duplicate-record-id", "non-wal", "mismatched-row",
              "unknown-schema", "missing-image", "bad-hash", "damaged-backup", "broken-link",
              "malformed-image", "wrong-geometry"):
    CASES[f"J1-S.6-{label}"] = lambda t, case=label: corrupt(t, case)
