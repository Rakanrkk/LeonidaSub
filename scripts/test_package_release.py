"""Usage: python -m unittest discover -s scripts -p test_package_release.py"""

import io
import os
import re
import subprocess
import tempfile
import unittest
import zipfile
from pathlib import Path
from unittest.mock import patch

import package_release as release


def fixture(name: str) -> bytes:
    data = bytearray(128)
    data[:2] = b"MZ"
    data[60] = 64
    data[64:70] = b"PE\0\0\x64\x86"
    if name.endswith(".asi"):
        data[87] = 0x20
        data.extend(b"LeonidaSub=")
    else:
        data.extend(b"LeonidaSub-Pack/")
    data.extend(release.PACKAGE["version"].encode())
    return bytes(data)


class ReleaseTests(unittest.TestCase):
    def test_flat_archive_with_defaults_and_repeatable_hash(self):
        real_payload = release.payload

        def payload(name):
            if name in release.BINS:
                return fixture(name)
            return real_payload(name)

        with (
            tempfile.TemporaryDirectory() as tmp,
            patch.object(release, "payload", payload),
            patch.object(release, "third_party_licenses", return_value=b"test notice"),
        ):
            root = Path(tmp)
            release.package(root)
            sums = (root / release.SUMS).read_bytes()
            with zipfile.ZipFile(root / release.ARCHIVE) as archive:
                self.assertEqual(len(archive.namelist()), 12)
                self.assertEqual(archive.read(release.LICENSES), b"test notice")
                self.assertTrue(all("/" not in name for name in archive.namelist()))
                self.assertEqual(
                    archive.read("LeonidaSub.toml"),
                    archive.read("LeonidaSub.example.toml"),
                )
                for name in ("install-subtitles.bat", "update-leonidasub.bat"):
                    self.assertNotIn(b"\n", archive.read(name).replace(b"\r\n", b""))
            release.package(root)
            self.assertEqual(sums, (root / release.SUMS).read_bytes())
            (root / release.ARCHIVE).write_bytes(b"broken")
            with self.assertRaisesRegex(ValueError, "SHA-256"):
                release.verify(root)

    def test_both_packaged_guides_link_to_upstream_credits_in_their_language(self):
        notice = release.payload("NOTICE.md").decode("utf-8")
        notes = release.release_notes(
            (release.ROOT / "CHANGELOG.md").read_text("utf-8"), publishing=False
        )
        for guide, heading in (
            ("README.md", "English"),
            ("README.zh-CN.md", "简体中文"),
        ):
            with self.subTest(guide=guide):
                body = release.payload(guide).decode("utf-8")
                anchor = "NOTICE.md#" + heading.lower()
                self.assertIn(f"]({anchor})", body)
                self.assertIn(anchor, notes)
                _, marker, following = notice.partition(f"\n## {heading}\n")
                self.assertTrue(marker)
                section = following.partition("\n## ")[0]
                for project in ("GameSub", "LocalizationPlus", "GameSub Overlay"):
                    self.assertIn(project, section)
                for repo in (
                    "liusihang/GTAVI-Radio-ZH",
                    "liusihang/Veyra-LocalizationPlus",
                    "jimokulou2-ops/gamesub-overlay",
                ):
                    url = f"https://github.com/{repo}"
                    self.assertIn(f"]({url})", body)
                    self.assertIn(url, notice)
                    self.assertIn(url, notes)

    def test_translated_guides_keep_language_links_and_examples_in_sync(self):
        def examples(markdown):
            return re.findall(
                r"^```(bash|text|toml)\n(.*?)^```",
                markdown,
                re.DOTALL | re.MULTILINE,
            )

        for en, zh in (
            ("README.md", "README.zh-CN.md"),
            ("CONTRIBUTING.md", "CONTRIBUTING.zh-CN.md"),
            ("docs/design.md", "docs/design.zh-CN.md"),
            ("docs/releasing.md", "docs/releasing.zh-CN.md"),
            ("docs/police.en.md", "docs/police.md"),
            ("docs/m0-analysis.en.md", "docs/m0-analysis.md"),
            ("docs/m0-offsets.en.md", "docs/m0-offsets.md"),
        ):
            with self.subTest(guide=en):
                english = (release.ROOT / en).read_text("utf-8")
                chinese = (release.ROOT / zh).read_text("utf-8")
                self.assertIn(Path(zh).name, english)
                self.assertIn(Path(en).name, chinese)
                self.assertEqual(examples(english), examples(chinese))
                self.assertEqual(
                    re.findall(r"0x[\da-fA-F]+", english),
                    re.findall(r"0x[\da-fA-F]+", chinese),
                )

    def test_rejects_wrong_architecture_version_and_private_paths(self):
        name = "LeonidaSub.asi"
        data = fixture(name)
        for invalid in (
            data[:68] + b"\x4c\x01" + data[70:],
            data + b"0",
            data + b"C:\\Users\\tester\\.cargo\\src",
            data + "d:/Users/测试/project".encode("utf-16-le"),
            fixture("leonidasub-pack.exe"),
        ):
            with self.assertRaises(ValueError):
                release.validate(name, invalid)

    def test_tag_mismatch_stops_before_build(self):
        with (
            patch.object(os, "environ", {"GITHUB_REF": "refs/tags/v0.0.0-invalid"}),
            patch("sys.argv", ["package_release.py"]),
            patch("sys.stderr", new_callable=io.StringIO) as errors,
            patch.object(release, "build") as build,
        ):
            with self.assertRaises(SystemExit):
                release.main()
            self.assertIn("Cargo version", errors.getvalue())
            build.assert_not_called()

    def test_notes_are_limited_to_exact_tag(self):
        body = "### Changes\n\n- English\n\n### 更新\n\n- 中文\n"
        heading = f"## {release.TAG} (2026-12-14)"
        changelog = f"## {release.TAG}0 (Unreleased)\n\nLater\n\n{heading}\n\n{body}\n## Earlier\n\nEarlier"
        self.assertEqual(release.release_notes(changelog, publishing=True), body)
        for invalid in (
            changelog.replace("2026-12-14", "Unreleased"),
            changelog.replace(heading, "## Other"),
            changelog + "\n" + heading + "\n\nTwice",
            changelog.replace(body, ""),
        ):
            with self.assertRaises(ValueError):
                release.release_notes(invalid, publishing=True)

    def test_release_notes_do_not_inherit_the_preview_image_revision(self):
        commit = "d" * 40
        env = {"GITHUB_REF": "refs/heads/main", "GITHUB_SHA": commit}
        with tempfile.TemporaryDirectory() as tmp:
            dest = Path(tmp) / "notes.md"
            argv = ["package_release.py", "--verify-only", "--notes-file", str(dest)]
            with (
                patch.object(os, "environ", env),
                patch("sys.argv", argv),
                patch("sys.stdout", new_callable=io.StringIO),
                patch.object(release, "verify"),
                patch.object(release, "checksum", return_value=""),
            ):
                release.main()
            original = (release.ROOT / "CHANGELOG.md").read_text("utf-8")
            notes = dest.read_text("utf-8")
            self.assertEqual(notes, release.release_notes(original, publishing=False))
            self.assertNotIn(commit, notes)

    def test_local_preview_after_a_release_uses_the_new_commit(self):
        head, tag = "1" * 40, "2" * 40
        for code, refs, expected in (
            (0, f"{head}\n{tag}\n", head),
            (0, f"{tag}\n{tag}\n", release.TAG),
            (1, "", release.TAG),
        ):
            result = subprocess.CompletedProcess([], code, stdout=refs)
            with (
                self.subTest(refs=refs),
                patch.object(Path, "exists", return_value=True),
                patch.object(subprocess, "run", return_value=result),
            ):
                self.assertEqual(release.local_archive_ref.__wrapped__(), expected)

    def test_preview_guides_follow_the_build_commit(self):
        commit = "b" * 40
        markdown = "[安装](docs/design.zh-CN.md#安装) [Credits](NOTICE.md#english)"
        for ref in ("refs/heads/main", "refs/pull/7/merge"):
            with (
                self.subTest(ref=ref),
                patch.object(os, "environ", {"GITHUB_REF": ref, "GITHUB_SHA": commit}),
            ):
                result = release.portable_links(markdown, in_zip=True)
                self.assertIn(f"/blob/{commit}/docs/design.zh-CN.md#安装", result)
                self.assertIn("](NOTICE.md#english)", result)
                notes = release.portable_links(markdown, in_zip=False)
                self.assertIn(f"/blob/{release.TAG}/docs/design.zh-CN.md#安装", notes)

    @patch.object(
        os,
        "environ",
        {"GITHUB_REF": f"refs/tags/{release.TAG}", "GITHUB_SHA": "c" * 40},
    )
    def test_archive_links_follow_the_tag(self):
        markdown = """<img src="docs/assets/hud.png">
![HUD](./docs/assets/hud.png)
[Report](.github/ISSUE_TEMPLATE/bug.yml)
[Security](SECURITY.md#report)
[Guide](README.md)
[Section](#readme)
[External](https://example.com/guide)
"""
        actual = release.portable_links(markdown, in_zip=True)
        repo = release.PACKAGE["repository"]
        raw = repo.replace("github.com", "raw.githubusercontent.com")
        self.assertEqual(actual.count(f"{raw}/{release.TAG}/docs/assets/hud.png"), 2)
        for name in (".github/ISSUE_TEMPLATE/bug.yml", "SECURITY.md#report"):
            self.assertIn(f"{repo}/blob/{release.TAG}/{name}", actual)
        for link in ("README.md", "#readme", "https://example.com/guide"):
            self.assertIn(f"]({link})", actual)


if __name__ == "__main__":
    unittest.main()
