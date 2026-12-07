#!/usr/bin/env python3
"""Synthetic-test-only NDJSON proxy; forwards real host requests exactly once."""
import json
import os
import subprocess
import sys
import time

host=os.environ["CAMPAIGN_REAL_HOST"]
mode=os.environ["CAMPAIGN_WORKER_TEST_MODE"]
log_path=os.environ["CAMPAIGN_WORKER_TEST_LOG"]
child=subprocess.Popen([host,"serve"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
saved=False
logged=set()
heartbeat_count=0
card_readback_pending=False
try:
    with open(log_path,"w",buffering=1) as log:
        for line in sys.stdin:
            request=json.loads(line)
            method=request["method"]
            log.write(json.dumps(dict(method=method,phase="sent"))+"\n")
            child.stdin.write(line);child.stdin.flush()
            response=child.stdout.readline()
            if not response:
                break
            result=json.loads(response)
            if method=="campaign.save" and "result" in result:
                saved=True
                if mode=="drop-save":
                    log.write(json.dumps(dict(method=method,phase="dropped"))+"\n");break
            if mode=="drop-copy" and method=="campaign.saveCopy" and "result" in result:
                log.write(json.dumps(dict(method=method,phase="dropped"))+"\n");break
            if mode=="bad-copy-ack" and method=="campaign.saveCopy" and "result" in result:
                result["result"]["revision"]+=1
                response=json.dumps(result)+"\n"
            if mode=="drop-refresh" and saved and method=="presentation.status":
                log.write(json.dumps(dict(method=method,phase="dropped"))+"\n");break
            if mode=="bad-open-ack" and method=="campaign.open" and "result" in result:
                log.write(json.dumps(dict(method=method,phase="delayed"))+"\n")
                time.sleep(2)
                # A real accepted switch, but an unsupported result shape.
                # The envelope remains valid and must not be retried.
                result["result"]={"unsupportedSyntheticAck":True}
                response=json.dumps(result)+"\n"
            if method=="record.publicCard.set" and "result" in result:
                if mode=="bad-card-ack":
                    result["result"]["publicCard"]["title"]="Synthetic wrong acknowledgement"
                    response=json.dumps(result)+"\n"
                if mode=="bad-card-readback":
                    card_readback_pending=True
                if mode=="drop-card-ack":
                    log.write(json.dumps(dict(method=method,phase="dropped"))+"\n");break
            if card_readback_pending and method=="item.get" and "result"in result:
                card_readback_pending=False
                result["result"]["item"]["gmNotes"]="Synthetic wrong independent readback"
                response=json.dumps(result)+"\n"
            if method=="presentation.heartbeat":
                heartbeat_count+=1
            delayed=((mode=="delay-play" and method=="presentation.play")
                     or (mode=="delay-save" and method=="campaign.save")
                     or (mode=="delay-layer" and method=="presentation.layers.apply")
                     or (mode=="delay-heartbeat" and method=="presentation.heartbeat")
                     or (mode=="delay-second-heartbeat" and method=="presentation.heartbeat" and heartbeat_count==2))
            if delayed and method not in logged:
                logged.add(method)
                log.write(json.dumps(dict(method=method,phase="delayed"))+"\n")
                if mode=="delay-play" and os.environ.get("CAMPAIGN_WORKER_PLAY_RELEASE"):
                    assert "result" in result, "Expected genuine successful synthetic Play response"
                    release=os.environ["CAMPAIGN_WORKER_PLAY_RELEASE"]
                    deadline=time.monotonic()+22
                    while not os.path.exists(release):
                        if time.monotonic()>=deadline:
                            raise AssertionError("Held synthetic Play exceeded verifier budget")
                        time.sleep(.025)
                else:
                    time.sleep(4 if mode=="delay-second-heartbeat" else 2)
            sys.stdout.write(response);sys.stdout.flush()
            ack=dict(method=method,phase="ack",ok="result" in result)
            if method=="presentation.heartbeat" and "result" in result:
                ack["heartbeat"]=result["result"]
            log.write(json.dumps(ack)+"\n")
except BrokenPipeError:
    pass
finally:
    child.stdin.close()
    try:child.wait(timeout=3)
    except subprocess.TimeoutExpired:
        child.kill();child.wait()
