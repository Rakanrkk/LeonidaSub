# Changelog · 更新记录

## v0.1.3 (2026-12-14)

**[Windows x64 ZIP](https://github.com/Rakanrkk/LeonidaSub/releases/download/v0.1.3/LeonidaSub-windows-x64.zip)** · [SHA-256](https://github.com/Rakanrkk/LeonidaSub/releases/download/v0.1.3/SHA256SUMS.txt) · [English guide](README.md) · [中文安装说明](README.zh-CN.md)

![Dispatch details and the two radio caption positions](docs/assets/dispatch.png)

### Dispatch timing and report history

- Police captions wait for playback to start. A call can sit in the queue longer than the whole recording. Captions now follow the sound through pauses, jumps and gaps between lines.
- Radio silence leaves the latest reports on screen until a correction, withdrawal or the end of the pursuit. A clock marks older reports. Urgent highlights and event banners still time out.
- Dispatch can describe a vehicle or a person across several calls. The board keeps those details together and separates reports about different suspects.

**Updating from v0.1.2** — Run `update-leonidasub.bat`, then restart the game or press **Insert** to reload all ViceHook plugins. Keep your existing settings and subtitle files. For timed dismissal, set `keep_intel_until_clear = false` under `[police]`. See [manual updates](README.md#updating-and-removal) for earlier versions.

LeonidaSub builds on Richard Lew’s [GameSub / LocalizationPlus](https://github.com/liusihang/Veyra-LocalizationPlus) and [GameSub Overlay (GSO)](https://github.com/jimokulou2-ops/gamesub-overlay) by `@jimokulou2-ops`. The radio work goes back to Richard’s [GTAVI-Radio-ZH](https://github.com/liusihang/GTAVI-Radio-ZH). Thank you to the subtitle authors, translators and HUD contributors. [Full credits](NOTICE.md#english)

### 警频字幕与战术板

- 警频录音排队时不再提前出字。即使等待时间超过整段录音的长度，字幕也会在语音起播后按实际进度显示，保留停顿和句间空白。
- 电台安静下来后，战术板保留本轮追捕中最近的有效情报。旧通报带时钟标记，紧急高亮和事件横幅仍会按时结束。更正或撤回只影响相关内容，消星后清空整板。
- 同一车辆或人物分几次播报的描述可以合并，不同嫌疑人的信息分别显示。

**从 v0.1.2 升级**可运行 `update-leonidasub.bat`，保留原配置与字幕库。重启游戏或按 **Insert** 重载全部 ViceHook 插件。要恢复定时收板，在 `[police]` 中设 `keep_intel_until_clear = false`。更早版本请看[手动更新说明](README.zh-CN.md#更新与卸载)。

LeonidaSub 在 Richard Lew 的 [GameSub / LocalizationPlus](https://github.com/liusihang/Veyra-LocalizationPlus) 和 `@jimokulou2-ops` 的 [GameSub Overlay（GSO）](https://github.com/jimokulou2-ops/gamesub-overlay) 基础上开发。早期电台字幕来自 Richard 的 [GTAVI-Radio-ZH](https://github.com/liusihang/GTAVI-Radio-ZH)。感谢字幕作者、译者和界面贡献者。[完整署名与上游说明](NOTICE.md#简体中文)

[Report an issue · 问题反馈](https://github.com/Rakanrkk/LeonidaSub/issues/new/choose)

## v0.1.2 (2026-12-14)

**[Windows x64 ZIP](https://github.com/Rakanrkk/LeonidaSub/releases/download/v0.1.2/LeonidaSub-windows-x64.zip)** · [SHA-256](https://github.com/Rakanrkk/LeonidaSub/releases/download/v0.1.2/SHA256SUMS.txt) · [English guide](README.md) · [中文安装说明](README.zh-CN.md)

![Dispatch board and radio layout](docs/assets/dispatch.png)

### Radio and dispatch

LeonidaSub builds on [GameSub / LocalizationPlus](https://github.com/liusihang/Veyra-LocalizationPlus) by Richard Lew and the [GameSub Overlay (GSO)](https://github.com/jimokulou2-ops/gamesub-overlay) project by `@jimokulou2-ops`. Thank you to the subtitle authors, translators and HUD contributors. [Full credits](https://github.com/Rakanrkk/LeonidaSub/blob/main/NOTICE.md#english)

- Car radio captions sit above native dialogue and police speech sits below it. Both use the same text renderer. **Page Down** toggles bilingual lines.
- Dispatch follows the playing speech, including delayed cues. The board only opens for extra information. It leaves the game's own stars, status bars and minimap clear. Locations, vehicle descriptions, separate suspects, outfits, reports and unit updates expire as they age.
- Fixed stale pedestrian lines, late radio track changes, lyrics highlighting during gaps, and overlays left behind on pause. Reloading a plugin during database startup is covered by a Windows integration test.
- Added per-channel language fallback and support for ViceHook builds without `gameInView`.

**First install** — Copy the [six plugin files](README.md#installation) next to the active `ViceHook.dll`. Run `install-subtitles.bat` and choose **1** for all channels. Test the layout with **End**. The ZIP contains no game files or subtitle databases.

**Upgrading from v0.1.0 or v0.1.1** — Extract to a separate folder and manually replace the ASI, pack utility, both batch files and example TOML. Keep your own `LeonidaSub.toml` and database. Older updaters may overwrite other files in a shared directory. Restart or press **Insert** in gameplay to reload all ViceHook plugins.

### 中文说明

LeonidaSub 在 Richard Lew 的 [GameSub / LocalizationPlus](https://github.com/liusihang/Veyra-LocalizationPlus) 和 `@jimokulou2-ops` 的 [GameSub Overlay（GSO）](https://github.com/jimokulou2-ops/gamesub-overlay) 基础上开发。感谢字幕作者、译者和界面贡献者。[完整署名与上游说明](https://github.com/Rakanrkk/LeonidaSub/blob/main/NOTICE.md#简体中文)

- 车台在原生对白上方，警频在下方，两路共用字体和描边。**Page Down** 切换双语。
- 警频按实际播放进度出字幕。战术板只在有补充情报时展开，避让状态条和小地图，警星沿用原版。位置、车辆、多人衣着和增援按通报更新，过期收起。
- 修复路人旧字幕残留、电台迟到编号漏匹配、间奏高亮和暂停残影。优化加载途中热重载，允许缺少 `gameInView` 的 ViceHook 加载。各频道独立选择可用语言。

**首次安装**请按[插件清单](README.zh-CN.md#安装)复制六个文件，运行 `install-subtitles.bat`，选 **1** 安装四路字幕。**End** 开关预览。

**旧版升级**请单独解压后手动替换 ASI、安装程序、两个批处理文件和示例配置，保留自己的 `LeonidaSub.toml` 和字幕库。旧版更新器可能覆盖其他同名文件。重启游戏或在游玩时按 **Insert** 重载所有 ViceHook 插件。

Tested in single-player on Windows x64 with build 1.0.2.1, Larp and ViceHook 0.3.4. [Feedback · 问题反馈](https://github.com/Rakanrkk/LeonidaSub/issues/new/choose)

## v0.1.1 (2026-12-14)

- Moved scrolling lyrics to independent DirectComposition visuals and measured wrapped lines with DirectWrite.
- Adjusted NPC projection, radio outlines, window positioning and plugin reload behavior.
- Added a GitHub release lookup fallback and checksum verification. [Release](https://github.com/Rakanrkk/LeonidaSub/releases/tag/v0.1.1)

- 滚动歌词使用独立的 DirectComposition 图层，通过 DirectWrite 测量折行后的文字高度。
- 调整路人字幕投影、电台描边、窗口定位和插件重载。
- 为 GitHub 发行版查询增加备用方式和校验值验证。[发行页](https://github.com/Rakanrkk/LeonidaSub/releases/tag/v0.1.1)

## v0.1.0 (2026-12-14)

- Initial Windows plugin for radio, music, ambient dialogue and police dispatch.
- Shipped the subtitle installer, update utility and offline preview. [Release](https://github.com/Rakanrkk/LeonidaSub/releases/tag/v0.1.0)

- Windows 插件支持汽车电台、歌曲、路人语音和警频字幕。
- 随附字幕库安装工具、更新工具和离线预览。[发行页](https://github.com/Rakanrkk/LeonidaSub/releases/tag/v0.1.0)
