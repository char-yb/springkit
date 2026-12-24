import hashlib
import io
import tarfile
import unittest

from update_formula import current, newest, source_url, stable_tag, update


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
        self.formula = f'  url "{source_url("v0.1.0")}"\n  sha256 "' + '0' * 64 + '"\n  license "MIT"\n'

    def test_only_canonical_release_urls_are_accepted(self):
        for text in ("other/springkit", "char-yb/fork"):
            with self.assertRaises(ValueError):
                current(self.formula.replace("char-yb/springkit", text))
        self.assertEqual(current(self.formula.replace("v0.1.0", "0.1.0")), (0, 1, 0))

    def test_latest_numeric_stable_tag(self):
        self.assertIsNone(newest(["v1.0.0-rc1", "nightly"]))
        self.assertEqual(newest(["v0.9.9", "0.10.0", "v1.0.0-beta"]), "0.10.0")

    def test_updates_only_release_fields(self):
        data = archive("0.10.0")
        result = update(self.formula, "v0.10.0", data)
        self.assertIn('/archive/refs/tags/v0.10.0.tar.gz"', result)
        self.assertNotIn('  version "', result)
        self.assertEqual(current(result), (0, 10, 0))
        self.assertIn(hashlib.sha256(data).hexdigest(), result)
        self.assertTrue(result.endswith('  license "MIT"\n'))
        self.assertEqual(update(result, "v0.10.0", data), result)

    def test_older_release_is_ignored(self):
        self.assertEqual(update(self.formula, "0.0.9", b""), self.formula)

    def test_invalid_tags_and_mismatches_fail(self):
        for tag in ("v0.2.0-rc1", "../main", "v0.2.0", "v01.2.3"):
            with self.subTest(tag=tag), self.assertRaises(ValueError):
                update(self.formula, tag, archive("0.3.0"))

    def test_stale_lock_file_blocks_update(self):
        with self.assertRaisesRegex(ValueError, "Cargo.lock"):
            update(self.formula, "v0.2.0", archive("0.2.0", locked="0.1.0"))

    def test_missing_or_duplicate_fields_fail(self):
        for formula in (self.formula.replace("sha256", "checksum"), self.formula * 2):
            with self.assertRaises(ValueError):
                update(formula, "0.2.0", archive("0.2.0"))

    def test_release_selection_ignores_drafts_and_prereleases(self):
        release = {"tag_name": "v0.1.2", "draft": False, "prerelease": False}
        self.assertEqual(stable_tag([release, release | {"tag_name": "v0.1.3", "draft": True},
                                     release | {"tag_name": "v0.2.0", "prerelease": True}]), "v0.1.2")
