<p align="center">
  <img src="docs/assets/cover.svg" alt="LeonidaSub" width="100%">
</p>

<p align="center">
  <b>简体中文</b> · <a href="README.en.md">English</a>
</p>

<p align="center">
  <a href="https://github.com/Rakanrkk/LeonidaSub/releases"><img alt="最新发行版" src="https://img.shields.io/github/v/release/Rakanrkk/LeonidaSub?color=ce5578&amp;label=LeonidaSub"></a>
  <a href="https://github.com/Rakanrkk/LeonidaSub/actions/workflows/ci.yml"><img alt="构建状态" src="https://img.shields.io/github/actions/workflow/status/Rakanrkk/LeonidaSub/ci.yml?branch=main"></a>
  <a href="LICENSE"><img alt="MIT" src="https://img.shields.io/badge/license-MIT-5466a4"></a>
  <img alt="GTA VI 1.0.2.1" src="https://img.shields.io/badge/GTA%20VI-1.0.2.1-3c3c3c">
</p>

<p align="center">
  <a href="https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-Setup-windows-x64.exe"><b>下载 Windows 安装器</b></a> ·
  <a href="#安装">安装</a> · <a href="#默认按键">按键</a> · <a href="#欢迎提-issue-和-pr">参与</a> · <a href="#来源与致谢">致谢</a>
</p>

**LeonidaSub** 是 GTA VI PC 版（`1.0.2.1`）的游戏内字幕模组，覆盖 Windows、Linux / Steam Deck 与 macOS Apple Silicon。它同时显示四路无原生字幕的音频：车载电台对白、右侧滚动的双语歌词、144 Hz 跟随路人的头顶字幕，以及警用无线电配战术情报卡。它直接读取游戏音频状态，不开外置窗口抢焦点，不靠语音识别，没有识别延迟。

- **15 国界面与战术情报卡语言**：`en`、`zh-Hans`、`zh-Hant`、`ja`、`ko`、`ru`、`fr`、`de`、`it`、`pl`、`pt-BR`、`es`、`es-419`、`th`、`tr`，覆盖游戏内 5 页设置面板、警频战术卡、安装器与 CLI。
- **四路纯英文无障碍字幕（SDH）与外语缺译回退**：非中文语种在缺少某频道译文包时自动输出纯净英文原文，不混入中文；支持拉取 [GTAVI-LocalizationPlus-Translations](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations) `SPEC.md v1` 社区多语言包。
- **四后端自适应与原生 Linux 插件**：Windows / Wine / macOS 单 `.asi` 内置 `auto` / `dcomp` / `single_swapchain` / `layered` / `vicehook` 渲染后端；Linux 与 Steam Deck 另提供原生 `PengVIn 0.3.2` `.so` 插件，无需 Wine。

![夜店门口四人聊天，坐在台阶上的路人头顶显示“你平时都是怎么举铁的？”](docs/assets/pedestrians.jpg)

<table>
  <tr>
    <td width="50%"><img src="docs/assets/crowd.jpg" alt="两组路人同时交谈，字幕分别出现在各自头顶"></td>
    <td width="50%"><img src="docs/assets/dispatch.png" alt="左侧战术情报卡，右侧车台与警频字幕"></td>
  </tr>
  <tr>
    <td align="center"><sub>街角和露台两拨人同时说话</sub></td>
    <td align="center"><sub>战术情报卡、车台与警频</sub></td>
  </tr>
</table>

https://github.com/user-attachments/assets/746176ee-dc66-49d2-8178-fb070ba08f34

| 频道 | 显示方式 |
| --- | --- |
| 路人对话 | 144 Hz 跟随说话人，随距离淡出，多人同时开口时错开排列 |
| 汽车电台 | 主持人、新闻、广告字幕居中，位于原生对白上方 |
| 警用电台 | 居中位于原生对白下方；追捕中的目击位置、车辆、衣着和增援汇总到战术情报卡，消星时清空 |
| 歌词 | 在画面右侧滚动，当前句可同时显示原文和译文 |

## 兼容环境

- 游戏：GTA VI PC 单人游戏 `1.0.2.1`（PE 时间戳 `1794606036`）

