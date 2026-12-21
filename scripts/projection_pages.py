"""Assemble the entire site from immutable, validated GitHub revision pointers."""
import base64
import hashlib
import importlib.util
import json
import os
import re
import sys
from datetime import datetime, timedelta
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import projection_view as view

spec = importlib.util.spec_from_file_location("publisher", HERE / "publish-projections.py")
bot = importlib.util.module_from_spec(spec)
spec.loader.exec_module(bot)
URL = "https://ricky-yosh.github.io/ttrpg-gm-campaign-manager/projections"
require = view.require


def digest(changes):
    return hashlib.sha256(json.dumps(changes, sort_keys=True).encode()).hexdigest()


def candidate(api, event, records):
    run, pr, artifact, document, counts = bot.validated_report(api, event)
    n = str(pr["number"])
    order = [bot.positive_id(run[k]) for k in ("run_number", "run_attempt")]
    if n in records and records[n]["order"] >= order:
        raise bot.Skip("Superseded or duplicate run")
    comment = bot.own_comment(api.comments(f"/issues/{n}/comments"))
    if bot.comment_order(comment) > order:
        raise bot.Skip("A newer Projections comment already exists")
    head = pr["head"]["sha"]
    merge = document["before"]["provenance"]["revision"]["commit"]  # checked by validated_report
    changes = view.verify(document, merge, view.snapshot(api, merge), view.snapshot(api, head))
    expires = datetime.fromisoformat(artifact["expires_at"].replace("Z", "+00:00"))
    require(expires.tzinfo is not None)
    record = dict(pr=pr["id"], order=order, run=run["id"], artifact=artifact["id"],
                  expires=int(expires.timestamp()),
                  head=head, base=merge, digest=digest(changes), counts=counts)
    return n, record


def validate(n, record):
    require(re.fullmatch("[1-9][0-9]{0,12}", n))
    fields = {"pr", "order", "run", "artifact", "head", "base", "digest", "counts"}
    require(fields <= record.keys() <= fields | {"expires", "comment_only"})
    if "comment_only" in record:
        require(record["comment_only"] is True)
    if "expires" in record:
        bot.positive_id(record["expires"])
    require(isinstance(record["order"], list) and len(record["order"]) == 2)
    for key in [record["pr"], record["run"], record["artifact"], *record["order"]]:
        bot.positive_id(key)
    require(bot.SHA.fullmatch(record["base"]) and bot.SHA.fullmatch(record["head"]))
    require(re.fullmatch("[a-f0-9]{64}", record["digest"]))
    require(set(record["counts"]) == set(bot.KINDS))
    require(all(type(v) is int and 0 <= v <= bot.MAX_CHANGES for v in record["counts"].values()))
    require(sum(record["counts"].values()) <= bot.MAX_CHANGES)


def expired(api, n, record, now):
    validate(n, record)
    if record.get("comment_only"):
        # The removal was already deployed. Reopening needs a new report.
        return True
    pr = api.json(f"/pulls/{n}")
    require(pr["number"] == int(n) and pr["id"] == record["pr"]
            and pr["base"]["repo"]["id"] == bot.REPO_ID)
    if pr["state"] == "open":
        return False
    require(pr["state"] == "closed")
    return now >= datetime.fromisoformat(pr["closed_at"].replace("Z", "+00:00")) + timedelta(days=30)


def assemble(api, records, now, site):
    """Start empty. Never publish a partial build if a retained source is missing."""
    site.mkdir()
    removed = []
    for n, record in records.items():
        if expired(api, n, record, now):
            removed.append(n)
            continue
        before = view.snapshot(api, record["base"])
        after = view.snapshot(api, record["head"])
        # Keep the live index's delta digest. Both full sides are rebuilt from pinned revisions.
        changes = view.delta(before, after)
        require(digest(changes) == record["digest"])
        require(record["counts"] == {k: sum(view.kind(v) == k for v in changes.values())
                                      for k in bot.KINDS})
        folder = site / "projections" / f"pr-{n}"
        folder.mkdir(parents=True)
        (folder / "index.html").write_bytes(view.render(record["base"], record["head"], before, after))
    # A valid empty deployment removes the final expired report.
    (site / "404.html").write_text("No retained journey report.", encoding="utf-8")
    return removed


def sync_comment(api, n, record, gone, now, *, relink=False):
    validate(n, record)
    path = f"/issues/{n}/comments"
    current = bot.own_comment(api.comments(path))
    if bot.comment_order(current) > record["order"]:
        return  # Keep a newer count-only comment. Continue syncing the other PRs.
    # Pre-pilot records lack an expiry time. Keep their time-limited link until removal.
    available = now.timestamp() < record["expires"] if "expires" in record else not gone
    native = bot.native_number(n, record["head"], record["run"], record["artifact"], record["order"])
    if native:
        try:
            live = ensure_current(api, n, record)
            if gone or live.get("draft") is not True or live["base"]["sha"] != os.environ["GITHUB_SHA"]:
                native = None
        except (OSError, ValueError, TypeError, KeyError):
            native = None  # A late push must not prevent normal Pages cleanup.
    if relink and not native:
        return
    body = bot.report_body(record["counts"], n, record["head"], record["run"], record["artifact"],
                           record["order"], current, native, pages=f"{URL}/pr-{n}/", gone=gone,
                           available=available)
    bot.write_comment(api, path, current, body, create=not gone)


