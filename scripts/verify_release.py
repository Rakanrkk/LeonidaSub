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
    from .package_setup import SETUP, members
else:
    import package_release as package
    from package_setup import SETUP, members

REPO = "Rakanrkk/LeonidaSub"
RELEASES = f"https://github.com/{REPO}/releases"
FILES = (
    package.ARCHIVE,
    package.VICEHOOK_MOD,
    package.VISE_VMOD,
    package.LINUX_ARCHIVE,
    package.MACOS_ARCHIVE,
    package.INSTALL_SH,
    package.SUMS,
    SETUP,
    SETUP + ".sha256",
)
SUMMED_FILES = (
    SETUP,
    package.ARCHIVE,
    package.VICEHOOK_MOD,
    package.VISE_VMOD,
    package.LINUX_ARCHIVE,
    package.MACOS_ARCHIVE,
    package.INSTALL_SH,
)
HISTORY = package.ROOT / "crates/leonida-pack/src/legacy-files.json"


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


def record_program(tag: str, archive: Path, digest: str) -> None:
    with archive.open("rb") as stream:
        if hashlib.file_digest(stream, "sha256").hexdigest() != digest:
            raise ValueError("Archive changed after download")
        with zipfile.ZipFile(stream) as z:
            files = {
                name: hashlib.sha256(z.read(Path(name).name)).hexdigest()
                for name in members("program")
            }
    original = HISTORY.read_bytes()
    history = json.loads(original)
    version = tag.removeprefix("v")
    if version in history:
        if history[version] != files:
            raise ValueError(f"Conflicting program hashes for {tag}")
        return
    history[version] = files
    with tempfile.TemporaryDirectory(dir=HISTORY.parent) as tmp:
        path = Path(tmp) / HISTORY.name
        path.write_text(json.dumps(history, indent=2) + "\n", "utf-8", newline="\n")
        if HISTORY.read_bytes() != original:
            raise ValueError("Program history changed during verification")
        path.replace(HISTORY)


def verify(tag: str, output: Path, *, record: bool = False) -> None:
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
        package.verify(stage, platform="windows-x64")
        package.verify_linux_archive(stage / package.LINUX_ARCHIVE, check_sums=True)
        package.verify_macos_archive(stage / package.MACOS_ARCHIVE, check_sums=True)
        sums = package.parse_checksums((stage / package.SUMS).read_text("ascii"))
        if set(sums.keys()) != set(SUMMED_FILES):
            raise ValueError("SHA256SUMS.txt asset set mismatch")
        for name in SUMMED_FILES:
            if sums[name] != hashes[name]:
                raise ValueError(f"SHA256SUMS.txt mismatch for {name}")
        digest = (stage / (SETUP + ".sha256")).read_text("ascii")
        if digest != f"{hashes[SETUP]}  {SETUP}\n":
            raise ValueError("Setup SHA-256 mismatch")
        if published_assets(tag, commit) != assets:
            raise ValueError("Release assets changed during verification")
        if os.path.lexists(output):
            raise ValueError("Output directory appeared during verification")
        stage.rename(output)
    if record:
        record_program(tag, output / package.ARCHIVE, hashes[package.ARCHIVE])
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
    parser.add_argument(
        "--record-program",
        action="store_true",
        help="Register verified program hashes for future updates without a receipt",
    )
    args = parser.parse_args()
    try:
        verify(args.tag, args.output, record=args.record_program)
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
