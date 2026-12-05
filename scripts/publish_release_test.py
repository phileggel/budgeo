"""Tests of publish_release.py (#67), with GitHub and the owner played by fakes."""

import json
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))

import publish_release  # noqa: E402

ASSETS = ["Budgeo_0.3.0_x64-setup.exe", "Budgeo_0.3.0_x64-setup.exe.sig", "latest.json"]
COMMIT = "a1b2c3"
GREEN = [
    {
        "headBranch": "v0.3.0",
        "headSha": COMMIT,
        "status": "completed",
        "conclusion": "success",
        "createdAt": "2",
    }
]


class Fake:
    """GitHub as `gh` answers it; the calls made are kept."""

    def __init__(self, assets=ASSETS, runs=GREEN):
        self.calls = []
        self.answers = {
            "list": [
                {"tagName": "v0.2.0", "isDraft": False, "createdAt": "1"},
                {"tagName": "v0.3.0", "isDraft": True, "createdAt": "2"},
            ],
            "view": {
                "name": "Budgeo 0.3.0",
                "body": "## Added\n\n- The owner keeps the list of payment methods.",
                "assets": [{"name": name} for name in assets],
            },
            "run": runs,
        }

    def __call__(self, args):
        self.calls.append(args)
        if args[:2] == ["release", "list"]:
            return json.dumps(self.answers["list"])
        if args[:2] == ["release", "view"]:
            return json.dumps(self.answers["view"])
        if args[:2] == ["run", "list"]:
            return json.dumps(self.answers["run"])
        if args[0] == "api":
            return COMMIT + "\n"
        return ""

    def published(self):
        return ["release", "edit", "v0.3.0", "--draft=false", "--latest"] in self.calls


def play(fake, answer="y", terminal=True):
    said = []
    code = publish_release.main(
        run=fake, ask=lambda _: answer, say=said.append, terminal=lambda: terminal
    )
    return code, said


class PublishRelease(unittest.TestCase):
    def test_publish_release_owner_says_yes_publishes_newest_draft(self):
        fake = Fake()
        code, _ = play(fake, "y")
        self.assertEqual(code, 0)
        self.assertTrue(fake.published())

    def test_publish_release_draft_ready_shows_title_and_notes_before_asking(self):
        fake = Fake()
        said = []
        asked_after = []
        publish_release.main(
            run=fake,
            ask=lambda _: asked_after.append(list(said)) or "",
            say=said.append,
            terminal=lambda: True,
        )
        shown = "\n".join(asked_after[0])
        self.assertIn("Budgeo 0.3.0", shown)
        self.assertIn("- The owner keeps the list of payment methods.", shown)

    def test_publish_release_owner_says_no_publishes_nothing(self):
        fake = Fake()
        code, said = play(fake, "")
        self.assertEqual(code, 1)
        self.assertFalse(fake.published())
        self.assertIn("nothing published", said[-1])

    def test_publish_release_run_not_green_refuses_without_asking(self):
        runs = [{**GREEN[0], "conclusion": "failure"}]
        fake = Fake(runs=runs)
        code, said = play(fake, "y")
        self.assertEqual(code, 1)
        self.assertFalse(fake.published())
        self.assertIn("completed/failure", said[-1])

    def test_publish_release_updater_assets_missing_refuses(self):
        fake = Fake(assets=["Budgeo_0.3.0_x64-setup.exe"])
        code, said = play(fake, "y")
        self.assertEqual(code, 1)
        self.assertFalse(fake.published())
        self.assertIn(".sig", said[-1])
        self.assertIn("latest.json", said[-1])

    def test_publish_release_no_terminal_publishes_nothing(self):
        fake = Fake()
        code, _ = play(fake, "y", terminal=False)
        self.assertEqual(code, 1)
        self.assertFalse(fake.published())

    def test_publish_release_run_on_another_commit_refuses(self):
        fake = Fake(runs=[{**GREEN[0], "headSha": "older"}])
        code, _ = play(fake, "y")
        self.assertEqual(code, 1)
        self.assertFalse(fake.published())

    def test_publish_release_no_run_on_tag_refuses(self):
        fake = Fake(runs=[{**GREEN[0], "headBranch": "v0.2.0"}])
        code, _ = play(fake, "y")
        self.assertEqual(code, 1)
        self.assertFalse(fake.published())


if __name__ == "__main__":
    unittest.main()
