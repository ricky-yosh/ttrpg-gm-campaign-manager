"""J3.3 and J3.5–7. Each fault occurs on disposable lab process channels."""
import fcntl
import json
import os
from pathlib import Path
import select
import signal
import socket
import sys
import time

from lab.host import Channel, HELLO, TIMEOUT, now
from reveal.relay import Relay
from reveal.sink import A, B, CHUNK, check, digest, drain, line
from reveal.steps import baseline, body, conceal, control, edit, pause, publish, reject, stage, stale, start, status


def pending(t, relay, clue):
    relay.hold_ack = True
    result = t.gm("presenter.resume", clue)
    assert result["pending"] and result["frame"] == 2 and result["live"] == digest(B)
    held = relay.take().decode("ascii")
    assert held == line(dict(control(t), frame=2, digest=digest(B)))
    assert status(t) == result
    return held


def race(t, winner):
    with Relay(t) as relay:
        baseline(t)
        clue = stage(t, "map:b", B)
        if winner == "edit":
            # The CLI has a committed reply, but the caller hasn't consumed it.
            # Issue Resume through a different stream while both calls are open.
            params = t.mutation("hide", {"map:b": "1", "fog:b": "1"}, id="fog:b",
                                map="map:b", value=0, runs=[[0, 0, 1]])
            request = dict(jsonrpc="2.0", id="race", method="fog.edit", params=params)
            t.data.sock.sendall(line(request).encode())
            assert select.select([t.data.sock], [], [], TIMEOUT)[0]
            t.record("journey", "edit-reply-ready", "hide")
            stale(t, clue)
            reply = t.data.read()
            assert reply["id"] == "race" and reply["result"]["revision"] == "2"
            t.record("journey", "edit-reply-consumed", "hide")
        else:
            held = pending(t, relay, clue)
            conceal(t)
            assert status(t)["pending"]
            reject("presenter.pending", t.gm, "presenter.pause", control(t))
            relay.inject("owner", held)
            drain(t, B, 2)
            assert status(t)["live"] == digest(B)
        assert t.gm("presenter.stop", control(t))["mode"] == "stopped"
        assert t.blank() == [{"kind": "blank"}]


def stopped(t):
    # A player close event and a status RPC can reach the owner in either order.
    limit = time.monotonic() + TIMEOUT
    while True:
        s = status(t)
        if s["mode"] == "stopped":
            assert not (s["generation"] or s["live"] or s["stage"] or s["pending"])
            return
        assert time.monotonic() < limit, "owner did not revoke generation"


def recover(t, old, *, inject_ack=False):
    stopped(t)
    with Relay(t) as fresh:
        start(t)
        frame, _, ack, _ = old
        assert frame["value"]["generation"] != t.generation
        reject("conflict.version", t.gm, "presenter.pause", {"generation": frame["value"]["generation"]})
        fresh.inject("player", frame["raw"])
        if inject_ack:
            fresh.inject("owner", ack["raw"])
        events = t.drain()
        assert events[0] == frame  # intentionally injected packet, never a swap
        check(events[1:], t.generation, t.deadline)
        reject("presenter.state", t.gm, "presenter.pause", control(t))
        reject("presenter.state", t.gm, "presenter.continue", dict(control(t), digest=digest(A)))
        reject("presenter.state", t.gm, "presenter.resume", dict(control(t), stage="1", digest=digest(B)))
        drain(t)
        publish(t)
        t.gm("presenter.stop", control(t))
        assert t.blank() == [{"kind": "blank"}]


def stop_or_restart(t, kind):
    old = baseline(t)
    stage(t, "map:b", B)
    if kind == "restart":
        mark = len(t.trace)
        t.kill()
        assert [e["value"] for e in t.trace[mark:] if e["channel"] == "player"] == [{"kind": "blank"}]
        t.launch()
        assert t.rpc("state.head")["revision"] == "1"
    else:
        t.gm("presenter.stop", control(t))
        assert t.blank() == [{"kind": "blank"}]
    recover(t, old)


