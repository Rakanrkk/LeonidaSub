"""Usage: python -m unittest discover -s scripts -p test_third_party_licenses.py"""

import os
import subprocess
import tempfile
import unittest
from functools import partial
from pathlib import Path
from unittest.mock import patch

import third_party_licenses as notices


class LicenseTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.package = {
            "name": "example",
            "version": "1.0.0",
            "source": notices.REGISTRY,
            "manifest_path": str(self.root / "Cargo.toml"),
            "license": "MIT OR Apache-2.0",
        }
        self.mit = "Copyright Example\nPermission is hereby granted\nWarranty"
        (self.root / "LICENSE-MIT").write_text(self.mit, encoding="utf-8")

    def test_deduplicates_text_without_losing_credits(self):
        notice = "Credit for the bundled component."
        (self.root / "NOTICE.md").write_text(notice, encoding="utf-8")
        packages = [self.package, dict(self.package, name="alpha")]
        result = notices._render(packages)
        self.assertEqual(result, notices._render(packages[::-1]))
        text = result.decode("utf-8")
        self.assertEqual(text.count(self.mit), 1)
        self.assertEqual(text.count(notice), 1)
        self.assertEqual(text.count("[1] LICENSE-MIT"), 2)
        self.assertEqual(text.count("[2] NOTICE.md"), 2)
        self.assertNotIn(str(self.root), text)
        for name in ("alpha", "example"):
            self.assertIn(f"https://crates.io/crates/{name}/1.0.0", text)

    def test_dual_license_requires_both_texts(self):
        package = dict(self.package, license="(MIT OR Apache-2.0) AND Unicode-3.0")
        with self.assertRaisesRegex(ValueError, "LICENSE-UNICODE"):
            notices._render([package])
        unicode_notice = self.root / "LICENSE-UNICODE"
        unicode_notice.write_text(self.mit, encoding="utf-8")
        with self.assertRaisesRegex(ValueError, "Invalid license text"):
            notices._render([package])
        unicode_notice.write_text(
            "Unicode License V3\nCopyright and Permission Notice", encoding="utf-8"
        )
        text = notices._render([package]).decode("utf-8")
        self.assertIn("MIT AND Unicode-3.0", text)
        self.assertIn("LICENSE-UNICODE", text)
        self.assertIn("LICENSE-MIT", text)

    def test_rejects_non_registry_packages_and_absolute_paths(self):
        for options in (
            {"source": None},
            {"license": "Unreviewed"},
            {"name": "../private"},
        ):
            with self.assertRaises(ValueError):
                notices._render([dict(self.package, **options)])
        for path in ("C:/Users/test", "/home/test", "file:///tmp/file"):
            (self.root / "NOTICE").write_text(path, encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "Private path"):
                notices._render([self.package])

    def test_embedded_licenses_follow_the_locked_shipped_binaries(self):
        colored = partial(
            subprocess.check_output, env={**os.environ, "CARGO_TERM_COLOR": "always"}
        )
        with patch.object(subprocess, "check_output", colored):
            packages = notices._dependencies()
        text = notices._render(packages).decode("utf-8")
        self.assertEqual(text.count("https://crates.io/crates/"), len(packages))
        for pkg in packages:
            name = pkg["name"]
            self.assertIn(f"https://crates.io/crates/{name}/{pkg['version']}", text)
            for file in notices.EXTRA_FILES.get(name, {}):
                self.assertIn(f"] {file}\n", text)

    def test_release_includes_unmodified_creative_commons_texts(self):
        import hashlib

        data = notices.licenses()
        for name, digest in (
            (
                "CC-BY-4.0",
                "9ba9550ad48438d0836ddab3da480b3b69ffa0aac7b7878b5a0039e7ab429411",
            ),
            (
                "CC-BY-SA-4.0",
                "28a9529c7d0bb4dc51f4bf5c116a3d16ef247a052f7591466768ddf563fd1cf5",
            ),
        ):
            text = (notices.ROOT / "licenses" / f"{name}.txt").read_bytes()
            self.assertEqual(hashlib.sha256(text).hexdigest(), digest)
            self.assertIn(text, data)


if __name__ == "__main__":
    unittest.main()
