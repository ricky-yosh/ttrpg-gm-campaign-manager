#!/usr/bin/env python3
"""Validate advertised success-result schemas against a real CLI child.

Test-only dependency: Python jsonschema (Draft 2020-12). All schemas and
references come from the child discovery response; external retrieval is
explicitly disabled. Run after a locked default host build, optionally set
CAMPAIGN_HOST to a stable host binary. No application data is used.
"""
import copy
import json
import os
from pathlib import Path
import subprocess
import tempfile

from jsonschema import Draft202012Validator, ValidationError
from referencing import Registry
from referencing.exceptions import NoSuchResource


ROOT = Path(__file__).resolve().parents[3]
HOST = os.environ.get("CAMPAIGN_HOST", str(ROOT / "target/debug/campaign"))
PNG = "iVBORw0KGgoAAAANSUhEUgAAAAMAAAACCAYAAACddGYaAAAAEUlEQVR4nGP4z1D/H4YZkDkAwLMO74j5T2kAAAAASUVORK5CYII="

EXPECTED = {
    "campaign.close", "campaign.saveCopy", "recovery.checkpoint", "recovery.inspect",
    "asset.import", "asset.prepareImage", "record.search", "record.references",
    "record.backlinks", "record.lifecycle.get", "record.lifecycle.list",
    "record.archive", "record.restore", "record.deletePreview",
    "record.deletePermanent", "item.delete", "map.delete", "history.status",
    "presentation.heartbeat", "thread.origin.get", "presentation.live",
    "presentation.status", "presentation.stage", "presentation.layers.apply",
    "presentation.tabs.apply", "presentation.play", "presentation.pause",
    "presentation.resume", "presentation.discard", "presentation.stop", "presentation.new",
}


def no_retrieval(uri):
    raise NoSuchResource(ref=uri)


def local_refs(node):
    if isinstance(node, dict):
        if "$ref" in node:
            assert node["$ref"].startswith("#/"), node["$ref"]
        for value in node.values():
            local_refs(value)
    elif isinstance(node, list):
        for value in node:
            local_refs(value)


class Client:
    def __init__(self):
        self.child = subprocess.Popen(
            [HOST, "serve"], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
            text=True,
        )
        self.request_id = 0
        self.validators = {}
        self.seen = set()
        self.validated = 0

    def call(self, method, **params):
        self.request_id += 1
        self.child.stdin.write(json.dumps({
            "jsonrpc": "2.0", "id": self.request_id,
            "method": method, "params": params,
        }) + "\n")
        self.child.stdin.flush()
        line = self.child.stdout.readline()
        assert line, f"Host exited before {method}"
        response = json.loads(line)
        assert response["id"] == self.request_id
        assert "error" not in response, (method, response)
        result = response["result"]
        if method in self.validators:
            self.validators[method].validate(result)
            self.seen.add(method)
            self.validated += 1
        return result

    def discover(self):
        description = self.call("system.describe")
        assert description["protocolVersion"] == 1
        schemas = description["outputSchemas"]
        assert set(schemas) == EXPECTED
        assert set(schemas) <= set(description["methods"])
        assert set(description["methods"]) == set(description["queries"]) | set(description["mutations"])
        for name in ("campaign.inspect", "campaign.save", "recovery.restore"):
            assert name in description["methods"] and name not in schemas
        for name, schema in schemas.items():
            local_refs(schema)
            Draft202012Validator.check_schema(schema)
            self.validators[name] = Draft202012Validator(
                schema, registry=Registry(retrieve=no_retrieval),
            )

    def reject(self, method, mutated):
        try:
            self.validators[method].validate(mutated)
        except ValidationError:
            return
        raise AssertionError(f"{method} schema accepted malformed consumer result")

    def close(self):
        self.child.stdin.close()
        assert self.child.wait() == 0


