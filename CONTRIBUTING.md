# Contributing to LeonidaSub

English · [简体中文](CONTRIBUTING.zh-CN.md) · [README](README.en.md)

We welcome issues and pull requests in English and Chinese.

## Report a problem

Start with the [issue forms](https://github.com/Rakanrkk/LeonidaSub/issues/new/choose). Tell us the game build, compatibility layer, ViceHook version, resolution, HDR setting, subtitle language and affected channel. Close [settings](docs/settings.md) before testing **End** for the preview. Exit the preview before reproducing a live issue.

A short sanitized log excerpt helps. Include the startup version and the relevant channel or error lines. Remove names, absolute paths, raw memory, private links and unrelated events. Use [private reporting](SECURITY.md) for vulnerabilities.

## Build on Windows x64

Install Rust for the MSVC target with rustfmt and Clippy, Visual Studio C++ Build Tools with a Windows SDK, and Python 3.12. [CI](.github/workflows/ci.yml) pins the Rust toolchain. Run from the repository root.

```text
cargo build --release --locked --workspace
cargo run --locked --release -p leonida-render --bin leonida-preview -- --smoke --sdr
python scripts/smoke_asi.py target/release/LeonidaSub.dll
```

The standalone preview uses sample lines. Omit `--smoke` to explore it. Use **S** for text size, **B** for bilingual captions, **H** for paper white and **Esc** to exit. The ASI smoke test runs on a private Windows desktop. It compiles a ViceHook fixture, creates a small SQLite pack and checks playback, pause, reload and teardown. It requires a working Windows graphics session.

For an in-game build, use a copy of `target/release/LeonidaSub.dll` named `LeonidaSub.asi`. Keep only one active copy. See [local deployment and rollback](docs/releasing.md) for backup commands.

You can also cross-compile from Linux or macOS with the `x86_64-pc-windows-gnu` target; the `leonida-setup` installer builds for it too:

```text
rustup target add x86_64-pc-windows-gnu
cargo build --release --locked --workspace --target x86_64-pc-windows-gnu
```

## Check a change

```text
cargo fmt --all -- --check
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo test --workspace --locked
python -m unittest discover -s scripts -p "test_*.py"
```

- Use a small fixture that reproduces the defect. For a timing fix, include the frame before and after a transition. For layout changes, check short and wrapped bilingual lines and the native dialogue band.
- To export sample images in PowerShell, set `$env:LEONIDASUB_PREVIEW_DIR = "C:/Temp/LeonidaPreview"` and run `cargo test --locked -p leonida-asi pixels_tests::pixels`. For the panel alone, use the filter `settings_pages_draw`. Check the 720p, 1080p and 2160p crops in both languages.
- Optional tests use `LEONIDASUB_TEST_GAME_EXE` for a local 1.0.2.1 executable and `LEONIDASUB_TEST_DB_DIR` for a compatible GameSub folder. The [dispatch guide](docs/police.en.md) lists the checks. Leave both variables unset for synthetic tests.
- Keep a pull request focused. Explain the effect on players, how you tested it and any changes to settings. Identify whether evidence came from fixtures, preview or live gameplay.

## Data and translation

For [in-game settings](docs/settings.md), edit the [message catalog](crates/leonida-core/src/i18n.rs). Each entry pairs a stable ID with a 15-locale array covering all supported UI languages, as in `Outline: ["Text outline", "文字描边", "文字描邊", "文字縁取り", "외곽선", "Обводка", "Contour", "Kontur", "Contorno", "Obrys", "Contorno", "Contorno", "Contorno", "เส้นขอบ", "Kenarlık"];`. Keep labels short and leave configuration keys and language tags unchanged. Use [the panel model](crates/leonida-core/src/panel.rs) to select messages. The renderer handles placement.

Run `cargo test --locked -p leonida-core` to check all 15 interface languages, English fallback and independent subtitle selection. Include a screenshot of the longest changed label. A new interface language also needs locale resolution, a menu choice and a round-trip test.

### Community language packs (`SPEC.md v1`)

Place translated SQLite databases under `<db_root>/languages/<locale>/` using the standard resource filenames (`music.sqlite`, `radio.sqlite`, `npc.sqlite`, `police_unified.sqlite`). Each file uses the `SPEC.md v1` schema:

- `meta` table required keys: `resource_id`, `audio_revision`, `subtitle_revision`, `language`, `pack_tier`, `schema_version` (`"1"`).
- `subtitle_cue(audio_id TEXT, a REAL, b REAL, src TEXT, zh TEXT, speaker TEXT)` with index `cue_time(audio_id, a)` (`police_unified.sqlite` also includes `subtitle_sources(canonical_source_id)`). `target` is accepted as a column alias for `zh`.
- Validate a `.sqlite` file, `<locale>/` directory, or `pack.<locale>.zip` locally before submitting:

```text
leonidasub-pack verify-pack ./pack.ko.zip --json
```

`verify-pack` checks SQLite integrity, required `meta` keys, timestamp ordering, UTF-8 validity, and translation coverage statistics. Missing channels or rows on non-Chinese locales automatically fall back to clean English `src` lines from the base library.

Use invented lines and synthetic fixtures in this repository. Keep game binaries, saves, font files, ripped dialogue, lyrics and database archives out of commits. For upstream code, data definitions or design work, credit the authors in both languages in [NOTICE.md](NOTICE.md#english). Link the source revision and license, and describe what you adapted.

For text corrections in the external database, use the [translation project](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations). For a correct line displayed late, in the wrong place or for the wrong speaker, file a LeonidaSub issue.
