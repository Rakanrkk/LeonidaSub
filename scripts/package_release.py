"""Usage: python scripts/package_release.py [--platform windows-x64|linux-x64|macos-arm64] [--verify-only] [--merge-sums] [--asi-path PATH] [--output target/dist] [--notes-file PATH]"""

import argparse
import gzip
import hashlib
import io
import json
import os
import re
import subprocess
import sys
import tarfile
import tempfile
import tomllib
import zipfile
from functools import cache
from pathlib import Path
from urllib.parse import urlsplit

ROOT = Path(__file__).resolve().parents[1]
ARCHIVE = "LeonidaSub-windows-x64.zip"
VICEHOOK_MOD = "LeonidaSub-vicehook-mod.zip"
VISE_VMOD = "LeonidaSub-vise.vmod"
LINUX_ARCHIVE = "LeonidaSub-linux-x64.tar.gz"
MACOS_ARCHIVE = "LeonidaSub-macos-arm64.zip"
INSTALL_SH = "install.sh"
SUMS = "SHA256SUMS.txt"
LICENSES = "THIRD-PARTY-LICENSES.txt"

PLATFORMS = ("windows-x64", "linux-x64", "macos-arm64")

BINS = {
    "LeonidaSub.asi": "LeonidaSub.dll",
    "leonidasub-pack.exe": "leonidasub-pack.exe",
}
FILES = {
    "LeonidaSub.toml": "LeonidaSub.example.toml",
    "LeonidaSub.example.toml": "LeonidaSub.example.toml",
    "install-subtitles.bat": "scripts/install-subtitles.bat",
    "update-leonidasub.bat": "scripts/update-leonidasub.bat",
    "llms.txt": "llms.txt",
    "LICENSE": "LICENSE",
    "NOTICE.md": "NOTICE.md",
    "README.md": "README.md",
    "README.zh-CN.md": "README.zh-CN.md",
    "CHANGELOG.md": "CHANGELOG.md",
}
CONTENTS = sorted({*BINS, *FILES, LICENSES})

LINUX_BINS = {
    "leonidasub-pack": "leonidasub-pack",
    "leonidasub-setup": "leonidasub-setup",
}
LINUX_FILES = {
    "install.sh": "install.sh",
    "llms.txt": "llms.txt",
    "LeonidaSub.example.toml": "LeonidaSub.example.toml",
    "LICENSE": "LICENSE",
    "NOTICE.md": "NOTICE.md",
}
LINUX_PENGVIN_SO = "pengvin/leonidasub/libleonidasub_pengvin.so"
LINUX_PENGVIN_TOML = "pengvin/leonidasub/mod.toml"
LINUX_EXECUTABLES = {"leonidasub-pack", "leonidasub-setup", "install.sh", LINUX_PENGVIN_SO}

MACOS_BINS = {
    "leonidasub-pack": "leonidasub-pack",
    "leonidasub-setup": "leonidasub-setup",
}
MACOS_FILES = {
    "Install LeonidaSub.command": "scripts/Install LeonidaSub.command",
    "install.sh": "install.sh",
    "llms.txt": "llms.txt",
    "LeonidaSub.example.toml": "LeonidaSub.example.toml",
    "LICENSE": "LICENSE",
    "NOTICE.md": "NOTICE.md",
}
MACOS_EXECUTABLES = {
    "Install LeonidaSub.command",
    "leonidasub-pack",
    "leonidasub-setup",
    "install.sh",
}

VICEHOOK_MOD_ENTRIES = ["asi/LeonidaSub.asi", "vicemod.json"]
VISE_VMOD_ENTRIES = ["plugins/LeonidaSub.asi", "vmod.json"]
VMOD_ALLOWED_KEYS = frozenset(
    {
        "author",
        "depends",
        "files",
        "id",
        "min_vise_version",
        "name",
        "schema",
        "version",
    }
)
VICEMOD_REQUIRED_KEYS = frozenset(
    {"id", "name", "version", "author", "game_build", "needs"}
)

KNOWN_SUM_ASSETS = (
    "LeonidaSub-Setup-windows-x64.exe",
    ARCHIVE,
    VICEHOOK_MOD,
    VISE_VMOD,
    LINUX_ARCHIVE,
    MACOS_ARCHIVE,
    INSTALL_SH,
)

