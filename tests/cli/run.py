"""Run against sibling campaign and campaign-owner binaries with synthetic data."""

import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
from tempfile import TemporaryDirectory
import time


def invoke(binary, env, *args, data="", success=True):
    result = subprocess.run(
        [binary, *args], env=env, input=data, text=True, capture_output=True, timeout=45
    )
    assert (result.returncode == 0) == success, result
    return result


def machine(binary, env, *args, error=None):
    output = invoke(binary, env, *args, "--json", success=error is None)
    assert output.stdout.count("\n") == 1 and output.stdout.endswith("\n"), output
    value = json.loads(output.stdout)
    if error is not None:
        assert value["error"]["data"]["kind"] == error, value
    return value


def offline(binary, env, root):
    help_text = invoke(binary, env, "--help").stdout
    assert "diagnostics export REF" in help_text and "npc update" in help_text
    assert "media import FILE" in help_text and "media export DIGEST NEW.ppm" in help_text
    help_json = machine(binary, env, "--help")
    assert help_json["source"] == "local" and "Static command reference" in help_text
    machine(binary, env, "--capability", "history.query", "--help", error="invalid.params")
    for hidden in ("debug.", "history.clear", "presenter.", "map.apply", "map.review", "media.collect"):
        assert hidden not in help_text and hidden not in json.dumps(help_json)
    for name in ("npc.get", "npc.update", "history.query", "map.propose"):
        assert name in help_json["methods"]
        spec = machine(binary, env, "describe", name)
        assert spec["method"] == name and spec["version"] == "1.0" and spec["source"] == "local"
        assert not spec["params"]["additionalProperties"]
        for member in ("params", "result", "error"):
            assert spec[member]["$schema"] == "https://json-schema.org/draft/2020-12/schema"
        assert set(spec["params"]["required"]) <= set(spec["example"])
    for name, capability in (("media.getPart", "state.read"), ("media.putPart", "media.write"),
                             ("media.release", "state.read")):
        assert name in help_json["methods"]
        spec = machine(binary, env, "describe", name)
        assert spec["capabilities"] == [capability]
        assert spec["params"]["additionalProperties"] is False
    machine(binary, env, "describe", "media.collect", error="method.not_found")
    for name in ("campaign.edit", "npc.update"):
        spec = machine(binary, env, "describe", name)
        pattern = re.compile(spec["params"]["properties"]["key"]["pattern"])
        assert all(pattern.fullmatch(key) for key in ("x", "k9", spec["example"]["key"]))
        assert not any(pattern.fullmatch(key) for key in ("\x00", "k\x1f", "\x7f"))
    machine(binary, env, "describe", "debug.arm", error="method.not_found")
    machine(binary, env, "--role", "gm", error="invalid.params")
    assert machine(binary, env, "diagnostics", "list")["incidents"] == []
    denied = invoke(binary, env, "diagnostics", "export", "PRIVATE_REF", "--json", success=False)
    assert "PRIVATE_REF" not in denied.stdout + denied.stderr
    assert json.loads(denied.stdout)["error"]["data"]["kind"] == "diagnostics.unavailable"

    path = root / "One shot.campaign"
    assert machine(binary, env, "create", path) == {"ok": True}
    manifest = (path / "manifest.json").read_bytes()
    invoke(binary, env, "create", path, "--json", success=False)
    assert manifest == (path / "manifest.json").read_bytes()
    return path


def media(call, path):
    source = path.with_name("Private map.ppm")
    output = path.with_name("Exported map.ppm")
    content = b"P6\n384 256\n255\n" + bytes(range(256)) * 1152
    source.write_bytes(content)
    digest = hashlib.sha256(content).hexdigest()
    call("--capability", "state.read", "media", "import", source, error="access.denied")
    info = call("--capability", "media.write", "media", "import", source)
    assert info == dict(digest=digest, size=len(content), width=384, height=256)
    call("--capability", "media.write", "media", "export", digest, output, error="access.denied")
    assert not output.exists()
    saved = call("--capability", "state.read", "media", "export", digest, output)
    assert saved == dict(digest=digest, size=len(content))
    assert output.read_bytes() == content and output.stat().st_mode & 0o777 == 0o600


