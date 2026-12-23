"""One-shot lab interposer for ordering and loss. Real receiver still decodes and ACKs."""
import json
from queue import Queue
import select
import socket
from threading import Thread

from lab.host import MAX_FRAME, TIMEOUT


class Relay:
    def __init__(self, trial):
        self.t = trial
        self.hold_ack = False
        self.hold_tail = False
        self.held = Queue()
        self.closed = False
        self.error = None

    def __enter__(self):
        self.owner = self.t.routes[0]
        self.player, self.t.routes[0] = socket.socketpair()
        self.t.session.callback(self.t.routes[0].close)
        self.owner.settimeout(TIMEOUT)
        self.player.settimeout(TIMEOUT)
        self.worker = Thread(target=self._pump)
        self.worker.start()
        return self

    def _pump(self):
        pending = {self.owner: bytearray(), self.player: bytearray()}
        try:
            while True:
                ready, _, _ = select.select(list(pending), [], [], TIMEOUT)
                if not ready:
                    raise TimeoutError("inactive player channel")
                for src in ready:
                    data = src.recv(65536)
                    if not data:
                        assert not any(pending.values()), "truncated player packet"
                        return
                    buf = pending[src]
                    buf.extend(data)
                    while b"\n" in buf:
                        size = buf.index(b"\n") + 1
                        assert size <= MAX_FRAME + 1
                        raw = bytes(buf[:size])
                        del buf[:size]
                        if src is self.player and self.hold_ack:
                            self.held.put(raw)
                        elif src is self.owner and self.hold_tail and json.loads(raw).get("offset", 0) > 0:
                            self.held.put(raw)
                        else:
                            (self.player if src is self.owner else self.owner).sendall(raw)
                    assert len(buf) <= MAX_FRAME
        except BaseException as error:
            if not self.closed:
                self.error = error
        finally:
            self.player.close()
            self.owner.close()

    def take(self):
        raw = self.held.get(timeout=TIMEOUT)
        self.t.record("journey", "withheld", raw.decode("ascii"))
        return raw

    def inject(self, destination, raw):
        self.t.record("journey", "inject-" + destination, raw)
        (self.owner if destination == "owner" else self.player).sendall(raw.encode("ascii"))

    def disconnect(self):
        self.closed = True
        if self.worker.is_alive():
            try:
                self.player.shutdown(socket.SHUT_RDWR)
            except OSError:
                if self.player.fileno() != -1:
                    raise
        self.worker.join(timeout=TIMEOUT)
        assert not self.worker.is_alive()
        assert self.held.empty(), "unobserved held packet"
        if self.error is not None:
            raise self.error

    def __exit__(self, *args):
        self.disconnect()