PRIVATE_PATH_RE = re.compile(
    rb"(?:[a-z]:/+users/|/(?:home|users)/)[^/\x00-\x1f:?*\"<>|]+/"
)

WORKSPACE = tomllib.loads((ROOT / "Cargo.toml").read_text("utf-8"))["workspace"]
PACKAGE = WORKSPACE["package"]
TAG = "v" + PACKAGE["version"]


def has_pengvin_crate() -> bool:
    return (ROOT / "crates" / "leonida-pengvin" / "Cargo.toml").is_file()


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


def build(platform: str = "windows-x64") -> None:
    if platform == "windows-x64":
        crates = ["leonida-asi", "leonida-pack", "leonida-render"]
    elif platform == "linux-x64":
        crates = ["leonida-pack", "leonida-setup"]
        if has_pengvin_crate():
            crates.append("leonida-pengvin")
    elif platform == "macos-arm64":
        crates = ["leonida-pack", "leonida-setup"]
    else:
        raise ValueError(f"Unsupported platform: {platform}")
    cmd = [
        "cargo",
        "build",
        "--locked",
        "--release",
        "--target-dir",
        "target",
    ]
    for crate in crates:
        cmd.extend(["-p", crate])
    subprocess.run(cmd, cwd=ROOT, env=build_env(), check=True)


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
def third_party_licenses(platform: str = "windows-x64") -> bytes:
    if __package__:
        from .third_party_licenses import licenses
    else:
        from third_party_licenses import licenses

    if platform == "windows-x64":
        data = licenses()
    elif platform == "linux-x64":
        pkgs = ("leonida-pack", "leonida-setup")
        if has_pengvin_crate():
            pkgs = (*pkgs, "leonida-pengvin")
        data = licenses(
            target="x86_64-unknown-linux-gnu",
            packages=pkgs,
            header="Linux x64 (x86_64-unknown-linux-gnu) | leonidasub-pack, leonidasub-setup and PengVIn plugin",
        )
    elif platform == "macos-arm64":
        data = licenses(
            target="aarch64-apple-darwin",
            packages=("leonida-pack", "leonida-setup"),
            header="macOS arm64 (aarch64-apple-darwin) | leonidasub-pack and leonidasub-setup",
        )
    else:
        raise ValueError(f"Unsupported platform: {platform}")
    if not data.strip():
        raise ValueError("No third-party licenses found")
    return data


def _check_no_private_paths(name: str, data: bytes) -> None:
    normalized = data.replace(b"\0", b"").replace(b"\\", b"/").lower()
    if PRIVATE_PATH_RE.search(normalized):
        raise ValueError(f"Local profile path in {name}")


def _validate_pe_x64(name: str, data: bytes) -> None:
    if len(data) < 64:
        raise ValueError(f"Expected Windows x64 PE in {name}")
    pe = int.from_bytes(data[60:64], "little")
    if not data.startswith(b"MZ") or data[pe : pe + 6] != b"PE\0\0\x64\x86":
        raise ValueError(f"Expected Windows x64 PE in {name}")
    is_dll = bool(int.from_bytes(data[pe + 22 : pe + 24], "little") & 0x2000)
    marker = b"LeonidaSub=" if is_dll else b"LeonidaSub-Pack/"
    expected = re.escape(marker + PACKAGE["version"].encode()) + rb"(?![\d.])"
    if is_dll != name.endswith(".asi") or not re.search(expected, data):
        raise ValueError(f"Expected {name} {TAG}")


def _validate_elf_x64(name: str, data: bytes) -> None:
    # ELF magic, 64-bit (2), little-endian (1), x86_64 e_machine (0x3e)
    if (
        len(data) < 20
        or data[:4] != b"\x7fELF"
        or data[4] != 2
        or data[5] != 1
        or int.from_bytes(data[18:20], "little") != 0x3E
    ):
        raise ValueError(f"Expected Linux x86_64 ELF in {name}")


