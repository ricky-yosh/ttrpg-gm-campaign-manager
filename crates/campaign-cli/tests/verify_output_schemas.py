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
    "presentation.heartbeat", "thread.origin.get",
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
        for name in ("campaign.inspect", "campaign.save", "recovery.restore",
                     "presentation.live", "presentation.status"):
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

            draft = c.call("recovery.checkpoint", path=draft_path, expectedRevision=rev)
            assert draft["source"] is None
            assert c.call("recovery.inspect", path=draft_path) == draft
            malformed = copy.deepcopy(draft)
            del malformed["source"]
            c.reject("recovery.checkpoint", malformed)
            rev = c.call("campaign.save", path=source, expectedRevision=rev)["revision"]
            c.call("asset.import", data=image["dataUrl"])
            c.call("campaign.saveCopy", path=copy_path, expectedRevision=rev)
            presenter = c.call("presentation.status")
            guard = {"campaignId": presenter["campaignId"],
                     "expectedPresentationRevision": presenter["presentationRevision"]}
            assert not c.call("presentation.heartbeat", **guard)["checkpointed"]
            c.call("presentation.play", **guard)
            presenter = c.call("presentation.status")
            guard["expectedPresentationRevision"] = presenter["presentationRevision"]
            c.call("presentation.heartbeat", **guard)
            c.call("presentation.stop", **guard)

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
