"""Publish the journey comparison from a completed Projections workflow run."""

import argparse
import io
import json
import os
import re
import stat
import sys
import zipfile
from datetime import datetime
from pathlib import Path
from urllib.error import HTTPError, URLError
from urllib.parse import urlsplit
from urllib.request import HTTPRedirectHandler, Request, build_opener

REPO = "ricky-yosh/ttrpg-gm-campaign-manager"
REPO_ID = 1386740701
PRODUCER = ".github/workflows/projections.yml"
ARTIFACT = "campaign-gm-projections"
REPORT = "journey-contracts.json"
MARKER = "<!-- campaign-gm-projections:v1 -->"
BOT = {"id": 41898282, "login": "github-actions[bot]", "type": "Bot"}
KINDS = ("added", "modified", "removed")
RUN_MARKER = re.compile(r"<!-- projections-run-number: ([0-9]{1,20}) -->")
ATTEMPT_MARKER = re.compile(r"<!-- projections-run-attempt: ([0-9]{1,20}) -->")
SHA = re.compile(r"[a-f0-9]{40}")
CASE_ID = re.compile(r"J[0-9]{1,8}(?:-[A-Z]{1,16})?(?:\.[0-9]{1,8})?")
MAX_ARCHIVE = 8 * 1024 * 1024
MAX_REPORT = 512 * 1024
MAX_CHANGES = 1000


class Skip(ValueError):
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
        or run["status"] != "completed"
        or run["conclusion"] != "success"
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
    # A PR that changes the producer could substitute its own report.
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


def eligible_artifact(result, run):
    artifacts = result["artifacts"]
    if result["total_count"] != 1 or len(artifacts) != 1:
        raise Skip("Expected one current Projections artifact.")
    artifact = artifacts[0]
    artifact_run = artifact["workflow_run"]
    if (
        artifact_run["id"] != run["id"]
        or artifact_run["repository_id"] != REPO_ID
        or artifact_run["head_repository_id"] != REPO_ID
        or artifact_run["head_sha"] != run["head_sha"]
        or artifact_run["head_branch"] != run["head_branch"]
        or artifact["name"] != ARTIFACT
        or artifact["expired"] is not False
        or not 0 < artifact["size_in_bytes"] <= MAX_ARCHIVE
        or datetime.fromisoformat(artifact["created_at"])
        < datetime.fromisoformat(run["run_started_at"])
    ):
        raise Skip("Artifact is unavailable, oversized, or from an earlier attempt.")
    positive_id(artifact["id"])
    return artifact


def report_counts(document, head):
    comparison = document["comparison"]
    changes = comparison["changes"]
    before, after = document["before"], document["after"]
    if (
        document["format"] != "projections.comparison"
        or type(document["version"]) is not int
        or document["version"] != 0
        or type(comparison["protocolVersion"]) is not int
        or comparison["protocolVersion"] != 0
        or any(side["projection"]["id"] != "journey-contracts" for side in (before, after))
        or after["provenance"]["revision"]["commit"] != head
        or not isinstance(changes, list)
        or len(changes) > MAX_CHANGES
    ):
        raise Skip("Unexpected journey comparison schema or revision.")

    counts = dict.fromkeys(KINDS, 0)
    seen = set()
    for change in changes:
        case_id, kind = change["id"], change["status"]
        if not CASE_ID.fullmatch(case_id) or case_id in seen or kind not in counts:
            raise Skip("Unexpected journey change metadata.")
        seen.add(case_id)
        counts[kind] += 1
    return counts


def bounded_read(source, limit):
    data = source.read(limit + 1)
    if len(data) > limit:
        raise Skip("Report exceeds the size limit.")
    return data


def read_archive(data):
    with zipfile.ZipFile(io.BytesIO(data)) as archive:
        entries = archive.infolist()
        if sorted(entry.filename for entry in entries) != ["journey-contracts.html", REPORT]:
            raise Skip("Unexpected Projections archive layout.")
        member = archive.getinfo(REPORT)
        if member.file_size > MAX_REPORT or stat.S_ISLNK(member.external_attr >> 16):
            raise Skip("Invalid report archive member.")
        with archive.open(member) as report:
            return json.loads(bounded_read(report, MAX_REPORT))


