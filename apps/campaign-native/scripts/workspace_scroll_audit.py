"""Strict wire audit for incidental workspace scrolling in synthetic editor journeys."""
import copy
import math


def audit_session_scrolls(wire, campaign_id, session_id):
    """Accept only exact position-only writes on the fixture's focused session.

    The synthetic journeys deliberately scroll while drafting. The native
    workspace now remembers those offsets, but it must not change focus,
    history, named saved arrangements, campaign content or Presenter state.
    Reconstruct the full expected raw workspace status and compare both the
    accepted mutation response and the immediate independent status read.
    """
    count = 0
    destination = {"kind": "record", "recordKind": "session", "recordId": session_id}
    for i, row in enumerate(wire):
        if row["phase"] != "sent" or row["method"] != "workspace.apply":
            continue
        count += 1
        assert i >= 2 and i + 3 < len(wire)
        before_req, before_ack = wire[i-2:i]
        after_ack, read_req, read_ack = wire[i+1:i+4]
        for req, ack in [(before_req, before_ack), (read_req, read_ack)]:
            assert req["phase"] == "sent" and req["method"] == "workspace.status"
            assert req["params"] == {}
            assert ack["phase"] == "ack" and ack["method"] == "workspace.status" and ack["ok"]
        assert after_ack["phase"] == "ack" and after_ack["method"] == "workspace.apply" and after_ack["ok"]
        before = before_ack["result"]
        params = row["params"]
        assert set(params) == {"campaignId", "expectedWorkspaceRevision", "action"}
        assert params["campaignId"] == before["campaignId"] == campaign_id
        assert params["expectedWorkspaceRevision"] == before["workspaceRevision"]
        assert before["persisted"] is True
        action = params["action"]
        assert set(action) == {"kind", "tabId", "position"} and action["kind"] == "setPosition"

        expected = copy.deepcopy(before)
        state = expected["state"]
        working = state["working"]
        pane = working["tree"]
        # Both fixtures use a single owned pane; an unrequested split, focus
        # change or destination replacement is not accepted by this audit.
        assert pane["kind"] == "pane" and pane["id"] == working["focusedPane"]
        assert pane["activeTab"] == action["tabId"]
        matches = [tab for tab in pane["tabs"] if tab["id"] == action["tabId"]]
        assert len(matches) == 1
        tab = matches[0]
        assert tab["destination"] == destination
        position = action["position"]
        y = position["scrollY"]
        assert type(y) in (int, float) and math.isfinite(y) and 0 <= y <= 1e9
        assert abs(y - tab["position"]["scrollY"]) >= 0.5
        assert position == dict(tab["position"], scrollY=y)
        tab["position"] = copy.deepcopy(position)
        for key in ("history", "recentlyClosed"):
            for visit in state[key]:
                if visit["layoutId"] == state["activeLayout"] and visit["tab"]["destination"] == destination:
                    visit["paneId"] = pane["id"]
                    visit["tab"] = copy.deepcopy(tab)
        saved = [layout["saved"] for layout in state["layouts"] if layout["id"] == state["activeLayout"]]
        assert len(saved) == 1
        expected["layoutDirty"] = working != saved[0]
        expected["workspaceRevision"] += 1
        assert after_ack["result"] == expected, (after_ack["result"], expected)
        assert read_ack["result"] == expected, (read_ack["result"], expected)
    assert count > 0, "Expected actual editor scroll checkpoints in this journey"
    return count
