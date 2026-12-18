"""Usage: python scripts/package_setup.py [--offline-db build/installer-library/db]"""

import argparse
import hashlib
import json
import lzma
import shutil
import struct
import subprocess
import tempfile
from pathlib import Path

if __package__:
    from . import package_release as release
else:
    import package_release as release

ROOT = release.ROOT
MANIFESTS = ROOT / "crates/leonida-setup"
SETUP = "LeonidaSub-Setup-windows-x64.exe"
OFFLINE = "LeonidaSub-Offline-local-windows-x64.exe"


def members(kind):
    return (MANIFESTS / f"{kind}.txt").read_text("utf-8").splitlines()


def compress(directory, kind, paths):
    names = members(kind)
    if len(paths) != len(names):
        raise ValueError(f"Missing {kind} files")
    digest = hashlib.sha256()
    for name, path in zip(names, paths, strict=True):
        digest.update(name.encode())
        with path.open("rb") as stream:
            digest.update(hashlib.file_digest(stream, "sha256").digest())
    target = directory / f"{kind}.xz"
    checksum = target.with_suffix(".sha256")
    if target.is_file() and checksum.is_file():
        with target.open("rb") as stream:
            previous = hashlib.file_digest(stream, "sha256").hexdigest()
        if checksum.read_text("ascii") == digest.hexdigest() + previous:
            return target
    with tempfile.TemporaryDirectory(dir=directory) as tmp:
        staging = Path(tmp) / target.name
        with lzma.open(staging, "wb", preset=9 if kind == "library" else 6) as out:
            for name, path in zip(names, paths, strict=True):
                print(f"Packing {name}", flush=True)
                out.write(struct.pack("<Q", path.stat().st_size))
                with path.open("rb") as stream:
                    shutil.copyfileobj(stream, out, 1024 * 1024)
        with staging.open("rb") as stream:
            xz_hash = hashlib.file_digest(stream, "sha256").hexdigest()
        staging.replace(target)
        checksum.write_text(digest.hexdigest() + xz_hash, "ascii")
    print(f"{target.name}: {target.stat().st_size:,} bytes", flush=True)
    return target


def build(program, library, output):
    env = release.build_env()
    env.pop("LEONIDA_LIBRARY", None)
    env["LEONIDA_PROGRAM"] = str(program.resolve())
    if library:
        env["LEONIDA_LIBRARY"] = str(library.resolve())
    subprocess.run(
        [
            "cargo",
            "build",
            "--locked",
            "--release",
            "--target-dir",
            "target",
            "-p",
            "leonida-setup",
        ],
        cwd=ROOT,
        env=env,
        check=True,
    )
    binary = ROOT / "target/release/leonidasub-setup.exe"
    data = binary.read_bytes()
    pe = int.from_bytes(data[60:64], "little")
    if (
        not data.startswith(b"MZ")
        or data[pe : pe + 6] != b"PE\0\0\x64\x86"
        or data[pe + 92 : pe + 94] != b"\x02\x00"
        or b"Microsoft.Windows.Common-Controls" not in data
        or program.read_bytes() not in data
        or (library and library.read_bytes() not in data)
        or any(str(p).encode() in data for p in (ROOT, Path.home()))
    ):
        raise ValueError("Invalid Windows setup binary or private build path")
    with tempfile.TemporaryDirectory(dir=output.parent) as tmp:
        stage = Path(tmp) / output.name
        stage.write_bytes(data)
        report = Path(tmp) / "version.json"
        subprocess.run(
            [stage, "--version", "--report", report],
            check=True,
            timeout=30,
        )
        info = json.loads(report.read_bytes())
        if info != {"version": release.PACKAGE["version"], "offline": bool(library)}:
            raise ValueError("Setup version or variant mismatch")
        stage.replace(output)
    line = f"{hashlib.sha256(data).hexdigest()}  {output.name}"
    output.with_suffix(".exe.sha256").write_text(line + "\n", "ascii", newline="\n")
    print(f"{output} ({len(data):,} bytes)\n{line}")


def package_installers(output: Path, offline_db: Path | None = None):
    cache = ROOT / "target/setup-cache"
    cache.mkdir(parents=True, exist_ok=True)
    with (
        release.checked_archive(output / release.ARCHIVE) as archive,
        tempfile.TemporaryDirectory(dir=cache) as tmp,
    ):
        paths = [
            Path(archive.extract(Path(name).name, tmp)) for name in members("program")
        ]
        program = compress(cache, "program", paths)
    build(program, None, output / SETUP)
    if offline_db:
        library = compress(
            cache, "library", [offline_db / n for n in members("library")]
        )
        private = ROOT / "target/local-only"
        private.mkdir(parents=True, exist_ok=True)
        build(program, library, private / OFFLINE)


def main():
    parser = argparse.ArgumentParser(
        description="Build the Windows installer and optional local offline edition."
    )
    parser.add_argument("--offline-db", type=Path)
    parser.add_argument("--output", type=Path, default=ROOT / "target/dist")
    parser.add_argument(
        "--from-zip",
        action="store_true",
        help="Reuse an already built release ZIP in --output",
    )
    args = parser.parse_args()
    if not args.from_zip:
        release.build()
        release.package(args.output)
    release.verify(args.output)
    package_installers(args.output, args.offline_db)


if __name__ == "__main__":
    main()
