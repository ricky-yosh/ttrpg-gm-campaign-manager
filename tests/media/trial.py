"""J1-S.7 media retention and connection-scoped transfers over the real CLI."""
import argparse
from collections import Counter
import hashlib
import json
import os
from pathlib import Path
import platform
import signal
import subprocess
import sys
import time

if not __debug__:
    raise SystemExit("Run without -O. This trial requires assertions.")

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tests"))
from lab import host

PART = 262144
MAP = "map:harbor"


def digest(data):
    return hashlib.sha256(data).hexdigest()


def image(width, height, pixel):
    return f"P6\n{width} {height}\n255\n".encode() + pixel * (width * height)


def refused(kind, send, method, params=None):
    try:
        send(method, params)
    except host.Problem as error:
        assert error.kind == kind, (method, error.kind, kind)
        return
    raise AssertionError(f"{method} accepted a request expected to fail with {kind}")


def upload(t, data):
    key = digest(data)
    for offset in range(0, len(data), PART):
        part = data[offset:offset + PART]
        end = offset + len(part)
        result = t.rpc("media.putPart", dict(digest=key, offset=offset, size=len(data), hex=part.hex()))
        assert result == dict(digest=key, next=end, complete=end == len(data))
        assert type(result["next"]) is int and type(result["complete"]) is bool
    return key


def read(send, key, data, offset):
    request = dict(digest=key, offset=offset)
    part = send("media.getPart", request)
    assert part == dict(request, size=len(data), hex=data[offset:offset + PART].hex())
    assert type(part["offset"]) is int and type(part["size"]) is int


def inventory(package):
    files = (package / "assets").iterdir()
    result = {}
    for path in files:
        assert path.is_file() and not path.is_symlink()
        data = path.read_bytes()
        assert path.name == digest(data)
        result[path.name] = len(data)
    return result


def collect(t, removed, *expected):
    result = t.gm("media.collect")
    assert result == {"removed": removed} and type(result["removed"]) is int
    after = inventory(t.package)
    assert after == {digest(data): len(data) for data in expected}
    t.record("vault", "inventory", after)


