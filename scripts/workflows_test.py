"""Tests on the GitHub workflows' text (#190), run with the scripts' tests of the harness."""

import json
import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
REVIEW = (ROOT / ".github" / "workflows" / "review.yml").read_text(encoding="utf-8")
DANEEL_PIN = re.compile(r"uses: phileggel/daneel/plugins/app/actions/(\w+)@([0-9a-f]{40})\s+#\s+(\S+)")


class DaneelPins(unittest.TestCase):
    def test_190_the_daneel_actions_share_one_release_the_plugins_one(self):
        """The CI reviewers, the checks and the agent's own plugins read the same rules."""
        pins = DANEEL_PIN.findall(REVIEW)
        self.assertEqual({action for action, _, _ in pins}, {"checks", "lanes", "review"})
        self.assertEqual(len({commit for _, commit, _ in pins}), 1, pins)
        settings = json.loads((ROOT / ".claude" / "settings.json").read_text(encoding="utf-8"))
        ref = settings["extraKnownMarketplaces"]["daneel"]["source"]["ref"]
        self.assertEqual({tag for _, _, tag in pins}, {ref})

    def test_190_the_pin_pattern_reads_one_or_two_spaces_before_the_tag(self):
        line = "uses: phileggel/daneel/plugins/app/actions/review@" + "a" * 40 + "{} # app--v1.0.0"
        for spaces in (" ", "  "):
            self.assertEqual(DANEEL_PIN.findall(line.format(spaces))[0][2], "app--v1.0.0")


if __name__ == "__main__":
    unittest.main()
