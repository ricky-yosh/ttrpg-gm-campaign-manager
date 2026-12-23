"""Run synthetic package races and fault cases. No database or owner claims."""

import hashlib
import os
from pathlib import Path
import select
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
DB_FILES = ("campaign.db", "campaign.db-wal", "campaign.db-shm", "campaign.db-journal")


def stage_faults(work):
    vault = work / "pkg/vault"
    shutil.copy(HERE / "faults.c", vault)
    manifest = vault / "package.blood"
    original = manifest.read_text()
    assert original.count('"posix.c"') == 1
    manifest.write_text(original.replace('"posix.c"', '"faults.c"'))


def build(work):
    for name in ("contract", "vault"):
        shutil.copytree(ROOT / "pkg" / name, work / "pkg" / name)
    (work / "workspace.blood").write_text('Workspace { members: ["pkg/*", "cmd/*"] }\n')
    stage_faults(work)
    probe = work / "cmd/probe"
    probe.mkdir(parents=True)
    shutil.copy(HERE / "probe.blood", probe)
    (probe / "package.blood").write_text(
        'Package { name: "probe", entry: "probe.main", deps: [Dep { name: "vault", '
        'allow_ffi: true }, Dep { name: "contract" }] }\n'
    )
    exe = work / "probe"
    subprocess.run(
        [ROOT / "scripts/blood", "build", "probe.main", "-o", exe],
        cwd=work, check=True, env=dict(os.environ, BLOOD_NO_VERDICT_CACHE="1", BLOOD_JOBS="1"),
    )
    return exe


def probe(exe, action, path, value="", *, fault="", expected=0, kind=""):
    result = subprocess.run(
        [exe, action, path, value], env=dict(os.environ, VAULT_FAULT=fault),
        capture_output=True, text=True, timeout=20,
    )
    assert result.returncode == expected, (action, result)
    if kind:
        assert result.stderr.strip() == kind, result
    return result.stdout


def prepare(exe, target, identity):
    stage = Path(probe(exe, "stage", target, identity))
    for name in DB_FILES:
        file = stage / name
        file.touch(mode=0o600)
        file.write_bytes(f"{name} {identity}".encode())
    return stage


def inventory(path):
    # Never dereference links, including in the independent oracle.
    if path.is_symlink():
        return os.readlink(path)
    if path.is_dir():
        return {p.name: inventory(p) for p in path.iterdir()}
    return hashlib.sha256(path.read_bytes()).hexdigest()


def races(exe, root):
    target = root / "race.campaign"
    stages = [prepare(exe, target, name) for name in ("a", "b")]
    before = [inventory(stage) for stage in stages]
    peers = [subprocess.Popen([exe, "install", stage, target],
                              env=dict(os.environ, VAULT_FAULT="race"), stdin=subprocess.PIPE,
                              stdout=subprocess.PIPE, stderr=subprocess.PIPE)
             for stage in stages]
    # Both processes must reach the exclusive rename before either can proceed.
    for peer in peers:
        assert select.select([peer.stdout], [], [], 20)[0]
        assert peer.stdout.read(1) == b"R"
    for peer in peers:
        peer.stdin.write(b"G")
        peer.stdin.flush()
    for peer in peers:
        peer.communicate(timeout=20)
    exits = [p.returncode for p in peers]
    assert sorted(exits) == [0, 1], exits
    winner = exits.index(0)
    assert inventory(target) == before[winner]
    assert inventory(stages[1 - winner]) == before[1 - winner]
    assert probe(exe, "inspect", target) == ("a", "b")[winner]

    for fault, status in (("before", 81), ("after", 82), ("directory", 1)):
        dest = root / f"{fault}.campaign"
        stage = prepare(exe, dest, "test")
        prior = inventory(stage)
        probe(exe, "install", stage, dest, fault=fault, expected=status,
              kind="storage.unknown" if fault == "directory" else "")
        assert (not dest.exists()) == (fault == "before")
        assert inventory(stage if fault == "before" else dest) == prior


def copies(exe, root):
    for index, present in enumerate(((), ("-journal",), ("-wal",), ("-wal", "-shm"),
                                     ("-wal", "-shm", "-journal"))):
        path = root / f"source-{index}.campaign"
        stage = prepare(exe, path, "copy")
        for suffix in ("-wal", "-shm", "-journal"):
            if suffix not in present:
                (stage / f"campaign.db{suffix}").unlink()
        probe(exe, "install", stage, path)
        before = inventory(path)
        destination = root / f"copy-{index}.campaign"
        clone = Path(probe(exe, "copy", path, destination))
        assert inventory(clone) == before
        probe(exe, "install", clone, destination)
        assert inventory(destination) == inventory(path) == before

    # Failed staging must leave neither a destination nor a private duplicate.
    # Unrelated stages and previously installed copies must survive.
    probe(exe, "put", path, "fixture")
    destination = root / "failed.campaign"
    sibling = root / "concurrent.campaign"
    in_progress = prepare(exe, sibling, "concurrent")
    before = inventory(root)
    for _ in range(2):
        for fault in ("setup", "write"):
            probe(exe, "stage", destination, "new", fault=fault, expected=1,
                  kind="storage.write_failed")
            assert inventory(root) == before, fault
        for fault in ("setup", "file", "sidecar", "asset"):
            probe(exe, "copy", path, destination, fault=fault,
                  expected=1, kind="storage.write_failed")
            assert inventory(root) == before, fault

    # Change an already copied main file, preserving size. No mixed clone can pass.
    child = subprocess.Popen([exe, "copy", path, path], stdin=subprocess.PIPE,
                             stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                             env=dict(os.environ, VAULT_FAULT="mutate"))
    assert select.select([child.stdout], [], [], 20)[0]
    assert child.stdout.read(1) == b"R"
    db = path / "campaign.db"
    data = db.read_bytes()
    db.write_bytes(data.replace(b"copy", b"edit"))
    _, error = child.communicate(input=b"G", timeout=20)
    assert child.returncode == 1 and error.strip() == b"storage.corrupt", error
    before[path.name]["campaign.db"] = inventory(db)
    assert inventory(root) == before
    probe(exe, "install", in_progress, sibling)
    assert inventory(sibling) == before[in_progress.name]


