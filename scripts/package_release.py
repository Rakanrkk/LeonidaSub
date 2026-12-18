"""Usage: python scripts/package_release.py [--verify-only] [--output target/dist] [--notes-file PATH]"""

import argparse
import hashlib
import io
import os
import re
import subprocess
import sys
import tempfile
import tomllib
import zipfile
from functools import cache
from pathlib import Path
from urllib.parse import urlsplit

ROOT = Path(__file__).resolve().parents[1]
ARCHIVE = "LeonidaSub-windows-x64.zip"
SUMS = "SHA256SUMS.txt"
LICENSES = "THIRD-PARTY-LICENSES.txt"
BINS = {
    "LeonidaSub.asi": "LeonidaSub.dll",
    "leonidasub-pack.exe": "leonidasub-pack.exe",
}
FILES = {
    "LeonidaSub.toml": "LeonidaSub.example.toml",
    "LeonidaSub.example.toml": "LeonidaSub.example.toml",
    "install-subtitles.bat": "scripts/install-subtitles.bat",
    "update-leonidasub.bat": "scripts/update-leonidasub.bat",
    "LICENSE": "LICENSE",
    "NOTICE.md": "NOTICE.md",
    "README.md": "README.md",
    "README.zh-CN.md": "README.zh-CN.md",
    "CHANGELOG.md": "CHANGELOG.md",
}
CONTENTS = sorted({*BINS, *FILES, LICENSES})
PACKAGE = tomllib.loads((ROOT / "Cargo.toml").read_text("utf-8"))["workspace"][
    "package"
]
TAG = "v" + PACKAGE["version"]


def build_env() -> dict[str, str]:
    env = os.environ.copy()
    encoded = env.get("CARGO_ENCODED_RUSTFLAGS")
    flags = encoded.split("\x1f") if encoded else env.get("RUSTFLAGS", "").split()
    for path, label in [
        (Path.home(), "/user"),
        (Path(env.get("CARGO_HOME", Path.home() / ".cargo")), "/cargo"),
        (ROOT, "/leonidasub"),
    ]:
        flags.append(f"--remap-path-prefix={path.resolve()}={label}")
    env["CARGO_ENCODED_RUSTFLAGS"] = "\x1f".join(flags)
    return env


def build() -> None:
    subprocess.run(
        [
            "cargo",
            "build",
            "--locked",
            "--release",
            "--target-dir",
            "target",
            "-p",
            "leonida-asi",
            "-p",
            "leonida-pack",
            "-p",
            "leonida-render",
        ],
        cwd=ROOT,
        env=build_env(),
        check=True,
    )


@cache
def local_archive_ref() -> str:
    if not (ROOT / ".git").exists():
        return TAG
    try:
        refs = subprocess.run(
            ["git", "rev-parse", "HEAD", f"refs/tags/{TAG}^{{commit}}"],
            cwd=ROOT,
            capture_output=True,
            text=True,
            check=False,
        )
    except FileNotFoundError:
        return TAG
    if refs.returncode == 0:
        head, tagged = refs.stdout.splitlines()
        if head != tagged:
            return head
    return TAG


def archive_ref() -> str:
    ref = os.environ.get("GITHUB_REF", "")
    if ref.startswith("refs/tags/"):
        return TAG
    sha = os.environ.get("GITHUB_SHA", "")
    if ref and re.fullmatch(r"[0-9a-f]{40}", sha):
        return sha
    return local_archive_ref()


def portable_links(markdown: str, *, in_zip: bool) -> str:
    revision = archive_ref() if in_zip else TAG
    repo = PACKAGE["repository"]
    raw = repo.replace("https://github.com/", "https://raw.githubusercontent.com/")

    def rewrite(match: re.Match) -> str:
        prefix, url = match.groups()
        dest = urlsplit(url)
        path = dest.path.removeprefix("./")
        if (
            not path
            or dest.scheme
            or url.startswith("/")
            or (in_zip and path in CONTENTS)
        ):
            return match[0]
        image = prefix.startswith("!") or re.search(
            r"src(?:set)?\s*=", prefix, re.IGNORECASE
        )
        base = raw if image else f"{repo}/blob"
        return f"{prefix}{base}/{revision}/{url.removeprefix('./')}"

    return re.sub(
        r"""(!\[[^\]\n]*\]\(|\]\(|\b(?:src|srcset|href)\s*=\s*["'])([^"'\s)<>]+)""",
        rewrite,
        markdown,
        flags=re.IGNORECASE,
    )


@cache
def third_party_licenses() -> bytes:
    if __package__:
        from .third_party_licenses import licenses
    else:
        from third_party_licenses import licenses

    data = licenses()
    if not data.strip():
        raise ValueError("No third-party licenses found")
    return data


def payload(name: str) -> bytes:
    if name == LICENSES:
        return third_party_licenses()
    if name in BINS:
        return (ROOT / "target" / "release" / BINS[name]).read_bytes()
    data = (ROOT / FILES[name]).read_text("utf-8")
    if name.endswith(".bat"):
        data = data.replace("\n", "\r\n")
    if name.endswith(".md"):
        data = portable_links(data, in_zip=True)
    return data.encode("utf-8")