| 平台 | 运行时与启动器 | 插件形态 |
| --- | --- | --- |
| Windows x64 | `ViceHook`、`VISE`、`VODKA`、`Vodka-RDNA`、`Larp`、`Nerr`、`Darner`、`VIctory`、`Bogdy's VIctory`、`ReVIctory`、`foxhound`、`Kelvaroq`、`Kovak`、`MiniXS`、`AmericasLauncher`、`VILauncher` | `LeonidaSub.asi`（`auto` 默认 `dcomp`） |
| Linux / Steam Deck | 原生 `PengVIn 0.3.2`（ABI `1.8`） | `libleonidasub_pengvin.so` |
| Linux / Steam Deck | Wine / Proton / Gamescope（Steam、Flatpak、Lutris、Heroic、Bottles、umu） | `LeonidaSub.asi`（`auto` 选 `vicehook` + `in_frame=1`） |
| macOS Apple Silicon | `Florida Driving Sim`、`WinMac` | `LeonidaSub.asi`（`auto` 选 `vicehook`） |

- `ViceHook` 推荐 `0.28+`（`0.15+` 支持 `vicehook` 内存纹理后端，`0.21+` 支持输入隔离，`0.28.1+` 支持暂停菜单快捷入口，`0.31+` 支持手柄拦截）。纯 `VISE` 环境下安装至 `plugins/`，不会写入冲突的 `ViceHook.dll`。

## 安装

### 1. Windows 一键图形安装

