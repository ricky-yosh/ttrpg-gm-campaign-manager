"""Independent pixel and closed-envelope checks shared with generated trials."""
import hashlib
import json
import re

from lab.host import now

if not __debug__:
    raise RuntimeError("Presenter evidence requires assertions enabled")


A = "0000ff" * 4
B = "ffffff" + "0000ff" * 3
CHUNK = 196608


def digest(pixels, width=2, height=2):
    assert len(pixels) == width * height * 6 and re.fullmatch("[a-f0-9]+", pixels)
    return hashlib.sha256(f"RGB8/{width}/{height}/{pixels}".encode("ascii")).hexdigest()


def line(packet):
    return json.dumps(packet, separators=(",", ":"), allow_nan=False) + "\n"


def wire(packet):
    return dict(kind="wire", raw=line(packet), value=packet)


def check(events, generation, deadline, pixels=None, frame=0, redraw=True, *,
          initial=None, width=2, height=2, hold=None):
    """Only the expected frame (if any) and exact ordered safety leases may occur."""
    assert re.fullmatch("[a-f0-9]{32}", generation)
    index = 0

    def expect(expected):
        nonlocal index
        kind = expected["kind"]
        assert index < len(events), f"missing {kind} at position {index}"
        event = events[index]
        assert event == expected, f"unexpected {kind} interval at position {index}"
        if kind == "swap":
            assert type(event["redraw"]) is bool
            assert type(event["width"]) is int and type(event["height"]) is int
        index += 1

    if initial is not None:
        assert 0 < initial < deadline
        expect(wire(dict(generation=generation, deadline=initial)))
        expect(dict(kind="effect", effect="ready", redraw=False))
        receipt = dict(generation=generation, fence="ready", sequence=0, frame=0, digest="")
        expect(dict(kind="ack", raw=line(receipt)))
    if hold is not None:
        sequence, number, fingerprint = hold
        limit = events[index]["value"]["deadline"]
        assert type(limit) is int and 0 < limit <= now() + 2000
        marker = dict(generation=generation, fence="pause", sequence=sequence)
        expect(wire(dict(marker, through=number, deadline=limit)))
        expect(dict(kind="effect", effect="pause", redraw=False))
        expect(dict(kind="ack", raw=line(dict(marker, frame=number, digest=fingerprint))))
    if pixels is not None:
        assert frame > 0
        fingerprint = digest(pixels, width, height)
        assert index < len(events), "missing delivery"
        limit = events[index].get("value", {}).get("deadline")
        assert type(limit) is int and 0 < limit <= now() + 2000
        for offset in range(0, len(pixels), CHUNK):
            expect(wire(dict(generation=generation, frame=frame, deadline=limit,
                             digest=fingerprint, width=width, height=height,
                             offset=offset, pixels=pixels[offset:offset + CHUNK])))
        expect(dict(kind="swap", width=width, height=height, pixels=pixels, redraw=redraw))
        ack = dict(generation=generation, frame=frame, digest=fingerprint)
        expect(dict(kind="ack", raw=line(ack)))
    else:
        assert frame == 0
    expect(wire(dict(generation=generation, deadline=deadline)))
    # Compare serialized bytes too. Decoding alone loses duplicate fields, spellings
    # and key order. A transient unauthorized swap cannot disappear in a final state.
    assert len(events) == index, f"{len(events) - index} unexpected player event(s)"


def drain(t, pixels=None, frame=0, redraw=True, *, start=False, width=2, height=2, hold=None):
    initial = t.deadline if start else None
    events = t.drain()
    check(events, t.generation, t.deadline, pixels, frame, redraw, initial=initial,
          width=width, height=height, hold=hold)
    return events
