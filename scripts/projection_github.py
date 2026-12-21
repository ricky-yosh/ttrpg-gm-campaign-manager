"""GitHub client and identity checks for the trusted Projections publisher."""

from copy import deepcopy
import json
import re
from urllib.error import HTTPError
from urllib.request import HTTPRedirectHandler, Request, build_opener

REPO = "ricky-yosh/ttrpg-gm-campaign-manager"
REPO_ID = 1386740701
PRODUCER = ".github/workflows/projections.yml"
MARKER = "<!-- campaign-gm-projections:v1 -->"
BOT = {"id": 41898282, "login": "github-actions[bot]", "type": "Bot"}
RUN_MARKER = re.compile(r"<!-- projections-run-number: ([0-9]{1,20}) -->")
ATTEMPT_MARKER = re.compile(r"<!-- projections-run-attempt: ([0-9]{1,20}) -->")
SHA = re.compile(r"[a-f0-9]{40}")


class Skip(ValueError):
    pass


class NotDraft(Skip):
    pass


def positive_id(value):
    if type(value) is not int or value <= 0:
        raise Skip("Invalid GitHub identifier.")
    return value


def eligible_run(run):
    if (
        run["repository"]["id"] != REPO_ID
        or run["head_repository"]["id"] != REPO_ID
        or run["path"] != PRODUCER
        or run["event"] != "pull_request"
        or not SHA.fullmatch(run["head_sha"])
    ):
        raise Skip("Ineligible Projections run.")

    associations = run["pull_requests"]
    if len(associations) != 1:
        raise Skip("Expected exactly one associated PR.")
    pr = associations[0]
    if (
        pr["head"]["repo"]["id"] != REPO_ID
        or pr["base"]["repo"]["id"] != REPO_ID
        or pr["head"]["ref"] != run["head_branch"]
        or pr["head"]["sha"] != run["head_sha"]
        or pr["base"]["ref"] != "main"
        or not SHA.fullmatch(pr["base"]["sha"])
    ):
        raise Skip("Run and PR association do not match.")
    for name in ("id", "workflow_id", "run_number", "run_attempt"):
        positive_id(run[name])
    positive_id(pr["id"])
    return positive_id(pr["number"]), pr


def same_pr_revision(live, associated):
    return (
        all(live[key] == associated[key] for key in ("number", "id"))
        and all(
            live[side]["repo"]["id"] == associated[side]["repo"]["id"]
            and all(live[side][key] == associated[side][key] for key in ("ref", "sha"))
            for side in ("head", "base")
        )
    )


def live_pr_matches(live, associated):
    return live["state"] == "open" and same_pr_revision(live, associated)


def check_producer(api, associated):
    # A PR cannot substitute a different check under the same workflow name.
    try:
        base, head = (
            api.json(f"/contents/{PRODUCER}?ref={associated[side]['sha']}")
            for side in ("base", "head")
        )
    except HTTPError as error:
        if error.code == 404:
            raise Skip("The producer workflow is missing from the PR head or base.") from error
        raise
    if (
        base["type"] != "file" or head["type"] != "file"
        or not SHA.fullmatch(base["sha"]) or base["sha"] != head["sha"]
    ):
        raise Skip("The PR changes the Projections producer.")


def comment_order(comment):
    """Old comments predate the attempt marker. Never rank those above a known attempt."""
    lines = comment["body"].splitlines() if comment else []
    run = RUN_MARKER.fullmatch(lines[1]) if len(lines) > 1 else None
    attempt = ATTEMPT_MARKER.fullmatch(lines[2]) if len(lines) > 2 else None
    return [int(run[1]) if run else 0, int(attempt[1]) if attempt else 0]


def own_comment(comments):
    matches = [
        comment for comment in comments
        if all((comment.get("user") or {}).get(key) == value for key, value in BOT.items())
        and (comment.get("body") or "").split("\n", 1)[0] == MARKER
    ]
    if len(matches) > 1:
        raise Skip("Multiple bot comments match the marker.")
    return matches[0] if matches else None


class Run:
    """Pin the event identity and re-read the run, draft and sticky order before writing."""

    def __init__(self, api, event, env):
        repo = event["repository"]
        self.api = api
        self.run = run = deepcopy(event["workflow_run"])
        self.number, self.pr = eligible_run(run)
        self.order = [run["run_number"], run["run_attempt"]]
        self.path = f"/issues/{self.number}/comments"
        self.head = run["head_sha"]
        self.base = self.pr["base"]["sha"]
        if not (env["GITHUB_REPOSITORY"] == repo["full_name"] == REPO
                and repo["id"] == REPO_ID and repo["default_branch"] == "main"
                and env["GITHUB_REF"] == "refs/heads/main" and env["GITHUB_SHA"] == self.base
                and env["GITHUB_EVENT_NAME"] == "workflow_run"
                and event["action"] == run["status"] and event["action"] in ("in_progress", "completed")):
            raise Skip("Unexpected publisher context.")
        workflow = api.json("/actions/workflows/projections.yml")
        if not (workflow["path"] == PRODUCER and workflow["state"] == "active"
                and positive_id(workflow["id"]) == run["workflow_id"]):
            raise Skip("Unexpected producer identity.")
        check_producer(api, self.pr)
        self.draft = self.current()[1]["draft"]

    def current(self):
        existing = own_comment(self.api.comments(self.path))
        if comment_order(existing) > self.order:
            raise Skip("A newer run already reported.")
        latest = self.api.json(f"/actions/runs/{self.run['id']}")
        _, linked = eligible_run(latest)
        if not (same_pr_revision(linked, self.pr) and all(
                latest[k] == self.run[k] for k in (
                    "workflow_id", "id", "run_number", "run_attempt", "status", "conclusion"))):
            raise Skip("The triggering run changed.")
        live = self.api.json(f"/pulls/{self.number}")
        if not live_pr_matches(live, self.pr):
            raise Skip("The PR changed or closed.")
        return existing, live

    def approved_draft(self):
        if (self.run["status"] != "completed" or self.run["conclusion"] != "success"
                or self.current()[1]["draft"] is not True):
            raise NotDraft("The reviewed draft is no longer eligible.")


class NoRedirect(HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        # Keep the Actions token scoped to api.github.com.
        return None


class GitHub:
    def __init__(self, token):
        self.token = token
        self.opener = build_opener(NoRedirect)

    def request(self, path, method="GET", payload=None):
        return self.opener.open(
            Request(
                f"https://api.github.com/repos/{REPO}{path}",
                data=json.dumps(payload).encode() if payload is not None else None,
                method=method,
                headers={
                    "Authorization": f"Bearer {self.token}",
                    "Accept": "application/vnd.github+json",
                    "Content-Type": "application/json",
                    "X-GitHub-Api-Version": ("2026-03-10" if path.startswith("/pulls/")
                                             and "/artifacts" in path else "2022-11-28"),
                },
            ),
            timeout=20,
        )

    def json(self, path, method="GET", payload=None):
        with self.request(path, method, payload) as response:
            return json.load(response)

    def comments(self, path):
        for page in range(1, 21):
            page_items = self.json(f"{path}?per_page=100&page={page}")
            yield from page_items
            if len(page_items) < 100:
                return
        raise Skip("Comment pagination limit reached.")