def _validate_macho(name: str, data: bytes) -> None:
    # 64-bit Mach-O little-endian (0xfeedfacf -> cf fa ed fe) or Fat/Universal
    valid_magics = (
        b"\xcf\xfa\xed\xfe",
        b"\xfe\xed\xfa\xcf",
        b"\xca\xfe\xba\xbe",
        b"\xbe\xba\xfe\xca",
    )
    if len(data) < 4 or data[:4] not in valid_magics:
        raise ValueError(f"Expected Mach-O binary in {name}")


def payload(name: str) -> bytes:
    if name == LICENSES:
        return third_party_licenses("windows-x64")
    if name in BINS:
        return (ROOT / "target" / "release" / BINS[name]).read_bytes()
    data = (ROOT / FILES[name]).read_text("utf-8")
    if name.endswith(".bat"):
        data = data.replace("\n", "\r\n")
    if name.endswith(".md"):
        data = portable_links(data, in_zip=True)
    return data.encode("utf-8")


def unix_text_payload(rel_path: str) -> bytes:
    text = (ROOT / rel_path).read_text("utf-8").replace("\r\n", "\n")
    return text.encode("utf-8")


def validate(name: str, data: bytes) -> None:
    _check_no_private_paths(name, data)
    if name not in BINS:
        if data != payload(name):
            raise ValueError(f"Unexpected file contents in {name}")
        return
    _validate_pe_x64(name, data)


def vicemod_manifest() -> bytes:
    obj = {
        "id": "leonidasub",
        "name": "LeonidaSub",
        "version": PACKAGE["version"],
        "author": "Rakanrkk",
        "game_build": "1.0.2.1",
        "needs": {"vicehook": "0.15.0"},
    }
    return (json.dumps(obj, indent=2) + "\n").encode("utf-8")


def vmod_manifest(asi_bytes: bytes) -> bytes:
    digest = hashlib.sha256(asi_bytes).hexdigest()
    obj = {
        "author": "Rakanrkk",
        "depends": [],
        "files": {"plugins/LeonidaSub.asi": digest},
        "id": "leonidasub",
        "min_vise_version": "0.7.1",
        "name": "LeonidaSub",
        "schema": "vise.vmod.v1",
        "version": PACKAGE["version"],
    }
    return (json.dumps(obj, indent=2) + "\n").encode("utf-8")


def parse_checksums(text: str) -> dict[str, str]:
    entries: dict[str, str] = {}
    for line in text.splitlines():
        if not line.strip():
            continue
        match = re.fullmatch(r"([0-9a-f]{64})  ([^\s/\\]+)", line)
        if not match:
            raise ValueError(f"Invalid SHA256SUMS.txt line: {line!r}")
        digest, name = match.groups()
        if name in entries:
            raise ValueError(f"Duplicate SHA256SUMS.txt entry for {name}")
        entries[name] = digest
    return entries


def format_checksums(directory: Path, names: list[str] | tuple[str, ...]) -> str:
    lines = []
    for name in sorted(names):
        path = directory / name
        digest = hashlib.sha256(path.read_bytes()).hexdigest()
        lines.append(f"{digest}  {name}\n")
    return "".join(lines)


def write_checksums(directory: Path, names: list[str] | tuple[str, ...] | None = None) -> str:
    if names is None:
        names = [name for name in KNOWN_SUM_ASSETS if (directory / name).is_file()]
    if not names:
        raise ValueError(f"No release assets found in {directory}")
    content = format_checksums(directory, names)
    (directory / SUMS).write_text(content, encoding="ascii", newline="\n")
    return content


def checksum(path: Path) -> str:
    return f"{hashlib.sha256(path.read_bytes()).hexdigest()}  {path.name}\n"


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
    actual = hashlib.sha256(data).hexdigest()
    sums = parse_checksums(path.with_name(SUMS).read_text("ascii"))
    if sums.get(ARCHIVE) != actual:
        raise ValueError(f"SHA-256 mismatch for {path}")
    archive = zipfile.ZipFile(io.BytesIO(data))
    if sorted(archive.namelist()) != CONTENTS:
        archive.close()
        raise ValueError(f"Unexpected archive contents in {path}")
    return archive


