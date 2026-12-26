# Windows setup

[Player instructions](../README.md#install) · [玩家安装说明](../README.zh-CN.md#安装) · [Releasing](releasing.md)

## Distribution

The online EXE carries the same plugin and tools as the ZIP. When no complete library is available it reads eleven entries from [LocalizationPlus 2026.12.7](https://github.com/liusihang/Veyra-LocalizationPlus/releases/tag/localizationplus-db-2026.12.7). The compressed data totals 172,583,973 bytes (164.6 MiB). Allow 3 GiB on the installation drive for the expanded library and up to 165 MiB in the Windows user profile for temporary downloads.

### VIctoryBogdy

Close the game and select the engine version you use in the launcher. Setup reads `%LOCALAPPDATA%\VIctoryBogdy\launcher\config.json` and checks the custom versions folder and the default `launcher\versions` folder. Confirm the path ends in the selected version’s `mods` folder, such as `v3.1.1\mods`. You can also browse to this folder directly.

If you previously imported the mod ZIP in the launcher, disable that import, launch the game once and exit before running Setup. This lets the launcher finish removing its managed copy. Keep the old subtitle library until you have checked live captions. The menu and import folders under `VIctoryBogdy\mods` are caches. The game can show the built-in preview without loading a subtitle library. Check for `DB Ready` in the active version’s `mods\LeonidaSub.probe.log`.

### Slow or interrupted connections

ZIP lookup, parallel transfers and the retry cache require Setup v0.2.0 or later.

If you already have the original Music, Radio, NPC or Police ZIPs, leave them unopened with their original filenames next to the installer. Setup reads the parts it needs, even if only one ZIP is available. All four matching ZIPs allow installation without contacting GitHub. A complete GameSub directory can be selected directly.

Setup downloads missing parts over up to six concurrent HTTPS connections. Each request covers at most 4 MiB. If a connection breaks, the downloader requests the remaining bytes through the [GitHub release asset API](https://docs.github.com/en/rest/releases/assets#get-a-release-asset) and retries the release link if needed. Both routes can depend on the same GitHub file server.

The progress bar counts compressed bytes. The dialog reports local reuse separately from average network speed. If setup fails, rerun it to reuse verified parts from `%LOCALAPPDATA%\LeonidaSub\downloads`. Setup checks each part against the embedded SHA-256 list, then checks each decoded ZIP entry's length and CRC-32. It removes the cached parts after installing the library, configuration and plugin successfully. If you abandon an installation, you can delete the downloads directory.

The offline EXE includes original dialogue, translations and lyrics. Keep it local until the distribution rights for those materials are clear. [NOTICE.md](../NOTICE.md#english) credits the contributors and describes the conversion. The installer includes the [CC BY](https://creativecommons.org/licenses/by/4.0/legalcode.txt) and [CC BY-SA](https://creativecommons.org/licenses/by-sa/4.0/legalcode.txt) legal texts in `THIRD-PARTY-LICENSES.txt`.

### What the public terms cover

- The [December 7 data release](https://github.com/liusihang/Veyra-LocalizationPlus/releases/tag/localizationplus-db-2026.12.7) gives installation instructions and checksums. Its [software license](https://github.com/liusihang/Veyra-LocalizationPlus/blob/e6bb4039e89716bda62d3627766b3d23392968ad/README.md#L249) covers project code. The translation project’s [December 9 clarification](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations/pull/1) and [terms](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations/blob/bebcf58453487e3a0ba07fa413c70fbf26a8996c/LICENSE-TRANSLATIONS.md#L9-L18) license contributor-owned translations and glossary entries under CC BY-SA 4.0. They exclude third-party source material and give no blanket grant for the earlier four databases.
- [Rockstar’s single-player mod guidance](https://support.rockstargames.com/articles/5NVOAYjcTomO8v6SX2k76k/pc-single-player-mods) points to its [terms, §§2.1–2.3](https://www.rockstargames.com/legal). The personal-use license does not authorize public redistribution of the game’s dialogue. The [posting policy](https://support.rockstargames.com/articles/7bNaeoMFTV0iUDGhStTXvz/policy-on-posting-copyrighted-rockstar-games-material) describes occasional fan uses and case-by-case licensing. [Lyrics have rights separate from recordings](https://www.copyright.gov/engage/musicians/).
- Removing originals sacrifices bilingual display and still leaves rights in the underlying works relevant to translations. See [China’s Copyright Law, Articles 13 and 24](https://ipc.court.gov.cn/zh-cn/news/view-6244.html). An index without text cannot supply offline captions. The current tracks and dispatch metadata also contain text.

For a public offline release, establish that the applicable terms cover the texts, translations, lyrics and metadata in the converted library and redistribution through GitHub Releases. An alternative is a compact download hosted directly by a provider entitled to distribute it. That would require a versioned source and checksum in the installer. The current online installer reads the original upstream archives.

### How the offline size compares

[ViceSub native-v0.3.5](https://github.com/KeJunMao/ViceSub/releases/tag/native-v0.3.5) ships a 60,273,182-byte Full EXE. Its [catalog compiler](https://github.com/KeJunMao/ViceSub/blob/native-v0.3.5/native/tools/catalog.py#L110-L124) stores original and translated text with timestamps and compresses 256 KiB blocks with MSZIP. Its [release script](https://github.com/KeJunMao/ViceSub/blob/native-v0.3.5/native/tools/release.py) applies ZIP Deflate.

ViceSub’s [release instructions](https://github.com/KeJunMao/ViceSub/blob/native-v0.3.5/native/CONTRIBUTING.md#L67) assign rights checks to the maintainer. The [workflow](https://github.com/KeJunMao/ViceSub/blob/native-v0.3.5/.github/workflows/native.yml#L27-L47) takes a subtitle installer from a draft and reuses it for subsequent releases. The [included notice](https://github.com/KeJunMao/ViceSub/blob/native-v0.3.5/native/NOTICE.md#L10-L12) reserves third-party rights. The published materials establish no permission for LeonidaSub to redistribute those texts.

LeonidaSub keeps the SQLite interface used by the ASI. The [local builder](../scripts/installer_library.py) extracts the NPC track fields used by the player, removes fingerprint data, stores the police source index alongside the cues and interns repeated tactical metadata fragments. SQLite views reconstruct each matching record on demand. The builder compares cue text, speakers, timing, track fields, police IDs and the retained dispatch metadata against the input. The 2026.12.7 library occupies 416,300,653 bytes in eleven files and 48,757,220 bytes in a solid XZ stream.

## Build and exercise

Use the Windows MSVC and Python environment in [the release guide](releasing.md). The default release command builds the online installer for new players and the ZIP for the updater. A plain Cargo build produces a setup host without the embedded payload.

```bash
python scripts/package_release.py
python scripts/test_setup.py target/dist/LeonidaSub-Setup-windows-x64.exe --fetch
```

Use `--fetch-recovery` in place of `--fetch` to block the last plugin replacement, retry from the verified cache and check cleanup for both the installer and standalone pack utility.

Run `cargo test --locked -p leonida-pack compare_limited_connections -- --ignored --nocapture` to compare one and six connections on a local server. Each connection has its own bandwidth limit. A shared link with a fixed total throughput will not scale the same way.

For a private offline build, start from a prepared GameSub directory. An existing GSO directory can contain `npc/fingerprints.sqlite` in place of `npc/tracks.sqlite`.

```bash
python scripts/installer_library.py 'D:/GameSub'
python scripts/package_setup.py --from-zip --offline-db build/installer-library/db
python scripts/test_setup.py target/local-only/LeonidaSub-Offline-local-windows-x64.exe --release-dir target/dist
python scripts/smoke_asi.py target/release/LeonidaSub.dll build/installer-library/db
```

The public workflow uploads the nine verified release assets (`LeonidaSub-Setup-windows-x64.exe`, `LeonidaSub-Setup-windows-x64.exe.sha256`, `LeonidaSub-windows-x64.zip`, `LeonidaSub-vicehook-mod.zip`, `LeonidaSub-vise.vmod`, `LeonidaSub-linux-x64.tar.gz`, `LeonidaSub-macos-arm64.zip`, `install.sh`, and `SHA256SUMS.txt`). The Windows ZIP retains its original name and unified `SHA256SUMS.txt` format for older updaters. Keep `target/local-only`, `target/setup-cache` and `build/installer-library` outside release assets.

### Refresh the upstream version

Run `python scripts/pin_subtitles.py 2026.12.7` with the new upstream version. The [generator](../scripts/pin_subtitles.py) reads the release asset IDs, ZIP directories and local headers, downloads the selected byte ranges and checks the ZIP sizes and CRCs before writing [subtitles.json](../crates/leonida-pack/subtitles.json). Review the asset names, offsets, sizes and hashes. Keep the targets in sync with [the installer file list](../crates/leonida-setup/library.txt). Update the player-facing size and version, run `cargo test --locked -p leonida-pack` and exercise a clean online installation with `--fetch`.

## Discovery and recovery

Setup checks the [ViceHook installation locations](https://github.com/0x000NULL/vicehook/blob/main/docs/INSTALL.md), launcher paths, common game directories and local overrides. It reads each DLL’s PE architecture and export names without loading it. A launcher’s `game-dir.txt` can associate a game on another drive with its plugin directory. The player chooses when multiple plugin directories match. Missing or incompatible ViceHook installations require a compatible loader before setup can continue.

A manual library selection overrides the configured path. Automatic selection checks the configured path, the ASI’s search order and common GSO folders. Setup opens the candidate with the player’s database loader and checks all four channels. An incomplete default directory is left in place and setup installs a separate library. When it must redirect the player, setup backs up the original TOML under `LeonidaSub/backup-*/` and changes `general.db_dir`.

Setup stages files on the destination volume. It checks the game process and configuration again before replacing files. A failed download discards the staging area. A failed replacement restores prior files in reverse order. If Windows prevents restoration, the error identifies the staging directory holding the original files.

## Repair and uninstall

Run Setup v0.2.0 or later again and choose your active ViceHook folder. Setup follows the Windows UI language. To use a different language for one run, set `LEONIDASUB_SETUP_LANGUAGE` to `en` or `zh` in the launching process.

- **Install or update** checks the subtitle library and reuses a complete copy. Use this when a channel is missing.
- **Repair offline** restores missing or outdated program files from the EXE, even if the configuration cannot be parsed. It never downloads subtitles or changes your TOML. If you edited program files, review the list. **Save changes and repair** keeps those exact files under `LeonidaSub/recovered-*/` before restoring the packaged versions.
- **Export diagnostics** writes a sanitized `LeonidaSub.diag.txt` (also available via `leonidasub-pack diag`).
- **Uninstall** removes verified program files and the installation record. Settings, subtitle databases, logs, saved edits, ViceHook and other mods stay in place. A modified ASI stays in the mods directory and can still load. Move it out of the folder if you want to disable it.

## Linux, Steam Deck, macOS, and headless CLI

In `v1.0.0`, the same discovery and install engine ships on Linux and macOS as `leonidasub-setup` (GUI via `zenity`/`kdialog` on Linux or `osascript` via `Install LeonidaSub.command` in `LeonidaSub-macos-arm64.zip` on macOS, plus terminal fallback) and `install.sh`:

```bash
curl -fsSL https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/install.sh | sh -s -- --yes --lang ko --json
curl -fsSL https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/install.sh | sh -s -- --yes --mods-folder /path/to/mods --json
```

For headless workflows and AI agents (see [`llms.txt`](../llms.txt)), `leonidasub-pack` exposes:

```bash
leonidasub-pack discover --json
leonidasub-pack install --yes --lang ko --json
leonidasub-pack install /path/to/mods --yes --lang ko --json
leonidasub-pack doctor --json
leonidasub-pack langs ./LeonidaSub/db --json
leonidasub-pack verify-pack ./pack.ko.zip --json
leonidasub-pack update --check --json
leonidasub-pack update --json
leonidasub-pack diag --out LeonidaSub.diag.txt
```

On Windows (`.asi`) and native Linux `PengVIn` (`.so`), the plugin also runs `leonidasub-pack update <mods_dir> --auto --json` in the background after startup (throttled to once every 6 hours, configurable via `[general] auto_update = "auto" | "notify_only" | "off"` or `LEONIDASUB_DISABLE_AUTO_UPDATE=1`, and manually triggerable from `\` → **Advanced** → **Check updates** or `PengVIn` mod settings). Live updates verify `SHA256SUMS.txt`, rename locked in-use binaries to `.old_*` (cleaned up automatically on the next startup), refresh installed community language packs when upstream SHA-256 digests change, and leave `LeonidaSub.toml`, the base `db/`, and `.off` / `.disabled` toggles untouched.

On Linux, native `PengVIn` installations deploy `leonidasub/mod.toml` + `libleonidasub_pengvin.so` (`ABI 1.8`) and enable `leonidasub = true` in `.pengvin/state.toml`. Wine/Proton installations deploy `LeonidaSub.asi` and add `[overlay] in_frame=1` to `ViceHook.ini` only when the key is absent (existing `in_frame=0` and comments are preserved). Pure `VISE` environments install to `plugins/` and never write a conflicting `ViceHook.dll`.

Setup and the updater share a lock and record the program version and per-file SHA-256 hashes in `LeonidaSub.install.json`. The list of allowed filenames comes from [program.txt](../crates/leonida-setup/program.txt). Each build recognizes previous releases using [historical checksums](../crates/leonida-pack/src/legacy-files.json). Setup also recognizes exact matches to its embedded files. It will not overwrite unrecognized edits during a normal upgrade. Close the game and any other installer before making changes.

The v0.2.0 updater knows older releases through v0.1.6. After a manual ZIP installation or an upgrade with an older batch file, run the [latest Setup](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-Setup-windows-x64.exe) and select **Install or update** once. This creates a complete record and prevents a later update from misidentifying unchanged v0.2.0 files as local edits.

## Command line

```bash
setup=target/dist/LeonidaSub-Setup-windows-x64.exe
"$setup" --check --report probe.json
"$setup" --silent --dir 'D:/Larp/mods' --db 'D:/GameSub' --report install.json
"$setup" --gui --dir 'D:/Larp/mods'
"$setup" --check --repair --dir 'D:/Larp/mods' --report repair-plan.json
"$setup" --silent --repair --dir 'D:/Larp/mods' --report repaired.json
"$setup" --check --uninstall --dir 'D:/Larp/mods' --report remove-plan.json
"$setup" --silent --uninstall --dir 'D:/Larp/mods' --report removed.json
```

Maintenance commands require `--dir` and do not take `--db`. Read the `custom` list before adding `--save-changes` to `--repair`. The `saved` field gives the recovery directory. Maintenance reports include the previous and packaged plugin hashes. If ViceHook was removed first, use `--uninstall` with the exact directory containing `LeonidaSub.install.json`.

Use a new report filename each time. `--check` performs discovery and library checks without installing. `--silent` installs to the selected directory, or to the single detected destination when `--dir` is omitted. Omit `--db` to allow reuse, offline extraction or automatic download. A manually selected library must pass validation. Reports include the selected paths, action (`reuse`, `extract` or `fetch`) and available track counts in music, radio, pedestrian and police order. Exit status 1 indicates failure. Reports contain local paths and should stay private.
