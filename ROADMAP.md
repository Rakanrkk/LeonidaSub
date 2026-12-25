# Roadmap · 后续方向

[English](#english) · [简体中文](#简体中文) · [Changelog · 更新记录](CHANGELOG.md)

## English

Player reports help set priorities. [Send a report](https://github.com/Rakanrkk/LeonidaSub/issues/new/choose) with the versions, steps to reproduce, expected result and a short sanitized example.

| Area | What to check next |
| --- | --- |
| Display compatibility | Check native dialogue margins at different safe-zone settings, on HDR and ultrawide displays and when switching monitors. |
| Ambient speech | Compare speaker placement and visibility in crowds, indoors and behind obstacles. The current line-of-sight check needs a native entity handle. |
| Radio and dispatch | Compare `[M3_RX]` with audible calls on foot, in vehicles and near officers. Record the time and channel of missed calls. |
| Languages | [Internationalization plan](#internationalization-i18n) |
| Game builds | Check signatures on each new build and repeat in-game tests before listing support. |

### Delivered Milestones (`v0.2.0–v1.0.0`)

- Graphical Windows installer (`LeonidaSub-Setup`), Linux/macOS native setup and `install.sh`, `vicemod.json` / `.vmod` packages, and headless AI Agent CLI (`discover`, `install --yes --json`, `doctor --json`, `llms.txt`).
- 15-language UI and tactical dispatch card (`en`, `zh-Hans`, `zh-Hant`, `ja`, `ko`, `ru`, `fr`, `de`, `it`, `pl`, `pt-BR`, `es`, `es-419`, `th`, `tr`) with `SPEC.md v1` community language pack loading, `verify-pack`, and 4-channel English SDH fallback.
- 4-backend adaptive rendering (`auto`, `dcomp`, `single_swapchain`, `layered`, `vicehook`), 144 Hz velocity-lookahead overhead tracking, and native Linux `PengVIn 0.3.2` `.so` plugin (`libleonidasub_pengvin.so`).
- Gamepad panel navigation, optional pause-menu entry (`pauseRowAdd`), and sanitized diagnostic export (`LeonidaSub.diag.txt`).
- Cross-platform `leonida-probe` core with lock-free memory probes, VAD-friendly readable region caching (`64` MRU / `2048`-slot 4-way probe / negative cache), and per-channel anchor health reporting.

### Next Checks

- Check all **25 resolved addresses** across upcoming game builds and Series X/S.
- Expand verified community language packs and refine typography for complex scripts and ultrawide safe areas.

### Internationalization (i18n)

The [v0.2.0 settings panel](docs/settings.md) offers English and Simplified Chinese controls and shows the subtitle language in use for each channel. [Windows Setup](docs/installer.md#repair-and-uninstall) follows the system language. [Translation guidance](CONTRIBUTING.md#data-and-translation) covers the panel catalog and screenshot tests.

- Bring dispatch labels, setup dialogs, download progress and updater errors into the shared catalog. Keep command names and machine-readable fields stable.
- Test partial community packs, missing translations and long lines across writing systems. Check font fallback, wrapping and safe areas during play.
- Check placeholders when adding formatted messages. Publish a glossary with new language packs.

## 简体中文

我们按玩家反馈安排优先级。[提交反馈](https://github.com/Rakanrkk/LeonidaSub/issues/new/choose)时请注明版本、复现步骤和预期效果，附一小段脱敏样本。

| 方向 | 接下来要核对的内容 |
| --- | --- |
| 显示兼容 | 检查不同安全区设置、HDR、超宽屏和切换显示器时，原生对白区域的留白是否足够。 |
| 路人语音 | 对比人群、室内和有遮挡时的字幕位置与可见性。当前视线检查需要游戏提供原生实体句柄。 |
| 电台与警频 | 在步行、乘车和靠近警员时对照 `[M3_RX]` 与实际听到的播报。记录漏报的时间和频道。 |
| 多语言 | [国际化计划](#国际化计划i18n) |
| 游戏版本 | 在每个新版本上核对特征匹配结果，实机复测后再列为支持版本。 |

### 已交付里程碑（`v0.2.0–v1.0.0`）

- 图形化 Windows 安装器（`LeonidaSub-Setup`）、Linux/macOS 原生安装器与 `install.sh`、`vicemod.json` / `.vmod` 标准包，以及面向 AI Agent 的无交互 CLI（`discover`、`install --yes --json`、`doctor --json`、`llms.txt`）。
- 15 国界面与警频战术情报卡（`en`、`zh-Hans`、`zh-Hant`、`ja`、`ko`、`ru`、`fr`、`de`、`it`、`pl`、`pt-BR`、`es`、`es-419`、`th`、`tr`），支持 `SPEC.md v1` 社区多语言包拉取校验（`verify-pack`）与四路英文 SDH 回退。
- 四后端自适应渲染（`auto`、`dcomp`、`single_swapchain`、`layered`、`vicehook`）、144 Hz 速度前瞻头顶跟踪，以及原生 Linux `PengVIn 0.3.2` `.so` 插件（`libleonidasub_pengvin.so`）。
- 手柄面板导航、可选暂停菜单快捷入口（`pauseRowAdd`）与一键脱敏诊断导出（`LeonidaSub.diag.txt`）。
- 跨平台 `leonida-probe` 核心，包含无锁内存探针、VAD 友好可读区缓存（`64` 槽 MRU / `2048` 槽 4 路探测 / 负缓存）与单通道健康度输出。

### 后续核对

- 在后续游戏版本和 Series X/S 上复核全部 **25 个解析地址**。
- 持续扩充社区语言包覆盖度，并优化复杂文字排版与超宽屏安全区。

### 国际化计划（i18n）

[v0.2.0 的设置面板](docs/settings.zh-CN.md)提供简体中文和英文界面，并显示各频道实际采用的字幕语言。[Windows 安装器](docs/installer.md#repair-and-uninstall)跟随系统语言。[翻译指南](CONTRIBUTING.zh-CN.md#数据与翻译)介绍面板词库和截图测试。

- 将警频标签、安装提示、下载进度和更新报错接入词库，保留命令名和供程序读取的字段。
- 用部分频道缺失的社区字幕库、缺译内容和多种文字的长句测试字体回退、换行和游戏安全区。
- 加入带参数的消息时校验占位符。发布新语言包时同步提供术语表。