def verify_vicehook_mod(path: Path, expected_asi: bytes | None = None) -> None:
    with zipfile.ZipFile(path) as archive:
        if sorted(archive.namelist()) != VICEHOOK_MOD_ENTRIES:
            raise ValueError(
                f"{path.name} must contain only {VICEHOOK_MOD_ENTRIES}, got {sorted(archive.namelist())}"
            )
        manifest_raw = archive.read("vicemod.json")
        _check_no_private_paths("vicemod.json", manifest_raw)
        manifest = json.loads(manifest_raw.decode("utf-8"))
        if not isinstance(manifest, dict) or set(manifest.keys()) != VICEMOD_REQUIRED_KEYS:
            raise ValueError(f"Unexpected keys in vicemod.json: {sorted(manifest.keys()) if isinstance(manifest, dict) else manifest}")
        if (
            manifest["id"] != "leonidasub"
            or manifest["name"] != "LeonidaSub"
            or manifest["version"] != PACKAGE["version"]
            or manifest["author"] != "Rakanrkk"
            or manifest["game_build"] != "1.0.2.1"
            or manifest["needs"] != {"vicehook": "0.15.0"}
        ):
            raise ValueError("Invalid vicemod.json metadata")
        asi = archive.read("asi/LeonidaSub.asi")
        _check_no_private_paths("asi/LeonidaSub.asi", asi)
        _validate_pe_x64("LeonidaSub.asi", asi)
        if expected_asi is not None and asi != expected_asi:
            raise ValueError("asi/LeonidaSub.asi does not match LeonidaSub-windows-x64.zip")


def verify_vise_vmod(path: Path, expected_asi: bytes | None = None) -> None:
    with zipfile.ZipFile(path) as archive:
        if sorted(archive.namelist()) != VISE_VMOD_ENTRIES:
            raise ValueError(
                f"{path.name} must contain only {VISE_VMOD_ENTRIES}, got {sorted(archive.namelist())}"
            )
        manifest_raw = archive.read("vmod.json")
        _check_no_private_paths("vmod.json", manifest_raw)
        manifest = json.loads(manifest_raw.decode("utf-8"))
        if not isinstance(manifest, dict) or set(manifest.keys()) != VMOD_ALLOWED_KEYS:
            raise ValueError(
                f"vmod.json must contain strictly {sorted(VMOD_ALLOWED_KEYS)}, got {sorted(manifest.keys()) if isinstance(manifest, dict) else manifest}"
            )
        asi = archive.read("plugins/LeonidaSub.asi")
        _check_no_private_paths("plugins/LeonidaSub.asi", asi)
        _validate_pe_x64("LeonidaSub.asi", asi)
        if expected_asi is not None and asi != expected_asi:
            raise ValueError("plugins/LeonidaSub.asi does not match LeonidaSub-windows-x64.zip")
        asi_sha = hashlib.sha256(asi).hexdigest()
        if (
            manifest["author"] != "Rakanrkk"
            or manifest["depends"] != []
            or manifest["files"] != {"plugins/LeonidaSub.asi": asi_sha}
            or manifest["id"] != "leonidasub"
            or manifest["min_vise_version"] != "0.7.1"
            or manifest["name"] != "LeonidaSub"
            or manifest["schema"] != "vise.vmod.v1"
            or manifest["version"] != PACKAGE["version"]
        ):
            raise ValueError("Invalid vmod.json metadata or SHA-256")