def chunks(t):
    data = image(4096, 2048, b"\x00\xff#")
    key = digest(data)
    methods = t.rpc("catalog.methods")
    assert {"media.putPart", "media.getPart", "media.release"} <= set(methods)
    assert "media.collect" not in methods
    refused("access.denied", t.rpc, "media.collect")
    refused("method.not_found", t.rpc, "catalog.describe", {"method": "media.collect"})
    head = t.rpc("state.head")
    assert head["revision"] == "0"
    start = dict(digest=key, size=len(data), offset=0, hex="50")
    for change in [dict(hex=""), dict(hex="F0"), dict(hex="0"), dict(digest=key.upper()),
                   dict(offset=-1), dict(offset=True), dict(size=1.5), dict(path="outside")]:
        refused("invalid.params", t.rpc, "media.putPart", dict(start, **change))
    for change in [dict(size=25165851), dict(hex="ab" * (PART + 1))]:
        refused("limit.exceeded", t.rpc, "media.putPart", dict(start, **change))
    for wrong in [key, digest(b"P")]:
        refused("invalid.params", t.rpc, "media.putPart", dict(start, digest=wrong, size=1))
    assert not inventory(t.package)
    assert t.cli("media.putPart", start) == dict(digest=key, next=1, complete=False)
    refused("invalid.params", t.rpc, "media.putPart", dict(start, offset=1, hex="36"))
    assert t.rpc("media.putPart", start) == dict(digest=key, next=1, complete=False)
    for change in [dict(offset=2), dict(offset=1, size=len(data) - 1), dict(offset=1, digest=digest(b"x"))]:
        refused("invalid.params", t.rpc, "media.putPart", dict(start, **change))
    requested = dict(digest=key, offset=0)
    refused("record.missing", t.rpc, "media.getPart", requested)
    assert upload(t, data) == key
    assert inventory(t.package) == {key: len(data)}
    refused("limit.exceeded", t.rpc, "media.get", dict(digest=key))
    read(t.rpc, key, data, 0)
    refused("invalid.params", t.rpc, "media.getPart", dict(requested, path="outside"))
    refused("invalid.params", t.rpc, "media.release", dict(digest=key, path="outside"))
    refused("invalid.params", t.cli, "media.getPart", dict(requested, offset=PART))
    refused("invalid.params", t.rpc, "media.getPart", dict(requested, offset=PART + 1))
    for offset in range(PART, len(data), PART):
        read(t.rpc, key, data, offset)
        refused("invalid.params", t.rpc, "media.getPart", dict(requested, offset=offset))
    refused("invalid.params", t.rpc, "media.getPart", dict(requested, offset=len(data)))
    assert t.rpc("media.release", dict(digest=key)) == {}
    assert t.rpc("state.head") == head
    assert not t.rpc("activity.list")["groups"] and not t.snapshot()
    return dict(bytes=len(data), digest=key, parts=(len(data) + PART - 1) // PART, revision="0")


def set_map(t, data, width, height, public=False, before="0"):
    body = dict(name="Harbor", width=width, height=height, image=digest(data), publicImage=public)
    edit = t.mutation("create" if before == "0" else "private", {MAP: before}, rows=[dict(id=MAP, body=body)])
    result = t.rpc("campaign.edit", edit)
    assert result["versions"] == {MAP: str(int(before) + 1)} and result["undoable"] is True


def replace(t, old, new, version="1", inline=False):
    params = t.mutation("replace", {MAP: version}, id=MAP, oldDigest=digest(old), digest=digest(new))
    if inline:
        params["hex"] = new.hex()
    result = t.rpc("map.replaceImage", params)
    rev = str(int(version) + 1)
    assert result == dict(key="replace", revision=rev, versions={MAP: rev}, undoable=True)
    assert t.rpc("map.replaceImage", params) == result
    assert t.rpc("receipt.get", dict(key="replace")) == {"receipt": result}
    return result


def clear(t):
    assert t.rpc("history.status")["undo"][-1] == "replace"
    assert t.gm("history.clearUndo") == {}
    assert t.rpc("history.status") == {"undo": [], "redo": []}


def replay_only(t, old, new, receipt):
    activity = t.rpc("activity.list")
    group = activity["groups"][-1]
    assert group["key"] == "replace" and group["revision"] == receipt["revision"]
    change, = group["changes"]
    assert change["before"]["body"]["image"] == digest(old)
    assert change["after"]["body"]["image"] == digest(new)
    collect(t, 1, new)
    refused("record.missing", t.rpc, "media.getPart", dict(digest=digest(old), offset=0))
    for reopened in (False, True):
        if reopened:
            t.restart()
        assert t.rpc("activity.list") == activity
        assert t.rpc("receipt.get", dict(key="replace")) == {"receipt": receipt}
        assert t.rpc("record.get", dict(id=MAP)) == change["after"]
        assert t.rpc("state.head")["revision"] == receipt["revision"]
        collect(t, 0, new)
    return dict(old=digest(old), current=digest(new), receipt=receipt, reopened=True)


def readers(t):
    old, new = (image(512, 342, pixel) for pixel in (b"abc", b"xyz"))
    old_key = upload(t, old)
    collect(t, 0, old)
    set_map(t, old, 512, 342)
    assert t.rpc("media.release", dict(digest=old_key)) == {}
    read(t.rpc, old_key, old, 0)
    read(t.gm_data, old_key, old, 0)
    # The one-shot CLI exits with an unfinished read. Its pin must go away.
    read(t.cli, old_key, old, 0)
    new_key = upload(t, new)
    receipt = replace(t, old, new)
    assert t.rpc("media.release", dict(digest=new_key)) == {}
    collect(t, 0, old, new)
    clear(t)
    collect(t, 0, old, new)
    assert t.rpc("media.release", dict(digest=old_key)) == {}
    refused("invalid.params", t.rpc, "media.getPart", dict(digest=old_key, offset=PART))
    collect(t, 0, old, new)
    for offset in range(PART, len(old), PART):
        read(t.gm_data, old_key, old, offset)
    assert t.gm_data("media.release", dict(digest=old_key)) == {}
    return replay_only(t, old, new, receipt)


def staged(t):
    old, new = (image(2, 2, pixel) for pixel in (b"abc", b"xyz"))
    assert t.cli("media.put", dict(digest=digest(old), hex=old.hex())) == dict(digest=digest(old))
    set_map(t, old, 2, 2, public=True)
    generation = t.start()["generation"]
    stage = t.gm("presenter.stage", dict(source=MAP, generation=generation))
    assert stage["stage"] and not stage["stale"] and not stage["live"]
    set_map(t, old, 2, 2, before="1")
    receipt = replace(t, old, new, "2", inline=True)
    clear(t)
    stale = t.gm("presenter.status")
    assert stale["stage"] == stage["stage"] and stale["stale"] and not stale["live"]
    collect(t, 0, old, new)
    events = t.drain()
    assert events and all(e["kind"] == "wire" and set(e["value"]) == {"generation", "deadline"} for e in events)
    assert t.gm("presenter.stop", dict(generation=generation))["mode"] == "stopped"
    assert [e["kind"] for e in t.blank()] == ["blank"]
    return replay_only(t, old, new, receipt)


def checked_backup(t, old):
    # Backup and collection are serialized by the same pair of locks.
    assert t.rpc("media.put", dict(digest=digest(old), hex=old.hex())) == dict(digest=digest(old))
    set_map(t, old, 512, 320)
    destination = t.root / "copy.campaign"
    command = [t.campaign, "backup", t.package, destination, "--json"]
    busy = t.run(*command, check=False)
    assert busy.returncode and json.loads(busy.stdout)["error"]["data"]["kind"] == "owner.busy"
    assert not destination.exists()
    t.stop()
    # Suspend just our disposable backup process after it has acquired the
    # source locks and entered staging. Fail if this schedule was missed.
    process = t.spawn(*command, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE)
    try:
        deadline = time.monotonic() + host.TIMEOUT
        while not any(t.root.glob(".campaign-stage-*")):
            assert process.poll() is None and time.monotonic() < deadline, "missed active backup"
            time.sleep(0.001)
        process.send_signal(signal.SIGSTOP)
        _, status = os.waitpid(process.pid, os.WUNTRACED)
        assert os.WIFSTOPPED(status) and not destination.exists()
        blocked = t.run(t.release / "campaign-owner", t.package, check=False)
        assert blocked.returncode == 1 and blocked.stderr.strip() == b"owner.busy"
        assert inventory(t.package) == {digest(old): len(old)}
        process.send_signal(signal.SIGCONT)
        out, err = process.communicate(timeout=host.TIMEOUT)
        assert process.returncode == 0 and json.loads(out) == {"ok": True}, err
    finally:
        if process.poll() is None:
            process.kill()
            process.communicate(timeout=host.TIMEOUT)
    assert inventory(destination) == {digest(old): len(old)}
    t.launch()
    return destination


def backup(t):
    old, new = (image(512, 320, pixel) for pixel in (b"abc", b"xyz"))
    destination = checked_backup(t, old)
    receipt = replace(t, old, new, inline=True)
    collect(t, 0, old, new)
    clear(t)
    result = replay_only(t, old, new, receipt)
    assert inventory(destination) == {digest(old): len(old)}
    return dict(result, backupBlockedOwner=True, ownerBlockedBackup=True, copyPreserved=True)


def observations(t):
    """Keep call order and answers without login proofs, paths or large payloads."""
    events = []
    for entry in t.trace:
        kind, value = entry["kind"], entry["value"]
        info = {}
        if kind == "request" and value["method"] != "hello":
            info = dict(method=value["method"], id=value["id"])
            for name in ("key", "id", "digest", "oldDigest", "size", "offset", "expected"):
                if name in value["params"]:
                    info.setdefault("params", {})[name] = value["params"][name]
        elif kind == "reply":
            info = dict(id=value.get("id"), outcome=value.get("error", {}).get("data", {}).get("kind", "ok"))
            result = value.get("result")
            if isinstance(result, dict):
                for name in ("revision", "key", "versions", "offset", "next", "size", "complete", "removed"):
                    if name in result:
                        info[name] = result[name]
        elif kind == "inventory":
            info = dict(digests=value)
        elif kind == "receive":
            info = dict(event=value["kind"])
        elif kind == "start":
            info = dict(binary=Path(value[0]).name)
            if value[3:4] == ["rpc"]:
                info["method"] = value[4]
        elif kind == "exit":
            info = dict(code=value["code"])
        else:
            continue
        events.append(dict(timeNs=entry["timeNs"], channel=entry["channel"], kind=kind, **info))
    return events


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--dev", type=Path, default=ROOT / "build/dev")
    parser.add_argument("--release", type=Path, default=ROOT / "build/release")
    args = parser.parse_args()
    files = [Path(__file__), Path(host.__file__), args.dev / "campaign-lab-owner",
             args.release / "campaign", args.release / "campaign-owner"]
    evidence = dict(passed=False, platform=platform.platform(), python=sys.version, cases={},
                    sha256={file.name: digest(file.read_bytes()) for file in files})
    directory = ROOT / "build/evidence/media"
    directory.mkdir(mode=0o700, parents=True, exist_ok=True)
    output = directory / "trial.json"
    for name, trial in [("transfer", chunks), ("J1-S.7 readers", readers),
                        ("J1-S.7 staged", staged), ("J1-S.7 backup", backup)]:
        case = {"passed": False}
        evidence["cases"][name] = case
        output.write_text(json.dumps(evidence, indent=2) + "\n")
        t = host.Trial(dev=args.dev, release=args.release, distribution=trial is chunks, debug=False)
        try:
            with t:
                case["result"] = trial(t)
            case["passed"] = True
        finally:
            case["events"] = observations(t)
            case["calls"] = Counter(e["method"] for e in case["events"] if "method" in e)
            output.write_text(json.dumps(evidence, indent=2) + "\n")
        print(name, "passed", flush=True)
    evidence["passed"] = True
    output.write_text(json.dumps(evidence, indent=2) + "\n")


if __name__ == "__main__":
    main()