def validate(name: str, data: bytes) -> None:
    normalized = data.replace(b"\0", b"").replace(b"\\", b"/").lower()
    if re.search(rb"[a-z]:/+users/|/home/[^/]+/|/users/[^/]+/", normalized):
        raise ValueError(f"Local profile path in {name}")
    if name not in BINS:
        if data != payload(name):
            raise ValueError(f"Unexpected file contents in {name}")
        return
    pe = int.from_bytes(data[60:64], "little")
    if not data.startswith(b"MZ") or data[pe : pe + 6] != b"PE\0\0\x64\x86":
        raise ValueError(f"Expected Windows x64 PE in {name}")
    is_dll = bool(int.from_bytes(data[pe + 22 : pe + 24], "little") & 0x2000)
    marker = b"LeonidaSub=" if is_dll else b"LeonidaSub-Pack/"
    expected = re.escape(marker + PACKAGE["version"].encode()) + rb"(?![\d.])"
    if is_dll != name.endswith(".asi") or not re.search(expected, data):
        raise ValueError(f"Expected {name} {TAG}")


def checksum(path: Path) -> str:
    return f"{hashlib.sha256(path.read_bytes()).hexdigest()}  {ARCHIVE}\n"


def release_notes(changelog: str, *, publishing: bool) -> str:
    sections = re.split(r"^##[ \t]+([^\n]+)$", changelog, flags=re.MULTILINE)
    matches = [
        (heading, body.strip())
        for heading, body in zip(sections[1::2], sections[2::2])
        if heading.split(maxsplit=1)[:1] == [TAG]
    ]
    if len(matches) != 1 or not matches[0][1]:
        raise ValueError(f"Expected one non-empty CHANGELOG.md section for {TAG}")
    heading, body = matches[0]
    if publishing and not re.fullmatch(
        rf"{re.escape(TAG)} \(\d{{4}}-\d{{2}}-\d{{2}}\)", heading
    ):
        raise ValueError(f"Expected dated CHANGELOG.md heading for {TAG}")
    return portable_links(body, in_zip=False) + "\n"


def checked_archive(path: Path) -> zipfile.ZipFile:
    if path.name != ARCHIVE:
        raise ValueError(f"Expected {ARCHIVE}")
    data = path.read_bytes()
    expected = f"{hashlib.sha256(data).hexdigest()}  {ARCHIVE}\n"
    if path.with_name(SUMS).read_text("ascii") != expected:
        raise ValueError(f"SHA-256 mismatch for {path}")
    archive = zipfile.ZipFile(io.BytesIO(data))
    if sorted(archive.namelist()) != CONTENTS:
        archive.close()
        raise ValueError(f"Unexpected archive contents in {path}")
    return archive


def verify(directory: Path) -> None:
    with checked_archive(directory / ARCHIVE) as archive:
        for name in archive.namelist():
            validate(name, archive.read(name))


def package(directory: Path) -> None:
    directory.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=directory) as tmp:
        stage = Path(tmp)
        path = stage / ARCHIVE
        with zipfile.ZipFile(path, "w") as archive:
            for name in CONTENTS:
                info = zipfile.ZipInfo(name)
                info.create_system = 0
                info.external_attr = 0x20
                archive.writestr(
                    info, payload(name), zipfile.ZIP_DEFLATED, compresslevel=9
                )
        (stage / SUMS).write_text(checksum(path), encoding="ascii", newline="\n")
        verify(stage)
        for name in (ARCHIVE, SUMS):
            (stage / name).replace(directory / name)


def main() -> None:
    parser = argparse.ArgumentParser(
        description=f"Build the online installer and updater ZIP for LeonidaSub {TAG}."
    )
    parser.add_argument(
        "--verify-only",
        action="store_true",
        help="Check the existing updater ZIP without rebuilding",
    )
    parser.add_argument("--output", type=Path, default=ROOT / "target" / "dist")
    parser.add_argument("--notes-file", type=Path)
    args = parser.parse_args()
    ref = os.environ.get("GITHUB_REF", "")
    publishing = ref.startswith("refs/tags/")
    if publishing and ref != f"refs/tags/{TAG}":
        parser.error(f"Tag {ref} does not match Cargo version {TAG}")
    notes = release_notes(
        (ROOT / FILES["CHANGELOG.md"]).read_text("utf-8"), publishing=publishing
    )
    if not args.verify_only:
        build()
        package(args.output)
    verify(args.output)
    if not args.verify_only:
        if __package__:
            from .package_setup import package_installers
        else:
            from package_setup import package_installers

        package_installers(args.output)
    if args.notes_file:
        args.notes_file.write_text(notes, encoding="utf-8", newline="\n")
    print(f"Verified {TAG} in {args.output}")
    print(checksum(args.output / ARCHIVE).rstrip())


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    main()
