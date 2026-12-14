"""Usage: python scripts/deploy_local.py <mods-dir> <backup-dir> [--from-archive ZIP] [--expect-sha256 HASH]"""

import argparse
import hashlib
import os
import shutil
import subprocess
import sys
import tempfile
from datetime import datetime
from pathlib import Path


def digest(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def plugin_bytes(archive: Path | None) -> bytes:
    if archive is not None:
        if __package__:
            from . import package_release as release
        else:
            import package_release as release

        with release.checked_archive(archive) as package:
            name = "LeonidaSub.asi"
            data = package.read(name)
            release.validate(name, data)
            return data
    root = Path(__file__).resolve().parents[1]
    build = root / "target"
    subprocess.run(
        [
            "cargo",
            "build",
            "--release",
            "--locked",
            "-p",
            "leonida-asi",
            "--target-dir",
            str(build),
        ],
        cwd=root,
        check=True,
    )
    return (build / "release" / "LeonidaSub.dll").read_bytes()


def main() -> None:
    parser = argparse.ArgumentParser(
        description="Replace an installed LeonidaSub ASI using a local build or a release archive."
    )
    parser.add_argument("mods", type=Path)
    parser.add_argument("backups", type=Path)
    parser.add_argument("--expect-sha256", help="Expected SHA-256 of the installed ASI")
    parser.add_argument(
        "--from-archive",
        type=Path,
        metavar="ZIP",
        help="Use a release ZIP with its adjacent SHA256SUMS.txt instead of building",
    )
    args = parser.parse_args()
    mods = args.mods.resolve(strict=True)
    target = mods / "LeonidaSub.asi"
    if not target.is_file() or target.is_symlink():
        parser.error(f"Expected an installed plugin at {target}")
    old = digest(target)
    if args.expect_sha256 and old != args.expect_sha256.lower():
        parser.error(f"Installed plugin changed ({old})")
    plugin = plugin_bytes(args.from_archive)
    new = hashlib.sha256(plugin).hexdigest()
    if new == old:
        print(f"Already installed {new}")
        return

    backup = args.backups.resolve() / datetime.now().strftime(
        "LeonidaSub-%Y%m%d-%H%M%S-%f"
    )
    backup.mkdir(parents=True)
    for name in [target.name, "LeonidaSub.toml", "LeonidaSub.probe.log"]:
        if (mods / name).is_file():
            shutil.copy2(mods / name, backup / name)
    if digest(backup / target.name) != old:
        raise RuntimeError("Installed plugin changed during backup")
    print(f"Backup {backup} ({old})")

    with tempfile.NamedTemporaryFile(
        dir=mods, prefix="LeonidaSub-", suffix=".tmp", delete=False
    ) as f:
        staged = Path(f.name)
    try:
        staged.write_bytes(plugin)
        if digest(staged) != new or digest(target) != old:
            raise RuntimeError("Plugin changed while staging")
        os.replace(staged, target)
    finally:
        staged.unlink(missing_ok=True)
    if digest(target) != new:
        raise RuntimeError(f"Installed hash mismatch, previous ASI saved in {backup}")
    print(f"Installed {target} ({new})")


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    main()
