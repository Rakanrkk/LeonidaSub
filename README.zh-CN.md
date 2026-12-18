<p align="center">
  <img src="docs/assets/cover.svg" alt="LeonidaSub" width="100%">
</p>

<p align="center">
  <a href="README.md">English</a> · <b>简体中文</b> &nbsp;·&nbsp;
  <a href="https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-Setup-windows-x64.exe"><b>下载 Windows x64 安装器</b></a> &nbsp;·&nbsp;
  <a href="#安装">安装</a> · <a href="docs/settings.zh-CN.md">游戏内设置</a> · <a href="#更新与卸载">升级与卸载</a>
</p>

<p align="center">
  <a href="https://github.com/Rakanrkk/LeonidaSub/releases"><img alt="最新发行版" src="https://img.shields.io/github/v/release/Rakanrkk/LeonidaSub?color=ce5578&amp;label=LeonidaSub"></a>
  <a href="https://github.com/Rakanrkk/LeonidaSub/actions/workflows/ci.yml"><img alt="Windows 构建状态" src="https://github.com/Rakanrkk/LeonidaSub/actions/workflows/ci.yml/badge.svg?branch=main"></a>
  <a href="LICENSE"><img alt="MIT" src="https://img.shields.io/badge/license-MIT-5466a4"></a>
</p>

**LeonidaSub** 让《侠盗猎车手 VI》里的路人开口时，头顶就出现中文字幕。人走过去，字幕也跟着走。街边几拨人同时聊天，也能看出是谁在说话。汽车电台、警频和歌词可以分别开关，装好字幕库后即可离线使用。

## 实机演示

**完整演示 · 2 分 04 秒**　00:00 路人对话　00:09 车台　00:21 歌词　00:25 警频　00:43 预览　00:59 设置　01:43 安装维护

https://github.com/user-attachments/assets/746176ee-dc66-49d2-8178-fb070ba08f34

*单人游戏实录，含路人特写。四路字幕由插件实时绘制，歌词片段换用原创配乐。设置录自开发版，安装维护展示 v0.2.0 的实际窗口。*

![夜店门口四人聊天，坐在台阶上的路人头顶显示“你平时都是怎么举铁的？”](docs/assets/pedestrians.jpg)

<details>
<summary><b>路人对话预告 · 16 秒</b></summary>

https://github.com/user-attachments/assets/3d227ced-ae4c-4da7-a8ce-b843048562b3

*从 4K 实录中裁切，路人字号设为 `npc.scale_multiplier = 1.32`。*

</details>

<details>
<summary><b>查看两组路人同时交谈的实机截图和电台布局</b></summary>

![左边街角与右边露台各有一组路人在说话，字幕分别出现在说话人头顶](docs/assets/crowd.jpg)

*街角两人正在聊价格，露台上的人也在说话。*

![左侧为调度情报，右侧车台字幕在上、警频字幕在下，中间留给游戏原生对白](docs/assets/dispatch.png)

*两处画面均取自插件的布局预览。右图两路字幕之间的空白留给游戏原生对白。*

</details>

