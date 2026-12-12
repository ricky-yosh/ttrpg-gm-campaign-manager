#!/usr/bin/env python3
"""Pass-through result logger used only by the synthetic X11 verifier."""
import json
import os
import subprocess
import sys

# Never allow response alteration in this verifier. A separate existing
# development proxy owns the deliberate failure/recovery test modes.
assert os.environ["CAMPAIGN_WORKER_TEST_MODE"] == "pass-through"
with subprocess.Popen(
    [os.environ["CAMPAIGN_REAL_HOST"], "serve"],
    stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True,
) as child, open(os.environ["CAMPAIGN_WORKER_TEST_LOG"], "w", buffering=1) as log:
    try:
        for line in sys.stdin:
            method = json.loads(line)["method"]
            log.write(json.dumps(dict(method=method, phase="sent")) + "\n")
            child.stdin.write(line)
            child.stdin.flush()
            response = child.stdout.readline()
            if not response:
                break
            result = json.loads(response)
            ack = dict(method=method, phase="ack", ok="result" in result)
            if method == "presentation.heartbeat" and "result" in result:
                ack["heartbeat"] = result["result"]
            if method == "workspace.apply" and "result" in result:
                ack["workspace"] = result["result"]
            sys.stdout.write(response)
            sys.stdout.flush()
            log.write(json.dumps(ack) + "\n")
    except BrokenPipeError:
        pass
    finally:
        child.stdin.close()
        try:
            child.wait(timeout=3)
        except subprocess.TimeoutExpired:
            child.kill()
            child.wait()
