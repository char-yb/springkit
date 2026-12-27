import hashlib
import json
import tempfile
import unittest
from pathlib import Path

from stage_pages import stage


class PagesTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.site = Path(temp.name) / "site"
        self.index = self.site / "index.html"
        self.files = Path(temp.name) / "assets"
        self.files.mkdir()
        self.tag = "v0.1.6"
        self.site.mkdir()
        self.index.write_text("previous installer")
        script = Path(__file__).with_name("install.sh.in").read_text().replace("@TAG@", self.tag)
        checksums = []
        for platform in ("macos-arm64", "macos-x86_64", "linux-arm64", "linux-x86_64"):
            name = f"springkit-{platform}"
            data = name.encode()
            (self.files / name).write_bytes(data)
            digest = hashlib.sha256(data).hexdigest()
            checksums.append(f"{digest}  {name}\n")
            script = script.replace(f"@SHA_{platform.upper().replace('-', '_')}@", digest)
        (self.files / "SHA256SUMS").write_text("".join(checksums))
        (self.files / "install.sh").write_text(script)

    def test_complete_release_replaces_previous_installer(self):
        stage(self.tag, self.files, self.site)
        self.assertEqual(self.index.read_bytes(), (self.files / "install.sh").read_bytes())
        self.assertNotIn("releases/latest", self.index.read_text())
        manifest = json.loads((self.site / "update.json").read_text())
        self.assertEqual(manifest["version"], self.tag[1:])
        self.assertEqual(len(manifest["sha256"]), 4)
        for platform, digest in manifest["sha256"].items():
            self.assertEqual(digest, hashlib.sha256(f"springkit-{platform}".encode()).hexdigest())

    def test_each_missing_or_corrupt_asset_preserves_previous_installer(self):
        for file in self.files.iterdir():
            original = file.read_bytes()
            with self.subTest(file=file.name):
                file.unlink()
                with self.assertRaises(FileNotFoundError):
                    stage(self.tag, self.files, self.site)
                file.write_bytes(b"bad")
                with self.assertRaises(ValueError):
                    stage(self.tag, self.files, self.site)
                self.assertEqual(self.index.read_text(), "previous installer")
                self.assertFalse((self.site / "update.json").exists())
            file.write_bytes(original)

    def test_wrong_tag_and_prerelease_never_replace_installer(self):
        for tag in ("v0.1.7", "v0.1.6-rc.1"):
            with self.assertRaises(ValueError):
                stage(tag, self.files, self.site)
            self.assertEqual(self.index.read_text(), "previous installer")
