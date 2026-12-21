"""Opt-in native PR HTML pilot. Only the existing comment jobs write comments."""

import json
import os
from pathlib import Path
import re
import sys
import zipfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
import projection_native as native
from projection_pages import bot

NAME = "campaign-gm.journey-contracts"
STAMP = re.compile(r"\n<!-- campaign-gm-html:v1 (\d+) (\d+) (\d+) ([a-f0-9]{64}) ([a-f0-9]{64}) -->\n\Z")
DIGEST = r"[a-f0-9]{64}"


def scope(env, event):
    repo = event["repository"]
    if not (env["GITHUB_REPOSITORY"] == repo["full_name"] == bot.REPO
            and repo["id"] == bot.REPO_ID and repo["default_branch"] == "main"
            and env["GITHUB_REF"] == "refs/heads/main"
            and env["GITHUB_EVENT_NAME"] == "workflow_run" and event["action"] == "completed"):
        raise bot.Skip("Not the trusted publisher.")
    run = event["workflow_run"]
    number, pr = bot.eligible_run(run)
    grant = env.get("GM_NATIVE_REVIEW", "")
    if not (re.fullmatch(rf"{number}:{DIGEST}(,{DIGEST}){{0,2}}", grant)
            and env["GITHUB_SHA"] == pr["base"]["sha"]):
        raise bot.Skip("Not an approved pilot target.")
    return grant.split(":")[1].split(",")


def fresh(api, run, pr):
    number = pr["number"]
    existing = bot.own_comment(api.comments(f"/issues/{number}/comments"))
    if bot.comment_order(existing) > [run["run_number"], run["run_attempt"]]:
        raise bot.Skip("A newer run already reported.")
    latest = api.json(f"/actions/runs/{run['id']}")
    _, linked = bot.eligible_run(latest)
    if not (bot.same_pr_revision(linked, pr) and all(
            latest[k] == run[k] for k in ("workflow_id", "id", "run_number", "run_attempt"))):
        raise bot.Skip("The producer run changed.")
    live = api.json(f"/pulls/{number}")
    if not (bot.live_pr_matches(live, pr) and live["draft"] is True):
        raise bot.Skip("The draft changed or closed.")


def validated(api, event, env):
    approved = scope(env, event)
    run, pr, artifact, document, counts = bot.validated_report(api, event)
    workflow = api.json("/actions/workflows/projections.yml")
    if not (workflow["path"] == bot.PRODUCER and workflow["state"] == "active"
            and bot.positive_id(workflow["id"]) == run["workflow_id"] == event["workflow_run"]["workflow_id"]
            and run["run_number"] == event["workflow_run"]["run_number"] and any(counts.values())):
        raise bot.Skip("No eligible change from the expected producer.")
    fresh(api, run, pr)
    merge = document["before"]["provenance"]["revision"]["commit"]
    saved = native.inputs(api, merge, run["head_sha"])
    native.verify(document, saved, producer=True)
    key = native.approval(pr["number"], pr["base"]["sha"], saved)
    if key not in approved:
        raise bot.Skip("This comparison has not been reviewed.")
    # Keep comparing against the immutable triggering attempt through the last write.
    return event["workflow_run"], pr, artifact["id"], key, saved


def prepare(api, event, env, path):
    run, pr, _, _, saved = validated(api, event, env)
    html = native.render(env["GM_NATIVE_BIN"], saved)
    fresh(api, run, pr)
    with path.open("xb") as out:
        out.write(html)
    return native.sha(html)


def owned(item):
    # GitHub's artifact creator shape includes login and id, not necessarily type.
    actor = item["creator"]
    if not (item["type"] == "embedded_html" and item["name"] == NAME
            and actor["login"] == bot.BOT["login"] and actor["id"] == bot.BOT["id"]
            and (item.get("updated_by_actor") or actor)["id"] == bot.BOT["id"]):
        raise bot.Skip("Name in use by a different author or artifact type.")
    return bot.positive_id(item["number"])


