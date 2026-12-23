"""Limit GitHub inputs to the supported profiles, targets and release tags."""
import json
import os
import subprocess

from distribution import SIGNING, require, version


def plan(event, ref, selected, platform, signing, product):
    tag = event == "push" and ref.startswith("refs/tags/")
    if tag:
        require(ref == f"refs/tags/v{product}", "Release tag must match VERSION exactly")
    if event != "workflow_dispatch":
        selected, platform = ("focused" if event == "pull_request" else "full"), "all"
    if not tag:
        signing = "ad-hoc"
    require(signing in SIGNING, "Unexpected MACOS_SIGNING mode")
    require(selected in {"focused", "full", "package"}, "Unknown verification profile")
    runners = {"macos": ["macos-15"], "linux": ["ubuntu-24.04"], "all": ["ubuntu-24.04", "macos-15"],
               "macos-26": ["macos-26"]}
    require(platform in runners, "Unknown platform")
    return dict(runners=runners[platform], full=selected == "full", package=selected != "focused",
                signing=signing, release=tag, prerelease=tag and "-" in product)


if __name__ == "__main__":
    values = plan(os.environ["GITHUB_EVENT_NAME"], os.environ["GITHUB_REF"],
                  os.environ["PROFILE"], os.environ["PLATFORM"],
                  os.getenv("MACOS_SIGNING") or "ad-hoc", version())
    if values["release"]:
        subprocess.run(["git", "merge-base", "--is-ancestor", os.environ["GITHUB_SHA"],
                        "origin/main"], check=True)
    with open(os.environ["GITHUB_OUTPUT"], "a") as out:
        for key, value in values.items():
            print(f"{key}={value if isinstance(value, str) else json.dumps(value)}", file=out)