def main():
    with tempfile.TemporaryDirectory(prefix="campaign-output-schemas-") as tmp:
        directory = Path(tmp)
        source = str(directory / "source.campaign")
        copy_path = str(directory / "copy.campaign")
        draft_path = str(directory / "draft.campaign-recovery.json")
        saved_draft_path = str(directory / "saved-draft.campaign-recovery.json")
        c = Client()
        try:
            c.discover()
            empty = c.call("campaign.close", expectedRevision=0)
            assert empty == {"revision": 0, "dirty": False, "path": None, "campaign": None}
            malformed = copy.deepcopy(empty)
            del malformed["campaign"]
            c.reject("campaign.close", malformed)
            history = c.call("history.status")
            assert history["history"]["undoLabel"] is None
            malformed = copy.deepcopy(history)
            del malformed["history"]["redoLabel"]
            c.reject("history.status", malformed)
            image = c.call("asset.prepareImage", base64=PNG)
            assert (image["width"], image["height"]) == (3, 2)

            new = c.call("campaign.new", name="Output schema fixture", expectedRevision=0)
            rev = new["revision"]
            first = c.call("npc.create", name="Guide A", expectedRevision=rev)
            rev = first["revision"]
            npc = first["npc"]["id"]
            second = c.call("npc.create", name="Guide B", expectedRevision=rev)
            rev = second["revision"]
            session = c.call(
                "session.create", title="Synthetic session", expectedRevision=rev,
                links=[{"kind": "npc", "targetId": npc, "label": "GM relationship"}],
                beats=[{"id": "beat", "title": "Fixture beat", "status": "planned",
                        "notes": [{"type": "p", "children": [{"text": ""}]}]}],
            )
            rev = session["revision"]
            session_id = session["session"]["id"]
            thread = c.call("thread.create", title="Synthetic thread", expectedRevision=rev)
            rev = thread["revision"]
            thread_id = thread["thread"]["id"]
            absent = c.call("thread.origin.get", threadId=thread_id)
            assert absent["originRef"] is None and absent["resolved"] is None
            thread["thread"]["originRef"] = {"kind": "beat", "sessionId": session_id, "beatId": "beat"}
            rev = c.call("thread.update", thread=thread["thread"], expectedRevision=rev)["revision"]
            origin = c.call("thread.origin.get", threadId=thread_id)
            assert origin["resolved"]["beatAvailable"]

            page = c.call("record.search", query="Guide", kind="npc", limit=1)
            assert page["nextOffset"] == 1
            final = c.call("record.search", query="Guide", kind="npc", limit=1, offset=1)
            assert final["nextOffset"] is None
            malformed = copy.deepcopy(final)
            del malformed["nextOffset"]
            c.reject("record.search", malformed)
            malformed = copy.deepcopy(final)
            malformed["records"][0]["privateNotes"] = "not part of this output"
            c.reject("record.search", malformed)
            references = c.call("record.references", kind="session", sourceId=session_id)
            assert references["edges"]
            c.call("record.backlinks", kind="npc", targetId=npc)
            c.call("record.lifecycle.list", limit=1)
            target = {"kind": "npc", "id": npc}
            c.call("record.lifecycle.get", target=target)
            rev = c.call("record.archive", target=target, expectedRevision=rev)["revision"]
            c.call("record.lifecycle.list", status="archived")
            rev = c.call("record.restore", target=target, expectedRevision=rev)["revision"]
            c.call("record.deletePreview", target=target)

            location = c.call("location.create", name="Harbor", expectedRevision=rev)
            rev = location["revision"]
            faction = c.call("faction.create", name="Wardens", expectedRevision=rev)
            rev = faction["revision"]
            map_record = c.call("map.create", name="Public map", kind="World",
                                width=image["width"], height=image["height"],
                                image={"type": "img", "url": image["dataUrl"]},
                                pins=[{"id": "PRIVATE_PIN", "x": 0.25, "y": 0.25,
                                       "label": "PRIVATE_PIN_LABEL",
                                       "locationId": location["location"]["id"],
                                       "destinationMapId": None}],
                                party={"x": 0.25, "y": 0.75}, expectedRevision=rev)
            rev = map_record["revision"]
            map_id = map_record["map"]["id"]
            token = c.call("token.create", mapId=map_id, sourceKind="npc", sourceId=npc,
                           x=0.75, y=0.25, expectedRevision=rev)
            rev = token["revision"]
            rev = c.call("map.fog.paint", mapId=map_id, mode="reveal",
                         rects=[{"min": {"x": 0.0, "y": 0.0}, "max": {"x": 1.0, "y": 1.0}}],
                         expectedRevision=rev)["revision"]
            for marker, label in (({"kind": "pin", "pinId": "PRIVATE_PIN"}, "Door"),
                                  ({"kind": "token", "tokenId": token["token"]["id"]}, None),
                                  ({"kind": "party"}, None)):
                rev = c.call("map.visibility.set", mapId=map_id, target=marker,
                             visible=True, publicLabel=label, expectedRevision=rev)["revision"]
            inventory_value = {"gold": 7, "entries": [{"id": "rope", "name": "Rope",
                                "kind": "item", "quantity": 1, "note": "Public"}]}
            rev = c.call("inventory.update", inventory=inventory_value, expectedRevision=rev)["revision"]
            scene = c.call("scene.create", gmName="PRIVATE_SCENE_CUE",
                           imageUrl=image["dataUrl"], expectedRevision=rev)
            rev = scene["revision"]
            rev = c.call("knowledge.set", target=target, state="known",
                         expectedRevision=rev)["revision"]

            draft = c.call("recovery.checkpoint", path=draft_path, expectedRevision=rev)
            assert draft["source"] is None
            assert c.call("recovery.inspect", path=draft_path) == draft
            malformed = copy.deepcopy(draft)
            del malformed["source"]
            c.reject("recovery.checkpoint", malformed)
            rev = c.call("campaign.save", path=source, expectedRevision=rev)["revision"]
            c.call("asset.import", data=image["dataUrl"])
            c.call("campaign.saveCopy", path=copy_path, expectedRevision=rev)
            def action(method, **extra):
                presenter = c.call("presentation.status")
                return c.call(method, campaignId=presenter["campaignId"],
                              expectedPresentationRevision=presenter["presentationRevision"], **extra)

            def stage(selection):
                action("presentation.stage", selection=selection)
                return c.call("presentation.live")

            default = c.call("presentation.status")
            assert default == {
                "campaignId": new["campaign"]["id"], "presentationRevision": default["presentationRevision"],
                "status": "stopped", "checkpointPaused": False, "elapsedMs": 0,
                "liveSelection": {"kind": "blank"}, "nextSelection": {"kind": "blank"},
                "live": {"kind": "blank"}, "next": {"kind": "blank"}}
            for mutate in (
                lambda v: v.pop("campaignId"),
                lambda v: v.update(status="unknown"),
                lambda v: v.update(tabs=None),
                lambda v: v.update(liveLayers=None),
                lambda v: v.update(rawCheckpoint={}),
                lambda v: v.update(live=None),
            ):
                malformed = copy.deepcopy(default)
                mutate(malformed)
                c.reject("presentation.status", malformed)
            assert c.call("presentation.live") is None
            assert not action("presentation.heartbeat")["checkpointed"]
            action("presentation.play")
            assert c.call("presentation.live") == {"kind": "blank"}
            action("presentation.heartbeat")
            npc_frame = stage({"kind": "npc", "npcId": npc})
            assert npc_frame == {"kind": "npc", "name": "Guide A", "description": "", "portraitUrl": None}
            malformed = copy.deepcopy(npc_frame)
            del malformed["portraitUrl"]
            c.reject("presentation.live", malformed)
            assert stage({"kind": "location", "locationId": location["location"]["id"]}) == {
                "kind": "location", "name": "Harbor", "description": "", "imageUrl": None}
            assert stage({"kind": "faction", "factionId": faction["faction"]["id"]}) == {
                "kind": "faction", "name": "Wardens", "description": "", "imageUrl": None}
            assert stage({"kind": "directory", "directoryKind": "characters"}) == {
                "kind": "directory", "directoryKind": "characters",
                "entries": [{"name": "Guide A", "description": "", "imageUrl": None}]}
            map_frame = stage({"kind": "map", "mapId": map_record["map"]["id"]})
            assert map_frame.pop("imageUrl").startswith("data:image/webp;base64,")
            assert map_frame == {"kind": "map", "title": "Map", "width": 3, "height": 2,
                                 "markers": [{"kind": "pin", "x": 0.25, "y": 0.25, "label": "Door"},
                                             {"kind": "token", "x": 0.75, "y": 0.25, "label": None},
                                             {"kind": "party", "x": 0.25, "y": 0.75}]}
            framed_map = c.call("presentation.live")
            action("presentation.tabs.apply", action={"kind": "setViewport",
                   "viewport": {"kind": "map", "centerX": 0.25, "centerY": 0.75, "zoom": 2.0}})
            assert c.call("presentation.live") == {
                "kind": "composition", "base": framed_map, "spotlight": None,
                "presence": None, "hint": None,
                "viewport": {"kind": "map", "centerX": 0.25, "centerY": 0.75, "zoom": 2.0}}
            malformed = copy.deepcopy(framed_map)
            malformed["markers"][0]["pinId"] = "PRIVATE_PIN"
            c.reject("presentation.live", malformed)
            assert stage({"kind": "scene", "sceneId": scene["scene"]["id"]}) == {
                "kind": "scene", "title": None, "width": 3, "height": 2,
                "imageUrl": image["dataUrl"]}
            inventory = stage({"kind": "inventory"})
            assert inventory == {"kind": "inventory", "inventory": inventory_value}
            opened = action("presentation.tabs.apply", action={"kind": "open", "selection": {"kind": "inventory"}})
            assert opened["tabs"] == {
                "nextId": 2, "activeTabId": 1,
                "tabs": [{"id": 1, "selection": {"kind": "inventory"}}]}
            malformed = copy.deepcopy(opened)
            malformed["tabs"]["tabs"][0]["viewport"] = None
            c.reject("presentation.status", malformed)
            spotlight_status = action("presentation.layers.apply", action={"kind": "setSpotlight",
                   "selection": {"kind": "npc", "npcId": npc}})
            assert spotlight_status["liveLayers"] == {
                "spotlightSelection": {"kind": "npc", "npcId": npc},
                "presence": {"visible": False, "placement": "bottom", "entries": []},
                "enabledViews": []}
            assert spotlight_status["liveHintRemainingMs"] is None
            assert spotlight_status["nextHintRemainingMs"] is None
            overlay = c.call("presentation.live")
            assert overlay == {"kind": "composition", "base": inventory,
                               "spotlight": npc_frame, "presence": None, "hint": None}
            action("presentation.layers.apply", action={"kind": "setPresence", "settings": {
                "visible": True, "placement": "left", "entries": [
                    {"npcId": second["npc"]["id"], "speaking": True},
                    {"npcId": npc, "identity": "public"}]}})
            action("presentation.layers.apply", action={"kind": "configureHint",
                   "enabledViews": ["inventory", "characters"]})
            action("presentation.layers.apply", action={"kind": "showHint"})
            action("presentation.tabs.apply", action={"kind": "setViewport",
                   "viewport": {"kind": "scroll", "position": 0.25}})
            held = c.call("presentation.live")
            assert held["presence"]["entries"][0] == {"identity": "unknown", "label": "Unknown", "speaking": True}
            assert held["hint"] == {"views": ["inventory", "characters"], "current": "inventory"}
            assert held["viewport"] == {"kind": "scroll", "position": 0.25}
            for mutate in (
                lambda v: v.update(kind="notComposition"),
                lambda v: v.update(spotlight=inventory),
                lambda v: v["presence"]["entries"][0].update(npcId="PRIVATE"),
                lambda v: v["presence"]["entries"][0].update(label="Private name"),
                lambda v: v.update(viewport={"kind": "unknown"}),
                lambda v: v.update(viewport=None),
                lambda v: v.pop("hint"),
            ):
                malformed = copy.deepcopy(held)
                mutate(malformed)
                c.reject("presentation.live", malformed)
            paused = action("presentation.pause")
            assert paused["status"] == "paused" and paused["checkpointPaused"]
            assert paused["live"] == held and paused["next"] == held
            assert paused["liveLayers"]["presence"]["entries"] == [
                {"npcId": second["npc"]["id"], "identity": "unknown", "speaking": True},
                {"npcId": npc, "identity": "public", "speaking": False}]
            assert paused["tabs"]["tabs"][0]["viewport"] == {"kind": "scroll", "position": 0.25}
            assert isinstance(paused["liveHintRemainingMs"], int)
            for mutate in (
                lambda v: v["liveLayers"]["presence"]["entries"][0].pop("identity"),
                lambda v: v["liveLayers"]["presence"].pop("visible"),
                lambda v: v["liveLayers"].pop("spotlightSelection"),
                lambda v: v["liveLayers"].update(spotlightSelection={"kind": "inventory"}),
                lambda v: v["tabs"].pop("activeTabId"),
                lambda v: v["tabs"]["tabs"][0].update(privateNotes="PRIVATE"),
                lambda v: v["live"]["presence"]["entries"][0].update(npcId="PRIVATE"),
                lambda v: v["next"]["presence"]["entries"][0].update(npcId="PRIVATE"),
            ):
                malformed = copy.deepcopy(paused)
                mutate(malformed)
                c.reject("presentation.status", malformed)
            c.reject("presentation.live", paused)
            assert stage({"kind": "blank"}) == held
            discarded = action("presentation.discard")
            assert discarded["next"] == held
            assert stage({"kind": "blank"}) == held
            action("presentation.resume")
            assert c.call("presentation.live")["base"] == {"kind": "blank"}
            action("presentation.stop")
            assert c.call("presentation.live") is None
            reset = action("presentation.new")
            assert reset["live"] == {"kind": "blank"} and reset["next"] == {"kind": "blank"}
            assert "liveLayers" not in reset and "nextLayers" not in reset
            assert "liveHintRemainingMs" not in reset and "nextHintRemainingMs" not in reset

            rev = c.call("npc.update", npcId=npc, name="Guide changed", expectedRevision=rev)["revision"]
            saved_draft = c.call("recovery.checkpoint", path=saved_draft_path, expectedRevision=rev)
            assert saved_draft["source"]["packagePath"] == str(Path(source).resolve())
            c.call("recovery.inspect", path=saved_draft_path)
            rev = c.call("record.deletePermanent", target=target, expectedRevision=rev,
                         confirmation={"target": target, "confirmed": True})["revision"]
            historical = c.call("record.references", kind="session", sourceId=session_id)
            assert any(edge["target"]["id"] == npc and edge["target"]["name"] is None
                       and not edge["target"]["available"] for edge in historical["edges"])
            c.call("record.backlinks", kind="npc", targetId=npc)

            item = c.call("item.create", name="Fixture item", expectedRevision=rev)
            rev = c.call("item.delete", itemId=item["item"]["id"], expectedRevision=item["revision"],
                         confirmed=True)["revision"]
            map_record = c.call("map.create", name="Fixture map", kind="World",
                                width=image["width"], height=image["height"],
                                image={"type": "img", "url": image["dataUrl"]},
                                expectedRevision=rev)
            rev = c.call("map.delete", mapId=map_record["map"]["id"],
                         expectedRevision=map_record["revision"], confirmed=True)["revision"]
            c.call("history.status")
            c.call("campaign.close", expectedRevision=rev, discardChanges=True)
            assert c.seen == EXPECTED, EXPECTED - c.seen
            print(f"Validated {c.validated} actual successful CLI results against all {len(c.seen)} advertised Draft 2020-12 schemas (local-only).")
        finally:
            c.close()


if __name__ == "__main__":
    main()