def lookup(api, route, selection="all"):
    """The default list hides versions associated with older heads."""
    found = None
    for page in range(1, 21):
        items = api.json(f"{route}?commit_oid={selection}&per_page=5&page={page}")
        native.require(isinstance(items, list) and len(items) <= 5)
        for item in items:
            if item["name"].casefold() == NAME:
                if found is not None:
                    raise bot.Skip("Ambiguous native artifact name.")
                owned(item)
                found = item
        if len(items) < 5:
            return found
    raise bot.Skip("Incomplete artifact listing.")


def publish(api, event, env, path):
    # The handoff ID and digest both come from this run’s successful read-only build.
    native.require(path.is_file() and not path.is_symlink() and path.stat().st_size <= native.LIMIT)
    html = path.read_bytes()
    native.require(native.sha(html) == env["GM_NATIVE_SHA"])
    run, pr, zip_id, key, saved = validated(api, event, env)
    native.inspect(html, saved)
    head, run_id = run["head_sha"], run["id"]
    order = (run["run_number"], run["run_attempt"])
    route = f"/pulls/{pr['number']}/artifacts"
    def confirmed(number, body):
        # A successful PUT alone is insufficient. GitHub can also return
        # unassociated versions in a current-head listing, so check the SHA.
        current = lookup(api, route, "current")
        native.require(current and current["number"] == number
                       and current["commit_oid"] == head and current["body"] == body)
        fresh(api, run, pr)
        return receipt(pr, run, zip_id, number)

    previous = lookup(api, route)
    # A previous PUT may have succeeded even if its comment or job output failed.
    if previous:
        prior = STAMP.search(previous["body"])
        if not prior or native.sha(previous["body"][:prior.start()].encode()) != prior[5]:
            raise bot.Skip("Unrecognized native report.")
        old = (int(prior[1]), int(prior[2]))
        if old > order or (old == order and (
                int(prior[3]) != run_id or prior[4] != key or previous["commit_oid"] != head)):
            raise bot.Skip("Superseded or conflicting native report.")
        if old == order:
            native.inspect(previous["body"][:prior.start()].encode(), saved)
            return confirmed(owned(previous), previous["body"])

    body = html.decode() + (
        f"\n<!-- campaign-gm-html:v1 {order[0]} {order[1]} {run_id} {key} {native.sha(html)} -->\n")
    native.require(len(body.encode()) <= native.LIMIT)
    fresh(api, run, pr)
    result = api.json(f"{route}/{NAME}", "PUT", dict(type="embedded_html", commit_oid=head, body=body))
    number = owned(result)
    native.require(not previous or number == previous["number"])
    return confirmed(number, body)


def receipt(pr, run, zip_id, number):
    # Never pass URLs, HTML, Markdown or labels from an API response to the sticky writer.
    return [pr["number"], run["head_sha"], run["id"], zip_id, run["run_number"], run["run_attempt"], number]


def main():
    env = os.environ
    command, = sys.argv[1:]
    event = json.loads(Path(env["GITHUB_EVENT_PATH"]).read_bytes())
    api = bot.GitHub(env["GH_TOKEN"])
    page = Path(env["RUNNER_TEMP"]) / "native-page" / "journey-contracts.html"
    if command == "prepare":
        page.parent.mkdir()
        result = "digest=" + prepare(api, event, env, page)
    elif command == "publish":
        result = "receipt=" + json.dumps(publish(api, event, env, page), separators=(",", ":"))
    else:
        raise ValueError("Unknown native publication stage.")
    with open(env["GITHUB_OUTPUT"], "a") as output:
        print(result, file=output)


if __name__ == "__main__":
    try:
        main()
    except bot.Skip:
        print("Native report skipped. No current, reviewed draft comparison to link.")
    except (OSError, ValueError, TypeError, KeyError, RecursionError, zipfile.BadZipFile):
        sys.exit("Native report unavailable. Keep the existing fallbacks.")
