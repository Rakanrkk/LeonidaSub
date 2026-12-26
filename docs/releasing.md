# Releasing LeonidaSub

English · [简体中文](releasing.zh-CN.md)

Run from the repository root in Git Bash on Windows x64. Match [CI](../.github/workflows/ci.yml) for Rust MSVC and Python. Use the Windows SDK, MSVC build tools, rustfmt, Clippy and an authenticated GitHub CLI.

## Prepare the candidate

Build the native Linux assets on Ubuntu 24.04. Run `python3 scripts/verify_pengvin_linux_e2e.py --archive target/dist/LeonidaSub-linux-x64.tar.gz --sums target/dist/SHA256SUMS.txt` before publishing. Repeat with the downloaded archive, checksums and published installer via `--install-sh`. The test uses a C compiler and GNU readelf to check both tools and the plugin for glibc requirements above 2.39, then installs, loads, renders, updates and unloads the plugin.

Run `python scripts/bump_version.py X.Y.Z` to update the workspace, lockfile, PengVIn manifest and cover. Give this version a single dated [changelog](../CHANGELOG.md) heading. Credit GTAVI-Radio-ZH, GameSub / LocalizationPlus and GameSub Overlay in both languages and link [the full credits](../NOTICE.md#english). Check both archived guides. The tag below comes from the workspace version. Stop on any failure.

```bash
tag=$(python -c 'from scripts.package_release import TAG; print(TAG)')
cargo fmt --all -- --check
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo test --locked --workspace
python -m unittest discover -s scripts -p 'test_*.py'
GITHUB_REF="refs/tags/$tag" python scripts/package_release.py --notes-file target/dist/RELEASE_NOTES.md
(cd target/dist && sha256sum --check --strict SHA256SUMS.txt LeonidaSub-Setup-windows-x64.exe.sha256)
python scripts/test_setup.py target/dist/LeonidaSub-Setup-windows-x64.exe
LEONIDASUB_TEST_RELEASE_DIR=target/dist LEONIDASUB_TEST_UPDATER="$(cygpath -am target/release/leonidasub-pack.exe)" cargo test --locked -p leonida-pack update::tests
python scripts/smoke_asi.py target/release/LeonidaSub.dll
```

`GITHUB_REF` enables local tag and date checks. Packaging calls [third_party_licenses.py](../scripts/third_party_licenses.py) for the locked dependencies. When settings rows or UI labels change, re-export `settings-*-1080p.png` via `LEONIDASUB_PREVIEW_DIR` (`settings_pages_draw_without_subtitles_in_both_languages`) into `docs/assets/settings-*.png`. Review links, notices and ZIP contents. Exclude personal settings, logs, game files, credentials and subtitle databases. Recheck an existing ZIP and adjacent checksum with `python scripts/package_release.py --verify-only --output target/dist`.

Keep the project [MIT notice](../LICENSE), [NOTICE.md](../NOTICE.md#licenses-and-distribution) and `THIRD-PARTY-LICENSES.txt` together. Check the NativeDB attribution, modification notes and CC BY 4.0 text. Keep the translation credits and CC BY-SA 4.0 text for covered contributions. The public release publishes the nine verified assets (`LeonidaSub-Setup-windows-x64.exe`, `LeonidaSub-Setup-windows-x64.exe.sha256`, `LeonidaSub-windows-x64.zip`, `LeonidaSub-vicehook-mod.zip`, `LeonidaSub-vise.vmod`, `LeonidaSub-linux-x64.tar.gz`, `LeonidaSub-macos-arm64.zip`, `install.sh`, and `SHA256SUMS.txt`). Keep the [offline library](installer.md#what-the-public-terms-cover) local.

## Verify setup and updates

Use an isolated mods folder. Install the previous stable release, customize a setting and record the hashes of the TOML, database and an unrelated plugin. Save the existing `LeonidaSub.install.json` outside the mods folder or record that it was absent. Upgrade with the candidate. Check the program files against the candidate ZIP and `LeonidaSub.install.json`. When the library stays in place, all three original hashes must match. Check redirection separately with the [installer guide](installer.md).

Run [offline repair and uninstall](installer.md#repair-and-uninstall) in English and Chinese. Check the missing-file repair, explicit recovery of edited files, locked-file rollback and preservation of edited files on removal. Verify that modified ASIs left in place appear in the result. Use `--check` before each command-line action. For downloader changes run the interruption test and a transfer with the real library. The latter can download up to 165 MiB and needs 3 GiB of disk space.

```bash
cargo test --locked -p leonida-pack retry_resumes_truncation_and_discards_corrupt_data
python scripts/test_setup.py target/dist/LeonidaSub-Setup-windows-x64.exe --fetch-recovery
```

## Exercise the plugin

The smoke test uses a private desktop, two ViceHook fixtures and synthetic subtitles. Repeat with a four-channel pack containing Simplified Chinese police subtitles. The `--quiet-seconds 65` check uses the default timers and keeps the radio silent for 65 seconds per interface. The board must stay visible until the pursuit ends. Set both paths to enable the conditional Rust tests.

```bash
db='D:/GameSub'
game='D:/Games/GTA VI/game_scarlett_master.exe'
python scripts/smoke_asi.py target/release/LeonidaSub.dll "$db" --quiet-seconds 65
LEONIDASUB_TEST_DB_DIR="$db" LEONIDASUB_TEST_GAME_EXE="$game" cargo test --release --locked --workspace
```

For an existing installation, keep backups outside `mods`. Deployment saves the old plugin, configuration and log, then replaces only the ASI. Optional `--expect-sha256` checks the installed ASI hash.

```bash
mods='D:/Games/GTA VI/mods'
python scripts/deploy_local.py "$mods" 'D:/ModBackups' --from-archive target/dist/LeonidaSub-windows-x64.zip
```

Press **Insert** in gameplay to reload all ViceHook plugins. Check startup with `python scripts/smoke_asi.py --verify-log "$mods/LeonidaSub.probe.log"`. Toggle **End** twice. After hearing a captioned call, run `python scripts/smoke_asi.py --verify-log "$mods/LeonidaSub.probe.log" --require-dispatch` to check for audio progress, a track match and live caption output since the latest startup. In live play, check song transitions, NPC speech, car radio above dialogue, dispatch below it and [board visibility](police.en.md) clear of native status bars. Check that queued speech stays silent on screen until audio starts. During a pursuit, check the board after 45 seconds of radio silence and again when the pursuit ends.

Record the commit and ASI hash with each result. Label fixture, **End** preview and live gameplay separately. Check that zero wanted stars and silence produce no dispatch captions. On a live call, match the audible line, screen timestamp and probe event. Verify [interface language and per-channel fallback](settings.md) separately. Check that focus loss leaves the foreground application’s shortcuts alone. Save only redacted excerpts for public reports. Exclude account names, personal paths, signed URLs, full logs and setup reports.

## Publish and verify

Pull requests and pushes to `main` build preview archives. Their documentation links point to the build commit. Published archives link to the release tag. A release branch has no publishing trigger. **Pushing a `v*` tag starts automatic publication.** Confirm a clean checkout, the correct `Rakanrkk/LeonidaSub` remote, a successful `main` run and an empty tag lookup.

```bash
sha=$(git rev-parse HEAD)
git status --short
gh run list --workflow ci.yml --branch main --commit "$sha"
git ls-remote origin "refs/tags/$tag"
```

Create an annotated tag on the reviewed commit. Check its resolved commit SHA before pushing the single ref.

```bash
git tag -a "$tag" "$sha" -m "LeonidaSub $tag" &&
  test "$(git rev-parse "refs/tags/$tag^{commit}")" = "$sha" &&
  git push origin "refs/tags/$tag"
```

Follow the tag run in [Actions](https://github.com/Rakanrkk/LeonidaSub/actions/workflows/ci.yml). CI re-downloads all nine draft assets (`LeonidaSub-Setup-windows-x64.exe`, `LeonidaSub-Setup-windows-x64.exe.sha256`, `LeonidaSub-windows-x64.zip`, `LeonidaSub-vicehook-mod.zip`, `LeonidaSub-vise.vmod`, `LeonidaSub-linux-x64.tar.gz`, `LeonidaSub-macos-arm64.zip`, `install.sh`, and `SHA256SUMS.txt`), compares them with the build and rechecks the tag before publishing. Stay on the tagged commit and choose a fresh output directory.

```bash
python scripts/verify_release.py "$tag" --output "target/verified/$tag" --record-program
LEONIDASUB_TEST_RELEASE_DIR="target/verified/$tag" cargo test --locked -p leonida-pack installs_packaged_release
```

Verification checks the tag against `HEAD`, stable release status, asset names and sizes, available GitHub digests, both checksum files and ZIP contents. To exercise a manual upgrade with no installation record, also set `LEONIDASUB_TEST_LEGACY_DIR` to a verified prior release directory containing the ZIP and its checksum. Test the downloaded installer against the ZIP from that same tag. Record both public links and hashes. Confirm `target/release/leonidasub-pack.exe update --check` reports the expected latest tag.

```bash
python scripts/test_setup.py "target/verified/$tag/LeonidaSub-Setup-windows-x64.exe"
```

After verification, review and commit the new entry in `crates/leonida-pack/src/legacy-files.json` on the development branch. The `--record-program` flag takes the program hashes from the published ZIP, so future installers can recognize a manual installation without a receipt. It refuses to replace an existing entry with different hashes. Omit the flag for a read-only check of the source tree.

## Recover

- **Interrupted upload** — Inspect `gh run view RUN_ID --log-failed`. After a transient failure, rerun the same tag with `gh run rerun RUN_ID --failed`. A retry refreshes draft assets and leaves published assets untouched.
- **Wrong commit or digest** — Stop distribution. Compare the tag commit with the workflow SHA and the downloads with the CI artifact. Never move a published tag or replace a published ZIP. Ship a corrected commit under a higher version.
- **Local regression** — For an ASI-only test, restore the previous `LeonidaSub.asi` and reload ViceHook. Keep the player's TOML and subtitle databases.
- **Full updater rollback** — Close the game and updater. In the isolated folder, restore the ASI, pack utility, both batch files and example TOML from the previous verified ZIP. Restore the saved `LeonidaSub.install.json` and check its hashes against the restored files. If there was no record before the update, remove only the record created by the test. Run `leonidasub-pack.exe update --check` in the restored folder to verify the detected version.
