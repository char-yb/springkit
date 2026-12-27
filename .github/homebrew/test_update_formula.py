import hashlib
import io
import json
import tarfile
import unittest
from unittest.mock import Mock, patch

from update_formula import FORMULA, PLATFORMS, current, main, newest, render, stable_tag, update


def archive(version, locked=None):
    data = io.BytesIO()
    with tarfile.open(fileobj=data, mode="w:gz") as bundle:
        root = tarfile.TarInfo(f"springkit-{version}")
        root.type = tarfile.DIRTYPE
        bundle.addfile(root)
        for name, text in {
            "Cargo.toml": f'[package]\nname = "springkit"\nversion = "{version}"',
            "Cargo.lock": f'[[package]]\nname="springkit"\nversion="{locked or version}"',
        }.items():
            entry = tarfile.TarInfo(f"springkit-{version}/{name}")
            entry.size = len(text.encode())
            bundle.addfile(entry, io.BytesIO(text.encode()))
    return data.getvalue()


class FormulaTests(unittest.TestCase):
    def setUp(self):
        self.formula = render(FORMULA.read_text(), "v0.1.0", dict.fromkeys(PLATFORMS, "0" * 64))
        self.assets = [p.encode() for p in PLATFORMS]
        self.sums = "".join(
            f"{hashlib.sha256(p.encode()).hexdigest()}  springkit-{p}\n" for p in PLATFORMS
        ).encode()

    def test_only_canonical_release_urls_are_accepted(self):
        for text in ("other/springkit", "char-yb/fork"):
            with self.assertRaises(ValueError):
                current(self.formula.replace("char-yb/springkit", text))

    def test_latest_numeric_stable_tag(self):
        self.assertIsNone(newest(["v1.0.0-rc1", "nightly"]))
        self.assertEqual(newest(["v0.9.9", "0.10.0", "v1.0.0-beta"]), "0.10.0")

    def test_pins_the_correct_digest_for_each_platform(self):
        with patch("update_formula.download", side_effect=[archive("0.10.0"), *self.assets, self.sums]) as fetch:
            result = update(self.formula, "v0.10.0")
        self.assertEqual(current(result), (0, 10, 0))
        for index, platform in enumerate(PLATFORMS, start=1):
            self.assertTrue(fetch.call_args_list[index].args[0].endswith(f"/v0.10.0/springkit-{platform}"))
            digest = hashlib.sha256(platform.encode()).hexdigest()
            self.assertRegex(result, f'"{platform}" +=> "{digest}"')
        self.assertNotIn("cargo", result)

    def test_older_release_is_ignored(self):
        self.assertEqual(update(self.formula, "v0.0.9"), self.formula)

    def test_invalid_tags_and_mismatches_fail(self):
        for tag in ("v0.2.0-rc1", "../main", "v0.2.0", "v01.2.3"):
            with self.subTest(tag=tag), self.assertRaises(ValueError), patch(
                "update_formula.download", return_value=archive("0.3.0")
            ):
                update(self.formula, tag)

    def test_stale_lock_file_blocks_update(self):
        with patch("update_formula.download", return_value=archive("0.2.0", locked="0.1.0")):
            with self.assertRaisesRegex(ValueError, "Cargo.lock"):
                update(self.formula, "v0.2.0")

    def test_missing_or_duplicate_fields_fail(self):
        for formula in (self.formula.replace("linux-arm64", "other"), self.formula * 2):
            with self.assertRaises(ValueError):
                render(formula, "v0.2.0", dict.fromkeys(PLATFORMS, "a" * 64))

    def test_incomplete_or_modified_release_fails(self):
        for assets in ([b""], [*self.assets, b""], [b"changed", *self.assets[1:], self.sums]):
            with patch("update_formula.download", side_effect=[archive("0.2.0"), *assets]):
                with self.assertRaises(ValueError):
                    update(self.formula, "v0.2.0")

    def test_automatic_update_waits_for_success_and_complete_assets(self):
        release = {"tag_name": "v0.2.0", "draft": False, "prerelease": False, "assets": []}
        for runs in (b"[]", b'[{"databaseId": 1}]'):
            formula = Mock()
            formula.read_text.return_value = self.formula
            with patch("update_formula.FORMULA", formula), patch("sys.argv", ["update_formula.py"]), \
                    patch("sys.stdin", io.StringIO(json.dumps([[release]]))), \
                    patch("update_formula.subprocess.check_output", return_value=runs), \
                    patch("update_formula.update") as build:
                main()
                build.assert_not_called()
                formula.write_text.assert_not_called()

    def test_release_selection_ignores_drafts_and_prereleases(self):
        release = {"tag_name": "v0.1.2", "draft": False, "prerelease": False}
        self.assertEqual(stable_tag([release, release | {"tag_name": "v0.1.3", "draft": True},
                                     release | {"tag_name": "v0.2.0", "prerelease": True}]), "v0.1.2")
