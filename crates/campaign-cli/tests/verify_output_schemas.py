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
import sqlite3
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
    "campaign.inspect", "campaign.new", "campaign.open", "campaign.save", "recovery.restore",
    "faction.members", "faction.affiliation.set", "faction.structure.set",
    "record.publicCard.get", "record.publicCard.set", "record.publicCard.reveal",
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
        self.inputs = {}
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
        self.inputs = description["methods"]
        assert set(schemas) == EXPECTED
        assert set(schemas) <= set(description["methods"])
        assert set(description["methods"]) == set(description["queries"]) | set(description["mutations"])
        for name in ("npc.list", "workspace.status", "workspace.apply"):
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
            empty_inspect = c.call("campaign.inspect")
            assert empty_inspect == {"revision": 0, "dirty": False, "path": None, "campaign": None}
            malformed = copy.deepcopy(empty_inspect)
            del malformed["path"]
            c.reject("campaign.inspect", malformed)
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
            assert new["path"] is None and new["dirty"] and "scenes" not in new["campaign"]
            assert new["campaign"]["workspace"] is None and new["campaign"]["section"] is None
            for mutate in (
                lambda v: v["campaign"].pop("npcs"),
                lambda v: v["campaign"].pop("workspace"),
                lambda v: v["campaign"].update(rawCampaign="not typed"),
                lambda v: v["campaign"].update(scenes=None),
                lambda v: v["campaign"].update(scenes=[]),
            ):
                malformed = copy.deepcopy(new)
                mutate(malformed)
                c.reject("campaign.new", malformed)
            first = c.call("npc.create", name="Guide A", expectedRevision=rev)
            rev = first["revision"]
            npc = first["npc"]["id"]
            raw_notes = [{"type": "extension-node", "pluginState": {"arbitrary": [0, False, None]},
                          "children": [{"text": "Fixture leaf", "customMark": {"x": 1}}]}]
            dossier = first["npc"]["presentation"]
            raw_statblock = {"custom": {"array": [1, None, "raw"], "flags": [True, False]}}
            dossier["statblock"]["data"] = raw_statblock
            rev = c.call("npc.update", npcId=npc, notes=raw_notes, presentation=dossier,
                         expectedRevision=rev)["revision"]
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
            inspection = c.call("campaign.inspect")
            assert "originRef" not in inspection["campaign"]["threads"][0]
            malformed = copy.deepcopy(inspection)
            malformed["campaign"]["threads"][0]["originRef"] = None
            c.reject("campaign.inspect", malformed)
            thread["thread"]["originRef"] = {"kind": "beat", "sessionId": session_id, "beatId": "beat"}
            rev = c.call("thread.update", thread=thread["thread"], expectedRevision=rev)["revision"]
            origin = c.call("thread.origin.get", threadId=thread_id)
            assert origin["resolved"]["beatAvailable"]
            # The separate deserialization contract still accepts explicit
            # null clear and omitted preserve in the existing update method.
            thread_input = c.inputs["thread.update"]
            local_refs(thread_input)
            input_validator = Draft202012Validator(thread_input, registry=Registry(retrieve=no_retrieval))
            clear = copy.deepcopy(thread["thread"])
            clear["originRef"] = None
            input_validator.validate({"thread": clear, "expectedRevision": rev})
            del clear["originRef"]
            input_validator.validate({"thread": clear, "expectedRevision": rev})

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
            faction_id = faction["faction"]["id"]
            member = c.call("faction.affiliation.set", npcId=npc, factionId=faction_id,
                            affiliation={"label": "Member", "classification": {"kind": "member", "role": None}},
                            expectedRevision=rev)
            rev = member["revision"]
            members = c.call("faction.members", factionId=faction_id)
            assert members["members"][0]["role"] is None and members["members"][0]["npcId"] == npc
            malformed = copy.deepcopy(members)
            del malformed["members"][0]["role"]
            c.reject("faction.members", malformed)
            related = c.call("faction.create", name="Private hierarchy", expectedRevision=rev)
            structure = c.call("faction.structure.set", factionId=faction_id,
                               structure={"parentId": related["faction"]["id"], "allies": [], "rivals": []},
                               expectedRevision=related["revision"])
            rev = structure["revision"]
            assert structure["faction"]["structure"]["parentId"] == related["faction"]["id"]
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

            item_fixture = c.call("item.create", name="Typed custom item", expectedRevision=rev)
            item_value = item_fixture["item"]
            item_value["values"] = {"fixture-text": "Raw field text", "fixture-number": 0,
                                    "fixture-flag": False}
            item_fields = [
                {"id": "fixture-text", "label": "Text", "kind": "text", "options": []},
                {"id": "fixture-number", "label": "Number", "kind": "number", "options": []},
                {"id": "fixture-flag", "label": "Flag", "kind": "checkbox", "options": []}]
            rev = c.call("item.update", item=item_value, newFields=item_fields,
                         expectedRevision=item_fixture["revision"])["revision"]
            rev = c.call("record.archive", target={"kind": "item", "id": item_value["id"]},
                         expectedRevision=rev)["revision"]
            definition = c.call("creature.definition.create", sourceId="fixture-catalog",
                                sourceVersion="1", name="Catalog fixture",
                                statblock={"fieldSetId": "dnd-5.5e", "fieldSetVersion": 1,
                                           "data": {"custom": ["fixture"]}}, expectedRevision=rev)
            instance = c.call("creature.instance.create", definitionId=definition["definition"]["id"],
                              name="Local fixture", expectedRevision=definition["revision"])
            rev = instance["revision"]
            public_item = c.call("item.create", name="PRIVATE_ITEM_TITLE", expectedRevision=rev)
            rev = public_item["revision"]
            card_targets = ({"kind": "item", "id": public_item["item"]["id"]},
                            {"kind": "thread", "id": thread_id})
            for target_card, title in zip(card_targets, ("Public item", "Public thread")):
                absent = c.call("record.publicCard.get", target=target_card)
                assert absent["publicCard"] is None
                malformed = copy.deepcopy(absent)
                del malformed["publicCard"]
                c.reject("record.publicCard.get", malformed)
                configured = c.call("record.publicCard.set", target=target_card,
                                    card={"title": title, "description": "Explicit text"}, expectedRevision=rev)
                assert configured["publicCard"]["revealed"] is False
                revealed = c.call("record.publicCard.reveal", target=target_card, revealed=True,
                                  expectedRevision=configured["revision"])
                assert revealed["publicCard"]["revealed"] is True
                rev = revealed["revision"]

            draft = c.call("recovery.checkpoint", path=draft_path, expectedRevision=rev)
            assert draft["source"] is None
            assert c.call("recovery.inspect", path=draft_path) == draft
            malformed = copy.deepcopy(draft)
            del malformed["source"]
            c.reject("recovery.checkpoint", malformed)
            saved = c.call("campaign.save", path=source, expectedRevision=rev)
            rev = saved["revision"]
            assert saved["path"] == str(Path(source).resolve()) and not saved["dirty"]
            assert saved["campaign"]["npcs"][0]["notes"] == raw_notes
            assert saved["campaign"]["npcs"][0]["presentation"]["statblock"]["data"] == raw_statblock
            assert saved["campaign"]["threads"][0]["originRef"] == thread["thread"]["originRef"]
            assert saved["campaign"]["scenes"][0]["gmName"] == "PRIVATE_SCENE_CUE"
            assert saved["campaign"]["items"][0]["values"] == item_value["values"]
            assert saved["campaign"]["itemFields"] == item_fields
            assert saved["campaign"]["recordLifecycle"]["archived"] == [
                {"kind": "item", "id": item_value["id"]}]
            assert saved["campaign"]["creatureDefinitions"][0]["id"] == definition["definition"]["id"]
            assert saved["campaign"]["creatureInstances"][0]["id"] == instance["instance"]["id"]
            for mutate in (
                lambda v: v["campaign"]["npcs"][0].update(extraField=True),
                lambda v: v["campaign"]["npcs"][0]["presentation"].pop("portrait"),
                lambda v: v["campaign"]["scenes"][0].pop("publicTitle"),
                lambda v: v["campaign"]["threads"][0].update(originRef=None),
                lambda v: v["campaign"]["sessions"][0]["beats"][0].pop("place"),
                lambda v: v["campaign"]["npcs"][0].update(notes={}),
            ):
                malformed = copy.deepcopy(saved)
                mutate(malformed)
                c.reject("campaign.save", malformed)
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
            public_item_frame = stage({"kind": "item", "itemId": public_item["item"]["id"]})
            assert public_item_frame == {"kind": "item", "title": "Public item", "description": "Explicit text"}
            public_thread_frame = stage({"kind": "thread", "threadId": thread_id})
            assert public_thread_frame == {"kind": "thread", "title": "Public thread", "description": "Explicit text"}
            action("presentation.layers.apply", action={"kind": "setSpotlight",
                   "selection": {"kind": "item", "itemId": public_item["item"]["id"]}})
            assert c.call("presentation.live")["spotlight"] == public_item_frame
            action("presentation.layers.apply", action={"kind": "setSpotlight",
                   "selection": {"kind": "thread", "threadId": thread_id}})
            assert c.call("presentation.live")["spotlight"] == public_thread_frame
            for frame in (public_item_frame, public_thread_frame):
                malformed = copy.deepcopy(frame)
                malformed["revealed"] = True
                c.reject("presentation.live", malformed)
                malformed = copy.deepcopy(frame)
                malformed["privateNotes"] = "forbidden"
                c.reject("presentation.live", malformed)
            action("presentation.layers.apply", action={"kind": "dismissSpotlight"})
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
            closed = c.call("campaign.close", expectedRevision=rev, discardChanges=True)
            # The copy is an isolated synthetic package. Add an authentic legacy
            # Dockview row, including tolerated old history and opaque renderer data.
            # The CLI—not Python—loads and serializes its normalized aggregate.
            root_grid = {"root": {"type": "branch", "data": []}, "height": 600,
                         "width": 800, "orientation": "HORIZONTAL"}
            layout = {"grid": root_grid, "panels": {}, "customRendererState": {"raw": [0, None, False]}}
            panels = {"legacy-unreferenced": {"opaquePluginData": [True, 7, "retained"]}}
            legacy = {"layout": layout, "panels": panels, "nextId": 3,
                      "sidebarWidth": 192, "collapsed": False, "history": {"entries": [
                          {"workspaceId": "legacy-tab", "name": npc, "legacyPreview": "ignored"},
                          {"kind": "map", "workspaceId": "legacy-tab", "section": None, "mapId": None,
                           "legacyPreview": "ignored"},
                          {"kind": "map", "workspaceId": "legacy-tab", "section": None, "mapId": map_id},
                          {"kind": "settings"}, {"kind": "section", "section": None}],
                          "index": 4}}
            with sqlite3.connect(Path(copy_path) / "campaign.sqlite") as db:
                db.execute("INSERT INTO workspace_state(state_key,value_json) VALUES('workspace',?)",
                           (json.dumps(legacy),))
            db.close()
            opened = c.call("campaign.open", path=copy_path, expectedRevision=closed["revision"])
            workspace = opened["campaign"]["workspace"]
            assert workspace["layout"] == layout and workspace["panels"] == panels
            assert workspace["history"]["entries"] == [
                {"kind": "character", "workspaceId": "legacy-tab", "characterId": npc, "section": None},
                {"kind": "map", "workspaceId": "legacy-tab", "section": None},
                {"kind": "map", "workspaceId": "legacy-tab", "section": None, "mapId": map_id},
                {"kind": "settings"}, {"kind": "section", "section": None}]
            for mutate in (
                lambda v: v["campaign"]["workspace"]["history"]["entries"][1].update(mapId=None),
                lambda v: v["campaign"]["workspace"]["history"]["entries"][0].update(legacyPreview="not emitted"),
                lambda v: v["campaign"]["workspace"].pop("panels"),
            ):
                malformed = copy.deepcopy(opened)
                mutate(malformed)
                c.reject("campaign.open", malformed)
            closed = c.call("campaign.close", expectedRevision=opened["revision"])
            restored = c.call("recovery.restore", path=draft_path, expectedRevision=closed["revision"],
                              expectedIntegritySha256=draft["integritySha256"])
            assert restored["path"] is None and restored["dirty"]
            assert restored["campaign"]["id"] != saved["campaign"]["id"]
            assert restored["campaign"]["npcs"][0]["notes"] == raw_notes
            assert restored["campaign"]["npcs"][0]["presentation"]["statblock"]["data"] == raw_statblock
            c.call("campaign.close", expectedRevision=restored["revision"], discardChanges=True)
            assert c.seen == EXPECTED, EXPECTED - c.seen
            print(f"Validated {c.validated} actual successful CLI results against all {len(c.seen)} advertised Draft 2020-12 schemas (local-only).")
        finally:
            c.close()


if __name__ == "__main__":
    main()
