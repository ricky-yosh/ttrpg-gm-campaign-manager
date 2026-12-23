#!/usr/bin/env python3
"""Run the real Blood/bsqlite transaction boundary in a disposable workspace."""

import hashlib
import os
from pathlib import Path
import platform
import select
import shutil
import signal
import sqlite3
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]


def build(work):
    # Keep the process launcher out of every product binary.
    for name in ("contract", "storage", "bsqlite", "verify"):
        source = ROOT / "pkg" / name
        if not source.exists():
            source = ROOT / "build/blood-src/pkg" / name
        shutil.copytree(source, work / "pkg" / name)
    (work / "workspace.blood").write_text('Workspace { members: ["pkg/*"] }\n')
    probe = work / "pkg/probe"
    probe.mkdir()
    (probe / "package.blood").write_text(
        'Package { name: "probe", deps: [Dep { name: "contract" }, '
        'Dep { name: "storage", caps: [.Clock,.Fs,.Random,.Stdio] }] }\n'
    )
    shutil.copyfile(Path(__file__).with_name("probe.blood"), probe / "probe.blood")
    exe = work / "probe"
    env = {**os.environ, "BLOOD_NO_VERDICT_CACHE": "1", "BLOOD_JOBS": "1"}
    subprocess.run([ROOT / "scripts/blood", "build", "probe.main", "-o", exe],
                   cwd=work, env=env, check=True)
    return exe


def inventory(folder):
    return {p.name: (p.stat().st_mode & 0o777, p.stat().st_size,
                     hashlib.sha256(p.read_bytes()).hexdigest())
            for p in sorted(folder.iterdir())}


def invoke(exe, db, mode):
    subprocess.run([exe, db, mode], check=True, timeout=30)


def interrupt(exe, db, mode, expected):
    invoke(exe, db, "seed")
    with subprocess.Popen([exe, db, mode], stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE) as child:
        try:
            ready, _, _ = select.select([child.stdout], [], [], 30)
            if not ready or child.stdout.readline() != (mode + "\n").encode():
                raise RuntimeError(f"failed to reach {mode} COMMIT")
        finally:
            child.kill()
            child.wait(timeout=10)
        if child.returncode != -signal.SIGKILL:
            raise RuntimeError(f"owner exited unexpectedly: {child.returncode}")
    snapshot = inventory(db.parent)
    if ("campaign.db" not in snapshot or set(snapshot) -
            {"campaign.db", "campaign.db-wal", "campaign.db-shm", "campaign.db-journal"}):
        raise RuntimeError(f"unexpected sidecars: {snapshot}")
    if mode == "after" and snapshot.get("campaign.db-wal", (0, 0))[1] <= 32:
        raise RuntimeError("missing committed WAL frames")
    # Read a disposable copy independently, including pending WAL frames.
    copy = db.parent.with_name(mode + "-reader")
    shutil.copytree(db.parent, copy)
    revision = "1" if expected == "old" else "2"
    expected_body = '{"name":"Old"}' if expected == "old" else '{"name":"新しい 🐉"}'
    reader = sqlite3.connect(copy / db.name)
    try:
        row = reader.execute("SELECT id, version, body FROM records").fetchall()
        head = reader.execute("SELECT head FROM campaign").fetchone()
        ops = reader.execute("SELECT op, digest FROM receipts ORDER BY rowid").fetchall()
        if (row != [("npc:hero", revision, expected_body)] or head != (revision,) or
                ops != [(f"op-{i}", (b"a" if i == 1 else b"b") * 64) for i in range(1, int(revision) + 1)]):
            raise RuntimeError("independent reader found a torn tuple")
    finally:
        reader.close()
    invoke(exe, db, expected)
    if snapshot != inventory(db.parent):
        raise RuntimeError("read-only inspection altered the crashed package")
    invoke(exe, db, "recover-" + expected)
    invoke(exe, db, expected)
    print(f"SIGKILL {mode} COMMIT -> {expected} tuple, unchanged inspection", snapshot)


def future_schema(exe, work):
    # Exercise a future user_version visible only through the WAL. SQLite is
    # an independent fixture writer. Blood performs all application reads.
    source = work / "seed.db"
    invoke(exe, source, "seed")
    dest = work / "future/campaign.db"
    dest.parent.mkdir()
    conn = sqlite3.connect(source)
    try:
        conn.execute("PRAGMA journal_mode=WAL")
        conn.execute("PRAGMA wal_autocheckpoint=0")
        if conn.execute("PRAGMA user_version").fetchone() != (1,):
            raise RuntimeError("unexpected baseline schema")
        conn.execute("PRAGMA wal_checkpoint(TRUNCATE)").fetchall()
        conn.execute("PRAGMA user_version=2")
        conn.commit()
        shutil.copyfile(source, dest)
        baseline = inventory(dest.parent)
        invoke(exe, dest, "old")
        if inventory(dest.parent) != baseline:
            raise RuntimeError("inspection of checkpointed database wrote sidecars")
        shutil.copyfile(str(source) + "-wal", str(dest) + "-wal")
    finally:
        conn.close()
    if int.from_bytes(dest.read_bytes()[60:64], "big") != 1:
        raise RuntimeError("future schema absent from WAL-only fixture")
    before = inventory(dest.parent)
    invoke(exe, dest, "reject")
    if inventory(dest.parent) != before:
        raise RuntimeError("future schema inspection altered the package")
    print("future schema in WAL refused without file changes", before)


def filesystem(path):
    if platform.system() == "Linux":
        return subprocess.check_output(["stat", "-f", "-c", "%T", path], text=True).strip()
    device = subprocess.check_output(["df", "-P", path], text=True).splitlines()[-1].split()[0]
    mounts = subprocess.check_output(["/sbin/mount"], text=True)
    for line in mounts.splitlines():
        if line.startswith(device + " on "):
            return line.rsplit(" (", 1)[-1].split(",", 1)[0].rstrip(")")
    return "unknown"


def main():
    subprocess.run([ROOT / "scripts/blood", "--version"], check=True)
    print("Native Blood bsqlite", platform.system(), platform.release(), platform.machine(),
          filesystem(ROOT), "SQLite reader", sqlite3.sqlite_version, flush=True)
    (ROOT / "build").mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=ROOT / "build", prefix="storage-test-") as tmp:
        work = Path(tmp)
        exe = build(work)
        for mode, expected in (("before", "old"), ("after", "new")):
            folder = work / mode
            folder.mkdir(mode=0o700)
            interrupt(exe, folder / "campaign.db", mode, expected)
        future_schema(exe, work)


if __name__ == "__main__":
    main()
