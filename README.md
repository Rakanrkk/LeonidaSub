<p align="center">
  <img src="docs/assets/cover.svg" alt="LeonidaSub" width="100%">
</p>

<p align="center">
  <b>简体中文</b> · <a href="README.en.md">English</a>
</p>

<p align="center">
  <a href="https://github.com/Rakanrkk/LeonidaSub/releases"><img alt="最新发行版" src="https://img.shields.io/github/v/release/Rakanrkk/LeonidaSub?color=ce5578&amp;label=LeonidaSub"></a>
  <a href="https://github.com/Rakanrkk/LeonidaSub/actions/workflows/ci.yml"><img alt="构建状态" src="https://github.com/Rakanrkk/LeonidaSub/actions/workflows/ci.yml/badge.svg?branch=main"></a>
  <a href="LICENSE"><img alt="MIT" src="https://img.shields.io/badge/license-MIT-5466a4"></a>
  <img alt="GTA VI 1.0.2.1" src="https://img.shields.io/badge/GTA%20VI-1.0.2.1-3c3c3c">
</p>

<p align="center">
  <a href="https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-Setup-windows-x64.exe"><b>下载 Windows 安装器</b></a> ·
  <a href="#安装">安装</a> · <a href="#默认按键">按键</a> · <a href="#欢迎提-issue-和-pr">参与</a> · <a href="#来源与致谢">致谢</a>
</p>

**LeonidaSub** 是 GTA VI PC 版（`1.0.2.1`）的游戏内字幕 `.asi` 模组，同时显示四路字幕：车载电台对白、右侧滚动的双语歌词、跟着路人走的头顶字幕，以及警用无线电配左上角战术情报卡。它直接读取游戏音频状态，用本地 DirectComposition 分层覆盖层绘制，不开外置窗口抢焦点，也不靠语音识别，所以没有识别延迟。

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
| 路人对话 | 跟随说话人，随距离淡出，多人同时开口时错开排列 |
| 汽车电台 | 主持人、新闻、广告字幕居中，位于原生对白上方 |
| 警用电台 | 居中位于原生对白下方；追捕中的目击位置、车辆、衣着和增援汇总到战术情报卡，消星时清空 |
| 歌词 | 在画面右侧滚动，当前句可同时显示原文和译文 |

## 兼容环境

