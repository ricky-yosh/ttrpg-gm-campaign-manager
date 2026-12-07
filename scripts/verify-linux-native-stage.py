#!/usr/bin/env python3
"""Verify an explicit stage and launch only synthetic CLI/GUI workflows.

The GUI smoke is opt-in. Release uses an independent Xvfb display with real
X11 input (Rune debug tooling is not shipped); debug-smoke uses Rune scripted
headless input. Optional --trace-sibling traces only the owned synthetic
process to verify which host executable launched. No user campaigns are opened.
"""
import argparse
import hashlib
import json
import os
import re
from pathlib import Path
import stat
import select
import signal
import time
import subprocess
import tempfile

PAYLOAD = ("campaign", "campaign-native", "LICENSE", "README.txt")
FILES = (*PAYLOAD, "manifest.json", "SHA256SUMS")
FORMAT = "campaign-native-linux-stage-v1"


def digest(path):
    result = hashlib.sha256()
    with path.open("rb") as file:
        for chunk in iter(lambda: file.read(1024 * 1024), b""):
            result.update(chunk)
    return result.hexdigest()


def verify_stage(directory):
    if directory.is_symlink() or {p.name for p in directory.iterdir()} != set(FILES):
        raise ValueError("Stage is not the exact distribution allowlist.")
    for name in FILES:
        path = directory / name
        if path.is_symlink() or not path.is_file():
            raise ValueError(f"Nonregular staged file: {name}")
    manifest = json.loads((directory / "manifest.json").read_text(encoding="utf-8"))
    if manifest["format"] != FORMAT or manifest["releaseStatus"] != "local-staging-only":
        raise ValueError("Unexpected stage manifest.")
    build = manifest["build"]
    if build["profile"] == "release":
        assert build["locked"] is True and build["features"] == [] and build["defaultFeatures"] is False
        assert build["buildSource"] == "git-archive"
        assert re.fullmatch(r"[0-9a-f]{40}|[0-9a-f]{64}",build["sourceRevision"])
        assert "-linux-" in build["target"]
        assert set(build["packages"]) == {"campaign","campaign-native"}
        assert set(build["lockfileSha256"]) == {"headless","native"}
        assert all(re.fullmatch(r"[0-9a-f]{64}",value) for value in build["lockfileSha256"].values())
        assert build["cargo"].startswith("cargo ") and "host:" in build["rustc"]
    elif build["profile"] != "debug-smoke":
        raise ValueError("Unknown staging profile.")
    assert [entry["name"] for entry in manifest["files"]] == list(PAYLOAD)
    for entry in manifest["files"]:
        path = directory / entry["name"]
        assert entry["sha256"] == digest(path) and entry["bytes"] == path.stat().st_size
        assert entry["mode"] == f"{stat.S_IMODE(path.stat().st_mode):04o}"
        if entry["name"] in ("campaign","campaign-native"):
            assert entry["mode"]=="0755"
            with path.open("rb") as executable:
                assert executable.read(4)==b"\x7fELF"
    expected = "".join(f"{digest(directory/name)}  {name}\n" for name in (*PAYLOAD, "manifest.json"))
    assert (directory / "SHA256SUMS").read_text(encoding="utf-8") == expected
    return build["profile"]


