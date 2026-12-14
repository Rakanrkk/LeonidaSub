# Contributing to LeonidaSub

English and Chinese reports and pull requests are welcome. 欢迎用中文或英文提交问题和代码。

## Report a problem

Start with the [issue forms](https://github.com/Rakanrkk/LeonidaSub/issues/new/choose). Tell us the game build, compatibility layer, ViceHook version, resolution, HDR setting and affected channel. Check whether **End** shows the preview, then leave the preview before reproducing a live issue.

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

## Check a change

```text
cargo fmt --all -- --check
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo test --workspace --locked
python -m unittest discover -s scripts -p "test_*.py"
```

- Use a small fixture that reproduces the defect. For a timing fix, include the frame before and after a transition. For layout changes, check short and wrapped bilingual lines and the native dialogue band.
- To export sample images in PowerShell, set `$env:LEONIDASUB_PREVIEW_DIR = "C:/Temp/LeonidaPreview"` and run `cargo test --locked -p leonida-asi police_tests::pixels`. The README uses `gallery-2160p.png`.
- Optional tests use `LEONIDASUB_TEST_GAME_EXE` for a local 1.0.2.1 executable and `LEONIDASUB_TEST_DB_DIR` for a compatible GameSub folder. The [dispatch guide](docs/police.md) lists the checks. Leave both variables unset for synthetic tests.
- Keep a pull request focused. Explain the effect on players, how you tested it and any changes to settings. Identify whether evidence came from fixtures, preview or live gameplay.

## Data and translation

Use invented lines and synthetic fixtures in this repository. Keep game binaries, saves, font files, ripped dialogue, lyrics and database archives out of commits. For upstream code, data definitions or design work, credit the authors in both languages in [NOTICE.md](NOTICE.md#english). Link the source revision and license, and describe what you adapted.

For text corrections in the external database, use the [translation project](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations). For a correct line displayed late, in the wrong place or for the wrong speaker, file a LeonidaSub issue.

## 中文速查

[提交问题](https://github.com/Rakanrkk/LeonidaSub/issues/new/choose)时请写明版本、兼容层、分辨率、HDR、字幕语言和复现步骤。先用 **End** 确认预览可见，再退出预览验证实况。仅贴与问题相关的脱敏日志。

在 Windows x64 安装 MSVC 版 Rust、C++ 构建工具、Windows SDK 和 Python 3.12 后，可按上面的命令编译并运行合成测试。提交代码时附上能复现问题的最小用例，标明测试环境。请使用自拟台词，不要提交游戏文件、存档、字体或字幕库。沿用上游代码、数据定义或界面设计时，请在[中英文署名页](NOTICE.md#简体中文)写明作者、原始版本、许可和本项目的改动。译文修订请前往[翻译项目](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations)。