def damaged(t, kind):
    with Relay(t) as relay:
        if kind == "duplicate":
            old = baseline(t)
            relay.inject("player", old[0]["raw"])
            # An intentional protocol violation makes the capture child fail.
            # Check the exact class as well as the final blank before reaping.
            events = t._capture()
            child = t.receiver
            _, err = child.communicate(timeout=TIMEOUT)
            t.receiver = None
            t.sink.close()
            assert events == [old[0], {"kind": "blank"}]
            assert child.returncode == 1 and err.strip() == b"presenter.delivery", err
        else:
            edit(t, "large", {"map:wide": dict(name="Wide", width=256, height=129)}, {"map:wide": "0"})
            old = baseline(t)
            pixels = "0000ff" * (256 * 129)
            clue = stage(t, "map:wide", pixels, 256, 129)
            relay.hold_tail = True
            assert t.gm("presenter.resume", clue)["pending"]
            tail = relay.take().decode("ascii")
            header = dict(control(t), frame=2, deadline=json.loads(tail)["deadline"],
                          digest=digest(pixels, 256, 129), width=256, height=129)
            assert tail == line(dict(header, offset=CHUNK, pixels=pixels[CHUNK:]))
            event = t.sink.read()
            assert event == dict(kind="wire", raw=line(dict(header, offset=0, pixels=pixels[:CHUNK])))
            event["value"] = json.loads(event["raw"])
            t.record("player", "receive", event)
            assert t.sink.read() == {"kind": "done"}
            assert status(t)["pending"]
            relay.disconnect()
            assert t.blank() == [{"kind": "blank"}]
    recover(t, old)


def reattach(t):
    # Invoke the production fixed sibling path. The private adapter hands its
    # inherited GM socket to this test client and immediately exits.
    with socket.socket(socket.AF_UNIX) as listener:
        listener.settimeout(TIMEOUT)
        listener.bind(str(t.root / "reattach"))
        listener.listen(1)
        assert t.rpc("gm.launch") == {"launched": True}
        client, _ = listener.accept()
        with client:
            client.settimeout(TIMEOUT)
            data, descriptors, _, _ = socket.recv_fds(client, 1, 1)
            assert data == b"G" and len(descriptors) == 1
    t.control = Channel(socket.socket(fileno=descriptors[0]), "gm", t.record)
    t.session.callback(t.control.close)
    fresh = t.control.call("hello", HELLO)
    for key in ("nonce", "campaign", "epoch", "packageId"):
        assert fresh[key] == t.binding[key]
    assert fresh["proof"] and fresh["proof"] != t.binding["proof"]
    old = Channel(t.ordinary_socket(), "old-data", t.record)
    try:
        reject("access.denied", old.call, "hello", dict(t.binding, capabilities=[]))
    finally:
        old.close()
    t.binding = fresh
    t.record("journey", "fresh-attach", t.owner.pid)


def lost(t, kind):
    with Relay(t) as relay:
        old = baseline(t)
        proof = stage(t, "map:b", B)
        held = old[2]["raw"]
        if kind in ("pending", "timeout"):
            held = pending(t, relay, proof)
            lease = dict(control(t), deadline=max(now() + 4500, t.deadline + 1))
            t.gm("presenter.renew", lease)
            events = t._capture(lease)
            check(events, t.generation, t.deadline, B, 2)
            deadline = events[0]["value"]["deadline"]
        # Retain the test peer only to attempt a late ACK after owner closure.
        with relay.owner.dup() as late:
            if kind == "expiry":
                # Suspend only this trial's owner. Receiver must blank itself
                # while both sockets are open, before resuming the owner.
                os.kill(t.owner.pid, signal.SIGSTOP)
                try:
                    assert t.blank() == [{"kind": "blank"}]
                    assert now() >= t.deadline
                    renewal = dict(control(t), deadline=now() + 4500)
                    t.control.sock.sendall(line(dict(jsonrpc="2.0", id="late",
                                                    method="presenter.renew", params=renewal)).encode())
                    t.record("journey", "late-renewal", renewal)
                finally:
                    os.kill(t.owner.pid, signal.SIGCONT)
            else:
                if kind in ("paused", "pending"):
                    t.control.sock.shutdown(socket.SHUT_WR)
                assert t.blank() == [{"kind": "blank"}]
                if kind == "timeout":
                    assert deadline <= now() < t.deadline
            if kind != "timeout":
                try:
                    assert t.control.reader.read(1) == b""
                except ConnectionResetError:
                    pass
            late.settimeout(TIMEOUT)
            assert late.recv(1) == b""
            try:
                late.sendall(held.encode("ascii"))
            except (BrokenPipeError, ConnectionResetError):
                pass
            t.record("journey", "late-ack-on-closed-stream", held)
    if kind != "timeout":
        reattach(t)
    recover(t, old)


