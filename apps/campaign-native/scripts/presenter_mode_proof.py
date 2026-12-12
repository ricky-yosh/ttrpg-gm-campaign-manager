"""Actual AT-SPI mode observation for post-Play native verifiers.

The product enters Presenter after accepted stopped→active Play. Authoring
journeys that need the prior GM workspace must deliberately return to it;
this helper observes exact pressed modes and dispatches at most one explicit
click. It never changes host state, uses a test-only app bypass, or retries
an already dispatched action.
"""
import time

from gi.repository import Gio, GLib

A = "org.a11y.atspi.Accessible"
ACTION = "org.a11y.atspi.Action"
PROPERTIES = "org.freedesktop.DBus.Properties"
ENABLED, PRESSED = 8, 20
MODE_KEYS = ("shell-mode-gm", "shell-mode-presenter")


def _call(connection, ref, interface, method, args=None):
    return connection.call_sync(
        *ref, interface, method, args, None, Gio.DBusCallFlags.NONE, 3000, None
    ).unpack()


def _props(connection, ref, interface=A):
    return _call(connection, ref, PROPERTIES, "GetAll", GLib.Variant("(s)", (interface,)))[0]


def _children(connection, ref):
    return [tuple(child) for child in _call(connection, ref, A, "GetChildren")[0]]


def _states(connection, ref):
    words = _call(connection, ref, A, "GetState")[0]
    return {32*i+j for i, word in enumerate(words) for j in range(32) if word & (1 << j)}


def _mode_rows(connection, gm_ref):
    # The mode controls are near the root of the single GM shell. Do not
    # traverse huge private record/atlas subtrees during an elapsed tick.
    pending = [tuple(gm_ref)]
    seen = set()
    bar = None
    while pending and len(seen) < 300:
        ref = pending.pop()
        if ref in seen:
            continue
        seen.add(ref)
        if _props(connection, ref).get("AccessibleId") == "shell-mode-bar":
            bar = ref
            break
        pending.extend(reversed(_children(connection, ref)))
    if bar is None:
        return None
    rows = {}
    pending = [bar]
    seen = set()
    while pending and len(seen) < 160:
        ref = pending.pop()
        if ref in seen:
            continue
        seen.add(ref)
        key = _props(connection, ref).get("AccessibleId")
        if key in MODE_KEYS:
            if key in rows:
                return None
            rows[key] = (ref, _states(connection, ref))
        pending.extend(reversed(_children(connection, ref)))
    return rows if not pending and set(rows) == set(MODE_KEYS) else None


def _wait(observe, description, seconds=35):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        try:
            if result := observe():
                return result
        except (GLib.Error, KeyError, OSError, IndexError):
            # Accessibility remount admission is read-only. Dispatch never
            # occurs inside this retry loop.
            pass
        time.sleep(.12)
    raise AssertionError("Timed out: " + description)


def wait_mode(connection, gm_ref, mode):
    if mode not in ("gm", "presenter"):
        raise ValueError("unknown GM shell mode")
    wanted = "shell-mode-" + mode
    other = next(key for key in MODE_KEYS if key != wanted)
    return _wait(
        lambda: rows if (rows := _mode_rows(connection, gm_ref))
        and PRESSED in rows[wanted][1] and PRESSED not in rows[other][1] else None,
        "exact pressed " + mode + " mode",
    )


def return_gm_after_play(connection, gm_ref):
    """Assert automatic Presenter entry, then explicitly inspect GM content."""
    wait_mode(connection, gm_ref, "presenter")

    def admitted():
        rows = _mode_rows(connection, gm_ref)
        if not rows:
            return None
        ref, states = rows["shell-mode-gm"]
        if (PRESSED in states or ENABLED not in states
                or PRESSED not in rows["shell-mode-presenter"][1]):
            return None
        actions = [
            _call(connection, ref, ACTION, "GetName", GLib.Variant("(i)", (index,)))[0]
            for index in range(_props(connection, ref, ACTION)["NActions"])
        ]
        return (ref, actions.index("click")) if "click" in actions else None

    ref, index = _wait(admitted, "enabled exact GM return from automatic Presenter")
    assert _call(connection, ref, ACTION, "DoAction", GLib.Variant("(i)", (index,)))[0]
    wait_mode(connection, gm_ref, "gm")
