"""The validator's own tests: every rule, and the message it gives when broken.

A bad entry that gets through is a broken `crust pkg add` for everyone, so the
point of these is less "does a good entry pass" and more "does each bad one
fail, and say why".

    python crustpack.store/tools/test_build_index.py
"""

import pathlib
import sys
import tempfile
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))

import build_index  # noqa: E402
from build_index import Problem  # noqa: E402

GOOD = """
name: crust_charts
description: "Charts for Crust: line, bar and pie, drawn by the engine."
repository: https://github.com/someone/crust_charts
license: MIT
tags: [charts, dataviz]
versions:
  - version: 0.2.0
    tag: v0.2.0
  - version: 0.2.1
    tag: v0.2.1
"""


def entry(text: str, name: str = "crust_charts"):
    """Runs one entry through the validator, from a file as it really is."""
    with tempfile.TemporaryDirectory() as directory:
        path = pathlib.Path(directory) / f"{name}.yaml"
        path.write_text(text, encoding="utf-8")
        return build_index.check(path)


def refused(test, text: str, expect: str, name: str = "crust_charts"):
    with test.assertRaises(Problem) as caught:
        entry(text, name)
    test.assertIn(expect, str(caught.exception), f"the message was: {caught.exception}")


class Entries(unittest.TestCase):
    def test_a_good_entry_becomes_a_record(self):
        record = entry(GOOD)
        self.assertEqual(record["name"], "crust_charts")
        self.assertEqual(record["license"], "MIT")
        self.assertFalse(record["sdk"])

    def test_versions_come_back_newest_first_however_they_were_listed(self):
        record = entry(GOOD)
        self.assertEqual([v["version"] for v in record["versions"]], ["0.2.1", "0.2.0"])
        self.assertEqual(record["latest"], "0.2.1", "the newest is the one `crust pkg add` takes")

    def test_a_release_sorts_ahead_of_its_own_pre_releases(self):
        text = GOOD.replace("- version: 0.2.0\n    tag: v0.2.0", "- version: 1.0.0-rc.1\n    tag: v1.0.0-rc.1")
        text = text.replace("- version: 0.2.1\n    tag: v0.2.1", "- version: 1.0.0\n    tag: v1.0.0")
        self.assertEqual(entry(text)["latest"], "1.0.0")

    def test_the_readme_is_read_from_the_tag_of_the_newest_release(self):
        # The page and the version someone installs then never disagree.
        record = entry(GOOD)
        self.assertEqual(
            record["readme_url"],
            "https://raw.githubusercontent.com/someone/crust_charts/v0.2.1/README.md",
        )

    def test_a_readme_somewhere_else_in_the_repository(self):
        record = entry(GOOD + "readme: docs/README.md\n")
        self.assertTrue(record["readme_url"].endswith("/v0.2.1/docs/README.md"))

    def test_gitlab_and_codeberg_have_their_own_raw_urls(self):
        gitlab = entry(GOOD.replace("github.com", "gitlab.com"))
        self.assertIn("gitlab.com/someone/crust_charts/-/raw/v0.2.1/README.md", gitlab["readme_url"])
        codeberg = entry(GOOD.replace("github.com", "codeberg.org"))
        self.assertIn("codeberg.org/someone/crust_charts/raw/v0.2.1/README.md", codeberg["readme_url"])

    def test_a_trailing_dot_git_is_not_part_of_the_name(self):
        record = entry(GOOD.replace("crust_charts\n", "crust_charts.git\n", 1).replace("name: crust_charts.git", "name: crust_charts"))
        self.assertEqual(record["repository"], "https://github.com/someone/crust_charts")


