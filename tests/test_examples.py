"""Check the profile combinations and commands published in both guides."""

import re
import unittest
from pathlib import Path

try:
    import tomllib
except ImportError:
    tomllib = None


ROOT = Path(__file__).resolve().parents[1]


def snippets(name):
    text = (ROOT / name).read_text(encoding="utf-8")
    return re.findall(r"^```(\w+)\n(.*?)^```", text, re.MULTILINE | re.DOTALL)


def services(file):
    text = (ROOT / "examples" / file).read_text(encoding="utf-8")
    return tomllib.loads(text)["service"]


class ExampleTests(unittest.TestCase):
    def test_guides_share_the_same_examples(self):
        english = snippets("README.md")
        self.assertTrue(english)
        self.assertEqual(english, snippets("README.pl.md"))

    @unittest.skipUnless(tomllib, "TOML comparison requires Python 3.11+")
    def test_cs2_documentation_matches_profile(self):
        examples = [
            tomllib.loads(code)
            for lang, code in snippets("README.md")
            if lang == "toml"
        ]
        self.assertIn({"service": services("cs2.toml")}, examples)

    @unittest.skipUnless(tomllib, "TOML comparison requires Python 3.11+")
    def test_game_budgets_are_consistent(self):
        games = services("games.toml")
        combined = services("all.toml")
        for file in (
            "fivem.toml",
            "cs2.toml",
            "minecraft-java.toml",
            "minecraft-bedrock.toml",
        ):
            for entry in services(file):
                if entry["port"] == 19133:
                    continue  # The second Bedrock port is opt-in in the combined profile.
                with self.subTest(file=file, port=entry["port"]):
                    self.assertIn(entry, games)
                    self.assertIn(entry, combined)
