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

    def test_spdx_with_exception_clause(self):
        package = dict(
            self.package,
            name="linux-raw-sys",
            license="Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT",
        )
        text = notices._render([package]).decode("utf-8")
        self.assertIn("linux-raw-sys 1.0.0 | MIT", text)
        self.assertIn("LICENSE-MIT", text)

    def test_slash_separated_dual_license(self):
        package = dict(
            self.package,
            name="rustc-hash",
            license="Apache-2.0/MIT",
        )
        text = notices._render([package]).decode("utf-8")
        self.assertIn("rustc-hash 1.0.0 | MIT", text)
        self.assertIn("LICENSE-MIT", text)

    def test_or_expression_selects_allowed_permissive_branch(self):
        apache = "Apache License\nVersion 2.0\nEnd of terms and conditions"
        (self.root / "LICENSE-APACHE").write_text(apache, encoding="utf-8")
        package = dict(
            self.package,
            name="self_cell",
            license="Apache-2.0 OR GPL-2.0-only",
        )
        text = notices._render([package]).decode("utf-8")
        self.assertIn("self_cell 1.0.0 | Apache-2.0", text)
        self.assertIn("LICENSE-APACHE", text)
        self.assertIn(apache, text)
        with self.assertRaisesRegex(ValueError, "Review license"):
            notices._render([dict(self.package, license="GPL-2.0-only OR LGPL-3.0-only")])
        with self.assertRaisesRegex(ValueError, "Review license"):
            notices._render([dict(self.package, license="MIT AND GPL-2.0-only")])

    def test_relative_license_stub_resolves_parent_or_falls_back(self):
        with tempfile.TemporaryDirectory() as outer:
            outer_path = Path(outer)
            crate = outer_path / "read-fonts"
            crate.mkdir()
            (crate / "LICENSE-MIT").write_text("../LICENSE-MIT\n", encoding="utf-8")
            parent_mit = "Copyright ReadFonts\nPermission is hereby granted\nWarranty"
            (outer_path / "LICENSE-MIT").write_text(parent_mit, encoding="utf-8")
            pkg = dict(
                self.package,
                name="read-fonts",
                manifest_path=str(crate / "Cargo.toml"),
                license="MIT OR Apache-2.0",
            )
            text = notices._render([pkg]).decode("utf-8")
            self.assertIn(parent_mit, text)
            self.assertNotIn("../LICENSE-MIT", text)

            # Without parent file, falls back to standard MIT license text.
            (outer_path / "LICENSE-MIT").unlink()
            text_fallback = notices._render([pkg]).decode("utf-8")
            self.assertIn("Permission is hereby granted", text_fallback)
            self.assertNotIn("../LICENSE-MIT", text_fallback)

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