class Refusals(unittest.TestCase):
    def test_the_file_has_to_be_named_after_the_package(self):
        refused(self, GOOD, "packages/crust_charts.yaml", name="charts")

    def test_a_name_that_is_not_a_package_name(self):
        refused(self, GOOD.replace("name: crust_charts", "name: Crust-Charts"), "not a package name")

    def test_the_frameworks_own_name_cannot_be_taken(self):
        refused(self, GOOD.replace("name: crust_charts", "name: crust"), "framework's own name", name="crust")

    def test_a_description_that_says_nothing(self):
        refused(self, GOOD.replace('"Charts for Crust: line, bar and pie, drawn by the engine."', '"charts"'), "between 10 and 200")

    def test_an_unknown_forge(self):
        refused(self, GOOD.replace("github.com", "example.com"), "unknown forge")

    def test_a_repository_that_is_not_one(self):
        refused(self, GOOD.replace("https://github.com/someone/crust_charts", "github.com/someone"), "should look like")

    def test_a_missing_licence(self):
        refused(self, GOOD.replace("license: MIT\n", ""), "missing `license`")

    def test_no_versions_at_all(self):
        refused(self, GOOD.split("versions:")[0] + "versions: []\n", "cannot be added")

    def test_a_version_that_is_not_one(self):
        refused(self, GOOD.replace("version: 0.2.1", "version: latest"), "not a version")

    def test_the_same_version_twice(self):
        refused(self, GOOD.replace("version: 0.2.0", "version: 0.2.1"), "listed twice")

    def test_a_release_with_no_tag_to_check_out(self):
        refused(self, GOOD.replace("    tag: v0.2.1\n", ""), "needs the `tag`")

    def test_a_key_nobody_reads(self):
        refused(self, GOOD + "downloads: 40000\n", "unknown key")

    def test_tags_that_are_not_words(self):
        refused(self, GOOD.replace("[charts, dataviz]", "[Charts]"), "lowercase words")

    def test_too_many_tags(self):
        refused(self, GOOD.replace("[charts, dataviz]", "[a, b, c, d, e, f, g, h, i]"), "keep it to 8")


class SdkPackages(unittest.TestCase):
    SDK = """
name: shadcn_ui
description: "shadcn/ui for Crust, drawn by the engine rather than a browser."
repository: https://github.com/MSatyam-Mishra/crust
license: MIT OR Apache-2.0
readme: packages/ui/shadcn/README.md
branch: master
sdk: true
versions:
  - version: 0.1.0
"""

    def test_a_package_that_ships_with_the_sdk_needs_no_tag(self):
        record = entry(self.SDK, name="shadcn_ui")
        self.assertTrue(record["sdk"])
        self.assertIsNone(record["versions"][0]["tag"])

    def test_and_reads_its_readme_from_the_branch_instead(self):
        record = entry(self.SDK, name="shadcn_ui")
        self.assertEqual(
            record["readme_url"],
            "https://raw.githubusercontent.com/MSatyam-Mishra/crust/master/packages/ui/shadcn/README.md",
        )

    def test_an_sdk_package_with_a_tag_is_a_mistake(self):
        refused(self, self.SDK.replace("  - version: 0.1.0", "  - version: 0.1.0\n    tag: v0.1.0"),
                "no tag to check out", name="shadcn_ui")


class TheIndexItself(unittest.TestCase):
    def test_the_committed_index_matches_the_entries(self):
        # The same check CI runs: the JSON the command downloads is the JSON
        # that packages/ says it should be.
        index, problems = build_index.build(online=False)
        self.assertEqual(problems, [], "every entry in packages/ should be valid")
        import json

        committed = json.loads(build_index.INDEX.read_text(encoding="utf-8"))
        self.assertTrue(
            build_index.same_but_for_the_clock(committed, index),
            "app/web/index.json is stale — run build_index.py and commit it",
        )

    def test_the_template_is_a_valid_entry(self):
        # A template that does not pass its own validator wastes everyone's
        # first pull request.
        record = entry((build_index.STORE / "TEMPLATE.yaml").read_text(encoding="utf-8"))
        self.assertEqual(record["name"], "crust_charts")
        self.assertEqual(record["latest"], "0.2.1")


if __name__ == "__main__":
    unittest.main(verbosity=2)