def owner(binary, env, path):
    def call(*args, error=None):
        return machine(binary, env, "--package", path, *args, error=error)

    hello = call("hello")
    binding = {field: hello[field] for field in ("campaign", "epoch")}
    assert all(binding.values())
    media(call, path)
    live = call("describe", "npc.update")
    local = machine(binary, env, "describe", "npc.update")
    assert live.pop("source") == "owner" and local.pop("source") == "local"
    assert live == local
    for method in ("media.getPart", "media.putPart", "media.release", "map.replaceImage"):
        spec = call("describe", method)
        assert spec["source"] == "owner"
        assert spec["params"] == machine(binary, env, "describe", method)["params"]
        if method == "map.replaceImage":
            assert "hex" not in spec["params"]["required"]
    call("describe", "media.collect", error="method.not_found")
    discovery = call("--help")
    assert discovery["source"] == "owner" and discovery["methods"] == call("methods")
    limited = call("--capability", "catalog", "--capability", "history.query", "--help")
    assert limited["source"] == "owner"
    assert limited["methods"] == ["catalog.methods", "catalog.describe", "history.query"]
    assert "npc.update" not in json.dumps(limited) and "search TEXT" not in json.dumps(limited)
    call("--capability", "history.query", "list", error="access.denied")
    assert call("--capability", "history.query", "--help")["methods"] == []
    call("--capability", "catalog", "describe", "history.query", error="method.not_found")
    call("--capability", "history.query", "head", error="access.denied")
    empty = call("types")
    assert empty["types"]["npc"] == 0 and empty["epoch"] == binding["epoch"]
    create = [
        "put", "npc:n7", json.dumps({"name": "Oak", "text": "line one\nline two"}),
        "--campaign", binding["campaign"], "--epoch", binding["epoch"], "--key", "add", "--expect", "0",
    ]
    prepared = call(*create, "--prepare")
    assert prepared["expected"] == {"npc:n7": "0"}
    first = call(*create)
    assert call("edit", json.dumps(prepared)) == first
    before = call("npc", "get", "n7")
    assert before["version"] == first["versions"]["npc:n7"]
    rename = [
        "npc", "update", "n7", "--campaign", binding["campaign"], "--epoch", binding["epoch"],
        "--expect", before["version"], "--name", "Willow 日本", "--actor", "agent", "--key",
    ]
    receipt = call(*rename, "rename")
    assert call(*rename, "rename") == receipt
    conflict = call(*rename, "stale", error="conflict.version")["error"]["data"]
    assert conflict["current"]["npc:n7"] == receipt["revision"]
    assert conflict["retry"] == "reconcile"
    assert call("receipt", "rename")["receipt"] == receipt
    found = call("search", "WILLOW", "--type", "npc")
    assert found["records"] == [dict(id="npc:n7", version=receipt["revision"], label="Willow 日本")]
    assert call("receipt", "stale")["receipt"] is None
    assert call("get", "npc:n7")["body"]["text"] == "line one\nline two"
    activity = call("activity")
    assert [group["key"] for group in activity["groups"]] == ["add", "rename"]
    assert not activity["more"]
    earlier = call("activity", "--before", receipt["revision"])
    assert [group["key"] for group in earlier["groups"]] == ["add"]
    page = call("history", "--target", "npc:n7", "--limit", "1")
    assert page["count"] == 1 and page["next"]
    assert not page["incompleteHistory"]
    assert not {"key", "epoch", "campaign", "head", "method"}.intersection(page["groups"][0])

    def frame(identifier, method, params):
        return json.dumps({"jsonrpc": "2.0", "id": identifier, "method": method, "params": params})

    lines = [
        frame("read", "npc.get", {"id": "npc:n7"}),
        frame("bad", "npc.get", {"id": "npc:n7", "role": "gm"}),
        frame("unknown", "debug.arm", {}),
    ]
    stream = invoke(binary, env, "--package", path, "stdio", data="\n".join(lines) + "\n")
    replies = [json.loads(line) for line in stream.stdout.splitlines()]
    assert [reply["id"] for reply in replies] == ["read", "bad", "unknown"]
    assert replies[0]["result"]["body"]["name"] == "Willow 日本"
    assert replies[1]["error"]["code"] == -32602
    assert replies[2]["error"]["code"] == -32601
    assert call("head")["revision"] == receipt["revision"]

    # The final connection can still be draining while the CLI exits.
    backup = path.with_name("backup.campaign")
    until = time.monotonic() + 10
    while True:
        result = subprocess.run(
            [binary, "backup", path, backup, "--json"], env=env, capture_output=True, text=True, timeout=45
        )
        if result.returncode == 0:
            break
        assert json.loads(result.stdout)["error"]["data"]["kind"] == "owner.busy", result
        assert time.monotonic() < until, result
        time.sleep(0.05)
    restored = path.with_name("restored.campaign")
    machine(binary, env, "restore", backup, restored)
    after = machine(binary, env, "--package", restored, "head")
    assert after["campaign"] == binding["campaign"] and after["epoch"] != binding["epoch"]
    assert after["revision"] == receipt["revision"]
    machine(binary, env, "--package", restored, *create, error="binding.mismatch")
    machine(binary, env, "--package", restored, "delete", "npc:n7", "--campaign", after["campaign"],
            "--epoch", after["epoch"], "--key", "remove", "--expect", receipt["revision"])
    assert machine(binary, env, "--package", restored, "list", "--type", "npc")["records"] == []


def large_fog(binary, env, path):
    """Ordinary commands join bounded wire replies across owner restarts."""
    machine(binary, env, "create", path)

    def call(*args):
        return machine(binary, env, "--package", path, *args)

    hello = call("hello")
    binding = {key: hello[key] for key in ("campaign", "epoch")}
    board = dict(name="Field", width=2048, height=2048, fogWidth=2048, fogHeight=2048)
    rows = [dict(id="map:m", body=board), dict(id="fog:f", body=dict(map="map:m"))]
    seed = call("edit", json.dumps(dict(**binding, key="seed", rows=rows,
                                        expected={row["id"]: "0" for row in rows})))
    stroke = dict(**binding, key="stroke", id="fog:f", map="map:m", value=1, runs=[[0, 0, 1]],
                  expected={row["id"]: seed["revision"] for row in rows})
    receipt = call("fog", "edit", json.dumps(stroke))
    row = call("get", "fog:f")
    assert row["version"] == receipt["revision"]
    assert row["body"]["cells"] == "8" + "0" * (1048576 - 1)
    page = call("activity")
    assert page["more"] and len(page["groups"]) == 1
    assert page["groups"][0]["changes"][0]["after"] == row
    assert call("activity", "--before", receipt["revision"])["groups"][0]["key"] == "seed"


def main(binary):
    with TemporaryDirectory(prefix="campaign-cli-") as temp:
        root = Path(temp).resolve()
        state = root / "state"
        state.mkdir(mode=0o700)
        env = dict(os.environ, CGM_STATE_DIR=str(state), CGM_DIAGNOSTICS="0")
        path = offline(binary, env, root)
        owner(binary, env, path)
        large_fog(binary, env, root / "fog.campaign")
    print("CLI discovery, media transfers, browsing, guarded edits, diagnostics, stdio and restore passed")


if __name__ == "__main__":
    main(Path(sys.argv[1]).resolve(strict=True))