def sync_comments(api, pending, now):
    """A failed thread must not prevent updates to other retained or expired PRs."""
    failed = []
    for n, record in pending["records"].items():
        try:
            sync_comment(api, n, record, n in pending["removed"], now)
        except (OSError, ValueError, TypeError, KeyError):
            failed.append(n)
    if failed:
        raise ValueError("Could not sync Projections comments for PRs " + ", ".join(failed))


# This dedicated branch holds pointers, never report text or executable files.
BRANCH = "projections-retention"
FILE = "/contents/retained.json"
PUBLISHER = ".github/workflows/projections-comment.yml"
DEPLOY_JOB = "Deploy retained reports"
COMMENT_JOB = "Sync retained links"
MAX_PLAN = 96000


def validate_state(data):
    """The contents writer accepts only a complete, single-PR transition or a sweep."""
    require(isinstance(data, dict) and set(data) == {"active", "pending"})
    active, pending = data["active"], data["pending"]
    require(isinstance(active, dict))
    for n, record in active.items():
        validate(n, record)
    if pending is None:
        return
    require(isinstance(pending, dict)
            and set(pending) == {"run", "attempt", "records", "removed", "changed"})
    bot.positive_id(pending["run"])
    bot.positive_id(pending["attempt"])
    records, removed, changed = (pending[k] for k in ("records", "removed", "changed"))
    require(isinstance(records, dict) and records)
    require(isinstance(removed, list) and all(isinstance(n, str) and n in records for n in removed))
    require(len(set(removed)) == len(removed))
    require(changed is None or (isinstance(changed, str) and changed in records and changed not in removed))
    require(records.keys() == active.keys() | ({changed} if changed is not None else set()))
    for n, record in records.items():
        validate(n, record)
        require(not record.get("comment_only") or n in removed)
        if n != changed:
            require(record == active[n])
        elif n in active:
            require(record["pr"] == active[n]["pr"] and record["order"] > active[n]["order"])


def read_state(api):
    item = api.json(f"{FILE}?ref={BRANCH}")
    require(item["type"] == "file" and bot.SHA.fullmatch(item["sha"]))
    data = json.loads(base64.b64decode(item["content"]))
    validate_state(data)
    return item["sha"], data


def deployed(api, state):
    """Commit a staged transition only when GitHub recorded its deployment success."""
    pending = state["pending"]
    if pending is None:
        return state["active"]
    run = bot.positive_id(pending["run"])
    attempt = bot.positive_id(pending["attempt"])
    path = f"/actions/runs/{run}/attempts/{attempt}"
    prior = api.json(path)
    require(prior["repository"]["id"] == bot.REPO_ID and prior["path"] == PUBLISHER
            and prior["id"] == run and prior["run_attempt"] == attempt
            and prior["head_branch"] == "main" and prior["event"] in ("workflow_run", "schedule")
            and prior["status"] == "completed")
    jobs = api.json(path + "/jobs?per_page=100")
    require(jobs["total_count"] == len(jobs["jobs"]))
    results = [j for j in jobs["jobs"] if j["name"] == DEPLOY_JOB]
    require(len(results) <= 1)
    if len(results) == 1 and results[0]["conclusion"] == "success":
        # Retain expiry work for retry if the comment job failed.
        if any(j["name"] == COMMENT_JOB and j["conclusion"] == "success" for j in jobs["jobs"]):
            return {n: r for n, r in pending["records"].items() if n not in pending["removed"]}
        return {n: dict(r, comment_only=True) if n in pending["removed"] else r
                for n, r in pending["records"].items()}
    # A successful run without the expected deployment job is ambiguous.
    require(prior["conclusion"] != "success")
    return state["active"]


def save_state(api, sha, active, pending):
    state = dict(active=active, pending=pending)
    validate_state(state)
    raw = json.dumps(state, sort_keys=True).encode()
    require(len(raw) <= 700000)
    api.json(FILE, "PUT", dict(branch=BRANCH, sha=sha,
                               message="Update retained Projections revision pointers",
                               content=base64.b64encode(raw).decode()))


def stage(api, event, now, site, run, attempt):
    sha, state = read_state(api)
    active = deployed(api, state)
    records = active.copy()
    replacement = None
    if "workflow_run" in event:
        replacement = candidate(api, event, active)
        n, record = replacement
        records[n] = record
    if not records:
        if state["pending"] is not None:
            save_state(api, sha, {}, None)
        return False
    removed = assemble(api, records, now, site)
    if replacement:
        ensure_current(api, n, record)
    pending = dict(run=run, attempt=attempt, records=records, removed=removed,
                   changed=n if replacement else None)
    save_state(api, sha, active, pending)
    return True


