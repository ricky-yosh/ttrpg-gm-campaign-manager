"""The trusted default-branch workflow's only native report and sticky comment writer."""

from http.client import HTTPException
import json
import os
from pathlib import Path
import re
import subprocess
import sys
from zlib import error as ZlibError

sys.path.insert(0, str(Path(__file__).resolve().parent))
import projection_github as bot
import projection_native as native

NAME = "campaign-gm.journey-contracts"
STAMP = re.compile(r"\n<!-- campaign-gm-html:v1 (\d+) (\d+) (\d+) ([a-f0-9]{64}) ([a-f0-9]{64}) -->\n\Z")
DIGEST = r"[a-f0-9]{64}"


STATUS = {
    "checking": "Checking this revision. No report is linked yet.",
    "check_failed": "The comparison did not finish successfully. No report was published for this run.",
    "empty": "No journey contract changes. No report was published.",
    "off": "No interactive report linked. Native delivery is off for this PR.",
    "draft": "No interactive report linked. Only a reviewed draft is eligible.",
    "waiting": "No interactive report linked. This revision needs disclosure approval.",
    "pending": "Preparing the interactive report. Waiting for GitHub confirmation.",
    "failed": "Interactive report unavailable. Publication or verification failed.",
}
ERRORS = (OSError, ValueError, TypeError, KeyError, RecursionError, EOFError, HTTPException,
          ZlibError, subprocess.SubprocessError)


def comment(ctx, status, counts=None, number=None):
    existing, live = ctx.current()
    if status in ("pending", "published") and live["draft"] is not True:
        raise bot.NotDraft("The draft was promoted.")
    base_url = f"https://github.com/{bot.REPO}"
    pr_url = f"{base_url}/pull/{ctx.number}"
    if status == "published":
        message = f"[Open interactive report]({pr_url}/artifacts/{bot.positive_id(number)}) in **Artifacts**"
    else:
        message = STATUS[status]
    summary = ""
    if counts is not None:
        summary = ("Counts cover changed IDs in `journeys.md` (J3 counts once), including steps and "
                   "linked matrix requirements, decisions and execution status. Separate checks "
                   "such as diagnostics are excluded.\n\n"
                   + " · ".join(f"{k.capitalize()} **{n}**" for k, n in counts.items()) + "\n\n")
    body = (f"{bot.MARKER}\n<!-- projections-run-number: {ctx.order[0]} -->\n"
            f"<!-- projections-run-attempt: {ctx.order[1]} -->\n"
            f"**Campaign GM journey contracts** · `{ctx.head[:12]}`\n\n"
            f"{summary}{message}\n\n[Files changed]({pr_url}/files) for the source diff"
            f" · [Comparison check]({base_url}/actions/runs/{ctx.run['id']})")
    if existing:
        if existing["body"] != body:
            ctx.api.json(f"/issues/comments/{bot.positive_id(existing['id'])}", "PATCH", {"body": body})
    else:
        ctx.api.json(ctx.path, "POST", {"body": body})
    return status


def owned(item):
    # GitHub's artifact creator shape includes login and id, not necessarily type.
    actor = item["creator"]
    if not (item["type"] == "embedded_html" and item["name"] == NAME
            and actor["login"] == bot.BOT["login"] and actor["id"] == bot.BOT["id"]
            and (item.get("updated_by_actor") or actor)["id"] == bot.BOT["id"]):
        raise ValueError("Name in use by a different author or artifact type.")
    native.require(type(item["number"]) is int and item["number"] > 0)
    return item["number"]


def lookup(api, route, selection="all"):
    """The default list hides versions associated with older heads."""
    found = None
    for page in range(1, 21):
        items = api.json(f"{route}?commit_oid={selection}&per_page=5&page={page}")
        native.require(isinstance(items, list) and len(items) <= 5)
        for item in items:
            native.require(isinstance(item, dict) and isinstance(item.get("name"), str))
            if item["name"].casefold() == NAME:
                if found is not None:
                    raise ValueError("Ambiguous native artifact name.")
                owned(item)
                found = item
        if len(items) < 5:
            return found
    raise ValueError("Incomplete artifact listing.")


