"""J2-S.7 on macOS. Run python3 tests/diagnostics/trial.py [build/release]."""
import argparse
import json
import os
from pathlib import Path
import platform
import stat
import sys
import time
import traceback
import uuid

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tests"))
from campaign.run import Campaign
from lab.host import encode
from media import trial as media

KIND = "media.write_failed"


class Incident(Campaign):
    def launch(self):
        self.env["API_KEY"] = "synthetic-private-credential"
        self.package = self.package.rename(self.root / "private-filename.campaign")
        super().launch()


def reject_install(t):
    old = media.image(4, 2, b"OLD")
    new = media.image(4, 2, b"INK")
    t.cli("media.put", dict(digest=media.digest(old), hex=old.hex()))
    media.set_map(t, old, 4, 2)
    rows = {"session:one": {"name": "Game"},
            "note:one": {"session": "session:one", "text": "private-note"},
            "npc:one": {"name": "unpublished-name"}}
    t.rpc("campaign.edit", t.edit("seed", rows, **dict.fromkeys(rows, "0")))
    assert "map.replaceImage" in t.rpc("catalog.methods")
    before = t.state()
    assert media.inventory(t.package) == {media.digest(old): len(old)}
    params = t.mutation("private-request", {media.MAP: "1"}, id=media.MAP,
                        oldDigest=media.digest(old), digest=media.digest(new), hex=new.hex())
    error = dict(code=-32000, message="Campaign operation failed",
                 data=dict(kind=KIND, current={}, affected=[], retry="stop"))
    assets = t.package / "assets"
    assert assets.is_dir() and not assets.is_symlink()
    # Vault requires mode 0700. Deny creation without invalidating the directory.
    flags = assets.stat().st_flags
    try:
        os.chflags(assets, flags | stat.UF_IMMUTABLE)
        assert stat.S_IMODE(assets.stat().st_mode) == 0o700
        try:
            (assets / "probe").touch(exist_ok=False)
        except PermissionError:
            pass
        else:
            raise AssertionError("media destination still writable")
        media.refused(KIND, t.rpc, "map.replaceImage", params)
        assert t.trace[-1]["value"] == dict(jsonrpc="2.0", id=str(t.data.serial), error=error)
        result = t.run(t.campaign, "--package", t.package, "rpc", "map.replaceImage",
                       encode(params), check=False)
        assert result.returncode == 1 and not result.stderr
        assert json.loads(result.stdout) == {"error": error}
    finally:
        os.chflags(assets, flags)
    assert t.state() == before
    assert media.inventory(t.package) == {media.digest(old): len(old)}
    assert t.rpc("receipt.get", dict(key=params["key"])) == {"receipt": None}


def records(t, start):
    log = Path(t.env["CGM_STATE_DIR"]) / "diagnostics"
    build = json.loads((t.release / "manifest.json").read_bytes())["build"]
    assert {file.name for file in log.iterdir()} == {"0.json", "1.json"}
    major = int(platform.mac_ver()[0].split(".")[0])
    rows = []
    for path in sorted(log.iterdir()):
        assert not path.is_symlink() and stat.S_IMODE(path.stat().st_mode) == 0o600
        row = json.loads(path.read_bytes())
        ref = uuid.UUID(row["reference"])
        assert ref.version == 4 and start <= row["hour"] <= int(time.time() // 3600)
        assert row == dict(version=1, reference=str(ref), hour=row["hour"], build=build,
                           os="macOS", major=major, arch=platform.machine(), operation="save",
                           phase="media", kind=KIND, outcome="failed")
        rows.append(row)
    assert rows[0]["reference"] != rows[1]["reference"]
    return rows


def offline(t, rows):
    def cli(*args):
        result = t.run(t.campaign, *args)
        assert not result.stderr
        return result.stdout.decode()

    help_text = cli("--help")
    assert "diagnostics list" in help_text and "diagnostics export" in help_text
    assert json.loads(cli("diagnostics", "list", "--json")) == dict(incidents=rows, gap=False)
    row = rows[0]
    command = ("diagnostics", "export", row["reference"])
    expected = (f"Campaign GM build {row['build']} on {row['os']} {row['major']} ({row['arch']})\n\n"
                f"Operation `save`, phase `media`, error `{KIND}`. The media write failed.\n\n"
                "- Steps to reproduce (omit private details)\n- Expected result\n- Observed result")
    assert cli(*command) == expected + "\n"
    assert json.loads(cli(*command, "--json")) == {"text": expected}


def main():
    if sys.platform != "darwin" or not __debug__ or os.geteuid() == 0:
        raise SystemExit("Run as an unprivileged macOS user without -O.")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("release", nargs="?", type=Path, default=ROOT / "build/release")
    with Incident(parser.parse_args().release) as t:
        start = int(time.time() // 3600)
        reject_install(t)
        rows = records(t, start)
        t.stop()  # Campaign verifies the explicit owner exited and its socket is gone.
        mode = stat.S_IMODE(t.package.stat().st_mode)
        t.package.chmod(0)
        try:
            offline(t, rows)
        finally:
            t.package.chmod(mode)
        assert not t.endpoint.exists() and records(t, start) == rows
    print("PASS authorized media denial, unchanged campaign, owner-down diagnostics export")


if __name__ == "__main__":
    try:
        main()
    except Exception as error:
        # Never print fixture paths, arguments, process output or incident contents.
        frame = traceback.extract_tb(error.__traceback__)[-1]
        raise SystemExit(f"{type(error).__name__} at {Path(frame.filename).name}:{frame.lineno}") from None
