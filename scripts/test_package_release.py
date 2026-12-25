"""Usage: python -m unittest discover -s scripts -p test_package_release.py"""

import gzip
import hashlib
import io
import json
import os
import re
import subprocess
import tarfile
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


def elf_fixture() -> bytes:
    data = bytearray(64)
    data[:4] = b"\x7fELF"
    data[4] = 2  # 64-bit
    data[5] = 1  # little-endian
    data[18:20] = (0x3E).to_bytes(2, "little")  # x86_64
    return bytes(data)


def macho_fixture() -> bytes:
    data = bytearray(64)
    data[:4] = b"\xcf\xfa\xed\xfe"  # 64-bit little-endian Mach-O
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
                self.assertEqual(len(archive.namelist()), 13)
                self.assertIn("llms.txt", archive.namelist())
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

    def test_markdown_local_links_and_anchors_resolve(self):
        def gfm_slug(heading: str) -> str:
            text = re.sub(r"`([^`]*)`", r"\1", heading.strip())
            text = re.sub(r"<[^>]+>", "", text).lower()
            out = []
            for ch in text:
                if ch.isalnum() or ch in ("-", "_"):
                    out.append(ch)
                elif ch.isspace():
                    out.append("-")
            return "".join(out)

        def collect_anchors(md_text: str) -> set[str]:
            anchors = set(re.findall(r'<a\s+id="([^"]+)"', md_text))
            counts: dict[str, int] = {}
            in_fence = False
            for line in md_text.splitlines():
                if line.strip().startswith("```"):
                    in_fence = not in_fence
                    continue
                if in_fence:
                    continue
                hm = re.match(r"^#{1,6}\s+(.+?)\s*$", line)
                if hm:
                    slug = gfm_slug(hm.group(1))
                    idx = counts.get(slug, 0)
                    counts[slug] = idx + 1
                    anchors.add(slug if idx == 0 else f"{slug}-{idx}")
            return anchors

        md_files = sorted(
            list(release.ROOT.glob("*.md"))
            + list((release.ROOT / "docs").glob("*.md"))
            + list((release.ROOT / "docs" / "i18n").glob("*.md"))
        )
        anchor_cache = {f.resolve(): collect_anchors(f.read_text("utf-8")) for f in md_files}
        link_pat = re.compile(r'(?:!?\[[^\]]*\]\(([^)]+)\))|(?:(?:href|src)="([^"]+)")')
        for f in md_files:
            in_fence = False
            for line_no, line in enumerate(f.read_text("utf-8").splitlines(), 1):
                if line.strip().startswith("```"):
                    in_fence = not in_fence
                    continue
                if in_fence:
                    continue
                for m in link_pat.finditer(line):
                    url = (m.group(1) or m.group(2)).strip()
                    if url.startswith(("http://", "https://", "mailto:")):
                        continue
                    path_part, sep, frag = url.partition("#")
                    target = (f.parent / path_part).resolve() if path_part else f.resolve()
                    self.assertTrue(
                        target.exists(),
                        f"{f.relative_to(release.ROOT)}:{line_no} broken path {url}",
                    )
                    if sep and frag and target.suffix.lower() == ".md":
                        anchors = anchor_cache.setdefault(
                            target, collect_anchors(target.read_text("utf-8"))
                        )
                        self.assertIn(
                            frag,
                            anchors,
                            f"{f.relative_to(release.ROOT)}:{line_no} broken anchor {url}",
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

    def test_vicehook_mod_and_vise_vmod_strict_manifests(self):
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
            release.package(root, platform="windows-x64")

            # ViceHook mod ZIP: strictly 2 entries
            vh_path = root / release.VICEHOOK_MOD
            with zipfile.ZipFile(vh_path) as z:
                self.assertEqual(sorted(z.namelist()), ["asi/LeonidaSub.asi", "vicemod.json"])
                manifest = json.loads(z.read("vicemod.json").decode("utf-8"))
                self.assertEqual(manifest["id"], "leonidasub")
                self.assertEqual(manifest["version"], release.PACKAGE["version"])
                self.assertEqual(manifest["needs"], {"vicehook": "0.15.0"})

            # Adding any extra file to ViceHook mod ZIP must fail
            bad_vh = root / "bad-vh.zip"
            with zipfile.ZipFile(bad_vh, "w") as z:
                z.writestr("asi/LeonidaSub.asi", fixture("LeonidaSub.asi"))
                z.writestr("vicemod.json", release.vicemod_manifest())
                z.writestr("README.md", b"extra")
            with self.assertRaisesRegex(ValueError, "must contain only"):
                release.verify_vicehook_mod(bad_vh)

            # VISE .vmod: strictly 2 entries and strictly 8 keys (no description)
            vmod_path = root / release.VISE_VMOD
            with zipfile.ZipFile(vmod_path) as z:
                self.assertEqual(sorted(z.namelist()), ["plugins/LeonidaSub.asi", "vmod.json"])
                manifest = json.loads(z.read("vmod.json").decode("utf-8"))
                self.assertEqual(set(manifest.keys()), release.VMOD_ALLOWED_KEYS)
                self.assertNotIn("description", manifest)
                self.assertEqual(manifest["schema"], "vise.vmod.v1")
                expected_sha = hashlib.sha256(fixture("LeonidaSub.asi")).hexdigest()
                self.assertEqual(manifest["files"], {"plugins/LeonidaSub.asi": expected_sha})

            # Unknown key like "description" in vmod.json must fail
            bad_vmod = root / "bad.vmod"
            bad_manifest = json.loads(release.vmod_manifest(fixture("LeonidaSub.asi")).decode("utf-8"))
            bad_manifest["description"] = "forbidden"
            with zipfile.ZipFile(bad_vmod, "w") as z:
                z.writestr("plugins/LeonidaSub.asi", fixture("LeonidaSub.asi"))
                z.writestr("vmod.json", json.dumps(bad_manifest).encode("utf-8"))
            with self.assertRaisesRegex(ValueError, "vmod.json must contain strictly"):
                release.verify_vise_vmod(bad_vmod)

    def test_linux_archive_permissions_elf_and_privacy(self):
        with (
            tempfile.TemporaryDirectory() as tmp,
            patch.object(release, "third_party_licenses", return_value=b"linux notice"),
        ):
            root = Path(tmp)
            fake_release = root / "target" / "release"
            fake_release.mkdir(parents=True)
            (fake_release / "leonidasub-pack").write_bytes(elf_fixture())
            (fake_release / "leonidasub-setup").write_bytes(elf_fixture())
            (fake_release / "libleonidasub_pengvin.so").write_bytes(elf_fixture())
            mod_toml_dst = root / "crates" / "leonida-pengvin" / "mod.toml"
            mod_toml_dst.parent.mkdir(parents=True, exist_ok=True)
            mod_toml_dst.write_bytes(
                (release.ROOT / "crates" / "leonida-pengvin" / "mod.toml").read_bytes()
            )
            asi_path = root / "LeonidaSub.asi"
            asi_path.write_bytes(fixture("LeonidaSub.asi"))
            out = root / "dist"

            real_root = release.ROOT
            orig_unix_text = release.unix_text_payload
            with (
                patch.object(release, "ROOT", root),
                patch.object(
                    release,
                    "unix_text_payload",
                    lambda rel: (real_root / rel).read_text("utf-8").replace("\r\n", "\n").encode("utf-8"),
                ),
            ):
                release.package(out, platform="linux-x64", asi_path=asi_path)
                release.verify(out, platform="linux-x64")

            with tarfile.open(out / release.LINUX_ARCHIVE, "r:gz") as tar:
                modes = {m.name: m.mode & 0o777 for m in tar.getmembers()}
                self.assertEqual(modes["leonidasub-pack"], 0o755)
                self.assertEqual(modes["leonidasub-setup"], 0o755)
                self.assertEqual(modes["install.sh"], 0o755)
                self.assertEqual(modes[release.LINUX_PENGVIN_SO], 0o755)
                self.assertEqual(modes[release.LINUX_PENGVIN_TOML], 0o644)
                self.assertIn("LeonidaSub.asi", modes)
                self.assertIn("llms.txt", modes)

            # Corrupt ELF header must fail
            (fake_release / "leonidasub-pack").write_bytes(b"not-an-elf")
            with (
                patch.object(release, "ROOT", root),
                patch.object(
                    release,
                    "unix_text_payload",
                    lambda rel: (real_root / rel).read_text("utf-8").replace("\r\n", "\n").encode("utf-8"),
                ),
                self.assertRaisesRegex(ValueError, "ELF"),
            ):
                release.package(out, platform="linux-x64")

            # Private path in binary must fail
            (fake_release / "leonidasub-pack").write_bytes(elf_fixture() + b"/home/alice/secret")
            with (
                patch.object(release, "ROOT", root),
                patch.object(
                    release,
                    "unix_text_payload",
                    lambda rel: (real_root / rel).read_text("utf-8").replace("\r\n", "\n").encode("utf-8"),
                ),
                self.assertRaisesRegex(ValueError, "Local profile path"),
            ):
                release.package(out, platform="linux-x64")
            _ = orig_unix_text

    def test_macos_archive_permissions_macho_and_privacy(self):
        with (
            tempfile.TemporaryDirectory() as tmp,
            patch.object(release, "third_party_licenses", return_value=b"macos notice"),
        ):
            root = Path(tmp)
            fake_release = root / "target" / "release"
            fake_release.mkdir(parents=True)
            (fake_release / "leonidasub-pack").write_bytes(macho_fixture())
            (fake_release / "leonidasub-setup").write_bytes(macho_fixture())
            asi_path = root / "LeonidaSub.asi"
            asi_path.write_bytes(fixture("LeonidaSub.asi"))
            out = root / "dist"

            real_root = release.ROOT
            with (
                patch.object(release, "ROOT", root),
                patch.object(
                    release,
                    "unix_text_payload",
                    lambda rel: (real_root / rel).read_text("utf-8").replace("\r\n", "\n").encode("utf-8"),
                ),
            ):
                release.package(out, platform="macos-arm64", asi_path=asi_path)
                release.verify(out, platform="macos-arm64")

            with zipfile.ZipFile(out / release.MACOS_ARCHIVE) as z:
                for exe in ("Install LeonidaSub.command", "leonidasub-pack", "leonidasub-setup", "install.sh"):
                    info = z.getinfo(exe)
                    self.assertEqual(info.create_system, 3)
                    self.assertEqual((info.external_attr >> 16) & 0o777, 0o755)
                self.assertIn("LeonidaSub.asi", z.namelist())
                self.assertIn("llms.txt", z.namelist())

            # Private path in macOS binary must fail
            (fake_release / "leonidasub-pack").write_bytes(macho_fixture() + b"/Users/bob/src")
            with (
                patch.object(release, "ROOT", root),
                patch.object(
                    release,
                    "unix_text_payload",
                    lambda rel: (real_root / rel).read_text("utf-8").replace("\r\n", "\n").encode("utf-8"),
                ),
                self.assertRaisesRegex(ValueError, "Local profile path"),
            ):
                release.package(out, platform="macos-arm64")

    def test_merge_sums_multi_asset_sha256sums(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for name in (release.ARCHIVE, release.VICEHOOK_MOD, release.VISE_VMOD, release.INSTALL_SH):
                (root / name).write_bytes(name.encode("utf-8"))
            content = release.write_checksums(root)
            parsed = release.parse_checksums(content)
            self.assertEqual(
                set(parsed.keys()),
                {release.ARCHIVE, release.VICEHOOK_MOD, release.VISE_VMOD, release.INSTALL_SH},
            )
            for name, digest in parsed.items():
                self.assertEqual(digest, hashlib.sha256(name.encode("utf-8")).hexdigest())


if __name__ == "__main__":
    unittest.main()