def verify_linux_archive(path: Path, *, check_sums: bool = False) -> None:
    data = path.read_bytes()
    if check_sums:
        sums = parse_checksums(path.with_name(SUMS).read_text("ascii"))
        if sums.get(path.name) != hashlib.sha256(data).hexdigest():
            raise ValueError(f"SHA-256 mismatch for {path}")
    required = {*LINUX_BINS, *LINUX_FILES, LICENSES}
    optional = {LINUX_PENGVIN_SO, LINUX_PENGVIN_TOML, "LeonidaSub.asi"}
    with tarfile.open(fileobj=io.BytesIO(data), mode="r:gz") as tar:
        members = tar.getmembers()
        names = [m.name for m in members]
        if len(names) != len(set(names)):
            raise ValueError(f"Duplicate entries in {path.name}")
        name_set = set(names)
        missing = required - name_set
        extra = name_set - required - optional
        if missing or extra:
            raise ValueError(
                f"Unexpected entries in {path.name}: missing={sorted(missing)}, extra={sorted(extra)}"
            )
        if (LINUX_PENGVIN_SO in name_set) != (LINUX_PENGVIN_TOML in name_set):
            raise ValueError(f"Incomplete PengVIn bundle in {path.name}")
        for member in members:
            extracted = tar.extractfile(member)
            if extracted is None:
                raise ValueError(f"Expected regular file for {member.name} in {path.name}")
            content = extracted.read()
            _check_no_private_paths(member.name, content)
            if member.name in LINUX_EXECUTABLES:
                if (member.mode & 0o777) != 0o755:
                    raise ValueError(
                        f"Expected mode 0o755 for {member.name}, got {oct(member.mode & 0o777)}"
                    )
            if member.name in LINUX_BINS or member.name == LINUX_PENGVIN_SO:
                _validate_elf_x64(member.name, content)
            elif member.name == "LeonidaSub.asi":
                _validate_pe_x64("LeonidaSub.asi", content)
            elif member.name == "install.sh":
                if b"\r\n" in content:
                    raise ValueError("install.sh must use LF line endings")


def verify_macos_archive(path: Path, *, check_sums: bool = False) -> None:
    data = path.read_bytes()
    if check_sums:
        sums = parse_checksums(path.with_name(SUMS).read_text("ascii"))
        if sums.get(path.name) != hashlib.sha256(data).hexdigest():
            raise ValueError(f"SHA-256 mismatch for {path}")
    required = {*MACOS_BINS, *MACOS_FILES, LICENSES}
    optional = {"LeonidaSub.asi"}
    with zipfile.ZipFile(io.BytesIO(data)) as archive:
        names = archive.namelist()
        if len(names) != len(set(names)):
            raise ValueError(f"Duplicate entries in {path.name}")
        name_set = set(names)
        missing = required - name_set
        extra = name_set - required - optional
        if missing or extra:
            raise ValueError(
                f"Unexpected entries in {path.name}: missing={sorted(missing)}, extra={sorted(extra)}"
            )
        for info in archive.infolist():
            content = archive.read(info.filename)
            _check_no_private_paths(info.filename, content)
            unix_mode = (info.external_attr >> 16) & 0o777
            if info.filename in MACOS_EXECUTABLES:
                if info.create_system != 3 or unix_mode != 0o755:
                    raise ValueError(
                        f"Expected Unix 0o755 for {info.filename}, got create_system={info.create_system}, mode={oct(unix_mode)}"
                    )
            if info.filename in MACOS_BINS:
                _validate_macho(info.filename, content)
            elif info.filename == "LeonidaSub.asi":
                _validate_pe_x64("LeonidaSub.asi", content)
            elif info.filename in ("install.sh", "Install LeonidaSub.command"):
                if b"\r\n" in content:
                    raise ValueError(f"{info.filename} must use LF line endings")


def verify(directory: Path, platform: str = "windows-x64") -> None:
    if platform == "windows-x64":
        sums = parse_checksums((directory / SUMS).read_text("ascii"))
        with checked_archive(directory / ARCHIVE) as archive:
            for name in archive.namelist():
                validate(name, archive.read(name))
            asi_bytes = archive.read("LeonidaSub.asi")
        for extra_name in (VICEHOOK_MOD, VISE_VMOD, INSTALL_SH):
            extra_path = directory / extra_name
            if not extra_path.is_file():
                raise ValueError(f"Missing release asset: {extra_name}")
            actual = hashlib.sha256(extra_path.read_bytes()).hexdigest()
            if sums.get(extra_name) != actual:
                raise ValueError(f"SHA-256 mismatch for {extra_path}")
        verify_vicehook_mod(directory / VICEHOOK_MOD, expected_asi=asi_bytes)
        verify_vise_vmod(directory / VISE_VMOD, expected_asi=asi_bytes)
        install_sh_data = (directory / INSTALL_SH).read_bytes()
        _check_no_private_paths(INSTALL_SH, install_sh_data)
        if install_sh_data != unix_text_payload(INSTALL_SH):
            raise ValueError(f"Unexpected file contents in {INSTALL_SH}")
    elif platform == "linux-x64":
        verify_linux_archive(directory / LINUX_ARCHIVE, check_sums=True)
    elif platform == "macos-arm64":
        verify_macos_archive(directory / MACOS_ARCHIVE, check_sums=True)
    else:
        raise ValueError(f"Unsupported platform: {platform}")