def comment_order(comment):
    """Old comments predate the attempt marker. Never rank those above a known attempt."""
    lines = comment["body"].splitlines() if comment else []
    run = RUN_MARKER.fullmatch(lines[1]) if len(lines) > 1 else None
    attempt = ATTEMPT_MARKER.fullmatch(lines[2]) if len(lines) > 2 else None
    return [int(run[1]) if run else 0, int(attempt[1]) if attempt else 0]


def comment_body(counts, run_id, artifact_id, run_number=None, attempt=None):
    result = "No journey contract changes."
    if any(counts.values()):
        result = " · ".join(f"{kind.capitalize()} **{counts[kind]}**" for kind in KINDS)
    run_url = f"https://github.com/{REPO}/actions/runs/{run_id}"
    metadata = f"<!-- projections-run-number: {run_number} -->\n" if run_number else ""
    if run_number and attempt:
        metadata += f"<!-- projections-run-attempt: {attempt} -->\n"
    artifact = (f"[HTML and JSON artifact]({run_url}/artifacts/{artifact_id}) (up to 14 days)"
                if artifact_id else "HTML and JSON artifact expired.")
    return (
        f"{MARKER}\n{metadata}**Campaign GM journey contracts**\n\n"
        "Counts cover changed IDs in `journeys.md` (J3 counts once), including steps and linked "
        "matrix requirements, decisions and execution status. Separate checks such as diagnostics "
        f"are outside this report.\n\n{result}\n\n[Actions run]({run_url}) · {artifact}"
    )


def native_number(n, head, run, archive, order):
    """A handoff is valid only for this precise producer ZIP and revision."""
    identity = [int(n), head, run, archive, *order]
    try:
        result = json.loads(os.environ.get("GM_NATIVE_RECEIPT") or "[]")
        if (isinstance(result, list) and result[:-1] == identity
                and type(result[-1]) is int and result[-1] > 0):
            return result[-1]
    except (ValueError, RecursionError):
        pass


def report_body(counts, n, head, run, archive, order, existing, number, *, pages=None, gone=False, available=True):
    """One verified primary link. Never use submitted URLs or copy arbitrary comment text."""
    body = comment_body(counts, run, archive if available else None, *order)
    identity = [int(n), head, run, archive, *order]
    prefix = "<!-- campaign-gm-native:v1 " + " ".join(map(str, identity)) + " "
    # A scheduled Pages sweep has no new native job. Retain the bot's verified
    # number only for this exact PR, head, producer run, ZIP and attempt.
    if not number and existing:
        match = re.fullmatch(re.escape(prefix) + r"([1-9][0-9]{0,19}) -->",
                             existing["body"].splitlines()[-1])
        if match:
            number = int(match[1])
    if number:
        pr_url = f"https://github.com/{REPO}/pull/{n}"
        links = (f"[Open interactive report]({pr_url}/artifacts/{number}) in **Artifacts**"
                 f" · [Files changed]({pr_url}/files) for the source diff")
        if pages:
            links += " · Pages report expired." if gone else f" · [Pages fallback]({pages})"
        summary, downloads = body.rsplit("\n\n", 1)
        downloads = downloads.replace("[HTML and JSON artifact]", "[Download Actions ZIP]")
        return (f"{summary}\n\n{links} · Report for `{head[:12]}`"
                f"\n\n{downloads}\n{prefix}{number} -->")
    if pages:
        link = "Interactive report expired." if gone else f"[Open interactive report]({pages})"
        return f"{body}\n\n{link} · Report for `{head[:12]}`"
    return body


def write_comment(api, path, existing, body, *, create=True):
    if existing:
        if existing["body"] == body:
            return "unchanged"
        comment_id = positive_id(existing["id"])
        api.json(f"/issues/comments/{comment_id}", "PATCH", {"body": body})
        return "updated"
    if create:
        api.json(path, "POST", {"body": body})
        return "created"


def own_comment(comments):
    matches = [
        comment for comment in comments
        if all((comment.get("user") or {}).get(key) == value for key, value in BOT.items())
        and (comment.get("body") or "").split("\n", 1)[0] == MARKER
    ]
    if len(matches) > 1:
        raise Skip("Multiple bot comments match the marker.")
    return matches[0] if matches else None


