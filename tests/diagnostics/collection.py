"""J2-S.7 control. Build the fault shim only into a disposable lab owner."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

if not __debug__:
    raise SystemExit("This trial requires assertions")

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tests"))
from lab.host import Trial
from lab.test_debug import Debug, note
from media.trial import inventory, refused
from vault.run import stage_faults


class CleanupTrial(Trial):
    def launch(self):
        self.env["VAULT_FAULT"] = "collect-sync"
        super().launch()


def build(work):
    shutil.copyfile(ROOT / "workspace.blood", work / "workspace.blood")
    shutil.copytree(ROOT / "pkg", work / "pkg")
    shutil.copytree(ROOT / "cmd/labowner", work / "cmd/labowner")
    stage_faults(work)
    binary = work / "campaign-lab-owner"
    subprocess.run([ROOT / "scripts/blood", "build", "labowner.main", "--dev", "-o", binary],
                   cwd=work, check=True, env=dict(os.environ, BLOOD_NO_VERDICT_CACHE="1", BLOOD_JOBS="1"))
    return binary


def reports(t, unused):
    listing = t.run(t.campaign, "diagnostics", "list", "--json").stdout
    reports = json.loads(listing)
    assert not reports["gap"] and len(reports["incidents"]) == 2
    rows = {row["operation"]: row for row in reports["incidents"]}
    result = {}
    for operation, phase, outcome in (("artwork", "cleanup", "unconfirmed"),
                                      ("save", "before_commit", "rolled_back")):
        row = rows[operation]
        assert (row["phase"], row["outcome"], row["kind"]) == (phase, outcome, "storage.write_failed")
        args = (t.campaign, "diagnostics", "export", row["reference"])
        text = t.run(*args).stdout.decode().rstrip("\n")
        assert json.loads(t.run(*args, "--json").stdout) == {"text": text}
        assert ("The edit rolled back." in text) == (operation == "save")
        assert ("Some artwork may already be gone." in text) == (operation == "artwork")
        for private in (str(t.root), unused, "SECRET-7", "SECRET-FAIL-4", "PRIVATE-MAP-", "note:one"):
            assert private not in text and private not in listing.decode()
        result[operation] = text
    return result


def check(t):
    controls = Debug()
    t.clue()
    keep = inventory(t.package)
    data = b"P6\n2 2\n255\nabcdefghijkl"
    unused = hashlib.sha256(data).hexdigest()
    t.rpc("media.put", dict(digest=unused, hex=data.hex()))
    assert inventory(t.package) == {**keep, unused: len(data)}
    held = controls.publish_and_pause(t)
    head = t.rpc("state.head")
    refused("storage.write_failed", t.gm, "media.collect")
    assert inventory(t.package) == keep
    assert t.gm("presenter.status") == held
    controls.quiet(t)
    t.arm("rollback")
    refused("storage.write_failed", t.rpc, "campaign.edit", note(t, "rollback"))
    assert t.rpc("receipt.get", dict(key="rollback"))["receipt"] is None
    assert t.rpc("state.head") == head and t.gm("presenter.status") == held
    controls.quiet(t)
    t.gm("presenter.stop", dict(generation=t.generation))
    assert t.blank() == [dict(kind="blank")]
    t.stop()
    offline = reports(t, unused)
    t.launch()
    assert inventory(t.package) == keep and t.rpc("state.head") == head
    assert reports(t, unused) == offline


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(dir=ROOT / "build", prefix="cleanup-") as directory:
        trial = CleanupTrial(release=Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "build/release")
        trial.lab = build(Path(directory))
        with trial as active:
            check(active)
    print("Partial artwork removal and confirmed rollback distinguished offline and after restart")
