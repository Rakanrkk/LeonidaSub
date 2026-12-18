# Windows setup

[Player instructions](../README.md#windows-installer) · [玩家安装说明](../README.zh-CN.md#一键安装) · [Releasing](releasing.md)

## Distribution

The online EXE carries the same plugin and tools as the ZIP. When no complete library is available it runs the embedded pack utility against [LocalizationPlus 2026.12.7](https://github.com/liusihang/Veyra-LocalizationPlus/releases/tag/localizationplus-db-2026.12.7). Eleven ZIP entries total 172,583,973 compressed bytes. The HTTP range probes, ZIP directories and local headers add 262,478 bytes. Allow 3 GiB on the installation drive for the expanded library.

The offline EXE includes subtitle text and lyrics. Keep it local unless redistribution rights have been cleared. The [community translation license](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations/blob/d671aac3bab43d956263611add5200e161d666d8/LICENSE-TRANSLATIONS.md) covers contributor-owned translations and glossary entries. Original dialogue, transcripts and lyrics have separate rights holders. See [project credits](../NOTICE.md#english).

### How the offline size compares

[ViceSub native-v0.3.5](https://github.com/KeJunMao/ViceSub/releases/tag/native-v0.3.5) ships a 60,273,182-byte Full ZIP. Its [catalog compiler](https://github.com/KeJunMao/ViceSub/blob/b336130e90902865032827299e2607525a2e1a3a/native/tools/catalog.py) indexes the data in binary form and compresses 256 KiB blocks with MSZIP. Its [release script](https://github.com/KeJunMao/ViceSub/blob/native-v0.3.5/native/tools/release.py) applies ZIP Deflate.

LeonidaSub keeps the SQLite interface used by the ASI. The [local builder](../scripts/installer_library.py) extracts the NPC track fields used by the player, removes fingerprint data, stores the police source index alongside the cues and interns repeated tactical metadata fragments. SQLite views reconstruct each matching record on demand. The builder compares cue text, speakers, timing, track fields, police IDs and the retained dispatch metadata against the input. The 2026.12.7 library occupies 416,300,653 bytes in eleven files and 48,757,220 bytes in a solid XZ stream.

## Build and exercise

Use the Windows MSVC and Python environment in [the release guide](releasing.md). The packaging script builds the ZIP and the online installer. Use `--from-zip` to reuse a verified ZIP in the same output directory. A plain Cargo build produces a setup host without the embedded payload.

```bash
python scripts/package_setup.py
python scripts/test_setup.py target/dist/LeonidaSub-Setup-windows-x64.exe --fetch
```

For a private offline build, start from a prepared GameSub directory. An existing GSO directory can contain `npc/fingerprints.sqlite` in place of `npc/tracks.sqlite`.

```bash
python scripts/installer_library.py 'D:/GameSub'
python scripts/package_setup.py --from-zip --offline-db build/installer-library/db
python scripts/test_setup.py target/local-only/LeonidaSub-Offline-local-windows-x64.exe --release-dir target/dist
python scripts/smoke_asi.py target/release/LeonidaSub.dll build/installer-library/db
```

The public workflow uploads only the online EXE, the ZIP and their individual checksum files. The ZIP retains its original name and `SHA256SUMS.txt` format for older updaters. Keep `target/local-only`, `target/setup-cache` and `build/installer-library` outside release assets.

## Discovery and recovery

Setup checks the [ViceHook installation locations](https://github.com/0x000NULL/vicehook/blob/main/docs/INSTALL.md), launcher paths, common game directories and local overrides. It reads each DLL’s PE architecture and export names without loading it. A launcher’s `game-dir.txt` can associate a game on another drive with its plugin directory. The player chooses when multiple plugin directories match. Missing or incompatible ViceHook installations require a compatible loader before setup can continue.

A manual library selection overrides the configured path. Automatic selection checks the configured path, the ASI’s search order and common GSO folders. Setup opens the candidate with the player’s database loader and checks all four channels. An incomplete default directory is left in place and setup installs a separate library. When it must redirect the player, setup backs up the original TOML under `LeonidaSub/backup-*/` and changes `general.db_dir`.

Setup stages files on the destination volume. It checks the game process and configuration again before replacing files. A failed download discards the staging area. A failed replacement restores prior files in reverse order. If Windows prevents restoration, the error identifies the staging directory holding the original files.

## Command line

```bash
setup=target/dist/LeonidaSub-Setup-windows-x64.exe
"$setup" --check --report probe.json
"$setup" --silent --dir 'D:/Larp/mods' --db 'D:/GameSub' --report install.json
```

Use a new report filename each time. `--check` performs discovery and library checks without installing. `--silent` installs to the selected directory, or to the single detected destination when `--dir` is omitted. Omit `--db` to allow reuse, offline extraction or automatic download. A manually selected library must pass validation. Reports include the selected paths, action (`reuse`, `extract` or `fetch`) and available track counts in music, radio, pedestrian and police order. Exit status 1 indicates failure. Reports contain local paths and should stay private.