def reconnect(t, mode):
    with Relay(t) as relay:
        old = catch_up(t, mode)
        relay.disconnect()
        assert t.blank() == [{"kind": "blank"}]
    stopped(t)
    edit(t, "disconnected", {"map:b": dict(body(t, "map:b"), name="Still private")}, {"map:b": "1"})
    recover(t, old, inject_ack=True)


def catch_up(t, mode):
    old = baseline(t)
    clue = stage(t, "map:b", B)
    head = t.gm_data("state.head")
    cursor = dict(epoch=head["epoch"], after=head["revision"])
    t.gm_data("state.watch", cursor)
    t.editor.close()
    t.editor = None
    conceal(t)
    part = t.gm_data("state.watch", cursor if mode == "journal" else {})
    assert part["count"] == 1 and part["revision"] == "2"
    payload = json.loads(part["data"])
    if mode == "journal":
        assert not part["resyncRequired"] and not payload["rows"]
        assert [g["key"] for g in payload["groups"]] == ["conceal"]
        assert payload["groups"][0]["changes"][0]["after"]["body"]["cells"] == "6"
    else:
        assert not payload["groups"]
        assert {row["id"]: row["body"] for row in payload["rows"]}["fog:b"]["cells"] == "6"
    t.record("journey", mode + "-catchup", part["revision"])
    stale(t, clue)
    return old


def locked(file):
    with file.open("rb") as stream:
        try:
            fcntl.flock(stream, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            return True
        return False


def idle(t, variant):
    start(t)
    publish(t)
    if variant.startswith("paused"):
        pause(t)
    owner, before = t.owner, status(t)
    runtime = Path("/private/tmp" if sys.platform == "darwin" else "/tmp") / f"cgm-{os.geteuid()}"
    gate, package = runtime / f"{t.identity}.lock", t.package / "owner.lock"
    t.ordinary.close()
    original = t.deadline
    for _ in range(5):
        # Observe each heartbeat interval with no ordinary client. Any
        # unsolicited output is a failure. Drain at each explicit renewal.
        assert not select.select([t.sink.sock, t.control.sock], [], [], 1)[0]
        assert owner.poll() is None and locked(gate) and locked(package)
        assert status(t) == before
        drain(t)
        t.record("journey", "locks-held", owner.pid)
    assert now() >= original
    assert t.cli("hello")["nonce"] == t.binding["nonce"]
    assert status(t) == before and locked(gate) and locked(package)
    drain(t)
    if variant.endswith("stop"):
        t.gm("presenter.stop", control(t))
        assert t.blank() == [{"kind": "blank"}]
        assert owner.poll() is None
        t.control.close()
    else:
        t.control.close()
        assert t.blank() == [{"kind": "blank"}]
    assert owner.wait(timeout=TIMEOUT) == 0
    assert not locked(gate) and not locked(package)
    assert not (runtime / f"{t.identity}.sock").exists()
    t.record("journey", "orderly-exit", owner.pid)
