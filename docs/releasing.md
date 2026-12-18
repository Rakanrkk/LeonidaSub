# Releasing LeonidaSub

English · [简体中文](releasing.zh-CN.md)

Run from the repository root in Git Bash on Windows x64. Match [CI](../.github/workflows/ci.yml) for Rust MSVC and Python. Use the Windows SDK, MSVC build tools, rustfmt, Clippy and an authenticated GitHub CLI.

## Prepare the candidate

Update [Cargo.toml](../Cargo.toml) and `Cargo.lock`. Write the GitHub release notes under one dated [changelog](../CHANGELOG.md) heading, e.g. `## v0.1.3 (2026-12-14)`. Credit GTAVI-Radio-ZH, GameSub / LocalizationPlus and GameSub Overlay in both languages. Link [the full credits](../NOTICE.md#english) and check the archive’s two guides against them. Set the corresponding tag below. Stop on any failure.

```bash
tag=v0.1.3
cargo fmt --all -- --check
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo test --locked --workspace
python -m unittest discover -s scripts -p 'test_*.py'
GITHUB_REF="refs/tags/$tag" python scripts/package_release.py --notes-file target/dist/RELEASE_NOTES.md
python scripts/package_setup.py --from-zip
python scripts/test_setup.py target/dist/LeonidaSub-Setup-windows-x64.exe --fetch
LEONIDASUB_TEST_RELEASE_DIR=target/dist cargo test --locked -p leonida-pack installs_packaged_release
python scripts/smoke_asi.py target/release/LeonidaSub.dll
```

`GITHUB_REF` enables local tag and date checks. Packaging calls [third_party_licenses.py](../scripts/third_party_licenses.py) for the locked dependencies. Review links, notices and ZIP contents. Exclude personal settings, logs, game files, credentials and subtitle databases. Recheck an existing ZIP and adjacent checksum with `python scripts/package_release.py --verify-only --output target/dist`.

The [installer guide](installer.md) covers discovery, silent checks and building a local offline installer. Publish only the online EXE, ZIP and their checksums.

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

Follow the tag run in [Actions](https://github.com/Rakanrkk/LeonidaSub/actions/workflows/ci.yml). CI re-downloads all four draft assets, compares them with the build and rechecks the tag before publishing. Stay on the tagged commit and choose a fresh output directory.

```bash
python scripts/verify_release.py "$tag" --output "target/verified/$tag"
LEONIDASUB_TEST_RELEASE_DIR="target/verified/$tag" cargo test --locked -p leonida-pack installs_packaged_release
```

Verification covers the tag commit against `HEAD`, stable release status, asset names and sizes, available GitHub digests, `SHA256SUMS.txt` and ZIP contents. Record the public links and hashes. Confirm `target/release/leonidasub-pack.exe update --check` reports the expected latest tag.

## Recover

- **Interrupted upload** — Inspect `gh run view RUN_ID --log-failed`. After a transient failure, rerun the same tag with `gh run rerun RUN_ID --failed`. A retry refreshes draft assets and leaves published assets untouched.
- **Wrong commit or digest** — Stop distribution. Compare the tag commit with the workflow SHA and the downloads with the CI artifact. Never move a published tag or replace a published ZIP. Ship a corrected commit under a higher version.
- **Local regression** — Restore the backed-up `LeonidaSub.asi` and reload ViceHook. Preserve the player's TOML and subtitle databases. If testing a full updater rollback, restore the matching pack utility, batch files and example TOML from the previous verified ZIP as well.