def _write_win_zip(path: Path, items: list[tuple[str, bytes]]) -> None:
    with zipfile.ZipFile(path, "w") as archive:
        for name, data in items:
            info = zipfile.ZipInfo(name)
            info.create_system = 0
            info.external_attr = 0x20
            archive.writestr(info, data, zipfile.ZIP_DEFLATED, compresslevel=9)


def package_windows(directory: Path) -> None:
    directory.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=directory) as tmp:
        stage = Path(tmp)
        asi_bytes = payload("LeonidaSub.asi")
        _write_win_zip(stage / ARCHIVE, [(name, payload(name)) for name in CONTENTS])
        _write_win_zip(
            stage / VICEHOOK_MOD,
            [
                ("asi/LeonidaSub.asi", asi_bytes),
                ("vicemod.json", vicemod_manifest()),
            ],
        )
        _write_win_zip(
            stage / VISE_VMOD,
            [
                ("plugins/LeonidaSub.asi", asi_bytes),
                ("vmod.json", vmod_manifest(asi_bytes)),
            ],
        )
        (stage / INSTALL_SH).write_bytes(unix_text_payload(INSTALL_SH))
        write_checksums(stage, [ARCHIVE, VICEHOOK_MOD, VISE_VMOD, INSTALL_SH])
        verify(stage, platform="windows-x64")
        for name in (ARCHIVE, VICEHOOK_MOD, VISE_VMOD, INSTALL_SH, SUMS):
            (stage / name).replace(directory / name)


def package_linux(
    directory: Path,
    *,
    asi_path: Path | None = None,
    pengvin_so: Path | None = None,
) -> None:
    directory.mkdir(parents=True, exist_ok=True)
    entries: dict[str, bytes] = {}
    for name, src in LINUX_BINS.items():
        entries[name] = (ROOT / "target" / "release" / src).read_bytes()
    for name, rel in LINUX_FILES.items():
        entries[name] = unix_text_payload(rel)
    entries[LICENSES] = third_party_licenses("linux-x64")

    so_path = pengvin_so or (ROOT / "target" / "release" / "libleonidasub_pengvin.so")
    mod_toml = ROOT / "crates" / "leonida-pengvin" / "mod.toml"
    if so_path.is_file() and mod_toml.is_file():
        entries[LINUX_PENGVIN_SO] = so_path.read_bytes()
        entries[LINUX_PENGVIN_TOML] = unix_text_payload("crates/leonida-pengvin/mod.toml")
    elif has_pengvin_crate():
        missing = [str(p) for p in (so_path, mod_toml) if not p.is_file()]
        raise FileNotFoundError(f"Missing PengVIn plugin files: {', '.join(missing)}")
    if asi_path is not None:
        if not asi_path.is_file():
            raise FileNotFoundError(f"Missing LeonidaSub.asi at {asi_path}")
        entries["LeonidaSub.asi"] = asi_path.read_bytes()

    with tempfile.TemporaryDirectory(dir=directory) as tmp:
        stage = Path(tmp)
        archive_path = stage / LINUX_ARCHIVE
        with (
            archive_path.open("wb") as raw_out,
            gzip.GzipFile(filename="", mode="wb", fileobj=raw_out, mtime=0) as gz,
            tarfile.open(fileobj=gz, mode="w") as tar,
        ):
            for name in sorted(entries):
                data = entries[name]
                info = tarfile.TarInfo(name=name)
                info.size = len(data)
                info.mode = 0o755 if name in LINUX_EXECUTABLES else 0o644
                info.mtime = 0
                info.uid = 0
                info.gid = 0
                info.uname = ""
                info.gname = ""
                tar.addfile(info, io.BytesIO(data))
        write_checksums(stage, [LINUX_ARCHIVE])
        verify(stage, platform="linux-x64")
        for name in (LINUX_ARCHIVE, SUMS):
            (stage / name).replace(directory / name)


