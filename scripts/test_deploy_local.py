"""Usage: python -m unittest discover -s scripts -p test_deploy_local.py"""

import contextlib
import io
import os
import subprocess
import sys
import tempfile
import unittest
import warnings
import zipfile
from pathlib import Path
from unittest.mock import patch

import deploy_local
import package_release as release
from test_package_release import fixture


class DeploymentTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.mods = self.root / "测试 mods"
        self.mods.mkdir()
        self.backups = self.root / "backups"
        self.plugin = self.mods / "LeonidaSub.asi"
        self.plugin.write_bytes(b"old plugin")
        self.old = deploy_local.digest(self.plugin)
        self.config = self.mods / "LeonidaSub.toml"
        self.config.write_bytes(b"custom")
        self.log = self.mods / "LeonidaSub.probe.log"
        self.log.write_bytes(b"session")
        self.zip = self.root / release.ARCHIVE
        self.sums = self.root / release.SUMS
        self.write_release()

    def write_release(self, *, names=release.CONTENTS, plugin=None):
        with zipfile.ZipFile(self.zip, "w") as archive:
            for name in names:
                data = fixture(name) if name in release.BINS else b"placeholder"
                if name == self.plugin.name and plugin is not None:
                    data = plugin
                archive.writestr(name, data)
        self.sums.write_text(release.checksum(self.zip), "ascii")

    def deploy(self, expected=None):
        cmd = [
            "deploy_local.py",
            str(self.mods),
            str(self.backups),
            "--from-archive",
            str(self.zip),
            "--expect-sha256",
            expected or self.old,
        ]
        with (
            patch("sys.argv", cmd),
            patch("subprocess.run", side_effect=AssertionError("unexpected build")),
            contextlib.redirect_stdout(io.StringIO()),
            contextlib.redirect_stderr(io.StringIO()),
        ):
            deploy_local.main()

    def test_install_preserves_config_and_backs_up_logs_once(self):
        self.deploy()
        self.assertEqual(self.plugin.read_bytes(), fixture(self.plugin.name))
        self.assertEqual(self.config.read_bytes(), b"custom")
        self.assertEqual(self.log.read_bytes(), b"session")
        self.deploy(deploy_local.digest(self.plugin))
        (backup,) = self.backups.iterdir()
        self.assertEqual((backup / self.plugin.name).read_bytes(), b"old plugin")
        self.assertEqual((backup / self.config.name).read_bytes(), b"custom")
        self.assertEqual((backup / self.log.name).read_bytes(), b"session")
        self.assertEqual(set(self.mods.iterdir()), {self.config, self.plugin, self.log})

    def test_redirected_console_handles_non_ascii_destination(self):
        result = subprocess.run(
            [
                sys.executable,
                deploy_local.__file__,
                self.mods,
                self.backups,
                "--from-archive",
                self.zip,
            ],
            capture_output=True,
            env={**os.environ, "PYTHONIOENCODING": "ascii:strict"},
            check=True,
        )
        self.assertIn(self.mods.name, result.stdout.decode("utf-8"))
        self.assertEqual(self.plugin.read_bytes(), fixture(self.plugin.name))

    def test_invalid_checksum_and_bad_plugin_do_not_modify_game(self):
        self.sums.unlink()
        with self.assertRaises(FileNotFoundError):
            self.deploy()
        self.sums.write_text("0" * 64 + "  " + release.ARCHIVE + "\n", "ascii")
        with self.assertRaisesRegex(ValueError, "SHA-256"):
            self.deploy()
        self.write_release(plugin=fixture("leonidasub-pack.exe"))
        with self.assertRaises(ValueError):
            self.deploy()
        with warnings.catch_warnings():
            warnings.simplefilter("ignore", UserWarning)
            self.write_release(names=release.CONTENTS + [self.plugin.name])
        with self.assertRaisesRegex(ValueError, "archive contents"):
            self.deploy()
        self.assertEqual(self.plugin.read_bytes(), b"old plugin")
        self.assertFalse(self.backups.exists())

    def test_stale_or_missing_installation_is_rejected(self):
        with self.assertRaises(SystemExit):
            self.deploy("0" * 64)
        self.plugin.unlink()
        with self.assertRaises(SystemExit):
            self.deploy()
        self.assertFalse(self.backups.exists())
        self.assertFalse(self.plugin.exists())

    def test_failed_rename_leaves_no_partial_file(self):
        with (
            patch("os.replace", side_effect=PermissionError),
            self.assertRaises(PermissionError),
        ):
            self.deploy()
        self.assertEqual(self.plugin.read_bytes(), b"old plugin")
        self.assertEqual(set(self.mods.iterdir()), {self.config, self.plugin, self.log})


if __name__ == "__main__":
    unittest.main()