四路字幕库来自 [GameSub / LocalizationPlus](https://github.com/liusihang/Veyra-LocalizationPlus)，界面布局沿用了 [GameSub Overlay（GSO）](https://github.com/jimokulou2-ops/gamesub-overlay) 的设计。[项目来源与致谢](#项目来源与致谢)

| 频道 | 显示位置 |
| --- | --- |
| 路人对话 | 字幕跟随说话人，随距离淡出，多人同时开口时错开排列。 |
| 汽车电台 | 主持人、新闻、广告等节目字幕居中显示在原生对白上方。 |
| 警用电台 | 居中显示在原生对白下方，与汽车电台共用字体、描边和说话人样式。 |
| 歌词 | 在画面右侧滚动，当前句可同时显示原文和译文。 |

**战术板只展示警频补充的情报。** 追捕中，目击位置、行进方向、车辆、衣着和增援会随通报更新。电台安静下来后，最近的情报仍留在板上，时钟图标标出较早的通报。撤回时清掉对应内容，消星时清空整板。单纯升星不会弹板，也不会重复显示警星。

## 安装

实测环境为 Windows x64、GTA VI 单人游戏 `1.0.2.1`（PE 时间戳 `1794606036`）、Larp 和 ViceHook `0.3.4`。其他游戏版本和兼容层仍需实机验证。

### Windows 安装器

1. 退出游戏。下载并双击 [**LeonidaSub-Setup-windows-x64.exe**](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-Setup-windows-x64.exe)。[更新记录及校验值](https://github.com/Rakanrkk/LeonidaSub/releases/latest)
2. 安装器会自动查找游戏和 ViceHook。核对插件目录，点 **一键安装**。如果有多个目录，选择你启动游戏所用的那一份。
3. 进入单人游戏，按 **End** 预览布局，再按一次返回实况。v0.2.0 起，按 `\` 打开[游戏内设置](docs/settings.zh-CN.md)。

安装器优先复用可用的四路字幕库。也可点 **选择已有字幕库**，指定 GSO 的 `db/GameSub`。找不到完整库时，安装器会自动从 [LocalizationPlus 2026.12.7](https://github.com/liusihang/Veyra-LocalizationPlus/releases/tag/localizationplus-db-2026.12.7) 下载并校验四路字幕，下载量约 165 MiB，请预留 3 GiB 磁盘空间。

**慢网或离线安装**　v0.2.0 起，可以把原版字幕 ZIP 保留原文件名放在安装器旁边。安装器只下载缺少的部分。下载中断后重新运行，可复用已校验数据。[下载与恢复说明](docs/installer.md#slow-or-interrupted-connections)

**没找到 ViceHook？** 手动选择游戏目录或 `ViceHook.dll` 所在的插件目录。尚未安装时，请按所用兼容层的说明[安装 ViceHook](https://github.com/0x000NULL/vicehook#install)，再运行安装器。

歌词和汽车电台提供简繁中文，选择繁体时，路人和警频回退到简体。原文取决于对应条目。详见[来源与授权说明](NOTICE.md#简体中文)。

<details>
<summary><b>手动安装 ZIP</b></summary>

1. 按所用兼容层的说明安装 [ViceHook](https://github.com/0x000NULL/vicehook#install)。找到正在生效的 `ViceHook.dll`，插件只装在它所在的目录。
2. 下载 [LeonidaSub-windows-x64.zip](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-windows-x64.zip)，解压到临时文件夹。初次安装时，将下面六个文件复制到插件目录。
   ```text
   LeonidaSub.asi
   LeonidaSub.toml
   LeonidaSub.example.toml
   leonidasub-pack.exe
   install-subtitles.bat
   update-leonidasub.bat
   ```
3. 在插件目录双击 `install-subtitles.bat`。选 **1** 安装四路字幕，下载约 165 MiB，建议预留 3 GiB。选 **2** 跳过警频，下载约 30 MiB，建议预留 200 MiB。字幕库保存在 `LeonidaSub/db/`。已有兼容的字幕库时，将 `general.db_dir` 设为库目录的绝对路径即可。使用 GSO 的玩家请选择已准备好的 `db/GameSub` 文件夹。
4. 进入实际游玩画面，按 **End** 检查布局，再按一次退出预览，等待游戏内播报。

</details>

<details>
<summary><b>可选修复 · 电台节目漏字幕</b></summary>

如果能听到新闻、广告或主持人串场却看不到字幕，安装字幕库后，在插件目录用 PowerShell 运行一次以下命令。把示例路径换成本机的 `audio.rpf` 和包含 `radio` 文件夹的字幕库根目录。

```powershell
.\leonidasub-pack.exe index-radio "D:\Games\Example\audio.rpf" ".\LeonidaSub\db"
```

重启游戏后生效。命令离线读取已验证的 1.0.2.1 版元数据，只在字幕库内生成 `radio/recordings.v1.json`。遇到不支持的格式会保留已有索引。字幕库的音频版本变化后需重新生成。将该 JSON 文件移出目录即可恢复常规匹配。[查看匹配原理](docs/m0-analysis.md)

</details>

## 默认按键

按 `\` 打开或关闭[游戏内设置](docs/settings.zh-CN.md)。面板内按 **End** 换页，**PgUp / PgDn** 选行，减号或等号调整。设置自动保存，关闭面板后可使用下列快捷键。

![设置面板显示字幕语言和各频道的实际译文语言](docs/assets/settings-zh-Hans-subtitles.png)

| 按键 | 功能 |
| --- | --- |
| 英文分号 `;` | 切换已安装的字幕语言。 |
| **Page Up** | 显示或隐藏全部字幕。 |
| **Page Down** | 在译文和双语之间切换汽车电台、路人和警频。保留歌词设置，已关闭或仅原文的频道也保持原样。 |
| **End** | 开关布局预览。预览使用自拟台词。 |
| **Pause** | 在游玩时把诊断信息写入 `LeonidaSub.probe.log`。 |
| **Insert** | ViceHook 默认重载键，会重新加载**全部插件**。 |

也可编辑 [LeonidaSub.toml](LeonidaSub.example.toml)，多数设置约一秒生效。更换字体或原地替换数据库文件后请重载插件。v0.1.6 及更早版本通过配置文件保存偏好。

<details>
<summary><b>语言、位置和独立开关</b></summary>

`music`、`radio`、`npc` 和 `police` 都有各自的 `display` 选项。可填 `target_only`（译文）、`source_only`（原文）、`bilingual`（双语）或 `off`（关闭）。缺少其中一种文本时会尝试使用另一种。

游戏有时会推进听不到的背景警频。自 v0.1.6 起，无星时开始的通报默认不显示字幕。如果你在无星时也能听到警频，可在 `[police]` 中设置 `show_ambient_captions = true`。

战术板默认保留本轮追捕的情报直到消星。喜欢旧版自动收起的方式，可在 `[police]` 中设置 `keep_intel_until_clear = false`。

只想看警频字幕时，修改现有的 `[police]` 段。

```toml
[police]
display = "bilingual"
show_caption = true
show_status_card = false
show_major_event_banner = false
```

战术板的 `anchor` 支持 `top_left`、`top_right`、`bottom_left`、`bottom_right`、`above_minimap`（小地图上方）和 `below_wanted`（原生警星下方）。选了右侧位置且歌词占用右侧时，板面暂时移到左侧。布局按预留区域避让状态条和小地图，自定义 HUD 或游戏安全区可能改变实际间距。

`general.language` 默认 `zh-Hans`，繁体用 `zh-Hant`。按游戏内的字幕大小手动设置 `npc.native_subtitle_size`。需要显示歌名和歌手时，开启 `music.show_header_card`。与其他模组的快捷键冲突时，可关闭对应菜单或调整 `[hotkeys]`。

</details>

## 更新与卸载

先退出游戏，运行[最新安装器](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-Setup-windows-x64.exe)，选择原来的插件目录。v0.2.0 起，安装器提供三种操作。

- **安装或升级**　保留设置和可用字幕库，补齐缺少的频道。
- **离线修复**　从安装器恢复程序文件。遇到本地修改，先核对清单，再决定是否另存并修复。
- **卸载**　仅移除可核实的程序文件和安装记录。配置、字幕库、日志和其他模组会保留。如果改过 ASI，请将卸载后留在原处的 ASI 移出插件目录，避免继续加载。

**用旧版 BAT 升级过，或手动解压了 ZIP？** 请运行一次最新 EXE，选 **安装或升级**，补齐 `LeonidaSub.install.json`。缺少这份记录时，v0.2.0 更新器下次可能把官方文件当作本地改动而停止。只装过 ASI 的用户也请直接运行 EXE。

完整安装、有安装记录且没改过程序文件时，也可双击 ASI 旁的 `update-leonidasub.bat`。旧版批处理可能覆盖本地改动。v0.2.0 及更早版本的更新器替换自身时，可能留下一个不再使用的 `.exe.old_*` 文件。

## 常见问题

| 现象 | 排查方法 |
| --- | --- |
| 按 `\` 没有反应 | 在正常游玩画面输入，退出输入法组字和其他菜单。检查插件版本是否达到 v0.2.0，以及 `[hotkeys]` 是否改过按键。 |
| 按 **End** 没有画面 | 回到正常游玩画面，按一次 **Page Up** 再试。检查 ASI 旁的日志是否有 `InlineDComp OK`，确认 ViceHook 只加载了一份插件。 |
| 预览正常，游戏中没有字幕 | 退出预览，在日志里找 `DB Ready` 和对应频道数量。确认 `db_dir` 指向包含各频道子目录的文件夹。 |
| 有警频字幕，没看到战术板 | 单纯升星或一般呼叫不会开板。详见[警频识别与显示条件](docs/police.md)。 |
| 下载中断 | 重新运行 EXE 重试。使用 ZIP 内的 `install-subtitles.bat` 时，可以复用已下载的有效文件，选项 2 会保留已有警频库。 |

[反馈问题](https://github.com/Rakanrkk/LeonidaSub/issues/new/choose) · [构建与贡献](CONTRIBUTING.zh-CN.md) · [项目设计](docs/design.zh-CN.md) · [后续方向](ROADMAP.md) · [安全报告](SECURITY.md#中文)

## 项目来源与致谢

- **字幕与界面**　感谢 Richard Lew（`@liusihang`）制作早期电台和播客字幕库 [GTAVI-Radio-ZH](https://github.com/liusihang/GTAVI-Radio-ZH)，并在 Likely7 和社区开发的 [Veyra](https://github.com/Likely7/Veyra-NRVideo) 上开发 [LocalizationPlus](https://github.com/liusihang/Veyra-LocalizationPlus)。四路字幕库、逐句歌词和警情数据来自该团队，`@zeke-chin` 参与了歌词排版。
- **独立叠加层**　感谢 `@jimokulou2-ops` 开发 [GameSub Overlay](https://github.com/jimokulou2-ops/gamesub-overlay)，让四路字幕能在 Windows 上独立运行。LeonidaSub 从 GSO 的数据库准备方式、双语显示和警情面板起步。
- **翻译与校对**　感谢 LocalizationPlus 团队维护简体中文和部分繁体字幕，也感谢[社区翻译项目](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations)的译者、术语整理者和校对者。错译和用词问题可[反馈到翻译仓库](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations/issues)。
- **游戏接口**　感谢 Ethan Aldrich 的 [ViceHook](https://github.com/0x000NULL/vicehook) 提供插件加载和调用接口，感谢 ScriptHook VI 贡献者在 [GTA VI NativeDB](https://github.com/modpapi/scripthook-vi/blob/505c54aa90cecba32b4bcf3b325e5c89a20ca0d6/nativedb/README.md) 中整理游戏函数名称和编号。

[上游版本、改动与许可](NOTICE.md#简体中文) · [LeonidaSub 原创代码的 MIT 许可](LICENSE)