def package_macos(directory: Path, *, asi_path: Path | None = None) -> None:
    directory.mkdir(parents=True, exist_ok=True)
    entries: dict[str, bytes] = {}
    for name, src in MACOS_BINS.items():
        entries[name] = (ROOT / "target" / "release" / src).read_bytes()
    for name, rel in MACOS_FILES.items():
        entries[name] = unix_text_payload(rel)
    entries[LICENSES] = third_party_licenses("macos-arm64")
    if asi_path is not None:
        if not asi_path.is_file():
            raise FileNotFoundError(f"Missing LeonidaSub.asi at {asi_path}")
        entries["LeonidaSub.asi"] = asi_path.read_bytes()

    with tempfile.TemporaryDirectory(dir=directory) as tmp:
        stage = Path(tmp)
        archive_path = stage / MACOS_ARCHIVE
        with zipfile.ZipFile(archive_path, "w") as archive:
            for name in sorted(entries):
                info = zipfile.ZipInfo(name)
                info.create_system = 3
                mode = 0o100755 if name in MACOS_EXECUTABLES else 0o100644
                info.external_attr = mode << 16
                archive.writestr(
                    info, entries[name], zipfile.ZIP_DEFLATED, compresslevel=9
                )
        write_checksums(stage, [MACOS_ARCHIVE])
        verify(stage, platform="macos-arm64")
        for name in (MACOS_ARCHIVE, SUMS):
            (stage / name).replace(directory / name)


def package(
    directory: Path,
    platform: str = "windows-x64",
    *,
    asi_path: Path | None = None,
) -> None:
    if platform == "windows-x64":
        package_windows(directory)
    elif platform == "linux-x64":
        package_linux(directory, asi_path=asi_path)
    elif platform == "macos-arm64":
        package_macos(directory, asi_path=asi_path)
    else:
        raise ValueError(f"Unsupported platform: {platform}")


def main() -> None:
    parser = argparse.ArgumentParser(
        description=f"Build release archives for LeonidaSub {TAG}."
    )
    parser.add_argument(
        "--platform",
        choices=PLATFORMS,
        default="windows-x64",
        help="Target platform to build and package (default: windows-x64)",
    )
    parser.add_argument(
        "--verify-only",
        action="store_true",
        help="Check the existing release archives without rebuilding",
    )
    parser.add_argument(
        "--merge-sums",
        action="store_true",
        help="Generate unified SHA256SUMS.txt for all release assets in --output",
    )
    parser.add_argument(
        "--asi-path",
        type=Path,
        help="Optional path to LeonidaSub.asi to bundle into linux-x64 / macos-arm64 archives",
    )
    parser.add_argument("--output", type=Path, default=ROOT / "target" / "dist")
    parser.add_argument("--notes-file", type=Path)
    args = parser.parse_args()
    ref = os.environ.get("GITHUB_REF", "")
    publishing = ref.startswith("refs/tags/")
    if publishing and ref != f"refs/tags/{TAG}":
        parser.error(f"Tag {ref} does not match Cargo version {TAG}")
    if args.merge_sums:
        content = write_checksums(args.output)
        print(f"Merged {SUMS} in {args.output}")
        print(content.rstrip())
        return
    notes = release_notes(
        (ROOT / FILES["CHANGELOG.md"]).read_text("utf-8"), publishing=publishing
    )
    if not args.verify_only:
        build(args.platform)
        package(args.output, platform=args.platform, asi_path=args.asi_path)
    verify(args.output, platform=args.platform)
    if not args.verify_only and args.platform == "windows-x64":
        if __package__:
            from .package_setup import package_installers
        else:
            from package_setup import package_installers

        package_installers(args.output)
        write_checksums(args.output)
    if args.notes_file:
        args.notes_file.parent.mkdir(parents=True, exist_ok=True)
        args.notes_file.write_text(notes, encoding="utf-8", newline="\n")
    print(f"Verified {TAG} ({args.platform}) in {args.output}")
    sums_path = args.output / SUMS
    if sums_path.is_file():
        print(sums_path.read_text("ascii").rstrip())


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    main()