def ensure_current(api, n, record):
    current = api.json(f"/actions/runs/{record['run']}")
    number, pr = bot.eligible_run(current)
    require(str(number) == n and pr["id"] == record["pr"] and current["id"] == record["run"]
            and current["head_sha"] == record["head"]
            and [current["run_number"], current["run_attempt"]] == record["order"])
    live = api.json(f"/pulls/{n}")
    if not bot.live_pr_matches(live, pr):
        raise bot.Skip("PR advanced before deployment")
    return live


def relink_native(api, event, state, now):
    """A native retry can follow successful Pages delivery without a new deployment."""
    run = event["workflow_run"]
    number, pr = bot.eligible_run(run)
    n = str(number)
    record = deployed(api, state).get(n)
    if (record and not record.get("comment_only") and record["pr"] == pr["id"]
            and record["head"] == run["head_sha"] and record["run"] == run["id"]
            and record["order"] == [run["run_number"], run["run_attempt"]]):
        sync_comment(api, n, record, False, now, relink=True)


def confirm(api, run, attempt, now):
    _, state = read_state(api)
    p = state["pending"]
    require((p["run"], p["attempt"]) == (run, attempt))
    for n, record in p["records"].items():
        require(expired(api, n, record, now) == (n in p["removed"]))
    if p["changed"]:
        ensure_current(api, p["changed"], p["records"][p["changed"]])
    return p


def require_site(api):
    site = api.json("/pages")
    require(site["build_type"] == "workflow" and not site.get("cname")
            and site["html_url"].rstrip("/") == URL.removesuffix("/projections"))


class Planner(bot.GitHub):
    """Read-only job. Emit only the bounded revision index for a separate CAS write."""
    plan = ""

    def json(self, path, method="GET", payload=None):
        if method == "GET":
            return super().json(path)
        require(method == "PUT" and path == FILE and not self.plan)
        self.plan = base64.b64encode(json.dumps(payload).encode()).decode()
        require(len(self.plan) <= MAX_PLAN)


def store(api, plan, run, attempt):
    require(0 < len(plan) <= MAX_PLAN)
    payload = json.loads(base64.b64decode(plan, validate=True))
    require(set(payload) == {"branch", "sha", "message", "content"}
            and payload["branch"] == BRANCH and bot.SHA.fullmatch(payload["sha"]))
    data = json.loads(base64.b64decode(payload["content"], validate=True))
    require(isinstance(data, dict) and set(data) == {"active", "pending"})
    pending = data["pending"]
    if pending is not None:
        require(isinstance(pending, dict) and (pending.get("run"), pending.get("attempt")) == (run, attempt))
    else:
        require(not data["active"])
    save_state(api, payload["sha"], data["active"], pending)


def main():
    from datetime import timezone
    env = os.environ
    require(env["GITHUB_REF"] == "refs/heads/main" and env["GITHUB_REPOSITORY"] == bot.REPO
            and env["GM_PAGES"] == "pilot-v1" and env["GITHUB_EVENT_NAME"] in ("workflow_run", "schedule"))
    event = json.loads(Path(env["GITHUB_EVENT_PATH"]).read_bytes())
    require(event["repository"]["id"] == bot.REPO_ID and event["repository"]["default_branch"] == "main")
    require(("workflow_run" in event) == (env["GITHUB_EVENT_NAME"] == "workflow_run"))
    run, attempt = (bot.positive_id(int(env[k])) for k in ("GITHUB_RUN_ID", "GITHUB_RUN_ATTEMPT"))
    now = datetime.now(timezone.utc)
    command, = sys.argv[1:]
    api = bot.GitHub(env["GH_TOKEN"])
    if command == "plan":
        api = Planner(env["GH_TOKEN"])
        require_site(api)
        try:
            ready = stage(api, event, now, Path(env["RUNNER_TEMP"]) / "site", run, attempt)
        except bot.Skip:
            print("Ineligible or superseded comparison. Keeping the deployed site.")
            return
        with open(env["GITHUB_OUTPUT"], "a") as out:
            print(f"plan={api.plan}", file=out)
            print(f"ready={int(ready)}", file=out)
    elif command == "store":
        store(api, env["PLAN"], run, attempt)
    elif command == "guard":
        require_site(api)
        confirm(api, run, attempt, now)
    elif command == "comments":
        _, state = read_state(api)
        p = state["pending"]
        if p and (p["run"], p["attempt"]) == (run, attempt):
            require(env["GM_DEPLOY_RESULT"] == "success")
            sync_comments(api, p, now)
        elif env.get("GM_NATIVE_RECEIPT") and "workflow_run" in event:
            relink_native(api, event, state, now)
        else:
            raise ValueError("No matching deployment")
    else:
        raise ValueError("Unknown publication phase")


if __name__ == "__main__":
    main()