- 游戏：GTA VI PC 单人游戏 `1.0.2.1`（PE 时间戳 `1794606036`），Windows x64
- 兼容层：`VODKA`（`0.8` / `0.9+`）、`VISE`（`0.9+`）、`Larp`、`Darner`、`VIctory`
- 插件加载：[ViceHook](https://github.com/0x000NULL/vicehook)，推荐 `0.28+`，游戏内按 `Insert` 热重载

## 安装

### 推荐：图形安装器

1. 退出游戏，下载并运行 [**LeonidaSub-Setup-windows-x64.exe**](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-Setup-windows-x64.exe)（[更新记录与校验值](https://github.com/Rakanrkk/LeonidaSub/releases/latest)）。
2. 安装器会找到游戏和 `ViceHook.dll` 所在目录，点 **一键安装**。它会复用已有的四路字幕库，找不到时自动从 [LocalizationPlus](https://github.com/liusihang/Veyra-LocalizationPlus/releases) 拉取并校验，下载约 165 MiB，请预留 3 GiB。
3. 进游戏按 `End` 预览排布，再按一次回到实况；按 `\` 打开毛玻璃设置面板。

升级时再次运行最新安装器，选原来的目录即可，设置和字幕库会保留。安装器还提供离线修复和卸载。网络不好时，把字幕 ZIP 保留原文件名放在安装器旁边，它只补缺的部分（[说明](docs/installer.md#slow-or-interrupted-connections)）。

<details>
<summary><b>手动安装：ZIP + 命令行</b></summary>

1. 下载 [LeonidaSub-windows-x64.zip](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-windows-x64.zip)，把里面的文件复制到 `ViceHook.dll` 所在目录：
   ```text
   LeonidaSub.asi
   LeonidaSub.toml
   LeonidaSub.example.toml
   leonidasub-pack.exe
   install-subtitles.bat
   update-leonidasub.bat
   ```
2. 双击 `install-subtitles.bat`：选 **1** 装四路字幕，选 **2** 跳过警频（约 30 MiB）。字幕库保存在 `LeonidaSub/db/`，已有兼容库时把 `general.db_dir` 指过去即可。
3. 以后更新运行 `update-leonidasub.bat`，或直接用 `leonidasub-pack.exe` 命令行。

电台节目听得到却没字幕时，可以生成录音索引，重启游戏生效（[匹配原理](docs/m0-analysis.md)）：

```powershell
.\leonidasub-pack.exe index-radio "D:\Games\Example\audio.rpf" ".\LeonidaSub\db"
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
| `End` | 开关排布预览 |
| `;` | 切换已安装的字幕语言 |
| `Page Up` | 显示或隐藏全部字幕 |
| `Page Down` | 车台、路人、警频在译文和双语之间切换 |
| `Pause` | 把诊断信息写入 `LeonidaSub.probe.log` |
| `Insert` | ViceHook 热重载全部插件 |

设置自动保存，也可以直接改 [LeonidaSub.toml](LeonidaSub.example.toml)，多数项约一秒生效。

## 欢迎提 Issue 和 PR

这个模组是边玩边修出来的，很多问题只有在你的机器、你的兼容层上才会冒出来，所以特别需要大家帮忙。

**遇到问题就直接[开个 Issue](https://github.com/Rakanrkk/LeonidaSub/issues/new/choose)。** 漏字、时间轴对不上、换了兼容层或新版本后窗口不对、崩溃，都算。顺手附上 `mods/LeonidaSub.probe.log`（游戏里按 `Pause` 能写一份）和兼容层版本号，我查起来会快很多。

**有想法也欢迎直接发 PR。** 改匹配规则、调 HUD 的视觉、补一门界面语言，或者顺手修个小毛病都很好。Windows 上 MSVC 构建和从其他系统用 `x86_64-pc-windows-gnu` 交叉编译都已经跑通，环境搭起来不麻烦，步骤见 [CONTRIBUTING.zh-CN.md](CONTRIBUTING.zh-CN.md)。

译文本身的错字和用词，请提到[社区翻译仓库](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations/issues)。

## 来源与致谢

LeonidaSub 建立在社区已有的工作之上，四部分来源和许可各自独立：

| 部分 | 作者 | 许可 |
| --- | --- | --- |
| 早期电台与播客字幕数据 [GTAVI-Radio-ZH](https://github.com/liusihang/GTAVI-Radio-ZH) | Richard Lew（`@liusihang`） | 见原仓库 |
| 四路字幕数据库发行 [GameSub / LocalizationPlus](https://github.com/liusihang/Veyra-LocalizationPlus) | LocalizationPlus 团队，基于 Likely7 与社区的 [Veyra](https://github.com/Likely7/Veyra-NRVideo) | GPL-3.0，数据不随本仓库分发，安装时按需拉取 |
| 独立四路浮层方案 [GameSub Overlay（GSO）](https://github.com/jimokulou2-ops/gamesub-overlay) | `@jimokulou2-ops` | 见原仓库 |
| 原生 Rust / ViceHook / DirectComposition 实现 | LeonidaSub | [MIT](LICENSE) |

LeonidaSub 从 GSO 的数据库准备方式、双语显示和警情面板起步，界面布局沿用了 GSO 的设计。上游版本、改动和许可细节见 [NOTICE.md](NOTICE.md#简体中文)。

也谢谢 [ViceHook](https://github.com/0x000NULL/vicehook) 的 Ethan Aldrich、整理 [GTA VI NativeDB](https://github.com/modpapi/scripthook-vi/blob/505c54aa90cecba32b4bcf3b325e5c89a20ca0d6/nativedb/README.md) 的 ScriptHook VI 贡献者，参与歌词排版的 `@zeke-chin`，以及社区翻译项目的译者和校对者。

最近几个版本离不开这些朋友：`@life2015` 修好了等长广播的电台匹配，`@rimu2222` 修好了主 HUD 静止时路人头顶字幕不刷新的问题，`@3035444613a-cmyk`、`@macjasontk`、`@hl1944059072-stack` 帮忙在不同版本上复现并抓日志。谢谢你们。

[构建与贡献](CONTRIBUTING.zh-CN.md) · [项目设计](docs/design.zh-CN.md) · [后续方向](ROADMAP.md) · [安全报告](SECURITY.md#中文)