def validated_report(api, event):
    if event["repository"]["id"] != REPO_ID or event["action"] != "completed":
        raise Skip("Unexpected workflow event.")
    trigger = event["workflow_run"]
    run_id = positive_id(trigger["id"])
    number, associated = eligible_run(trigger)

    run_path = f"/actions/runs/{run_id}"
    run = api.json(run_path)
    current_number, current_association = eligible_run(run)
    if (
        current_number != number
        or not same_pr_revision(current_association, associated)
        or run["id"] != run_id
        or run["run_attempt"] != trigger["run_attempt"]
    ):
        raise Skip("The triggering run has changed.")

    pr_path = f"/pulls/{number}"
    if not live_pr_matches(api.json(pr_path), associated):
        raise Skip("PR head or base is stale, or the PR is closed.")

    check_producer(api, associated)
    positive_id(run["run_number"])
    positive_id(run["run_attempt"])
    artifacts = api.json(f"{run_path}/artifacts?name={ARTIFACT}&per_page=2")
    artifact = eligible_artifact(artifacts, run)
    document = read_archive(api.archive(artifact["id"]))
    counts = report_counts(document, run["head_sha"])
    base, head = associated["base"]["sha"], run["head_sha"]
    merge = api.json(f"/compare/{base}...{head}?per_page=1")["merge_base_commit"]["sha"]
    if not SHA.fullmatch(merge) or document["before"]["provenance"]["revision"]["commit"] != merge:
        raise Skip("Report has the wrong merge base.")
    return run, associated, artifact, document, counts


def publish(api, event):
    run, associated, artifact, _, counts = validated_report(api, event)
    number, run_id, run_number = associated["number"], run["id"], run["run_number"]
    pr_path, run_path = f"/pulls/{number}", f"/actions/runs/{run_id}"

    comments_path = f"/issues/{number}/comments"
    existing = own_comment(api.comments(comments_path))
    order = [run_number, run["run_attempt"]]
    if comment_order(existing) > order:
        raise Skip("A newer Projections run already published.")
    native = native_number(number, run["head_sha"], run_id, artifact["id"], order)

    # Recheck after download and listing, immediately before the write.
    current_run = api.json(run_path)
    _, pr = eligible_run(current_run)
    live = api.json(pr_path)
    if (not same_pr_revision(pr, associated) or current_run["id"] != run_id
            or [current_run["run_number"], current_run["run_attempt"]] != order
            or not live_pr_matches(live, associated)):
        raise Skip("The run or PR advanced before publication.")
    body = report_body(counts, number, run["head_sha"], run_id, artifact["id"], order, existing,
                       native if live.get("draft") is True else None)
    return write_comment(api, comments_path, existing, body)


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

    def archive(self, artifact_id):
        try:
            with self.request(f"/actions/artifacts/{artifact_id}/zip"):
                raise Skip("Expected an artifact download redirect.")
        except HTTPError as response:
            with response:
                if response.code != 302:
                    raise
                target = response.headers.get("Location", "")
        url = urlsplit(target)
        if url.scheme != "https" or not url.hostname or url.username or url.password:
            raise Skip("Invalid artifact download URL.")
        with self.opener.open(Request(target), timeout=20) as download:
            return bounded_read(download, MAX_ARCHIVE)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--publish", action="store_true", help="consume the workflow event and write to GitHub")
    parser.add_argument("--preview", type=Path, help="render a local comparison JSON without network access")
    parser.add_argument("--head")
    parser.add_argument("--run-id", type=int)
    parser.add_argument("--run-number", type=int, help="include the hidden run ordering marker in a preview")
    parser.add_argument("--artifact-id", type=int)
    args = parser.parse_args()
    try:
        if args.preview and not args.publish:
            with args.preview.open("rb") as report:
                counts = report_counts(json.loads(bounded_read(report, MAX_REPORT)), args.head)
            print(comment_body(
                counts, positive_id(args.run_id), positive_id(args.artifact_id),
                positive_id(args.run_number) if args.run_number is not None else None,
            ))
        elif args.publish and not args.preview:
            with open(os.environ["GITHUB_EVENT_PATH"], encoding="utf-8") as source:
                event = json.load(source)
            print(f"Projections comment {publish(GitHub(os.environ['GH_TOKEN']), event)}.")
        else:
            parser.error("Specify either --publish or --preview.")
    except Skip as error:
        print(f"Skipped: {error}")
        return 0 if args.publish else 1
    except (KeyError, TypeError, ValueError, RecursionError, zipfile.BadZipFile):
        print("Invalid or incomplete Projections data.", file=sys.stderr)
        return 1
    except (URLError, OSError):
        print("Could not read Projections data or complete the GitHub request.", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
