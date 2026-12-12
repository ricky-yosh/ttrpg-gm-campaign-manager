"""Synthetic-only additional full-readback evidence for compact GUI receipts.

Keep the actual native wire result unchanged. Whole-campaign comparisons in
older acceptance scripts may explicitly use the separately captured read-only
receipt, AFTER checking that its scope and complete compact projection match.
No mutation is retried; the extra request is not attributed to the native GUI.
"""
import json


def only(row, keys):
    return {key: row[key] for key in keys}


def projected_overview(full):
    campaign = full["campaign"]
    if campaign is None:
        overview = None
    else:
        overview = only(campaign, ("id", "name", "statblockFieldSet", "npcs", "recordLifecycle"))
        overview["locations"] = [only(r, ("id", "name", "parentId")) for r in campaign["locations"]]
        overview["factions"] = [
            dict(only(r, ("id", "name")), structure=r.get("structure"))
            for r in campaign["factions"]
        ]
        overview["sessions"] = [
            dict(only(r, ("id", "title", "number", "date", "previous")),
                 beats=[only(b, ("id", "title")) for b in r["beats"]])
            for r in campaign["sessions"]
        ]
        overview["threads"] = [
            dict(only(r, ("id", "title", "status", "origin")),
                 originRef=r.get("originRef"), publicCard=r.get("publicCard"))
            for r in campaign["threads"]
        ]
        overview["items"] = [
            dict(only(r, ("id", "name")), publicCard=r.get("publicCard")) for r in campaign["items"]
        ]
        overview["maps"] = [
            dict(only(r, ("id", "name", "locationIds")),
                 pins=[only(p, ("id", "label", "locationId")) for p in r["pins"]])
            for r in campaign["maps"]
        ]
        for collection in ("creatureDefinitions", "creatureInstances"):
            overview[collection] = [only(r, ("id", "name")) for r in campaign[collection]]
        overview["scenes"] = [
            only(r, ("id", "gmName", "publicTitle", "width", "height"))
            for r in campaign.get("scenes", [])
        ]
    return dict(only(full, ("revision", "dirty", "path")), view="overview", campaign=overview)


def identical_json(left, right):
    # Python's == treats booleans as numeric 0/1. Receipt comparison must
    # retain JSON types even if a malformed producer changes one.
    return json.dumps(left, sort_keys=True, separators=(",", ":")) == json.dumps(
        right, sort_keys=True, separators=(",", ":"))


def capture_full_readback(child, request, reply, methods):
    """Return extra log fields, only for explicitly chosen compact receipts."""
    if request["method"] not in methods or "result" not in reply:
        return {}
    compact = reply["result"]
    requested = request["params"].get("responseView")
    if requested != "overview":
        assert isinstance(compact, dict) and "view" not in compact
        return {}
    assert isinstance(compact, dict) and compact.get("view") == "overview"
    assert request["id"] == reply["id"] and reply["jsonrpc"] == "2.0"
    query = dict(jsonrpc="2.0", id=f"verifier-full-readback-{request['id']}",
                 method="campaign.inspect", params={})
    child.stdin.write(json.dumps(query) + "\n")
    child.stdin.flush()
    receipt = json.loads(child.stdout.readline())
    assert receipt["jsonrpc"] == "2.0" and receipt["id"] == query["id"] and "result" in receipt
    assert set(receipt) == {"jsonrpc", "id", "result"}
    assert identical_json(compact, projected_overview(receipt["result"]))
    return {"fullReadback": {"nativeRequestId": request["id"], "request": query, "response": receipt}}


def exact_result(row):
    """Get a proven full result, with compact wire and separate query retained."""
    result = row["result"]
    if isinstance(result, dict) and result.get("view") == "overview":
        evidence = row["fullReadback"]
        request, receipt = evidence["request"], evidence["response"]
        assert request["method"] == "campaign.inspect" and request["params"] == {}
        assert set(request) == {"jsonrpc", "id", "method", "params"}
        assert set(receipt) == {"jsonrpc", "id", "result"}
        assert request["jsonrpc"] == receipt["jsonrpc"] == "2.0"
        assert request["id"] == receipt["id"] == f"verifier-full-readback-{evidence['nativeRequestId']}"
        full = receipt["result"]
        assert set(full) == {"revision", "dirty", "path", "campaign"}
        assert identical_json(result, projected_overview(full))
        return full
    return result
