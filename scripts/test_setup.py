"""Usage: python scripts/test_setup.py SETUP_EXE [--release-dir DIR] [--fetch | --fetch-recovery | --db COMPLETE_LIBRARY]"""

import argparse
import hashlib
import json
import os
import shutil
import subprocess
import tempfile
import time
import tomllib
from pathlib import Path

if __package__:
    from . import package_setup as package
    from .smoke_asi import synthetic_pack
else:
    import package_setup as package
    from smoke_asi import synthetic_pack


def require(ok, detail):
    if not ok:
        raise AssertionError(detail)


def state(directory):
    files = {}
    for path in directory.rglob("*"):
        stat = path.stat()
        files[path.relative_to(directory)] = stat.st_size, stat.st_mtime_ns
    return files


def exercise(exe, temp, release_dir, db=None, fetch=False, recovery=False):
    report = temp / "result.json"
    env = dict(os.environ, LOCALAPPDATA=str(temp / "profile"))
    cache = temp / "profile/LeonidaSub/downloads"

    def run(*args, ok=True):
        require(
            args[0] == "--dir" and args[1].resolve().is_relative_to(temp.resolve()),
            args,
        )
        report.unlink(missing_ok=True)
        before = state(layer) if "--check" in args else None
        result = subprocess.run(
            [exe, "--silent", *args, "--report", report],
            cwd=temp,
            env=env,
            check=False,
            capture_output=True,
            creationflags=subprocess.CREATE_NO_WINDOW,
            timeout=1800,
        )
        require(report.is_file(), (args, result.returncode, result.stderr[-1500:]))
        info = json.loads(report.read_bytes())
        require(
            result.returncode == (0 if ok else 1) and info.get("ok") is ok, (args, info)
        )
        if before is not None:
            require(state(layer) == before, f"--check changed {layer}")
        if ok:
            require(info["version"] == package.release.PACKAGE["version"], info)
            require(info["check"] is ("--check" in args), info)
            require(Path(info["mods"]).samefile(mods), info)
            require(Path(info["game"]).samefile(game), info)
        else:
            require(info.get("error"), info)
        return info

    def record(version, names):
        receipt.write_text(
            json.dumps(
                {
                    "product": "LeonidaSub",
                    "schema": 1,
                    "version": version,
                    "sha256": {
                        name: hashlib.sha256((mods / name).read_bytes()).hexdigest()
                        for name in names
                    },
                }
            ),
            encoding="utf-8",
        )

    game = temp / "游戏 GTA VI"
    game.mkdir()
    game_exe = game / "game_scarlett_master.exe"
    game_exe.touch()
    layer = temp / "Larp"
    mods = layer / "mods"
    mods.mkdir(parents=True)
    (layer / "game-dir.txt").write_text(str(game), encoding="utf-8")
    receipt = mods / "LeonidaSub.install.json"
    hook = mods / "ViceHook.dll"
    run("--dir", mods, ok=False)
    hook.write_bytes(b"MZ")
    run("--dir", mods, "--check", ok=False)
    subprocess.run(
        [
            "rustc",
            "--edition=2021",
            "--crate-type=cdylib",
            package.ROOT / "scripts/fixtures/vicehook.rs",
            "-o",
            hook.name,
        ],
        cwd=mods,
        check=True,
    )
    original = hook.read_bytes()
    bogdy = temp / "profile/VIctoryBogdy"
    launcher = bogdy / "launcher"
    launcher.mkdir(parents=True)
    versions = temp / "自定义 版本"
    engine = versions / "v3.1.1"
    active = engine / "mods"
    active.mkdir(parents=True)
    (engine / "victory-amd.exe").touch()
    shutil.copyfile(hook, active / hook.name)
    (launcher / "config.json").write_text(
        json.dumps({"install_dir": str(versions), "selected": engine.name, "game_dir": str(game)}),
        encoding="utf-8",
    )
    old = bogdy / "mods/menu-bogdy"
    old_db = synthetic_pack(old / "LeonidaSub/db")
    for channel in ("radio", "npc"):
        shutil.copytree(old_db / "music", old_db / channel)
    shutil.copyfile(hook, old / hook.name)
    old_state = state(old)
    run("--dir", old, "--check", ok=False)
    mods = active
    config = active / "LeonidaSub.toml"
    config.write_text("[general]\nlanguage = 'zh-Hans' # keep\n", encoding="utf-8")
    saved = config.read_bytes()
    probe = run("--dir", bogdy, "--check")
    require(probe["action"] == "migrate", probe)
    require(not (active / "LeonidaSub").exists(), probe)
    result = run("--dir", bogdy)
    require(result["action"] == "migrate", result)
    require(Path(result["db"]).samefile(active / "LeonidaSub/db"), result)
    require(state(old) == old_state and config.read_bytes() == saved, "source library or TOML changed")
    require(run("--dir", bogdy, "--check")["action"] == "reuse", "missed migrated library")
    mods = layer / "mods"
    print("Bogdy custom engine and cached library migration passed.", flush=True)
    other = game / "mods"
    other.mkdir()
    shutil.copyfile(hook, other / hook.name)
    run("--dir", temp, ok=False)
    require(list(temp.rglob("LeonidaSub.asi")) == [active / "LeonidaSub.asi"], "ambiguous target modified")
    plan = run("--dir", layer, "--check")
    require(plan["action"] in {"fetch", "extract"}, plan)
    incomplete = mods / "LeonidaSub/db/music"
    incomplete.mkdir(parents=True)
    (incomplete / "tracks.sqlite").write_bytes(b"damaged")
    repair = run("--dir", mods, "--check")
    require(repair["action"] == plan["action"], repair)
    require(Path(repair["db"]) != incomplete.parent, repair)
    run("--dir", mods, "--db", incomplete.parent, ok=False)
    require(
        (incomplete / "tracks.sqlite").read_bytes() == b"damaged", "lost partial data"
    )
    config = mods / "LeonidaSub.toml"
    config.write_bytes(b"[general\n")
    run("--dir", mods, ok=False)
    require(config.read_bytes() == b"[general\n", "lost invalid user configuration")
    config.unlink()
    print("Discovery, ambiguity, damaged data and read-only checks passed.", flush=True)
    automatic = db is None and plan["action"] == "fetch" and not fetch
    if automatic:
        db = synthetic_pack(game / "tools/GameSubOverlay/db/GameSub")
        for channel in ("radio", "npc"):
            shutil.copytree(db / "music", db / channel)
        metadata = db / "police/police-metadata.sqlite"
        valid = metadata.read_bytes()
        metadata.write_bytes(b"broken")
        run("--dir", mods, "--db", db, ok=False)
        require(
            run("--dir", mods, "--check")["action"] == "fetch", "reused broken metadata"
        )
        require(
            not (mods / "LeonidaSub.asi").exists(), "installed with invalid metadata"
        )
        metadata.write_bytes(valid)
        require(
            run("--dir", mods, "--check")["action"] == "reuse",
            "missed external library",
        )
    else:
        incomplete.parent.rename(temp / "incomplete")

    if recovery:
        require(plan["action"] == "fetch", "recovery requires the online installer")
        exe = Path(shutil.copyfile(exe, temp / "setup.exe"))
        manifest = json.loads(
            (package.ROOT / "crates/leonida-pack/subtitles.json").read_bytes()
        )
        hashes = {
            digest: "/police/" in name
            for archive in manifest["archives"]
            for name, entry in archive["entries"].items()
            for digest in entry["sha256"]
        }
        lock = mods / "LeonidaSub.asi"
        lock.write_bytes(b"old plugin")
        record("0.1.5", [lock.name])
        with lock.open("rb"):
            run("--dir", layer, ok=False)
        require(lock.read_bytes() == b"old plugin", "locked plugin changed")
        require(not incomplete.parent.exists(), "failed commit retained database")
        require(
            {p.name for p in cache.iterdir()} == hashes.keys(),
            "lost verified downloads before commit",
        )
        print("Failed commit preserved all verified downloads.", flush=True)
    print(f"Installing {plan['action'] if db is None else 'reuse'}", flush=True)
    start = time.monotonic()
    installed = run("--dir", layer, *(["--db", db] if db and not automatic else []))
    elapsed = time.monotonic() - start
    require(installed["action"] == ("reuse" if db else plan["action"]), installed)
    library = Path(installed["db"])
    if db:
        require(library.samefile(db), installed)
        if automatic:
            selected = tomllib.loads(config.read_text("utf-8"))["general"]["db_dir"]
            require(Path(selected).samefile(db), "player will load the wrong library")
            require(
                (incomplete / "tracks.sqlite").read_bytes() == b"damaged",
                "partial library overwritten",
            )
    else:
        require(library.samefile(mods / "LeonidaSub/db"), installed)
        for name in package.members("library"):
            require((library / name).stat().st_size > 0, name)
    original_db = state(library)
    size = sum(
        size for path, (size, _) in original_db.items() if (library / path).is_file()
    )
    label = "Retry" if recovery else "First install"
    print(f"{label}: {elapsed:.2f} s, database: {size:,} bytes", flush=True)
    if recovery:
        require(not cache.exists(), "setup retained downloads after commit")
        cache.mkdir()
        for digest in hashes:
            (cache / digest).touch()
        for args in (["--no-police"], []):
            subprocess.run(
                [mods / "leonidasub-pack.exe", "fetch", library, *args],
                cwd=temp,
                env=env,
                check=True,
                capture_output=True,
                timeout=60,
                creationflags=subprocess.CREATE_NO_WINDOW,
            )
            left = {digest for digest, police in hashes.items() if args and police}
            require(
                {p.name for p in cache.glob("*")} == left, "wrong cache cleanup scope"
            )
        print(
            "Setup and standalone fetch cleared only the selected downloads.",
            flush=True,
        )
    require(config.exists(), "missing configuration")
    stub = temp / "fixture.rs"
    busy_marker = game / "running"
    busy_marker.touch()
    stub.write_text(
        'fn main() { println!("ready"); while std::path::Path::new("running").exists() {'
        "std::thread::sleep(std::time::Duration::from_millis(25)); } }",
        encoding="ascii",
    )
    subprocess.run(["rustc", stub, "-o", game_exe], cwd=temp, check=True)
    with subprocess.Popen(
        [game_exe],
        cwd=game,
        stdout=subprocess.PIPE,
        creationflags=subprocess.CREATE_NO_WINDOW,
    ) as process:
        try:
            require(
                process.stdout.readline().strip() == b"ready", "failed to start fixture"
            )
            busy = run("--dir", mods, ok=False)
            require(process.poll() is None, "game fixture exited during the check")
            require("游戏" in busy["error"], busy)
        finally:
            busy_marker.unlink(missing_ok=True)
    digest = hashlib.sha256((mods / "LeonidaSub.asi").read_bytes()).hexdigest()
    require(installed["plugin_sha256"] == digest, "wrong plugin checksum")
    manifest = json.loads(receipt.read_bytes())
    require(manifest["version"] == installed["version"], manifest)
    require(set(manifest["sha256"]) == set(package.members("program")), manifest)
    for name, expected in manifest["sha256"].items():
        require(
            hashlib.sha256((mods / name).read_bytes()).hexdigest() == expected, name
        )
    custom = config.read_bytes() + b"\r\n# Keep this setting\r\n"
    config.write_bytes(custom)
    plugin = mods / "LeonidaSub.asi"
    plugin.write_bytes(b"outdated")
    (mods / "leonidasub-pack.exe").write_bytes(b"old tool")
    unknown = run("--dir", mods, ok=False)
    require("LeonidaSub.asi" in unknown["error"], unknown)
    require(plugin.read_bytes() == b"outdated", "custom plugin overwritten")
    record("0.1.5", package.members("program"))
    with plugin.open("rb"):
        run("--dir", mods, ok=False)
    require(plugin.read_bytes() == b"outdated", "lost original plugin")
    require(
        (mods / "leonidasub-pack.exe").read_bytes() == b"old tool", "rollback failed"
    )
    (mods / "other.asi").write_bytes(b"untouched")
    updated = run("--dir", mods)
    require(
        updated["action"] == "reuse" and Path(updated["db"]).samefile(library), updated
    )
    require(len(updated["tracks"]) == 4 and min(updated["tracks"]) > 0, updated)
    require(config.read_bytes() == custom, "reinstall replaced custom settings")
    require(state(library) == original_db, "reinstall rewrote the database")
    require(hook.read_bytes() == original, "reinstall changed ViceHook")
    require(
        (mods / "other.asi").read_bytes() == b"untouched", "changed unrelated plugin"
    )
    archive = release_dir / package.release.ARCHIVE
    with package.release.checked_archive(archive) as release:
        for name in package.members("program"):
            require((mods / name).read_bytes() == release.read(Path(name).name), name)
    print(
        f"Installed and upgraded files match the release. Tracks {updated['tracks']}",
        flush=True,
    )

    if db is None:
        moved = game / "tools/GameSubOverlay/db/GameSub"
        moved.parent.mkdir(parents=True)
        library.rename(moved)
        external = run("--dir", mods)
        require(
            external["action"] == "reuse" and Path(external["db"]).samefile(moved),
            external,
        )
        saved = tomllib.loads(config.read_text(encoding="utf-8"))
        require(Path(saved["general"]["db_dir"]).samefile(moved), saved["general"])
        require(
            b"# Keep this setting" in config.read_bytes(), "lost settings on redirect"
        )
        backups = (mods / "LeonidaSub").glob("backup-*/LeonidaSub.toml")
        require(
            any(path.read_bytes() == custom for path in backups),
            "missing config backup",
        )
        require(state(moved) == original_db, "changed shared GameSub library")
        print("Reused a separate GameSub library.", flush=True)
        library = moved
        custom = config.read_bytes()

    plugin.write_bytes(b"local development build")
    plan = run("--dir", mods, "--repair", "--check")
    require(plan["custom"] == [plugin.name], plan)
    run("--dir", mods, "--repair", ok=False)
    require(
        plugin.read_bytes() == b"local development build",
        "repair overwrote unapproved edits",
    )
    fixed = run("--dir", mods, "--repair", "--save-changes")
    saved = Path(fixed["saved"]) / plugin.name
    require(saved.read_bytes() == b"local development build", "lost custom plugin")
    require(
        hashlib.sha256(plugin.read_bytes()).hexdigest()
        == fixed["package_plugin_sha256"]
        == digest,
        fixed,
    )
    config.write_bytes(b"[broken")
    helper = mods / "install-subtitles.bat"
    helper.unlink()
    run("--dir", mods, "--repair")
    require(
        helper.is_file() and config.read_bytes() == b"[broken",
        "repair depended on config",
    )
    config.write_bytes(custom)
    require(state(library) == original_db, "repair touched library")
    record("999.0.0", package.members("program"))
    run("--dir", mods, "--repair", ok=False)
    run("--dir", mods, ok=False)
    record(installed["version"], package.members("program"))
    unknown = mods / "LeonidaSub/other.dll"
    unknown.write_bytes(b"other")
    record(installed["version"], [unknown.relative_to(mods).as_posix()])
    run("--dir", mods, "--uninstall", ok=False)
    require(unknown.read_bytes() == b"other", "receipt expanded the allowlist")
    record(installed["version"], package.members("program"))
    helper.write_bytes(b"custom helper")
    preview = run("--dir", mods, "--uninstall", "--check")
    require(
        preview["custom"] == [helper.name] and plugin.name in preview["files"], preview
    )
    with receipt.open("rb"):
        run("--dir", mods, "--uninstall", ok=False)
    require(
        plugin.is_file() and receipt.is_file(), "failed uninstall did not roll back"
    )
    require(state(library) == original_db, "failed uninstall touched database")
    hook.rename(mods / "ViceHook.disabled")
    removed = run("--dir", mods, "--uninstall")
    require(removed["files"] == preview["files"], removed)
    require(all(not (mods / name).exists() for name in removed["files"]), removed)
    require(helper.read_bytes() == b"custom helper", "removed custom helper")
    require(
        (mods / "ViceHook.disabled").read_bytes() == original, "uninstall removed hook"
    )
    require(
        config.read_bytes() == custom and state(library) == original_db,
        "lost personal data",
    )
    require(
        (mods / "other.asi").read_bytes() == b"untouched"
        and unknown.read_bytes() == b"other",
        "lost unrelated files",
    )
    require(
        saved.read_bytes() == b"local development build", "lost saved custom plugin"
    )
    require(not list(mods.glob(".LeonidaSub-*")), "temporary setup files remain")
    print(
        "Offline repair, custom files, downgrade protection and uninstall rollback passed.",
        flush=True,
    )


def main():
    parser = argparse.ArgumentParser(
        description="Exercise a packaged Windows installer in isolation."
    )
    parser.add_argument("exe", type=Path)
    parser.add_argument(
        "--release-dir", type=Path, help="Directory with the matching ZIP and checksums"
    )
    source = parser.add_mutually_exclusive_group()
    source.add_argument(
        "--fetch", action="store_true", help="Download all four channels"
    )
    source.add_argument("--db", type=Path)
    source.add_argument(
        "--fetch-recovery",
        action="store_true",
        help="Block the final replacement, retry and check cache cleanup",
    )
    args = parser.parse_args()
    exe = args.exe.resolve(strict=True)
    release_dir = args.release_dir or exe.parent
    with exe.open("rb") as stream:
        print(
            f"{exe.name} SHA-256 {hashlib.file_digest(stream, 'sha256').hexdigest()}",
            flush=True,
        )
    with tempfile.TemporaryDirectory(prefix="leonidasub-setup-") as directory:
        exercise(
            exe,
            Path(directory),
            release_dir,
            args.db.resolve(strict=True) if args.db else None,
            args.fetch or args.fetch_recovery,
            args.fetch_recovery,
        )


if __name__ == "__main__":
    main()