def reviewed(ctx, grant, key):
    return (re.fullmatch(rf"{ctx.number}:{DIGEST}(,{DIGEST}){{0,2}}", grant)
            and key in grant.split(":")[1].split(","))


def deliver(ctx, saved, counts, key, render):
    # Nothing crosses workflow runs except GitHub's authenticated event metadata.
    route = f"/pulls/{ctx.number}/artifacts"
    run_id = ctx.run["id"]
    previous = lookup(ctx.api, route)
    body = None
    if previous:
        prior = STAMP.search(previous["body"])
        native.require(prior and native.sha(previous["body"][:prior.start()].encode()) == prior[5])
        old = [int(prior[1]), int(prior[2])]
        if old > ctx.order:
            raise bot.Skip("Superseded native report.")
        if old == ctx.order:
            # A prior PUT may have succeeded even though the comment failed.
            native.require(int(prior[3]) == run_id and prior[4] == key and previous["commit_oid"] == ctx.head)
            native.inspect(previous["body"][:prior.start()].encode(), saved)
            number, body = owned(previous), previous["body"]

    if body is None:
        comment(ctx, "pending", counts)
        html = render(saved)
        native.inspect(html, saved)
        body = html.decode() + (
            f"\n<!-- campaign-gm-html:v1 {ctx.order[0]} {ctx.order[1]} {run_id} {key} {native.sha(html)} -->\n")
        native.require(len(body.encode()) <= native.LIMIT)
        # Rendering can take minutes. Do not overwrite a changed number, owner or version.
        if lookup(ctx.api, route) != previous:
            raise bot.Skip("The native artifact changed while rendering.")
        ctx.approved_draft()
        result = ctx.api.json(f"{route}/{NAME}", "PUT",
                              dict(type="embedded_html", commit_oid=ctx.head, body=body))
        number = owned(result)
        native.require(not previous or number == previous["number"])

    # The current listing can include unassociated versions. Check the SHA explicitly.
    current = lookup(ctx.api, route, "current")
    native.require(current and current["number"] == number
                   and current["commit_oid"] == ctx.head and current["body"] == body)
    return number


def publish(api, event, env, render=native.render_approved):
    ctx = bot.Run(api, event, env)
    if ctx.run["status"] == "in_progress":
        return comment(ctx, "checking")
    if ctx.run["conclusion"] != "success":
        return comment(ctx, "check_failed")
    counts = number = None
    try:
        merge = api.json(f"/compare/{ctx.base}...{ctx.head}?per_page=1")["merge_base_commit"]["sha"]
        saved = native.inputs(api, merge, ctx.head)
        counts = native.counts(native.view.delta(*native.cases(saved)))
        grant = env.get("GM_NATIVE_REVIEW", "")
        if not any(counts.values()):
            status = "empty"
        elif not grant.startswith(f"{ctx.number}:"):
            status = "off"
        elif ctx.draft is not True:
            status = "draft"
        else:
            key = native.approval(ctx.number, ctx.base, saved)
            if reviewed(ctx, grant, key):
                ctx.approved_draft()
                number = deliver(ctx, saved, counts, key, render)
                status = "published"
            else:
                status = "waiting"
    except bot.NotDraft:
        status = "draft"
    except bot.Skip:
        raise  # Do not mutate a stale, foreign, closed or superseded PR.
    except ERRORS:
        comment(ctx, "failed", counts)
        raise
    # A lost final response is not an upload failure. Re-run to reconcile it.
    try:
        return comment(ctx, status, counts, number)
    except bot.NotDraft:
        return comment(ctx, "draft", counts)


def main():
    env = os.environ
    event = json.loads(Path(env["GITHUB_EVENT_PATH"]).read_bytes())
    status = publish(bot.GitHub(env["GH_TOKEN"]), event, env)
    print(f"Projections status: {status}")


if __name__ == "__main__":
    try:
        main()
    except bot.Skip:
        print("Skipped an ineligible or superseded run.")
    except ERRORS:
        sys.exit("Could not verify or publish the journey comparison.")
