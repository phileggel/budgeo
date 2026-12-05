#!/usr/bin/env python3
"""Publish the newest draft release, once the owner says yes (#67).

The owner runs it as `just publish-release`; the agent never does (CLAUDE.md: never publish a
release; `.claude/settings.json` denies the recipe). It finds the newest draft `v*` release,
refuses unless the release workflow's run on its tag ended green and the draft holds the
installer, its `.sig` and `latest.json` (what the updater reads, #49), shows the tag, the
draft's title and its notes (the changelog section release.py writes, #108), and asks; on a
yes, it publishes the draft as the latest release.

It answers only a person at a terminal: with no terminal (an agent's shell), it publishes
nothing.

Exit: 0 published, 1 refused or not confirmed, 2 GitHub could not be read.
"""

from __future__ import annotations

import json
import subprocess
import sys
from collections.abc import Callable

WORKFLOW = "release.yml"

Run = Callable[[list[str]], str]


def gh(args: list[str]) -> str:
    """The output of a `gh` call; a failure stops the script."""
    try:
        done = subprocess.run(["gh", *args], capture_output=True, text=True)
    except OSError as failure:
        raise RuntimeError(f"gh cannot be run: {failure}") from failure
    if done.returncode != 0:
        raise RuntimeError((done.stderr or done.stdout).strip())
    return done.stdout


def newest_draft(releases: list[dict]) -> str | None:
    """The tag of the newest draft release named `v*`, or None."""
    drafts = [r for r in releases if r.get("isDraft") and str(r.get("tagName", "")).startswith("v")]
    drafts.sort(key=lambda r: r.get("createdAt", ""), reverse=True)
    return drafts[0]["tagName"] if drafts else None


def refusals(tag: str, commit: str, assets: list[str], runs: list[dict]) -> list[str]:
    """Why the draft of `tag`, on `commit`, cannot be published; none when it can."""
    reasons = []
    installers = [a for a in assets if a.endswith(".exe")]
    if len(installers) != 1:
        reasons.append(f"the draft holds {len(installers)} installers, not one")
    elif f"{installers[0]}.sig" not in assets:
        reasons.append(f"the draft lacks {installers[0]}.sig")
    if "latest.json" not in assets:
        reasons.append("the draft lacks latest.json")
    # A run on the tag's commit: a tag moved since cannot borrow an older run's green.
    on_tag = [r for r in runs if r.get("headBranch") == tag and r.get("headSha") == commit]
    if not on_tag:
        reasons.append(f"no {WORKFLOW} run on {tag}")
    else:
        last = max(on_tag, key=lambda r: r.get("createdAt", ""))
        if last.get("status") != "completed" or last.get("conclusion") != "success":
            reasons.append(
                f"the last {WORKFLOW} run on {tag} is {last.get('status')}/{last.get('conclusion')}"
            )
    return reasons


def main(
    run: Run = gh,
    ask: Callable[[str], str] = input,
    say: Callable[[str], None] = print,
    terminal: Callable[[], bool] = sys.stdin.isatty,
) -> int:
    if not terminal():
        say("publish-release: the owner runs it at a terminal; nothing published.")
        return 1
    try:
        releases = json.loads(
            run(["release", "list", "--json", "tagName,isDraft,createdAt", "--limit", "30"])
        )
        tag = newest_draft(releases)
        if tag is None:
            say("publish-release: no draft release to publish.")
            return 1
        release = json.loads(run(["release", "view", tag, "--json", "name,body,assets"]))
        assets = [a["name"] for a in release.get("assets", [])]
        commit = run(["api", f"repos/{{owner}}/{{repo}}/commits/{tag}", "--jq", ".sha"]).strip()
        fields = "headBranch,headSha,status,conclusion,createdAt"
        runs = json.loads(
            run(["run", "list", "--workflow", WORKFLOW, "--json", fields, "--limit", "30"])
        )
    except (RuntimeError, json.JSONDecodeError, KeyError) as failure:
        say(f"publish-release: GitHub could not be read: {failure}")
        return 2
    reasons = refusals(tag, commit, assets, runs)
    if reasons:
        say(f"publish-release: {tag} is not published: " + "; ".join(reasons) + ".")
        return 1
    say(f"publish-release: {tag} is ready: " + ", ".join(sorted(assets)) + ".")
    say(f"\n{release.get('name') or tag}\n")
    say((release.get("body") or "(no notes)").strip() + "\n")
    try:
        answer = ask(f"Publish {tag} as the latest release? [y/N] ")
    except (EOFError, KeyboardInterrupt):
        answer = ""
    if answer.strip().lower() not in ("y", "yes"):
        say("publish-release: nothing published.")
        return 1
    try:
        run(["release", "edit", tag, "--draft=false", "--latest"])
    except RuntimeError as failure:
        say(f"publish-release: {tag} could not be published: {failure}")
        return 2
    say(f"publish-release: {tag} is published.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