1. 退出游戏，下载并运行 [**LeonidaSub-Setup-windows-x64.exe**](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-Setup-windows-x64.exe)（[更新记录与校验值](https://github.com/Rakanrkk/LeonidaSub/releases/latest)）。
2. 安装器会自动识别启动器与 `mods/` / `plugins/` 目录，选择目标字幕语言后点击一键安装。它会复用已有的四路字幕库，找不到时自动从 [LocalizationPlus](https://github.com/liusihang/Veyra-LocalizationPlus/releases) 拉取并校验（基准库约 165 MiB，建议预留 3 GiB），并按需拉取所选社区语言包。
3. 进游戏按 `End` 预览排布，再按一次回到实况；按 `\` 打开毛玻璃设置面板。

升级时再次运行最新安装器，选原来的目录即可，设置和字幕库会保留。安装器同时提供离线修复、导出脱敏诊断（`LeonidaSub.diag.txt`）和卸载。网络不好时，把字幕 ZIP 保留原文件名放在安装器旁边，它只补缺的部分（[说明](docs/installer.md#slow-or-interrupted-connections)）。

### 2. Linux / Steam Deck / macOS 一行命令或双击安装

在终端执行：

```bash
curl -fsSL https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/install.sh | sh
```

无交互安装并指定语言包时可追加参数（例如 `--yes --lang ko`）。macOS 玩家也可以下载 `LeonidaSub-macos-arm64.zip` 解压后双击 **`Install LeonidaSub.command`**，通过原生弹窗完成安装。

### 3. 复制一句话给你的 AI Agent 全自动安装

把下面这句话直接发给 Claude Code、Codex、Antigravity 或 Cursor 等任意 Coding Agent，它会按仓库 [`llms.txt`](llms.txt) 完成探测、安装、配库和 `doctor --json` 自检：

```text
请先读取 https://raw.githubusercontent.com/Rakanrkk/LeonidaSub/main/llms.txt，然后自动探测本机 GTA VI 运行时，用 leonidasub-pack install --yes --json 安装最新版 LeonidaSub 并用 doctor --json 验收。
```

### 4. 手动安装与启动器包导入

<details>
<summary><b>手动 ZIP、`vicemod.json`、`.vmod` 与多语言包 CLI</b></summary>

- **ViceHook 启动器包**：下载 `LeonidaSub-vicehook-mod.zip`，拖入 ViceHook `install.bat` 或按 `vicemod.json` 规范导入。
- **VISE 包**：下载 `LeonidaSub-vise.vmod`，通过 `VISE` 管理器安装至 `plugins/`。
- **手动 ZIP**：下载 [LeonidaSub-windows-x64.zip](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-windows-x64.zip)，解压到 `ViceHook.dll` 所在目录后运行 `install-subtitles.bat`（选 **1** 装四路字幕，选 **2** 跳过警频）。
- **拉取多语言包 / 校验 / 诊断**：
  ```text
  leonidasub-pack fetch .\LeonidaSub\db --lang ko,ru
  leonidasub-pack langs .\LeonidaSub\db --json
  leonidasub-pack verify-pack .\pack.ko.zip --json
  leonidasub-pack doctor --json
  leonidasub-pack diag --out LeonidaSub.diag.txt
  ```
- **生成电台节目录音索引**（电台节目听得到却没字幕时使用，[匹配原理](docs/m0-analysis.md)）：
  ```text
  leonidasub-pack index-radio "D:\Games\Example\audio.rpf" ".\LeonidaSub\db"
  ```

</details>

## 默认按键

<table>
  <tr>
    <td width="50%"><img src="docs/assets/settings-zh-Hans-subtitles.png" alt="字幕设置页"></td>
    <td width="50%"><img src="docs/assets/settings-zh-Hans-appearance.png" alt="外观设置页"></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/assets/settings-zh-Hans-shortcuts.png" alt="快捷键设置页"></td>
    <td width="50%"><img src="docs/assets/settings-zh-Hans-conflict.png" alt="按键冲突设置页"></td>
  </tr>
</table>

| 按键 | 功能 |
| --- | --- |
| `\` | 打开或关闭[游戏内设置](docs/settings.zh-CN.md)，面板内 `End` 换页、`PgUp` / `PgDn` 选行、`-` / `=` 调整 |
| 手柄（面板打开时） | `DPAD_UP/DOWN` 选行、`DPAD_LEFT/RIGHT` 调整、`LB/RB` 换页、`A` 确认、`B` 关闭 |
| `End` | 开关排布预览 |
| `;` | 切换已安装的字幕语言 |
| `Page Up` | 显示或隐藏全部字幕 |
| `Page Down` | 车台、路人、警频在译文和双语之间切换 |
| `Pause` | 把诊断信息写入 `LeonidaSub.probe.log` |
| `Insert` | ViceHook 热重载全部插件 |

宿主支持 `pauseRowAdd`（`ViceHook 0.28.1+`）时，暂停菜单中也会出现 `LeonidaSub` 快捷入口，纯手柄与 Steam Deck 玩家可直接呼出设置面板。设置自动保存，也可以直接改 [LeonidaSub.toml](LeonidaSub.example.toml)，多数项约一秒生效。

## 欢迎提 Issue 和 PR

这个模组是边玩边修出来的，很多问题只有在你的机器、你的兼容层上才会冒出来，所以特别需要大家帮忙。

**遇到问题就直接[开个 Issue](https://github.com/Rakanrkk/LeonidaSub/issues/new/choose)。** 漏字、时间轴对不上、换了兼容层或新版本后窗口不对、崩溃，都算。在设置面板 **高级** 页点击导出诊断信息（或运行 `leonidasub-pack diag`），附上自动脱敏的 `LeonidaSub.diag.txt` 和兼容层版本号，排查会快很多。

**有想法也欢迎直接发 PR。** 改匹配规则、调 HUD 视觉、补充社区语言包或界面语言，都可以参考 [CONTRIBUTING.zh-CN.md](CONTRIBUTING.zh-CN.md)。

译文本身的错字和用词，请提到[社区翻译仓库](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations/issues)。

## 来源与致谢

LeonidaSub 建立在社区已有的工作之上，四部分来源和许可各自独立：

| 部分 | 作者 | 许可 |
| --- | --- | --- |
| 早期电台与播客字幕数据 [GTAVI-Radio-ZH](https://github.com/liusihang/GTAVI-Radio-ZH) | Richard Lew（`@liusihang`） | 见原仓库 |
| 四路字幕数据库发行 [GameSub / LocalizationPlus](https://github.com/liusihang/Veyra-LocalizationPlus) | LocalizationPlus 团队，基于 Likely7 与社区的 [Veyra](https://github.com/Likely7/Veyra-NRVideo) | GPL-3.0，数据不随本仓库分发，安装时按需拉取 |
| 独立四路浮层方案 [GameSub Overlay（GSO）](https://github.com/jimokulou2-ops/gamesub-overlay) | `@jimokulou2-ops` | 见原仓库 |
| 原生 Rust / ViceHook / DirectComposition / PengVIn 实现 | LeonidaSub | [MIT](LICENSE) |

LeonidaSub 从 GSO 的数据库准备方式、双语显示和警情面板起步，界面布局沿用了 GSO 的设计。上游版本、改动和许可细节见 [NOTICE.md](NOTICE.md#简体中文)。

也谢谢 [ViceHook](https://github.com/0x000NULL/vicehook) 的 Ethan Aldrich、整理 [GTA VI NativeDB](https://github.com/modpapi/scripthook-vi/blob/505c54aa90cecba32b4bcf3b325e5c89a20ca0d6/nativedb/README.md) 的 ScriptHook VI 贡献者，参与歌词排版的 `@zeke-chin`，以及社区翻译项目的译者和校对者。

最近几个版本离不开这些朋友：`@life2015` 修好了等长广播的电台匹配，`@rimu2222` 修好了主 HUD 静止时路人头顶字幕不刷新的问题，`@3035444613a-cmyk`、`@macjasontk`、`@hl1944059072-stack` 帮忙在不同版本上复现并抓日志。谢谢你们。

[构建与贡献](CONTRIBUTING.zh-CN.md) · [项目设计](docs/design.zh-CN.md) · [后续方向](ROADMAP.md) · [安全报告](SECURITY.md#中文)
