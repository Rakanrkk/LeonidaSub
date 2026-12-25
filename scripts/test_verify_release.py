"""Usage: python -m unittest discover -s scripts -p test_verify_release.py"""

import hashlib
import io
import json
import subprocess
import tempfile
import unittest
import zipfile
from pathlib import Path
from unittest.mock import patch

import verify_release as release
from test_package_release import elf_fixture, fixture, macho_fixture

package = release.package
TAG = package.TAG
COMMIT = "a" * 40


class VerifyReleaseTests(unittest.TestCase):
    def setUp(self):
        self.root = Path(self.enterContext(tempfile.TemporaryDirectory()))
        self.output = self.root / "验收 & MOD"
        self.enterContext(
            patch.object(package, "third_party_licenses", return_value=b"notice")
        )
        payload = package.payload
        with patch.object(
            package,
            "payload",
            lambda name: fixture(name) if name in package.BINS else payload(name),
        ):
            package.package(self.root, platform="windows-x64")

        # Build synthetic Linux and macOS archives in self.root
        fake_root = Path(self.enterContext(tempfile.TemporaryDirectory()))
        fake_rel = fake_root / "target" / "release"
        fake_rel.mkdir(parents=True)
        real_root = package.ROOT
        (fake_rel / "leonidasub-pack").write_bytes(elf_fixture())
        (fake_rel / "leonidasub-setup").write_bytes(elf_fixture())
        with (
            patch.object(package, "ROOT", fake_root),
            patch.object(
                package,
                "unix_text_payload",
                lambda rel: (real_root / rel).read_text("utf-8").replace("\r\n", "\n").encode("utf-8"),
            ),
        ):
            package.package(self.root, platform="linux-x64")
        (fake_rel / "leonidasub-pack").write_bytes(macho_fixture())
        (fake_rel / "leonidasub-setup").write_bytes(macho_fixture())
        with (
            patch.object(package, "ROOT", fake_root),
            patch.object(
                package,
                "unix_text_payload",
                lambda rel: (real_root / rel).read_text("utf-8").replace("\r\n", "\n").encode("utf-8"),
            ),
        ):
            package.package(self.root, platform="macos-arm64")

        setup = self.root / release.SETUP
        setup.write_bytes(fixture(setup.name))
        digest = hashlib.sha256(setup.read_bytes()).hexdigest()
        (self.root / (setup.name + ".sha256")).write_text(
            f"{digest}  {setup.name}\n", encoding="ascii", newline="\n"
        )
        package.write_checksums(self.root)
        self.files = [(self.root / name).read_bytes() for name in release.FILES]
        self.record = {
            "tag_name": TAG,
            "target_commitish": "main",
            "draft": False,
            "prerelease": False,
            "published_at": "2026-12-14T00:00:00Z",
            "html_url": f"{release.RELEASES}/tag/{TAG}",
            "assets": [
                {
                    "id": i + 1,
                    "name": name,
                    "size": len(self.files[i]),
                    "digest": "sha256:" + hashlib.sha256(self.files[i]).hexdigest(),
                    "state": "uploaded",
                    "browser_download_url": f"{release.RELEASES}/download/{TAG}/{name}",
                }
                for i, name in enumerate(release.FILES)
            ],
        }
        self.commit = COMMIT
        self.enterContext(patch.object(subprocess, "check_output", return_value=COMMIT))
        self.api = self.enterContext(patch.object(release, "api", side_effect=self.get))

    def get(self, endpoint, *, binary=False):
        if binary:
            for index in range(len(self.files)):
                if endpoint == f"releases/assets/{index + 1}":
                    return self.files[index]
            self.fail("Unexpected asset ID")
        if endpoint == f"commits/refs/tags/{TAG}":
            return json.dumps({"sha": self.commit}).encode()
        self.assertEqual(endpoint, f"releases/tags/{TAG}")
        return json.dumps(self.record).encode()

    def test_exact_release_with_optional_github_digest(self):
        del self.record["assets"][0]["digest"]
        self.record["assets"].reverse()
        with (
            patch("sys.argv", ["verify_release.py", TAG, "--output", str(self.output)]),
            patch("sys.stdout", new_callable=io.StringIO) as log,
        ):
            release.main()
        self.assertIn(COMMIT, log.getvalue())
        self.assertEqual({p.name for p in self.output.iterdir()}, set(release.FILES))
        for name, data in zip(release.FILES, self.files):
            self.assertEqual((self.output / name).read_bytes(), data)
            self.assertIn(hashlib.sha256(data).hexdigest(), log.getvalue())
            self.assertIn(f"{release.RELEASES}/download/{TAG}/{name}", log.getvalue())

    def test_no_network_or_overwrite_on_invalid_input(self):
        for tag in ("../v1.0.0", TAG + "-rc1", TAG + "0"):
            with self.assertRaises(ValueError):
                release.verify(tag, self.output)
        self.output.mkdir()
        saved = self.output / package.ARCHIVE
        saved.write_bytes(b"keep")
        with self.assertRaisesRegex(ValueError, "new output"):
            release.verify(TAG, self.output)
        self.assertEqual(saved.read_bytes(), b"keep")
        self.api.assert_not_called()

    def test_registers_only_verified_program_files_once(self):
        history = self.root / "legacy-files.json"
        history.write_bytes(b'{"0.0.0": {}}')
        with (
            patch.object(release, "HISTORY", history),
            patch("sys.stdout", new_callable=io.StringIO),
        ):
            release.verify(TAG, self.output, record=True)
            hashes = json.loads(history.read_bytes())
            self.assertEqual(hashes["0.0.0"], {})
            recorded = hashes[TAG[1:]]
            self.assertEqual(set(recorded), set(release.members("program")))
            self.assertNotIn("LeonidaSub.toml", recorded)
            archive = self.output / package.ARCHIVE
            digest = hashlib.sha256(archive.read_bytes()).hexdigest()
            with zipfile.ZipFile(archive) as z:
                for name, actual in recorded.items():
                    expected = hashlib.sha256(z.read(Path(name).name)).hexdigest()
                    self.assertEqual(actual, expected)
            timestamp = history.stat().st_mtime_ns
            release.record_program(TAG, archive, digest)
            self.assertEqual(history.stat().st_mtime_ns, timestamp)
            with self.assertRaisesRegex(ValueError, "Archive changed"):
                release.record_program(TAG, archive, "0" * 64)
            history.write_text(json.dumps({TAG[1:]: {}}), "utf-8")
            with self.assertRaisesRegex(ValueError, "Conflicting"):
                release.record_program(TAG, archive, digest)
            self.assertEqual(json.loads(history.read_bytes()), {TAG[1:]: {}})

    def test_requires_exact_commit_and_stable_release(self):
        self.commit = "b" * 40
        with self.assertRaisesRegex(ValueError, "HEAD"):
            release.verify(TAG, self.output)
        self.commit = COMMIT
        for field, value in (
            ("draft", True),
            ("prerelease", True),
            ("tag_name", TAG + "0"),
            ("html_url", "https://example.com/"),
            ("published_at", None),
        ):
            with patch.dict(self.record, {field: value}), self.assertRaises(ValueError):
                release.verify(TAG, self.output)
        self.assertFalse(self.output.exists())

    def test_rejects_unexpected_missing_and_invalid_assets(self):
        first, second, *extra = self.record["assets"]
        for items in (
            [first],
            [second, second],
            [first, second, first],
            [first, dict(second, name="../other")],
            [first, dict(second, id="-1")],
            [first, dict(second, id=first["id"])],
            [first, dict(second, state="starter")],
            [first, dict(second, browser_download_url="https://example.com/")],
        ):
            with (
                patch.dict(self.record, assets=items + extra),
                self.assertRaises(ValueError),
            ):
                release.verify(TAG, self.output)
        self.assertFalse(self.output.exists())

    def test_rejects_truncation_wrong_github_digest_and_invalid_sha256sums(self):
        first = self.record["assets"][0]
        sums_idx = release.FILES.index(package.SUMS)
        sums_asset = self.record["assets"][sums_idx]
        with patch.dict(first, size=1), self.assertRaisesRegex(ValueError, "Size"):
            release.verify(TAG, self.output)
        with (
            patch.dict(sums_asset, digest="sha256:bad"),
            self.assertRaisesRegex(ValueError, "GitHub digest"),
        ):
            release.verify(TAG, self.output)
        self.files[sums_idx] = b"!" * len(self.files[sums_idx])
        with (
            patch.dict(sums_asset, digest=None),
            self.assertRaisesRegex(ValueError, "SHA256SUMS"),
        ):
            release.verify(TAG, self.output)
        self.assertEqual({p.name for p in self.root.iterdir()}, set(release.FILES))

    def test_invalid_setup_checksum_is_not_saved(self):
        self.files[-1] = b"!" * len(self.files[-1])
        self.record["assets"][-1]["digest"] = None
        with self.assertRaisesRegex(ValueError, "Setup SHA-256"):
            release.verify(TAG, self.output)
        self.assertFalse(self.output.exists())

    def test_invalid_zip_with_matching_hashes_is_not_saved(self):
        self.files[0] = b"invalid zip"
        digest = hashlib.sha256(self.files[0]).hexdigest()
        sums_idx = release.FILES.index(package.SUMS)
        self.files[sums_idx] = f"{digest}  {package.ARCHIVE}\n".encode()
        for item, data in zip(self.record["assets"], self.files):
            item.update(
                size=len(data), digest="sha256:" + hashlib.sha256(data).hexdigest()
            )
        with self.assertRaises(zipfile.BadZipFile):
            release.verify(TAG, self.output)
        self.assertFalse(self.output.exists())

    def test_moved_tag_or_replaced_asset_before_completion(self):
        def move_tag(*_, **__):
            self.commit = "c" * 40

        def replace_asset(*_, **__):
            self.record["assets"][0]["id"] = 99

        for side_effect in (move_tag, replace_asset):
            self.commit = COMMIT
            with (
                patch.object(package, "verify", side_effect=side_effect),
                self.assertRaises(ValueError),
            ):
                release.verify(TAG, self.output)
            self.assertFalse(self.output.exists())


class GitHubTests(unittest.TestCase):
    def test_get_only_and_redacted_errors(self):
        for stderr, message in (
            (b"HTTP 404", "HTTP 404"),
            (b"rate limit exceeded", "rate limit"),
            (b"connection failed", "network"),
        ):
            result = subprocess.CompletedProcess(
                [], 1, b"private", stderr + b" https://cdn.example/?token=private"
            )
            with (
                patch.object(subprocess, "run", return_value=result) as run,
                self.assertRaisesRegex(ValueError, message) as error,
            ):
                release.api("releases/assets/42", binary=True)
            self.assertNotIn("private", str(error.exception))
            args = run.call_args.args[0]
            self.assertEqual(args[args.index("--method") + 1], "GET")
            self.assertEqual(args[-1], f"repos/{release.REPO}/releases/assets/42")
            self.assertIn("Accept: application/octet-stream", args)


if __name__ == "__main__":
    unittest.main()
