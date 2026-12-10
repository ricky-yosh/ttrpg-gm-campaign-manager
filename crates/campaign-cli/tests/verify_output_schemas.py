#!/usr/bin/env python3
"""Validate advertised success-result schemas against a real CLI child.

Test-only dependency: Python jsonschema (Draft 2020-12). All schemas and
references come from the child discovery response; external retrieval is
explicitly disabled. Run after a locked default host build, optionally set
CAMPAIGN_HOST to a stable host binary. No application data is used.
"""
import copy
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sqlite3
import tempfile
import time

from jsonschema import Draft202012Validator, ValidationError
from referencing import Registry
from referencing.exceptions import NoSuchResource


ROOT = Path(__file__).resolve().parents[3]
HOST = os.environ.get("CAMPAIGN_HOST", str(ROOT / "target/debug/campaign"))
PNG = "iVBORw0KGgoAAAANSUhEUgAAAAMAAAACCAYAAACddGYaAAAAEUlEQVR4nGP4z1D/H4YZkDkAwLMO74j5T2kAAAAASUVORK5CYII="

EXPECTED = {
    "campaign.close", "campaign.saveCopy", "recovery.checkpoint", "recovery.inspect",
    "recovery.autoCheckpoint", "recovery.autoList", "recovery.readDraft",
    "presentation.noteImage.preview",
    "asset.import", "asset.prepareImage", "record.search", "record.references",
    "record.backlinks", "record.lifecycle.get", "record.lifecycle.list",
    "record.archive", "record.restore", "record.deletePreview",
    "record.deletePermanent", "item.delete", "map.delete", "history.status",
    "presentation.heartbeat", "thread.origin.get", "presentation.live",
    "presentation.status", "presentation.stage", "presentation.layers.apply",
    "presentation.tabs.apply", "presentation.tabs.navigation", "presentation.play", "presentation.pause",
    "presentation.resume", "presentation.discard", "presentation.stop", "presentation.new",
    "campaign.inspect", "campaign.new", "campaign.open", "campaign.save", "recovery.restore",
    "faction.members", "faction.affiliation.set", "faction.structure.set",
    "playerLink.list", "playerLink.set",
    "record.publicCard.get", "record.publicCard.set", "record.publicCard.reveal",
    "workspace.status", "workspace.apply", "npc.list", "npc.get",
    "location.list", "location.get", "faction.list", "faction.get",
    "item.list", "item.get", "thread.list", "thread.get", "session.list", "session.get",
    "map.list", "map.get", "map.thumbnail", "scene.list", "scene.get",
    "creature.definition.list", "creature.definition.get",
    "creature.instance.list", "creature.instance.get", "inventory.get",
    "knowledge.list", "knowledge.get", "knowledge.set",
    "presentation.npc", "presentation.location", "presentation.faction", "presentation.inventory",
    "history.undo", "history.redo",
    "npc.create", "npc.update", "npc.undo", "npc.redo", "location.create", "location.update",
    "faction.create", "faction.update", "inventory.update", "item.create", "item.update",
    "thread.create", "thread.update", "session.create", "session.update", "session.capture",
    "session.visit.record", "session.visit.update", "session.visit.remove", "session.visit.reorder",
    "session.beat.setPlace", "map.create", "map.pin.createWithLocation", "map.update", "map.calibrate", "map.configure",
    "map.fog.paint", "map.visibility.set", "map.visibility.setTitle", "map.visibility.reset",
    "creature.definition.create", "creature.instance.create", "creature.instance.update",
    "scene.create", "scene.update",
    "session.references", "session.backlinks", "session.places", "session.placeBacklinks",
    "template.preview", "template.list", "template.get", "template.create",
    "template.update", "template.remove", "map.snap", "map.measure",
    "token.create", "token.get", "token.list", "token.remove", "token.previewMove", "token.move",
    "system.describe", "state.subscribe", "state.events",
    "operation.start", "operation.status", "operation.cancel", "operation.takeResult",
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
    def __init__(self, env):
        self.child = subprocess.Popen(
            [HOST, "serve"], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
            text=True, env=env,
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
        assert set(schemas) == set(description["methods"])
        assert set(description["methods"]) == set(description["queries"]) | set(description["mutations"])
        for name, schema in schemas.items():
            local_refs(schema)
            Draft202012Validator.check_schema(schema)
            self.validators[name] = Draft202012Validator(
                schema, registry=Registry(retrieve=no_retrieval),
            )
        # Catalog values are intentional JSON Schema documents, not arbitrary
        # application data. Validate each input document and the typed
        # discovery envelope itself; no recursive RPC/schema retrieval.
        for schema in self.inputs.values():
            local_refs(schema)
            Draft202012Validator.check_schema(schema)
        assert self.call("system.describe") == description
        malformed = copy.deepcopy(description)
        malformed["methods"]["campaign.inspect"] = "not a schema document"
        self.reject("system.describe", malformed)
        malformed = copy.deepcopy(description)
        del malformed["outputSchemas"]
        self.reject("system.describe", malformed)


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
        directory = Path(tmp).resolve()
        source = str(directory / "source.campaign")
        copy_path = str(directory / "copy.campaign")
        draft_path = str(directory / "draft.campaign-recovery.json")
        saved_draft_path = str(directory / "saved-draft.campaign-recovery.json")
        # The new automatic recovery contract must not inspect, retain or
        # prune any actual user's snapshots. Isolate all supported state roots.
        state = directory / "state"
        state.mkdir(mode=0o700)
        home = directory / "home"
        home.mkdir(mode=0o700)
        c = Client(dict(os.environ, XDG_STATE_HOME=str(state), HOME=str(home),
                        LOCALAPPDATA=str(state)))
        try:
            c.discover()
            baseline = c.call("state.subscribe")
            epoch = baseline["cursor"]["hostEpoch"]
            empty_events = c.call("state.events", hostEpoch=epoch, afterSequence=0, limit=1)
            assert empty_events["events"] == [] and empty_events["oldestSequence"] is None
            assert empty_events["nextCursor"] == baseline["cursor"]
            malformed = copy.deepcopy(empty_events)
            del malformed["oldestSequence"]
            c.reject("state.events", malformed)
            malformed = copy.deepcopy(baseline)
            malformed["state"]["campaignName"] = "private"
            c.reject("state.subscribe", malformed)
            empty_auto = c.call("recovery.autoList")
            assert empty_auto == {"snapshots": [], "warnings": []}
            malformed = copy.deepcopy(empty_auto)
            del malformed["warnings"]
            c.reject("recovery.autoList", malformed)
            empty_inspect = c.call("campaign.inspect")
            assert empty_inspect == {"revision": 0, "dirty": False, "path": None, "campaign": None}
            malformed = copy.deepcopy(empty_inspect)
            del malformed["path"]
            c.reject("campaign.inspect", malformed)
            assert c.call("campaign.inspect", responseView="full") == empty_inspect
            compact_empty = c.call("campaign.inspect", responseView="overview")
            assert compact_empty == dict(empty_inspect, view="overview")
            malformed = dict(compact_empty, view="summary")
            c.reject("campaign.inspect", malformed)
            malformed = dict(compact_empty, view="full")
            c.reject("campaign.inspect", malformed)
            for method, bad in (("campaign.inspect", "summary"), ("map.list", "overview")):
                validator = Draft202012Validator(c.inputs[method], registry=Registry(retrieve=no_retrieval))
                for invalid in ({"responseView": bad}, {"responseView": None}, {"invented": True}):
                    assert not validator.is_valid(invalid), (method, invalid)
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
            def terminal(operation):
                deadline = time.monotonic() + 10
                while True:
                    status = c.call("operation.status", **operation)
                    if status["state"]["status"] not in ("running", "cancelRequested"):
                        return status
                    assert time.monotonic() < deadline
                    time.sleep(0.01)
            started = c.call("operation.start", kind="prepareImage", base64=PNG)
            operation = started["operation"]
            assert started["state"] == {"status": "running"}
            assert operation["hostEpoch"] == epoch
            assert terminal(operation)["state"] == {"status": "succeeded"}
            result = c.call("operation.takeResult", **operation)
            assert result == {"operation": operation, "image": image}
            malformed = copy.deepcopy(result)
            malformed["image"]["path"] = "/private"
            c.reject("operation.takeResult", malformed)
            malformed = copy.deepcopy(started)
            malformed["state"]["message"] = "not a running field"
            c.reject("operation.start", malformed)
            pending = c.call("operation.start", kind="prepareImage", base64=PNG)["operation"]
            c.call("operation.cancel", **pending)
            assert terminal(pending)["state"] == {"status": "canceled"}
            failed = c.call("operation.start", kind="prepareImage", base64="invalid")["operation"]
            failure = terminal(failed)
            assert failure["state"]["status"] == "failed"
            malformed = copy.deepcopy(failure)
            del malformed["state"]["message"]
            c.reject("operation.status", malformed)
            assert c.call("state.subscribe") == baseline

            new = c.call("campaign.new", name="Output schema fixture", expectedRevision=0)
            rev = new["revision"]
            page = c.call("state.events", hostEpoch=epoch, afterSequence=0, limit=1)
            assert page["events"][0]["sequence"] == 1
            malformed = copy.deepcopy(page)
            malformed["events"][0]["campaign"] = {"private": "data"}
            c.reject("state.events", malformed)
            gap = c.call("state.events", hostEpoch=epoch, afterSequence=99, limit=1)
            assert gap["resnapshotRequired"] and gap["nextCursor"] is None
            empty_workspace = c.call("workspace.status")
            assert empty_workspace["state"]["historyIndex"] is None
            assert empty_workspace["state"]["working"]["tree"]["activeTab"] is None
            for mutate in (
                lambda v: v["state"].pop("historyIndex"),
                lambda v: v["state"]["working"]["tree"].pop("activeTab"),
                lambda v: v["state"]["working"]["tree"].update(unknownPanel="invalid"),
            ):
                malformed = copy.deepcopy(empty_workspace)
                mutate(malformed)
                c.reject("workspace.status", malformed)
            for method, field in (
                ("npc.list", "npcs"), ("location.list", "locations"), ("faction.list", "factions"),
                ("item.list", "items"), ("thread.list", "threads"), ("session.list", "sessions"),
                ("map.list", "maps"), ("scene.list", "scenes"),
                ("creature.definition.list", "definitions"), ("creature.instance.list", "instances"),
            ):
                assert c.call(method)[field] == []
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
            # Creation undo removes the selected NPC; both repeated NPC
            # fields are required null rather than omitted. Redo restores it.
            removed_npc = c.call("npc.undo", npcId=npc, expectedRevision=rev)
            assert removed_npc["npc"] is None and removed_npc["history"]["npc"] is None
            assert removed_npc["label"] == "Create NPC"
            for mutate in (
                lambda v: v.pop("npc"),
                lambda v: v["history"].pop("npc"),
                lambda v: v["history"].pop("undoLabel"),
            ):
                malformed = copy.deepcopy(removed_npc)
                mutate(malformed)
                c.reject("npc.undo", malformed)
            restored_npc = c.call("npc.redo", npcId=npc, expectedRevision=removed_npc["revision"])
            assert restored_npc["npc"] == first["npc"] == restored_npc["history"]["npc"]
            rev = restored_npc["revision"]
            raw_notes = [{"type": "extension-node", "pluginState": {"arbitrary": [0, False, None]},
                          "children": [{"text": "Fixture leaf", "customMark": {"x": 1}}]},
                         {"type": "img", "url": image["dataUrl"],
                          "alt": "PRIVATE_SPOTLIGHT_ALT", "caption": [{"text": "PRIVATE_SPOTLIGHT_CAPTION"}],
                          "children": [{"text": ""}]}]
            dossier = first["npc"]["presentation"]
            raw_statblock = {"custom": {"array": [1, None, "raw"], "flags": [True, False]}}
            dossier["statblock"]["data"] = raw_statblock
            edited_npc = c.call("npc.update", npcId=npc, notes=raw_notes, presentation=dossier,
                                expectedRevision=rev)
            assert edited_npc["npc"] == edited_npc["history"]["npc"]
            assert edited_npc["history"]["redoLabel"] is None
            malformed = copy.deepcopy(edited_npc)
            malformed["npc"] = None
            c.reject("npc.update", malformed)
            malformed = copy.deepcopy(edited_npc)
            malformed["history"]["npc"] = None
            c.reject("npc.update", malformed)
            rev = edited_npc["revision"]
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
            assert [row["id"] for row in c.call("npc.list")["npcs"]] == [second["npc"]["id"]]
            assert c.call("npc.get", npcId=npc)["npc"]["id"] == npc
            c.call("record.lifecycle.list", status="archived")
            rev = c.call("record.restore", target=target, expectedRevision=rev)["revision"]
            c.call("record.deletePreview", target=target)

            location = c.call("location.create", name="Harbor", expectedRevision=rev)
            loc_edit = copy.deepcopy(location["location"])
            loc_edit["gmNotes"] = "Private location note"
            location = c.call("location.update", location=loc_edit, expectedRevision=location["revision"])
            rev = location["revision"]
            # Existing full-record no-op returns the identical DTO.
            assert c.call("location.update", location=location["location"], expectedRevision=rev) == location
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
            related = c.call("faction.create", name="Public Parent", expectedRevision=rev)
            structure = c.call("faction.structure.set", factionId=faction_id,
                               structure={"parentId": related["faction"]["id"], "allies": [], "rivals": []},
                               expectedRevision=related["revision"])
            rev = structure["revision"]
            assert structure["faction"]["structure"]["parentId"] == related["faction"]["id"]
            faction_edit = copy.deepcopy(structure["faction"])
            faction_edit["gmNotes"] = "Private faction note"
            faction = c.call("faction.update", faction=faction_edit, expectedRevision=rev)
            rev = faction["revision"]
            assert faction["faction"]["structure"] == structure["faction"]["structure"]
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
            thumb_before = c.call("campaign.inspect")
            thumb_history = c.call("history.status")
            thumb = c.call("map.thumbnail", campaignId=new["campaign"]["id"],
                           expectedRevision=rev, mapId=map_id)
            assert thumb["kind"] == "gmMapThumbnail" and thumb["revision"] == rev
            assert thumb["mapId"] == map_id and thumb["campaignId"] == new["campaign"]["id"]
            assert (thumb["sourceWidth"],thumb["sourceHeight"]) == (image["width"],image["height"])
            import base64
            assert thumb["sourceSha256"] == hashlib.sha256(base64.b64decode(image["dataUrl"].split(",",1)[1])).hexdigest()
            assert set(thumb["image"]) == {"dataUrl","width","height"} and thumb["image"]["width"] == image["width"]
            assert thumb["image"]["height"] == image["height"] and thumb["image"]["dataUrl"].startswith("data:image/webp;base64,")
            assert c.call("campaign.inspect") == thumb_before and c.call("history.status") == thumb_history
            assert c.call("presentation.live") is None
            for field,value in (("kind","map"),("sourceSha256","INVALID"),("map",map_record["map"])):
                malformed = dict(thumb, **{field:value})
                c.reject("map.thumbnail", malformed)
            malformed = copy.deepcopy(thumb)
            malformed["image"]["width"] = 161
            c.reject("map.thumbnail", malformed)
            compound = c.call("map.pin.createWithLocation", mapId=map_id,
                              location={"name": "Separate new place"}, pin={"point": {"x": 0.5, "y": 0.75}},
                              expectedRevision=rev)
            assert compound["pin"]["locationId"] == compound["location"]["id"]
            assert compound["location"]["partyKnowledge"] == "unknown"
            malformed = copy.deepcopy(compound)
            del malformed["pin"]["destinationMapId"]
            c.reject("map.pin.createWithLocation", malformed)
            malformed = copy.deepcopy(compound)
            malformed["pin"]["privateProjection"] = "must reject"
            c.reject("map.pin.createWithLocation", malformed)
            rev = c.call("history.undo", expectedRevision=compound["revision"])["revision"]
            map_record = c.call("map.get", mapId=map_id)
            map_edit = copy.deepcopy(map_record["map"])
            map_edit["name"] = "Renamed private map"
            map_record = c.call("map.update", map=map_edit, expectedRevision=rev)
            rev = map_record["revision"]
            calibrated = c.call("map.calibrate", mapId=map_id,
                                pointA={"x": 0.0, "y": 0.0}, pointB={"x": 1.0, "y": 0.0},
                                knownDistance=3.0, units="metres", expectedRevision=rev)
            rev = calibrated["revision"]
            configured_map = c.call("map.configure", mapId=map_id, expectedRevision=rev,
                                    grid={"mode":"square","visible":True,"size":2.0,
                                          "offsetX":0.0,"offsetY":0.0,"orientation":"pointy"},
                                    snap=False)
            rev = configured_map["revision"]
            point = {"x": 0.25, "y": 0.25}
            unsnapped = c.call("map.snap", mapId=map_id, point=point, snap=False)
            assert unsnapped["cell"] is None and unsnapped["requested"] == point
            snapped = c.call("map.snap", mapId=map_id, point=point, snap=True)
            assert set(snapped["cell"]) == {"col", "row"}
            malformed = copy.deepcopy(snapped)
            malformed["cell"]["q"] = 0
            c.reject("map.snap", malformed)
            measured = c.call("map.measure", mapId=map_id,
                              points=[{"x":0.0,"y":0.0},{"x":1.0,"y":0.0}], snap=False)
            assert measured["metric"] == "straight" and measured["segments"][0]["fromCell"] is None
            malformed = copy.deepcopy(measured)
            del malformed["segments"][0]["fromCell"]
            c.reject("map.measure", malformed)
            # Generic circle drawing overlay only; no targeting or rules.
            origin = {"kind":"point","point":point,"snap":False}
            shape = {"kind":"circle","radius":1.0,"units":"imagePixels"}
            assert c.call("template.list", mapId=map_id)["templates"] == []
            preview = c.call("template.preview", mapId=map_id, origin=origin, shape=shape)
            assert preview["geometry"]["outline"] == {"kind":"circle"}
            overlay = c.call("template.create", mapId=map_id, origin=origin, shape=shape,
                             expectedRevision=rev)
            rev = overlay["revision"]
            overlay_id = overlay["template"]["id"]
            listed = c.call("template.list", mapId=map_id)
            got_overlay = c.call("template.get", mapId=map_id, templateId=overlay_id)
            assert listed["templates"] == [{"template":got_overlay["template"],"geometry":got_overlay["geometry"]}]
            edited_overlay = c.call("template.update", mapId=map_id, templateId=overlay_id,
                                    expectedRevision=rev)
            assert edited_overlay["origin"] is None and edited_overlay["revision"] == rev
            malformed = copy.deepcopy(edited_overlay)
            del malformed["origin"]
            c.reject("template.update", malformed)
            malformed = copy.deepcopy(preview)
            malformed["geometry"]["outline"]["privateRecord"] = "not a drawing field"
            c.reject("template.preview", malformed)
            removed_overlay = c.call("template.remove", mapId=map_id, templateId=overlay_id,
                                     expectedRevision=rev)
            assert removed_overlay["removed"] and removed_overlay["template"]["id"] == overlay_id
            rev = removed_overlay["revision"]
            titled = c.call("map.visibility.setTitle", mapId=map_id, publicTitle="Temporary title",
                            expectedRevision=rev)
            reset = c.call("map.visibility.reset", mapId=map_id, expectedRevision=titled["revision"])
            rev = reset["revision"]
            assert c.call("map.visibility.reset", mapId=map_id, expectedRevision=rev) == reset
            token = c.call("token.create", mapId=map_id, sourceKind="npc", sourceId=npc,
                           x=0.75, y=0.25, expectedRevision=rev)
            rev = token["revision"]
            assert c.call("token.get", mapId=map_id, tokenId=token["token"]["id"]) == token
            assert c.call("token.list", mapId=map_id)["tokens"] == [token["token"]]
            malformed = copy.deepcopy(token)
            del malformed["token"]["definitionAvailable"]
            c.reject("token.get", malformed)
            temporary = c.call("token.create", mapId=map_id, sourceKind="npc", sourceId=npc,
                               x=0.25, y=0.25, snap=False, expectedRevision=rev)
            rev = temporary["revision"]
            temporary_id = temporary["token"]["id"]
            points = [{"x":0.25,"y":0.25},{"x":0.5,"y":0.5}]
            preview_move = c.call("token.previewMove", mapId=map_id, tokenId=temporary_id,
                                  points=points, snap=False)
            assert preview_move["movement"]["requestedPoints"] == points
            moved = c.call("token.move", mapId=map_id, tokenId=temporary_id, points=points,
                           snap=False, expectedRevision=rev)
            assert moved["moved"] and moved["token"]["x"] == 0.5
            malformed = copy.deepcopy(moved)
            malformed["token"]["privateStatblock"] = {}
            c.reject("token.move", malformed)
            removed = c.call("token.remove", mapId=map_id, tokenId=temporary_id,
                             expectedRevision=moved["revision"])
            assert removed["removed"] and removed["token"]["id"] == temporary_id
            rev = removed["revision"]
            rev = c.call("map.fog.paint", mapId=map_id, mode="reveal",
                         rects=[{"min": {"x": 0.0, "y": 0.0}, "max": {"x": 1.0, "y": 1.0}}],
                         expectedRevision=rev)["revision"]
            for marker, label in (({"kind": "pin", "pinId": "PRIVATE_PIN"}, "Door"),
                                  ({"kind": "token", "tokenId": token["token"]["id"]}, None),
                                  ({"kind": "party"}, None)):
                rev = c.call("map.visibility.set", mapId=map_id, target=marker,
                             visible=True, publicLabel=label, expectedRevision=rev)["revision"]
            session_edit = c.call("session.get", sessionId=session_id)["session"]
            session_edit["date"] = "2026-12-07"
            edited_session = c.call("session.update", session=session_edit, expectedRevision=rev)
            rev = edited_session["revision"]
            captured = c.call("session.capture", sessionId=session_id, text="Literal private <note>",
                              expectedRevision=rev)
            assert captured["session"]["happened"][-1]["children"][0]["text"] == "Literal private <note>"
            rev = captured["revision"]
            references = c.call("session.references", sessionId=session_id)
            assert references["references"][0]["name"] == "Guide A"
            assert c.call("session.backlinks", kind="npc", targetId=npc)["sessions"][0]["id"] == session_id
            malformed = copy.deepcopy(references)
            del malformed["references"][0]["name"]
            c.reject("session.references", malformed)
            place = {"kind": "location", "locationId": location["location"]["id"]}
            first_visit = c.call("session.visit.record", sessionId=session_id, place=place,
                                 note="First visit", expectedRevision=rev)
            first_visit_id = first_visit["session"]["visits"][0]["id"]
            second_visit = c.call("session.visit.record", sessionId=session_id,
                                  place={"kind":"pin","mapId":map_id,"pinId":"PRIVATE_PIN"},
                                  note="Second visit", expectedRevision=first_visit["revision"])
            second_visit_id = second_visit["session"]["visits"][1]["id"]
            corrected = c.call("session.visit.update", sessionId=session_id, visitId=first_visit_id,
                               note="Corrected private visit", expectedRevision=second_visit["revision"])
            reordered = c.call("session.visit.reorder", sessionId=session_id, visitId=second_visit_id,
                               index=0, expectedRevision=corrected["revision"])
            assert reordered["session"]["visits"][0]["id"] == second_visit_id
            places = c.call("session.places", sessionId=session_id)
            assert places["visits"][0]["pin"]["place"]["available"]
            assert places["visits"][1]["pin"] is None
            malformed = copy.deepcopy(places)
            del malformed["visits"][1]["pin"]
            c.reject("session.places", malformed)

            removed_visit = c.call("session.visit.remove", sessionId=session_id, visitId=second_visit_id,
                                   expectedRevision=reordered["revision"])
            assert len(removed_visit["session"]["visits"]) == 1
            planned = c.call("session.beat.setPlace", sessionId=session_id, beatId="beat",
                             place=place, expectedRevision=removed_visit["revision"])
            places = c.call("session.places", sessionId=session_id)
            assert places["planned"][0]["beatId"] == "beat"
            place_backlinks = c.call("session.placeBacklinks", place=place)
            assert place_backlinks["sessions"][0]["planned"] == places["planned"]
            malformed = copy.deepcopy(place_backlinks)
            malformed["sessions"][0]["privateNotes"] = []
            c.reject("session.placeBacklinks", malformed)

            cleared = c.call("session.beat.setPlace", sessionId=session_id, beatId="beat",
                             place=None, expectedRevision=planned["revision"])
            assert cleared["session"]["beats"][0]["place"] is None
            malformed = copy.deepcopy(cleared)
            del malformed["session"]["beats"][0]["place"]
            c.reject("session.beat.setPlace", malformed)
            rev = cleared["revision"]
            inventory_value = {"gold": 7, "entries": [{"id": "rope", "name": "Rope",
                                "kind": "item", "quantity": 1, "note": "Public"}]}
            rev = c.call("inventory.update", inventory=inventory_value, expectedRevision=rev)["revision"]
            scene = c.call("scene.create", gmName="PRIVATE_SCENE_CUE",
                           imageUrl=image["dataUrl"], expectedRevision=rev)
            # Scene mutation returns the full record, unlike metadata-only list.
            scene_updated = c.call("scene.update", sceneId=scene["scene"]["id"],
                                   gmName="PRIVATE_SCENE_CUE", publicTitle=None,
                                   imageUrl=image["dataUrl"], expectedRevision=scene["revision"])
            assert scene_updated == scene
            rev = scene_updated["revision"]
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
            item_edited = c.call("item.update", item=item_value, newFields=item_fields,
                                 expectedRevision=item_fixture["revision"])
            assert item_edited["item"]["values"] == item_value["values"]
            assert item_edited["itemFields"] == item_fields
            malformed = copy.deepcopy(item_edited)
            del malformed["itemFields"]
            c.reject("item.update", malformed)
            rev = item_edited["revision"]
            rev = c.call("record.archive", target={"kind": "item", "id": item_value["id"]},
                         expectedRevision=rev)["revision"]
            definition = c.call("creature.definition.create", sourceId="fixture-catalog",
                                sourceVersion="1", name="Catalog fixture",
                                statblock={"fieldSetId": "dnd-5.5e", "fieldSetVersion": 1,
                                           "data": {"custom": ["fixture"]}}, expectedRevision=rev)
            instance = c.call("creature.instance.create", definitionId=definition["definition"]["id"],
                              name="Local fixture", expectedRevision=definition["revision"])
            instance = c.call("creature.instance.update", instanceId=instance["instance"]["id"],
                              notes="Private local note", expectedRevision=instance["revision"])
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

            undone = c.call("history.undo", expectedRevision=rev)
            assert undone["label"] == "Reveal public card"
            assert c.call("record.publicCard.get", target=card_targets[1])["publicCard"]["revealed"] is False
            redone = c.call("history.redo", expectedRevision=undone["revision"])
            rev = redone["revision"]
            assert redone["history"]["redoLabel"] is None
            malformed = copy.deepcopy(redone)
            del malformed["history"]["redoLabel"]
            c.reject("history.redo", malformed)

            aggregate = c.call("campaign.inspect")["campaign"]
            compact = c.call("campaign.inspect", responseView="overview")
            assert compact["view"] == "overview" and compact["revision"] == rev
            overview = compact["campaign"]
            assert overview["npcs"] == aggregate["npcs"]
            assert overview["recordLifecycle"] == aggregate["recordLifecycle"]
            assert overview["maps"] == [
                dict(id=m["id"], name=m["name"], locationIds=m["locationIds"],
                     pins=[{key: pin[key] for key in ("id", "label", "locationId")} for pin in m["pins"]])
                for m in aggregate["maps"]]
            assert overview["scenes"] == [
                {key:s[key] for key in ("id", "gmName", "publicTitle", "width", "height")}
                for s in aggregate.get("scenes", [])]
            malformed = copy.deepcopy(compact)
            malformed["campaign"].pop("maps")
            c.reject("campaign.inspect", malformed)
            malformed = copy.deepcopy(compact)
            malformed["campaign"]["maps"][0]["image"] = aggregate["maps"][0]["image"]
            c.reject("campaign.inspect", malformed)
            summary = c.call("map.list", responseView="summary")
            assert summary == dict(view="summary", revision=rev, maps=[
                {key:m[key] for key in ("id","name","kind","width","height")}
                for m in c.call("map.list")["maps"]])
            malformed = copy.deepcopy(summary)
            malformed["maps"][0]["image"] = aggregate["maps"][0]["image"]
            c.reject("map.list", malformed)
            malformed = dict(summary, view="overview")
            c.reject("map.list", malformed)
            record_cases = [
                ("npc", "npcs", "npc", "npcId", npc, aggregate["npcs"][0]),
                ("location", "locations", "location", "locationId", location["location"]["id"], aggregate["locations"][0]),
                ("faction", "factions", "faction", "factionId", faction_id, aggregate["factions"][0]),
                ("item", "items", "item", "itemId", public_item["item"]["id"], aggregate["items"][-1]),
                ("thread", "threads", "thread", "threadId", thread_id, aggregate["threads"][0]),
                ("session", "sessions", "session", "sessionId", session_id, aggregate["sessions"][0]),
                ("map", "maps", "map", "mapId", map_id, aggregate["maps"][0]),
                ("creature.definition", "definitions", "definition", "definitionId",
                 definition["definition"]["id"], aggregate["creatureDefinitions"][0]),
                ("creature.instance", "instances", "instance", "instanceId",
                 instance["instance"]["id"], aggregate["creatureInstances"][0]),
            ]
            for method, plural, field, id_field, identity, expected in record_cases:
                got = c.call(method + ".get", **{id_field: identity})
                assert got == {"revision": rev, field: expected}
                listed = c.call(method + ".list")
                assert listed["revision"] == rev and expected in listed[plural]
                malformed = copy.deepcopy(got)
                malformed[field]["inventedPrivateField"] = "not a domain field"
                c.reject(method + ".get", malformed)
                malformed = copy.deepcopy(listed)
                del malformed[plural]
                c.reject(method + ".list", malformed)
            item_list = c.call("item.list")
            assert item_list["itemFields"] == item_fields
            assert [item["id"] for item in item_list["items"]] == [public_item["item"]["id"]]
            assert c.call("item.get", itemId=item_value["id"])["item"]["values"] == item_value["values"]
            got_scene = c.call("scene.get", sceneId=scene["scene"]["id"])
            assert got_scene["scene"] == aggregate["scenes"][0]
            scene_list = c.call("scene.list")
            assert scene_list["scenes"] == [{"id": scene["scene"]["id"], "gmName": "PRIVATE_SCENE_CUE",
                                              "publicTitle": None, "width": 3, "height": 2}]
            malformed = copy.deepcopy(scene_list)
            malformed["scenes"][0]["image"] = got_scene["scene"]["image"]
            c.reject("scene.list", malformed)
            malformed = copy.deepcopy(scene_list)
            del malformed["scenes"][0]["publicTitle"]
            c.reject("scene.list", malformed)
            assert c.call("inventory.get") == {"revision": rev, "inventory": inventory_value}
            knowledge = c.call("knowledge.get", target=target)
            assert knowledge == {"revision": rev, "target": target, "state": "known"}
            assert any(row["target"] == target and row["state"] == "known"
                       for row in c.call("knowledge.list", kind="npc")["records"])
            assert c.call("presentation.npc", npcId=npc) == {
                "kind": "npc", "name": "Guide A", "description": "", "portraitUrl": None}
            assert c.call("presentation.location", locationId=location["location"]["id"]) == {
                "kind": "location", "name": "Harbor", "description": "", "imageUrl": None}
            assert c.call("presentation.faction", factionId=faction_id) == {
                "kind": "faction", "name": "Wardens", "description": "", "imageUrl": None}
            inv = c.call("presentation.inventory")
            assert inv == {"kind": "inventory", "inventory": inventory_value}
            malformed = copy.deepcopy(inv)
            malformed["inventory"]["entries"][0]["privateCatalogId"] = item_value["id"]
            c.reject("presentation.inventory", malformed)
            malformed = c.call("presentation.npc", npcId=npc)
            malformed["npcId"] = npc
            c.reject("presentation.npc", malformed)
            malformed = c.call("presentation.npc", npcId=npc)
            malformed["kind"] = "faction"
            c.reject("presentation.npc", malformed)
            malformed = copy.deepcopy(knowledge)
            malformed["state"] = "private"
            c.reject("knowledge.get", malformed)

            def workspace_action(action):
                state = c.call("workspace.status")
                return c.call("workspace.apply", campaignId=state["campaignId"],
                              expectedWorkspaceRevision=state["workspaceRevision"], action=action)
            opened_npc = workspace_action({"kind": "open", "destination": {
                "kind": "record", "recordKind": "npc", "recordId": npc}})
            pane_id = opened_npc["state"]["working"]["tree"]["id"]
            opened_map = workspace_action({"kind": "open", "destination": {
                "kind": "record", "recordKind": "map", "recordId": map_id}})
            tab_id = opened_map["state"]["working"]["tree"]["activeTab"]
            split = workspace_action({"kind": "split", "tabId": tab_id,
                                      "targetPaneId": pane_id, "axis": "horizontal", "side": "after"})
            assert split["state"]["working"]["tree"]["kind"] == "split"
            positioned = workspace_action({"kind": "setPosition", "tabId": tab_id,
                                           "position": {"scrollX": 12, "scrollY": 34,
                                                        "camera": {"x": 0.25, "y": 0.75, "zoom": 2}}})
            assert positioned["state"]["working"]["tree"]["second"]["tabs"][0]["position"]["camera"] == {
                "x": 0.25, "y": 0.75, "zoom": 2}
            malformed = copy.deepcopy(positioned)
            del malformed["state"]["working"]["tree"]["second"]["tabs"][0]["position"]["selectedPinId"]
            c.reject("workspace.apply", malformed)
            assert c.call("campaign.inspect")["revision"] == rev
            assert "presenterSidebar" not in positioned["state"]
            request = dict(campaignId=positioned["campaignId"], expectedWorkspaceRevision=positioned["workspaceRevision"],
                           action={"kind":"setPresenterSidebar","open":False,"width":339.25})
            input_validator = Draft202012Validator(c.inputs["workspace.apply"], registry=Registry(retrieve=no_retrieval))
            input_validator.validate(request)
            for change in ({"width":199.9}, {"width":400.1}, {"width":None}, {"private":True}):
                bad=copy.deepcopy(request);bad["action"].update(change)
                try:input_validator.validate(bad)
                except ValidationError:pass
                else:raise AssertionError("Invalid Presenter sidebar input schema accepted")
            sidebar=c.call("workspace.apply",**request)
            expected=copy.deepcopy(positioned["state"]);expected["presenterSidebar"]={"open":False,"width":339.25}
            assert sidebar["state"]==expected and sidebar["layoutDirty"]==positioned["layoutDirty"]
            assert c.call("workspace.status")==sidebar
            for change in ({"width":199.9},{"width":400.1},{"private":True},{"open":None}):
                bad=copy.deepcopy(sidebar);bad["state"]["presenterSidebar"].update(change);c.reject("workspace.status",bad)
            malformed=copy.deepcopy(sidebar);del malformed["state"]["presenterSidebar"]["open"];c.reject("workspace.apply",malformed)
            malformed=copy.deepcopy(sidebar);malformed["state"]["presenterSidebar"]=None;c.reject("workspace.status",malformed)

            draft = c.call("recovery.checkpoint", path=draft_path, expectedRevision=rev)
            assert draft["source"] is None
            assert c.call("recovery.inspect", path=draft_path) == draft
            malformed = copy.deepcopy(draft)
            del malformed["source"]
            c.reject("recovery.checkpoint", malformed)
            # The old accepted-only shape omits both private review fields.
            assert "draftFieldCount" not in draft and "draftFieldsSha256" not in draft
            before_auto = c.call("campaign.inspect")
            before_history = c.call("history.status")
            before_workspace = c.call("workspace.status")
            auto_v1 = c.call("recovery.autoCheckpoint", expectedRevision=rev)
            assert auto_v1["source"] is None and auto_v1["capturedRevision"] == rev
            assert "draftFieldCount" not in auto_v1 and "draftFieldsSha256" not in auto_v1
            assert c.call("recovery.readDraft", path=auto_v1["path"],
                          expectedIntegritySha256=auto_v1["integritySha256"]) == {"fields": []}
            fields = [["Private review field", "PRIVATE_UNAPPLIED_C α\nsecond line"],
                      ["Exact false-mark candidate", '{"bold":false}']]
            auto_v2 = c.call("recovery.autoCheckpoint", expectedRevision=rev, draftFields=fields)
            assert auto_v2["campaignId"] == new["campaign"]["id"]
            assert auto_v2["capturedRevision"] == rev and auto_v2["draftFieldCount"] == len(fields)
            digest = hashlib.sha256(json.dumps(fields, ensure_ascii=False,
                                              separators=(",", ":")).encode("utf-8")).hexdigest()
            assert auto_v2["draftFieldsSha256"] == digest and auto_v2["source"] is None
            assert "PRIVATE_UNAPPLIED_C" not in json.dumps(auto_v2)
            assert all(directory in Path(s["path"]).resolve().parents for s in (auto_v1, auto_v2))
            auto_list = c.call("recovery.autoList")
            assert len(auto_list["snapshots"]) == 2 and not auto_list["warnings"]
            assert auto_v1 in auto_list["snapshots"] and auto_v2 in auto_list["snapshots"]
            assert c.call("recovery.inspect", path=auto_v2["path"]) == auto_v2
            read = c.call("recovery.readDraft", path=auto_v2["path"],
                          expectedIntegritySha256=auto_v2["integritySha256"])
            assert read == {"fields": fields}
            # Schema validates structural wire shape; semantic digest equality,
            # version/presence, pair count and privacy are independently checked.
            for method, original, changes in (
                ("recovery.autoCheckpoint", auto_v2, (
                    lambda v: v.update(draftFieldCount=-1),
                    lambda v: v.update(draftFieldsSha256=42),
                    lambda v: v.update(draftFields=fields),
                    lambda v: v.pop("integritySha256"))),
                ("recovery.inspect", auto_v2, (
                    lambda v: v.update(privateEditorText="not a summary field"),)),
                ("recovery.autoList", auto_list, (
                    lambda v: v["snapshots"][0].update(draftFields=fields),
                    lambda v: v.update(warnings=[False]))),
                ("recovery.readDraft", read, (
                    lambda v: v.pop("fields"),
                    lambda v: v["fields"][0].append("unexpected"),
                    lambda v: v["fields"][0].pop(),
                    lambda v: v["fields"][0].__setitem__(1, None),
                    lambda v: v.update(campaign={"private": "unexpected"}))),
            ):
                for mutate in changes:
                    malformed = copy.deepcopy(original)
                    mutate(malformed)
                    c.reject(method, malformed)
            assert c.call("campaign.inspect") == before_auto
            assert c.call("history.status") == before_history
            assert c.call("workspace.status") == before_workspace
            assert c.call("presentation.live") is None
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
            # A genuinely clean saved campaign may still have private local
            # C text. It must remain absent from the accepted authoring and
            # carry the exact saved-source provenance, never auto-save.
            clean_before = c.call("campaign.inspect")
            assert not clean_before["dirty"]
            clean_auto = c.call("recovery.autoCheckpoint", expectedRevision=rev, draftFields=fields)
            assert clean_auto["source"]["packagePath"] == str(Path(source).resolve())
            assert clean_auto["draftFieldsSha256"] == digest and clean_auto["draftFieldCount"] == len(fields)
            assert c.call("recovery.readDraft", path=clean_auto["path"],
                          expectedIntegritySha256=clean_auto["integritySha256"]) == {"fields": fields}
            assert clean_auto in c.call("recovery.autoList")["snapshots"]
            assert c.call("campaign.inspect") == clean_before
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
            before_preview = c.call("campaign.inspect")
            before_preview_history = c.call("history.status")
            before_preview_cursor = c.call("state.subscribe")
            note_source = {"owner": {"kind": "npc", "recordId": npc}, "path": [1]}
            preview = action("presentation.noteImage.preview", expectedRevision=rev, source=note_source)
            assert set(preview) == {"imageUrl", "width", "height", "sha256"}
            assert (preview["width"], preview["height"]) == (3, 2)
            assert preview["imageUrl"] == image["dataUrl"]
            # The receipt binds exact private owner/path and cleaned image,
            # but contains neither the owner nor private captions/alt text.
            expected_preview_hash = hashlib.sha256(
                json.dumps(note_source, ensure_ascii=False, separators=(",", ":")).encode("utf-8")
                + b"\0" + preview["imageUrl"].encode("utf-8")
            ).hexdigest()
            assert preview["sha256"] == expected_preview_hash
            assert "PRIVATE_SPOTLIGHT" not in json.dumps(preview) and npc not in json.dumps(preview)
            for mutate in (
                lambda v: v.pop("sha256"),
                lambda v: v.update(width=-1),
                lambda v: v.update(imageUrl=None),
                lambda v: v.update(source=note_source),
                lambda v: v.update(caption="PRIVATE_SPOTLIGHT_CAPTION"),
            ):
                malformed = copy.deepcopy(preview)
                mutate(malformed)
                c.reject("presentation.noteImage.preview", malformed)
            assert c.call("campaign.inspect") == before_preview
            assert c.call("history.status") == before_preview_history
            assert c.call("state.subscribe") == before_preview_cursor
            assert c.call("presentation.status") == default
            assert c.call("presentation.live") is None
            assert not action("presentation.heartbeat")["checkpointed"]
            action("presentation.play")
            assert c.call("presentation.live") == {"kind": "blank"}
            held_spot = action("presentation.pause")
            spot = action("presentation.layers.apply", action={
                "kind": "setNoteImageSpotlight", "source": note_source,
                "expectedRevision": rev, "expectedSha256": preview["sha256"], "confirmed": True})
            expected_spot = {"kind": "image", "imageUrl": preview["imageUrl"],
                             "width": preview["width"], "height": preview["height"]}
            assert spot["live"] == held_spot["live"] == c.call("presentation.live")
            assert spot["next"]["spotlight"] == expected_spot
            assert spot["nextLayers"]["temporaryImageSpotlight"] is True
            malformed = copy.deepcopy(spot)
            malformed["next"]["spotlight"]["source"] = note_source
            c.reject("presentation.layers.apply", malformed)
            malformed = copy.deepcopy(spot)
            malformed["next"]["spotlight"]["imageUrl"] = None
            c.reject("presentation.layers.apply", malformed)
            resumed_spot = action("presentation.resume")
            assert resumed_spot["live"] == spot["next"] == c.call("presentation.live")
            malformed = copy.deepcopy(resumed_spot["live"])
            malformed["spotlight"]["caption"] = "PRIVATE_SPOTLIGHT_CAPTION"
            c.reject("presentation.live", malformed)
            cleared_spot = action("presentation.layers.apply", action={"kind": "dismissSpotlight"})
            assert cleared_spot["live"] == c.call("presentation.live") == {"kind": "blank"}
            assert c.call("campaign.inspect") == before_preview
            assert c.call("history.status") == before_preview_history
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
            nav = c.call("presentation.tabs.navigation")
            assert nav["historyIndex"] == 0 and nav["visitCount"] == 1
            assert not nav["canGoBack"] and nav["recentlyClosed"] == []
            action("presentation.tabs.apply", action={"kind": "open", "selection": {"kind": "blank"}})
            action("presentation.tabs.apply", action={"kind": "close", "tabId": 2})
            nav = c.call("presentation.tabs.navigation")
            assert nav["recentlyClosed"] == [{"tab": {"id": 2, "selection": {"kind": "blank"}}, "available": True}]
            malformed = copy.deepcopy(nav)
            malformed["recentlyClosed"][0]["tab"]["privateNotes"] = "must reject"
            c.reject("presentation.tabs.navigation", malformed)
            malformed = copy.deepcopy(nav)
            del malformed["historyIndex"]
            c.reject("presentation.tabs.navigation", malformed)
            action("presentation.tabs.apply", action={"kind": "navigate", "direction": "back"})
            action("presentation.tabs.apply", action={"kind": "reopen", "tabId": 2})
            action("presentation.tabs.apply", action={"kind": "navigate", "direction": "back"})
            assert c.call("presentation.live") == inventory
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

            assert c.call("playerLink.list")["links"] == []
            rev = c.call("knowledge.set", target={"kind":"faction","id":faction_id},
                         state="known", expectedRevision=rev)["revision"]
            link = {"kind":"factionMember","npcId":npc,"factionId":faction_id}
            approved = c.call("playerLink.set", link=link, revealed=True, expectedRevision=rev)
            rev = approved["revision"]
            assert approved["links"] == [link]
            assert c.call("playerLink.list") == approved
            malformed=copy.deepcopy(approved)
            malformed["links"][0]["role"]="Private"
            c.reject("playerLink.set", malformed)
            assert "links" not in c.call("presentation.faction", factionId=faction_id)
            rev = c.call("campaign.save", expectedRevision=rev)["revision"]
            revealed=c.call("presentation.faction", factionId=faction_id)
            assert revealed["links"] == [{"kind":"member","name":"Guide A"}]
            for wrong in ([], None, [{"kind":"member","name":"Guide A","npcId":npc}],
                          [{"kind":"mapOf","name":"Passage"}]):
                malformed=copy.deepcopy(revealed)
                malformed["links"]=wrong
                c.reject("presentation.faction", malformed)
            action("presentation.play")
            shown=stage({"kind":"faction","factionId":faction_id})
            assert shown==revealed
            action("presentation.pause")
            rev=c.call("playerLink.set",link=link,revealed=False,expectedRevision=rev)["revision"]
            rev=c.call("campaign.save",expectedRevision=rev)["revision"]
            assert c.call("presentation.live")==shown
            assert "links" not in action("presentation.discard")["next"]
            assert "links" not in action("presentation.resume")["live"]
            action("presentation.stop")
            rev = c.call("knowledge.set", target={"kind":"faction","id":related["faction"]["id"]},
                         state="known", expectedRevision=rev)["revision"]
            parent_link = {"kind":"factionParent","childId":faction_id,"parentId":related["faction"]["id"]}
            rev = c.call("playerLink.set", link=parent_link, revealed=True, expectedRevision=rev)["revision"]
            rev = c.call("campaign.save", expectedRevision=rev)["revision"]
            action("presentation.play")
            faction_directory = stage({"kind":"directory","directoryKind":"factions"})
            assert faction_directory["entries"][0]["links"] == [{"kind":"parent","name":"Public Parent"}]
            assert faction_directory["entries"][1]["links"] == [{"kind":"child","name":"Wardens"}]
            assert faction_id not in json.dumps(faction_directory)
            assert related["faction"]["id"] not in json.dumps(faction_directory)
            malformed = copy.deepcopy(faction_directory)
            malformed["directoryKind"] = "characters"
            c.reject("presentation.live", malformed)
            for field in ("id", "role", "label"):
                malformed = copy.deepcopy(faction_directory)
                malformed["entries"][0]["links"][0][field] = "private"
                c.reject("presentation.live", malformed)
            action("presentation.stop")

            # Location directory link summaries use the same exact saved
            # per-edge authorization while carrying only public map titles.
            location_id = location["location"]["id"]
            rev = c.call("knowledge.set", target={"kind":"location","id":location_id},
                         state="known", expectedRevision=rev)["revision"]
            map_record = c.call("map.get", mapId=map_id)
            map_edit = copy.deepcopy(map_record["map"])
            map_edit["locationIds"] = [location_id]
            map_record = c.call("map.update", map=map_edit, expectedRevision=rev)
            rev = map_record["revision"]
            rev = c.call("map.visibility.setTitle", mapId=map_id, publicTitle="Public Atlas",
                         expectedRevision=rev)["revision"]
            map_link = {"kind":"mapOf","locationId":location_id,"mapId":map_id}
            pin_link = {"kind":"appearsOn","locationId":location_id,"mapId":map_id,"pinId":"PRIVATE_PIN"}
            rev = c.call("playerLink.set", link=map_link, revealed=True, expectedRevision=rev)["revision"]
            rev = c.call("playerLink.set", link=pin_link, revealed=True, expectedRevision=rev)["revision"]
            rev = c.call("campaign.save", expectedRevision=rev)["revision"]
            action("presentation.play")
            location_directory = stage({"kind":"directory","directoryKind":"locations"})
            location_entry = next(row for row in location_directory["entries"] if row["name"] == "Harbor")
            assert location_entry["links"] == [
                {"kind":"mapOf","name":"Public Atlas"},
                {"kind":"appearsOn","name":"Public Atlas"},
            ]
            for private in (location_id, map_id, "PRIVATE_PIN", "PRIVATE_PIN_LABEL", "Private location note"):
                assert private not in json.dumps(location_directory)
            malformed = copy.deepcopy(location_directory)
            malformed["directoryKind"] = "factions"
            c.reject("presentation.live", malformed)
            malformed = copy.deepcopy(location_directory)
            malformed["entries"][0]["links"][0]["kind"] = "parent"
            c.reject("presentation.live", malformed)
            action("presentation.stop")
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
            unavailable = c.call("session.references", sessionId=session_id)
            assert unavailable["references"][0]["name"] is None
            assert not unavailable["references"][0]["available"]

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
            closed = c.call("campaign.close", expectedRevision=restored["revision"], discardChanges=True)
            # Explicit compact lifecycle branches must retain acknowledgement
            # identity and revision, never become the only persistence source.
            compact_package = str(directory / "compact.campaign")
            created = c.call("campaign.new", name="Compact synthetic lifecycle",
                             expectedRevision=closed["revision"], responseView="overview")
            assert created == c.call("campaign.inspect", responseView="overview")
            assert created["view"] == "overview" and created["dirty"] and created["path"] is None
            saved_compact = c.call("campaign.save", path=compact_package,
                                   expectedRevision=created["revision"], responseView="overview")
            assert saved_compact == c.call("campaign.inspect", responseView="overview")
            assert not saved_compact["dirty"] and saved_compact["path"] == str(Path(compact_package).resolve())
            closed = c.call("campaign.close", expectedRevision=saved_compact["revision"])
            reopened = c.call("campaign.open", path=compact_package,
                              expectedRevision=closed["revision"], responseView="overview")
            assert reopened == c.call("campaign.inspect", responseView="overview")
            assert reopened["campaign"] == saved_compact["campaign"]
            closed = c.call("campaign.close", expectedRevision=reopened["revision"])
            recovered = c.call("recovery.restore", path=draft_path, expectedRevision=closed["revision"],
                               expectedIntegritySha256=draft["integritySha256"], responseView="overview")
            assert recovered == c.call("campaign.inspect", responseView="overview")
            assert recovered["campaign"]["npcs"][0]["notes"] == raw_notes and recovered["dirty"]
            c.call("campaign.close", expectedRevision=recovered["revision"], discardChanges=True)
            assert c.seen == EXPECTED, EXPECTED - c.seen
            print(f"Validated {c.validated} actual successful CLI results against all {len(c.seen)} advertised Draft 2020-12 schemas (local-only).")
        finally:
            c.close()


if __name__ == "__main__":
    main()
