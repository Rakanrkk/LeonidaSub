"""Usage from the tagged checkout: python scripts/verify_release.py v0.1.3 --output target/verified/v0.1.3"""

import argparse
import hashlib
import json
import os
import re
import subprocess
import sys
import tempfile
import zipfile
import zlib
from pathlib import Path
from typing import NamedTuple

if __package__:
    from . import package_release as package
    from .package_setup import SETUP
else:
    import package_release as package
    from package_setup import SETUP

REPO = "Rakanrkk/LeonidaSub"
RELEASES = f"https://github.com/{REPO}/releases"
FILES = (package.ARCHIVE, package.SUMS, SETUP, SETUP + ".sha256")


class Asset(NamedTuple):
    id: int
    size: int
    digest: str | None
    url: str


def api(endpoint: str, *, binary: bool = False) -> bytes:
    accept = "application/octet-stream" if binary else "application/vnd.github+json"
    result = subprocess.run(
        [
            "gh",
            "api",
            "--hostname",
            "github.com",
            "--method",
            "GET",
            "-H",
            f"Accept: {accept}",
            f"repos/{REPO}/{endpoint}",
        ],
        capture_output=True,
        check=False,
    )
    if result.returncode:
        # gh errors can include signed redirect URLs.
        reason = "check gh auth status and network access"
        if b"rate limit" in result.stderr.lower():
            reason = "GitHub API rate limit exceeded"
        elif status := re.search(rb"HTTP \d{3}", result.stderr):
            reason = status[0].decode()
        raise ValueError(f"Cannot fetch {endpoint} ({reason})")
    return result.stdout


def metadata(endpoint: str) -> dict:
    try:
        record = json.loads(api(endpoint))
    except (json.JSONDecodeError, UnicodeDecodeError):
        raise ValueError(f"Invalid GitHub response for {endpoint}") from None
    if isinstance(record, dict):
        return record
    raise ValueError(f"Invalid GitHub response for {endpoint}")


def published_assets(tag: str, commit: str) -> dict[str, Asset]:
    if metadata(f"commits/refs/tags/{tag}").get("sha") != commit:
        raise ValueError(f"Remote tag {tag} does not point to HEAD {commit}")
    release = metadata(f"releases/tags/{tag}")
    if (
        release.get("tag_name") != tag
        or release.get("draft") is not False
        or release.get("prerelease") is not False
        or not release.get("published_at")
        or release.get("html_url") != f"{RELEASES}/tag/{tag}"
    ):
        raise ValueError(f"Expected a published stable release for {tag}")
    items = release.get("assets")
    if not isinstance(items, list) or len(items) != len(FILES):
        raise ValueError(f"Expected exactly {', '.join(FILES)}")
    assets = {}
    for item in items:
        name = item.get("name") if isinstance(item, dict) else None
        if name not in FILES or name in assets:
            raise ValueError("Unexpected or duplicate release asset")
        url = f"{RELEASES}/download/{tag}/{name}"
        if (
            item.get("state") != "uploaded"
            or item.get("browser_download_url") != url
            or type(item.get("id")) is not int
            or item["id"] <= 0
            or any(existing.id == item["id"] for existing in assets.values())
            or type(item.get("size")) is not int
            or item["size"] <= 0
        ):
            raise ValueError(f"Invalid asset metadata for {name}")
        assets[name] = Asset(item["id"], item["size"], item.get("digest"), url)
    return assets


def download(assets: dict[str, Asset], stage: Path) -> dict[str, str]:
    hashes = {}
    for name in FILES:
        asset = assets[name]
        data = api(f"releases/assets/{asset.id}", binary=True)
        digest = hashlib.sha256(data).hexdigest()
        if len(data) != asset.size:
            raise ValueError(f"Size mismatch for {name}")
        if asset.digest is not None and asset.digest != f"sha256:{digest}":
            raise ValueError(f"GitHub digest mismatch for {name}")
        (stage / name).write_bytes(data)
        hashes[name] = digest
    return hashes


def verify(tag: str, output: Path) -> None:
    if not re.fullmatch(r"v[0-9]+\.[0-9]+\.[0-9]+", tag) or tag != package.TAG:
        raise ValueError(
            f"Check out the requested tag first (Cargo version {package.TAG})"
        )
    if os.path.lexists(output):
        raise ValueError("Choose a new output directory")
    commit = subprocess.check_output(
        ["git", "rev-parse", "--verify", "HEAD"], cwd=package.ROOT, text=True
    ).strip()
    if not re.fullmatch(r"[0-9a-f]{40}", commit):
        raise ValueError("Expected a full Git commit SHA")
    assets = published_assets(tag, commit)
    output.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=output.parent) as tmp:
        stage = Path(tmp) / "release"
        stage.mkdir()
        hashes = download(assets, stage)
        package.verify(stage)
        digest = (stage / (SETUP + ".sha256")).read_text("ascii")
        if digest != f"{hashes[SETUP]}  {SETUP}\n":
            raise ValueError("Setup SHA-256 mismatch")
        if published_assets(tag, commit) != assets:
            raise ValueError("Release assets changed during verification")
        if os.path.lexists(output):
            raise ValueError("Output directory appeared during verification")
        stage.rename(output)
    print(f"Verified {tag} at {commit}")
    print(f"{RELEASES}/tag/{tag}")
    for name in FILES:
        print(assets[name].url)
        print(f"{hashes[name]}  {name}")


def main() -> None:
    parser = argparse.ArgumentParser(
        description="Verify the published GitHub release against the checked-out commit."
    )
    parser.add_argument("tag", help="Stable release tag, e.g. v0.1.3")
    parser.add_argument(
        "--output", required=True, type=Path, help="New output directory"
    )
    args = parser.parse_args()
    try:
        verify(args.tag, args.output)
    except (
        OSError,
        RuntimeError,
        ValueError,
        subprocess.SubprocessError,
        zipfile.BadZipFile,
        zlib.error,
    ) as error:
        parser.exit(1, f"Release verification failed: {error}\n")


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    main()