def media(exe, root):
    for fault, status in (("write", 1), ("file", 1), ("install", 1),
                          ("directory", 1), ("before", 81), ("after", 82)):
        path = root / f"media-{fault}.campaign"
        probe(exe, "install", prepare(exe, path, "media"), path)
        keep = probe(exe, "put", path, "old")
        assert keep == hashlib.sha256(b"old").hexdigest()
        before = inventory(path)
        probe(exe, "put", path, "new", fault=fault, expected=status,
              kind="media.write_failed" if status == 1 else "")
        assert probe(exe, "inspect", path) == "media"
        orphan = fault in {"before", "after", "directory"}
        assert probe(exe, "collect", path, keep) == str(int(orphan))
        assert inventory(path) == before


def bounds(exe, root):
    path = root / "limits.campaign"
    probe(exe, "install", prepare(exe, path, "limits"), path)
    asset = probe(exe, "put", path, "small")
    before = inventory(path)
    limits = {name: 1 << 30 for name in DB_FILES}
    limits.update({"manifest.json": 4096, f"assets/{asset}": 64 << 20})
    for name, limit in limits.items():
        file = path / name
        data = file.read_bytes()
        os.truncate(file, limit + 1)
        probe(exe, "inspect", path, expected=1, kind="limit.exceeded")
        assert file.stat().st_size == limit + 1
        file.write_bytes(data)
    path.chmod(0o755)
    probe(exe, "inspect", path, expected=1)
    path.chmod(0o700)
    for name in DB_FILES:
        (path / name).chmod(0o644)
    assert probe(exe, "inspect", path) == "limits"
    assert inventory(path) == before


def links(exe, root):
    sentinel = root / "sentinel"
    sentinel.touch(mode=0o600)
    sentinel.write_bytes(b"outside")
    path = root / "table.campaign"
    probe(exe, "install", prepare(exe, path, "links"), path)
    asset = probe(exe, "put", path, "outside")
    for name in (*DB_FILES, "manifest.json", "owner.lock", "assets", f"assets/{asset}"):
        entry = path / name
        original = root / "original"
        entry.rename(original)
        entry.symlink_to(original)
        before = inventory(root)
        probe(exe, "inspect", path, expected=1)
        assert inventory(root) == before
        entry.unlink()
        original.rename(entry)

    item = path / "assets" / asset
    item.unlink()
    item.hardlink_to(sentinel)
    probe(exe, "inspect", path, expected=1)
    probe(exe, "put", path, "outside", expected=1)
    assert sentinel.read_bytes() == b"outside"
    item.unlink()
    os.mkfifo(item, 0o600)
    probe(exe, "inspect", path, expected=1)
    item.unlink()
    alias = root / "alias.campaign"
    alias.symlink_to(path)
    probe(exe, "inspect", alias, expected=1)
    ancestor = root / "alias"
    ancestor.symlink_to(root)
    probe(exe, "inspect", ancestor / path.name, expected=1)
    probe(exe, "stage", ancestor / "new.campaign", "test", expected=1)
    assert probe(exe, "inspect", path) == "links"


def linux_mounts(exe, fixtures):
    def filesystem(path):
        return subprocess.check_output(
            ["findmnt", "-n", "-o", "FSTYPE", "--target", path], text=True
        ).strip()

    print(f"Linux synthetic fixtures on {filesystem(fixtures)}. Durability unqualified.")
    assert filesystem("/dev/shm") == "tmpfs"
    with tempfile.TemporaryDirectory(prefix="cgm-vault-", dir="/dev/shm") as tmpfs:
        target = Path(tmpfs) / "volatile.campaign"
        probe(exe, "stage", target, "tmpfs", expected=1, kind="package.invalid")
        assert not list(Path(tmpfs).iterdir())


if __name__ == "__main__":
    linux = sys.platform == "linux"
    with tempfile.TemporaryDirectory(prefix="cgm-vault-", dir=ROOT if linux else None) as base:
        workspace = Path(base).resolve()
        binary = build(workspace)
        fixtures = workspace / "fixtures"
        fixtures.mkdir()
        if linux:
            linux_mounts(binary, fixtures)
        races(binary, fixtures)
        copies(binary, fixtures)
        media(binary, fixtures)
        links(binary, fixtures)
        bounds(binary, fixtures)
        print("vault install races, sidecar copies, interruptions, media faults, bounds and link refusal passed")
