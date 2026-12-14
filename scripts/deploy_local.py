"""Usage: python scripts/deploy_local.py <mods-dir> <backup-dir> [--expect-sha256 HASH]"""

import argparse
import hashlib
import os
import shutil
import subprocess
import tempfile
from datetime import datetime
from pathlib import Path


def digest(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main() -> None:
    parser = argparse.ArgumentParser(
        description="Build and replace an installed LeonidaSub ASI."
    )
    parser.add_argument("mods", type=Path)
    parser.add_argument("backups", type=Path)
    parser.add_argument("--expect-sha256")
    args = parser.parse_args()
    mods = args.mods.resolve(strict=True)
    target = mods / "LeonidaSub.asi"
    if not target.is_file() or target.is_symlink():
        parser.error(f"Expected an installed plugin at {target}")
    old = digest(target)
    if args.expect_sha256 and old != args.expect_sha256.lower():
        parser.error(f"Installed plugin changed ({old})")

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
    plugin = build / "release" / "LeonidaSub.dll"
    new = digest(plugin)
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
        shutil.copyfile(plugin, staged)
        if digest(staged) != new or digest(target) != old:
            raise RuntimeError("Plugin changed while staging")
        os.replace(staged, target)
    finally:
        staged.unlink(missing_ok=True)
    if digest(target) != new:
        raise RuntimeError(f"Installed hash mismatch, previous ASI saved in {backup}")
    print(f"Installed {target} ({new})")


if __name__ == "__main__":
    main()