class Client:
    def __init__(self, executable, cwd, env):
        self.process = subprocess.Popen([str(executable), "serve"], cwd=cwd, env=env,
                                        stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
        self.request_id = 0

    def request(self, method, **params):
        self.request_id += 1
        self.process.stdin.write(json.dumps({"jsonrpc": "2.0", "id": self.request_id,
                                             "method": method, "params": params})+"\n")
        self.process.stdin.flush()
        if not select.select([self.process.stdout], [], [], 30)[0]:
            raise TimeoutError(f"Packaged host did not answer {method} in time.")
        reply = json.loads(self.process.stdout.readline())
        assert reply["id"] == self.request_id, reply
        return reply

    def call(self, method, **params):
        reply = self.request(method, **params)
        assert "result" in reply,reply
        return reply["result"]

    def close(self):
        self.process.stdin.close()
        self.process.stdout.close()
        try:
            status = self.process.wait(timeout=10)
        except subprocess.TimeoutExpired:
            self.process.kill()
            self.process.wait()
            raise
        assert status == 0


def terminate_group(process):
    if process.poll() is not None:
        return
    try:
        os.killpg(process.pid, signal.SIGTERM)
    except ProcessLookupError:
        pass
    try:
        process.wait(timeout=10)
    except subprocess.TimeoutExpired:
        try:
            os.killpg(process.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
        process.wait(timeout=10)


def wait_for(callback, seconds=20):
    deadline=time.monotonic()+seconds
    while time.monotonic()<deadline:
        result=callback()
        if result:
            return result
        time.sleep(.1)
    raise TimeoutError("Timed out waiting for packaged X11 window.")


def release_x11_smoke(directory, work, scope, package, env, trace_sibling, title, name):
    """Real default release binaries have no Rune scripted/headless tooling."""
    xvfb=os.environ.get("CAMPAIGN_XVFB","Xvfb")
    xdotool=os.environ.get("CAMPAIGN_XDOTOOL","xdotool")
    capture=os.environ.get("CAMPAIGN_X11_IMPORT","import")
    read_fd,write_fd=os.pipe()
    server=None
    native=None
    try:
        with (scope/"xvfb.log").open("x",encoding="utf-8") as log:
            # The X server chooses an unused display; never use the user's
            # actual display or another test's fixed display. No TCP listener.
            server=subprocess.Popen([xvfb,"-displayfd",str(write_fd),"-screen","0","1600x1000x24","-nolisten","tcp","-ac"],
                                    env=env,stdout=log,stderr=subprocess.STDOUT,pass_fds=(write_fd,),start_new_session=True)
        os.close(write_fd);write_fd=None
        # Read the complete line before closing the read end. Xvfb may
        # write the number and newline separately.
        raw=bytearray()
        deadline=time.monotonic()+15
        while b"\n" not in raw and len(raw)<64:
            remaining=deadline-time.monotonic()
            if remaining<=0 or not select.select([read_fd],[],[],remaining)[0]:
                raise TimeoutError("Private Xvfb did not report its display.")
            chunk=os.read(read_fd,64-len(raw))
            if not chunk:
                break
            raw.extend(chunk)
        display=raw.decode("ascii").strip()
        if not display.isdigit() or b"\n" not in raw:
            raise RuntimeError("Private Xvfb did not allocate a display.")
        os.close(read_fd);read_fd=None
        time.sleep(.5)
        if server.poll() is not None:
            raise RuntimeError("Private Xvfb exited during display allocation.")
        xenv=dict(env)
        for key in ("WAYLAND_DISPLAY","WAYLAND_SOCKET","XAUTHORITY"):
            xenv.pop(key,None)
        xenv["DISPLAY"]=":"+display

        def xdo(*args,required=True):
            return subprocess.run([xdotool,*map(str,args)],env=xenv,text=True,stdout=subprocess.PIPE,
                                  stderr=subprocess.DEVNULL,check=required,timeout=10).stdout.strip()

        command=[str(directory/"campaign-native")]
        trace=scope/"startup-execve.log"
        if trace_sibling:
            command=["strace","-f","-e","trace=execve","-o",str(trace),*command]
        with (scope/"startup.log").open("x",encoding="utf-8") as log:
            native=subprocess.Popen(command,cwd=work,env=xenv,stdout=log,stderr=subprocess.STDOUT,start_new_session=True)
        gm=wait_for(lambda:next(iter(xdo("search","--name","^Campaign Manager$",required=False).splitlines()),None))
        xdo("windowmove",gm,20,20)
        xdo("windowsize",gm,1280,900)
        xdo("windowfocus",gm)
        time.sleep(1.5)
        # This is the actual default native window's Open path and button,
        # not a dev command. The authoritative proof below is the exact
        # selected package's writer lock, not a screenshot alone.
        xdo("mousemove","--window",gm,454,89,"click",1)
        xdo("type","--delay",7,str(package))
        xdo("mousemove","--window",gm,730,89,"click",1)
        time.sleep(3)
        subprocess.run([capture,"-window",gm,str(scope/"startup.png")],env=xenv,check=True,timeout=15)
        probe=Client(directory/"campaign",work,env)
        try:
            response=probe.request("campaign.open",path=str(package),expectedRevision=0)
            error=response.get("error",{})
            assert error.get("data",{}).get("code")=="storage" and "Campaign is busy or cannot be locked" in error.get("message",""),response
        finally:
            probe.close()
        print("release: actual isolated X11 packaged GUI opened exact synthetic writer lock",flush=True)
    finally:
        if read_fd is not None: os.close(read_fd)
        if write_fd is not None: os.close(write_fd)
        if native is not None: terminate_group(native)
        if server is not None: terminate_group(server)
    # The GUI process group has stopped, so another packaged host can reopen
    # the same committed package. No synthetic authoring or checkpoint changed.
    reopened=Client(directory/"campaign",work,env)
    try:
        result=reopened.call("campaign.open",path=str(package),expectedRevision=0)
        assert result["campaign"]["name"]==title
        assert result["campaign"]["npcs"][0]["name"]==name
        assert reopened.call("presentation.live") is None
    finally:
        reopened.close()


def smoke(directory, gui, trace_sibling, evidence):
    profile = verify_stage(directory)
    env = dict(os.environ)
    env.pop("CAMPAIGN_HOST", None)
    env.pop("CAMPAIGN_DEVELOPMENT_FIXTURE_PATH", None)
    with tempfile.TemporaryDirectory(prefix="packaged-campaign-smoke-") as temporary:
        work = Path(temporary)
        package = work / "synthetic.campaign"
        title, name = "Packaged startup (synthetic)", "Synthetic witness"
        client = Client(directory / "campaign", work, env)
        try:
            discovery = client.call("system.describe")
            assert discovery["protocolVersion"] == 1
            assert client.call("campaign.inspect")["campaign"] is None
            new = client.call("campaign.new", name=title, expectedRevision=0)
            npc = client.call("npc.create", name=name, expectedRevision=new["revision"])
            saved = client.call("campaign.save", path=str(package), expectedRevision=npc["revision"])
            assert not saved["dirty"] and saved["path"] == str(package)
            closed = client.call("campaign.close", expectedRevision=saved["revision"])
            assert closed["campaign"] is None
            opened = client.call("campaign.open", path=str(package), expectedRevision=closed["revision"])
            assert opened["campaign"]["name"] == title
            assert opened["campaign"]["npcs"][0]["name"] == name
            assert client.call("presentation.live") is None
        finally:
            client.close()
        print(f"{profile}: packaged CLI synthetic save/close/reopen PASS", flush=True)
        if not gui:
            return
        scope = evidence or work
        fixture = work / "MUST-NOT-CREATE.campaign"
        env["CAMPAIGN_DEVELOPMENT_FIXTURE_PATH"] = str(fixture)
        if profile=="release":
            release_x11_smoke(directory,work,scope,package,env,trace_sibling,title,name)
            assert not fixture.exists(),"Development fixture unexpectedly enabled."
            if trace_sibling:
                marker=f'execve("{directory / "campaign"}",'
                lines=[line for line in (scope/"startup-execve.log").read_text().splitlines() if marker in line]
                assert len(lines)==1 and '"serve"' in lines[0],lines
                print("release: trace verified sibling campaign host launch",flush=True)
            print("release: actual X11 packaged startup and ignored dev fixture PASS",flush=True)
            verify_stage(directory)
            return
        type_time = len(str(package)) * .018
        open_time = 1.3 + type_time
        script = work / "open.json"
        script.write_text(json.dumps({"events": [
            {"t": .35, "type": "tap", "key": "open-path", "hold": .03, "window": "gm"},
            {"t": .5, "type": "type", "text": str(package), "every": .018, "window": "gm"},
            {"t": open_time, "type": "tap", "key": "open-campaign", "hold": .03, "window": "gm"},
        ]}), encoding="utf-8")
        snapshot, tree = scope / "startup.png", scope / "startup.json"
        trace = scope / "startup-execve.log"
        command = [str(directory / "campaign-native"), "--realtime", "--window", "gm",
                   "--size", "1400x900", "--scale", "1", "--script", str(script),
                   "--at", str(open_time+2.2), "--snap", str(snapshot), "--tree", str(tree)]
        if trace_sibling:
            command = ["strace", "-f", "-e", "trace=execve", "-o", str(trace), *command]
        with (scope / "startup.log").open("x", encoding="utf-8") as log:
            subprocess.run(command, cwd=work, env=env, stdout=log, stderr=subprocess.STDOUT,
                           check=True, timeout=120)
        data = json.loads(tree.read_text(encoding="utf-8"))
        elements = {e.get("key"):e for e in data["elements"] if e.get("key")}
        assert elements["campaign-title"].get("text") == title, elements["campaign-title"]
        assert elements["active-path"].get("text") == str(package), elements["active-path"]
        assert name in json.dumps(data)
        assert not fixture.exists(), "Development fixture unexpectedly enabled."
        if trace_sibling:
            marker = f'execve("{directory / "campaign"}",'
            lines = [line for line in trace.read_text().splitlines() if marker in line]
            assert len(lines) == 1 and '"serve"' in lines[0], lines
            print(f"{profile}: trace verified sibling campaign host launch", flush=True)
        print(f"{profile}: packaged Rune GUI synthetic Open + ignored dev fixture PASS", flush=True)
    # Staging payload remained unchanged throughout startup.
    verify_stage(directory)


def main():
    if not __debug__:
        raise RuntimeError("Smoke verification requires Python assertions enabled.")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--gui", action="store_true")
    parser.add_argument("--trace-sibling", action="store_true")
    parser.add_argument("--evidence", type=Path, help="Unused directory for synthetic GUI evidence")
    args = parser.parse_args()
    if args.trace_sibling and not args.gui:
        parser.error("--trace-sibling requires --gui")
    if args.evidence and not args.gui:
        parser.error("--evidence requires --gui")
    directory = args.directory.expanduser().resolve(strict=True)
    if args.directory.is_symlink():
        parser.error("Choose the real staged directory, not a symlink")
    evidence = args.evidence
    if evidence:
        parent = evidence.parent.resolve(strict=True)
        evidence = parent / evidence.name
        if evidence == directory or directory in evidence.parents or any(p.suffix == ".campaign" for p in (evidence,*evidence.parents)):
            parser.error("Evidence must be outside the stage and all campaign packages.")
        evidence.mkdir()  # exclusive, no reuse
    smoke(directory, args.gui, args.trace_sibling, evidence)


if __name__ == "__main__":
    main()
