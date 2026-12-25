# 参与 LeonidaSub

简体中文 · [English](CONTRIBUTING.md) · [项目主页](README.zh-CN.md)

欢迎用中文或英文提交问题和拉取请求。

## 反馈问题

请在[问题表单](https://github.com/Rakanrkk/LeonidaSub/issues/new/choose)中写明游戏版本、兼容层、ViceHook 版本、分辨率、HDR 设置、字幕语言和受影响的频道。先关闭[设置面板](docs/settings.zh-CN.md)，按 **End** 确认能否看到预览，再退出预览，在实际游玩中复现。

附上一小段脱敏日志，保留启动版本、相关频道或报错信息。删去姓名、绝对路径、原始内存、私密链接和无关事件。安全问题请走[私密报告](SECURITY.md#中文)。

## 在 Windows x64 上构建

安装 MSVC 目标的 Rust 工具链、rustfmt、Clippy、Visual Studio C++ 生成工具、Windows SDK 和 Python 3.12。[CI 工作流](.github/workflows/ci.yml)中列出了固定的 Rust 版本。在仓库根目录运行以下命令。

```text
cargo build --release --locked --workspace
cargo run --locked --release -p leonida-render --bin leonida-preview -- --smoke --sdr
python scripts/smoke_asi.py target/release/LeonidaSub.dll
```

独立预览使用自拟台词。去掉 `--smoke` 即可交互预览，按 **S** 调整字号、**B** 切换双语、**H** 调整纸白亮度、**Esc** 退出。ASI 加载测试需要可用的 Windows 图形会话。脚本会在独立桌面编译模拟 ViceHook 接口，创建临时 SQLite 库，检查播放、暂停、重载和卸载。

实机测试时，复制 `target/release/LeonidaSub.dll`，将副本命名为 `LeonidaSub.asi`。只保留一份生效的插件。备份命令见[本机部署和回退](docs/releasing.zh-CN.md)。

也可以在 Linux 或 macOS 上用 `x86_64-pc-windows-gnu` 目标交叉编译，`leonida-setup` 安装器同样支持这个目标：

```text
rustup target add x86_64-pc-windows-gnu
cargo build --release --locked --workspace --target x86_64-pc-windows-gnu
```

## 验证改动

```text
cargo fmt --all -- --check
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo test --workspace --locked
python -m unittest discover -s scripts -p "test_*.py"
```

- 用尽量小的测试样本复现问题。修复时间同步时覆盖切换前后一帧，调整布局时检查双语短句、折行和原生对白预留区域。
- 在 PowerShell 中设置 `$env:LEONIDASUB_PREVIEW_DIR = "C:/Temp/LeonidaPreview"`，运行 `cargo test --locked -p leonida-asi pixels_tests::pixels` 可导出预览图。只看面板时将筛选词换成 `settings_pages_draw`，对照检查 720p、1080p 和 2160p 下的中英文截图。
- 扩展测试可将 `LEONIDASUB_TEST_GAME_EXE` 设为本机 1.0.2.1 可执行文件的路径，将 `LEONIDASUB_TEST_DB_DIR` 设为兼容的 GameSub 库目录。详见[警频检查指南](docs/police.md)。只做合成测试时无需设置这两个变量。
- 每份拉取请求聚焦一个问题，说明玩家能看到的变化、测试方式和配置改动。区分合成样本、预览和实机结果。

## 数据与翻译

[游戏内设置](docs/settings.zh-CN.md)的文字集中在[界面词库](crates/leonida-core/src/i18n.rs)。每条词条将固定标识映射到 15 门界面语言的字符串数组，例如 `Outline: ["Text outline", "文字描边", "文字描邊", "文字縁取り", "외곽선", "Обводка", "Contour", "Kontur", "Contorno", "Obrys", "Contorno", "Contorno", "Contorno", "เส้นขอบ", "Kenarlık"];`。标签尽量简短，保留配置键和语言标记。[面板逻辑](crates/leonida-core/src/panel.rs)负责选词，渲染器负责排版。

运行 `cargo test --locked -p leonida-core` 检查全部 15 门界面语言、缺译回退英文和字幕语言的独立切换。提交时附上改动中最长标签的截图。增加界面语言还需补齐语言识别、菜单选项和来回切换测试。

### 社区多语种语言包（`SPEC.md v1`）

将译文 SQLite 数据库放在 `<db_root>/languages/<locale>/` 目录下，文件名与频道资源一一对应（`music.sqlite`、`radio.sqlite`、`npc.sqlite`、`police_unified.sqlite`）。每个库遵循 `SPEC.md v1` 表结构：

- `meta` 表必需键：`resource_id`、`audio_revision`、`subtitle_revision`、`language`、`pack_tier`、`schema_version`（`"1"`）。
- 数据表 `subtitle_cue(audio_id TEXT, a REAL, b REAL, src TEXT, zh TEXT, speaker TEXT)` 及索引 `cue_time(audio_id, a)`（`police_unified.sqlite` 另含 `subtitle_sources(canonical_source_id)`）。加载时同时兼容 `zh` 与 `target` 译文列名。
- 提交前可在本地校验单个 `.sqlite`、`<locale>/` 目录或 `pack.<locale>.zip`：

```text
leonidasub-pack verify-pack ./pack.ko.zip --json
```

`verify-pack` 会校验 SQLite 完整性、`meta` 必需键、时间戳顺序、UTF-8 有效性以及翻译覆盖率统计。非中文语种缺少频道或行时，播放器会自动回退显示基准库的纯净英文 `src` 原文。

使用自拟台词和合成测试数据。提交内容不要包含游戏文件、存档、字体、提取的游戏对白、歌词或数据库压缩包。沿用上游代码、数据定义或界面设计时，请在[中英文署名页](NOTICE.md#简体中文)写明作者、原始版本、许可和本项目的改动。

外部字幕库的译文修订请提交给[翻译项目](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations)。如果文本正确，但出字太迟、位置错误或跟错说话人，请在 LeonidaSub 仓库反馈。
