# Project origins and credits · 项目来源与致谢

[English](#english) · [简体中文](#简体中文) · [NativeDB](#nativedb)

## English

LeonidaSub grew out of the subtitle work in [GameSub / LocalizationPlus][loc] and the standalone [GameSub Overlay (GSO)][gso]. We used GSO’s prepared GameSub libraries and its working four-channel interface as the starting point for the plugin.

### Subtitle databases and HUD credits

- **Early radio subtitles.** Richard Lew (`@liusihang`) published [GTAVI-Radio-ZH][radio] for radio and podcasts in Simplified and Traditional Chinese. [LocalizationPlus credits][loc-credit] trace the radio work back to this library.
- **GameSub / LocalizationPlus.** Richard Lew and the LocalizationPlus team built the subtitle system on [Veyra-NRVideo][veyra] by Likely7 and the Veyra contributors. They published the [four GameSub libraries][data] for radio, music, pedestrians and police dispatch. Thank you to `@zeke-chin` for work on the lyrics layout.
- **GameSub Overlay.** `@jimokulou2-ops` made the system usable as a standalone Windows overlay and provided [database preparation][gso-db], bilingual controls and a [localizable HUD][gso-hud]. We worked from [GSO v0.2.2][gso-tag]. Its [upstream manifest][manifest] identifies [LocalizationPlus commit `feab65c`][base] as the source of the bundled GameSub backend and HUD.
- **Translation and review.** The LocalizationPlus team maintains Simplified Chinese and selected Traditional Chinese subtitles. Thank you to the translators, glossary editors and reviewers at [GTAVI-LocalizationPlus-Translations][tr]. Send [text corrections][text-fixes] there and [timing or display reports][bugs] to LeonidaSub.

### What LeonidaSub adapts

| Area | Upstream work and changes in LeonidaSub |
| --- | --- |
| Playback | GSO identifies audio by fingerprint. The Rust plugin reads the game’s playback state through ViceHook and matches identifiers and timing against the same GameSub data. It can read a library already prepared by GSO. |
| Lyrics | The [LocalizationPlus lyrics layout][lyrics] supplies the text hierarchy, background gradient and equalizer motif. LeonidaSub draws the lines with DirectWrite and scrolls them with DirectComposition. |
| Dispatch | The [police panel][police] and [dispatch metadata][metadata] inform the location roles, unit states and clothing colors. LeonidaSub times police speech independently, shows it below the game’s dialogue and keeps additional reports on a separate board. |
| Installation | The pack utility downloads selected entries from [LocalizationPlus 2026.12.7][data] or imports a local GameSub library. It extracts the NPC track table from a temporary fingerprint database and decompresses the police subtitles and metadata. |

The ZIP and online installer contain the plugin and tools. The online installer reuses a prepared library or fetches data from the upstream release. Players install ViceHook separately.

The local offline build repacks the four [LocalizationPlus 2026.12.7 databases][data] into SQLite. It keeps the original and translated lines, speakers and timestamps. It omits fingerprints, selects pedestrian track fields and stores repeated police metadata once. [The conversion script][conversion] checks those fields against the input.

### ViceHook and GTA VI NativeDB

Thank you to Ethan Aldrich for [ViceHook][vh] (© 2026 Ethan Aldrich, [MIT][vh-license]). LeonidaSub binds the API of the loaded `ViceHook.dll` at runtime.

Thank you to the [PengVIn][pengvin] contributors for the [`pengvin-mod`][pengvin-mod] native Linux mod ABI (`0.3.2`, ABI `1.8`, [MIT][pengvin-mod-license]). `leonida-pengvin` embeds the C-ABI struct definitions from `pengvin-mod`.

The [ScriptHook VI contributors][native-credits] published the [GTA VI NativeDB for build 1794606036][native-table] under [CC BY 4.0][cc-by]. LeonidaSub converts selected names and IDs from [ViceHook’s copy][copy] to Rust constants. The technical notes also reproduce selected offsets, signatures and confidence ratings. See [NativeDB](#nativedb) below.

### Licenses and distribution

- The [MIT license](LICENSE) applies to LeonidaSub’s own code. `THIRD-PARTY-LICENSES.txt` contains the plugin, setup and pack utility dependency licenses and the two Creative Commons licenses referenced here.
- [Veyra][veyra-terms] (© 2026 Likely7 and Veyra contributors) and [LocalizationPlus][loc-terms] publish their software under GPL-3.0-only. [GSO][gso-terms] publishes its software under [GPL-3.0][gso-license]. Their authors retain their rights.
- The [translation project’s terms][tr-terms] cover original community translations and glossary entries under [CC BY-SA 4.0][cc-sa] to the extent contributors hold the rights. Where LeonidaSub adapts such licensed contributions, those adaptations remain under CC BY-SA 4.0. Preserve the credits and license link and identify changes when sharing them.
- Game dialogue, transcripts, lyrics, names and trademarks remain with their respective rights holders, including Rockstar Games and Take-Two Interactive. The database licenses only cover the rights held by their contributors.

## 简体中文

LeonidaSub 建立在 [GameSub / LocalizationPlus][loc] 的字幕工作和 [GameSub Overlay（GSO）][gso] 独立叠加层之上。开发之初，我们使用 GSO 准备好的 GameSub 字幕库，以它实际运行的四路字幕界面为基础，逐步将这套方案改成游戏内插件。

### 字幕项目与贡献者

- **早期电台字幕**　Richard Lew（`@liusihang`）发布的 [GTAVI-Radio-ZH][radio] 提供了电台和播客的简体、繁体中文字幕。[LocalizationPlus 的署名说明][loc-credit] 记录了这项早期工作。
- **GameSub / LocalizationPlus**　Richard Lew 和 LocalizationPlus 团队在 Likely7 与社区开发的 [Veyra-NRVideo][veyra] 上构建了字幕系统，发布了覆盖电台、歌曲、路人和警频的 [GameSub 四路数据库][data]。感谢 `@zeke-chin` 参与歌词排版。
- **GameSub Overlay**　`@jimokulou2-ops` 将这套系统做成了独立的 Windows 叠加层，提供[数据库准备工具][gso-db]、双语切换和[界面本地化][gso-hud]。LeonidaSub 起步时使用的是 [GSO v0.2.2][gso-tag]。该版的[上游清单][manifest]注明，随附的 GameSub 后端和界面来自 [LocalizationPlus 提交 `feab65c`][base]。
- **翻译与校对**　LocalizationPlus 团队维护简体中文和部分繁体中文字幕。感谢 [GTAVI-LocalizationPlus-Translations][tr] 的译者、术语整理者和校对者。译文问题请[反馈给翻译项目][text-fixes]，时间或显示错误请[反馈给 LeonidaSub][bugs]。

### 沿用的设计与本项目的改动

| 部分 | 上游贡献和 LeonidaSub 的改动 |
| --- | --- |
| 播放匹配 | GSO 用音频指纹识别播放内容。Rust 插件通过 ViceHook 读取游戏播放状态，按标识和时间匹配同一套 GameSub 数据，可以直接读取 GSO 准备好的库。 |
| 歌词 | 字号层次、背景渐变和均衡器图案沿用 [LocalizationPlus 歌词界面][lyrics]的设计。LeonidaSub 用 DirectWrite 排字，用 DirectComposition 滚动歌词。 |
| 警频 | 地点角色、增援状态和衣着颜色分类沿用上游的[警情面板][police]与[调度数据定义][metadata]。LeonidaSub 将警频字幕独立计时，放在原生对白下方，战术板只展示补充情报。 |
| 安装 | 安装工具从 [LocalizationPlus 2026.12.7 四库发行版][data] 按需下载，也能从本地 GameSub 库导入。路人库从临时指纹数据库提取音轨表，警频库解压字幕和警情元数据。 |

ZIP 和在线安装器提供插件和配套工具。在线安装器复用现有字幕库，缺库时从上游发行页下载。ViceHook 需单独安装。

本地离线版将 [LocalizationPlus 2026.12.7 四库][data]重新整理为 SQLite 文件，保留原文、译文、说话人和时间轴。它移除音频指纹，筛选路人音轨字段，并将重复的警情数据合并存储。[转换脚本][conversion]会对照输入库核验这些字段。

### 游戏接口与原生函数数据

感谢 Ethan Aldrich 开发 [ViceHook][vh]（© 2026 Ethan Aldrich，[MIT 许可][vh-license]）。LeonidaSub 在运行时调用已加载的 `ViceHook.dll`。

感谢 [PengVIn][pengvin] 贡献者以 [MIT 许可][pengvin-mod-license]发布 [`pengvin-mod`][pengvin-mod] 原生 Linux 插件接口（`0.3.2`，ABI `1.8`）。`leonida-pengvin` 内嵌了其 C-ABI 结构体定义。

感谢 [ScriptHook VI 贡献者][native-credits]以 [CC BY 4.0][cc-by] 发布 [GTA VI NativeDB（构建 1794606036）][native-table]。LeonidaSub 从 [ViceHook 收录的副本][copy]中选取函数名和编号，转换为 Rust 常量。技术文档另摘录了部分地址偏移、函数签名和可信度，详见下方 [NativeDB](#nativedb)。

### 许可与分发

- LeonidaSub 的原创代码采用 [MIT 许可](LICENSE)。`THIRD-PARTY-LICENSES.txt` 收录插件、安装器和打包工具的依赖许可，以及本文提及的两份知识共享许可全文。
- [Veyra][veyra-terms]（© 2026 Likely7 和 Veyra 贡献者）与 [LocalizationPlus][loc-terms] 的软件采用 GPL-3.0-only，[GSO][gso-terms] 的软件采用 [GPL-3.0][gso-license]。各作者保留其权利。
- [翻译项目许可][tr-terms]中的 [CC BY-SA 4.0][cc-sa] 适用于贡献者有权许可的原创译文和社区术语。LeonidaSub 对这部分已获许可内容的改编沿用 CC BY-SA 4.0。分享时请保留署名和许可链接，并标明改动。
- 游戏对白、听写原文、歌词、名称和商标等权利归 Rockstar Games、Take-Two Interactive 及其他相应权利人。数据库许可只涵盖贡献者享有的权利。

## NativeDB

The table covers the Rust constants for build `1794606036`. Unlisted constants are rated `corroborated`. The [technical notes](docs/m0-offsets.en.md) give each excerpt its own rating.

下表仅列出构建 `1794606036` 对应的 Rust 常量中评级有别于 `corroborated` 的条目。[技术文档](docs/m0-offsets.md)中的摘录逐项注明评级。

| Confidence · 可信度 | Names · 名称 |
| --- | --- |
| `verified-medium` | `PLAYER_PED_ID`, `GET_ENTITY_COORDS`, `GET_PLAYER_WANTED_LEVEL` |
| `inferred-medium` | `GET_PLAYER_RADIO_STATION_GENRE`, `GET_AMBIENT_VOICE_NAME_HASH`, `ENABLE_MOVIE_SUBTITLES` |
| `guide` | `_GET_LAST_PLAYED_SPEECH_FOR_PED`, `_GET_CRIME_DISPATCH_TYPE_FOR_PLAYER` |

[radio]: https://github.com/liusihang/GTAVI-Radio-ZH
[loc]: https://github.com/liusihang/Veyra-LocalizationPlus
[loc-credit]: https://github.com/liusihang/Veyra-LocalizationPlus/blob/main/THIRD_PARTY_NOTICES.md#audio-fingerprints-and-localization-hud-for-optional-gameradio-subtitles
[loc-terms]: https://github.com/liusihang/Veyra-LocalizationPlus/blob/main/NOTICE.md
[veyra]: https://github.com/Likely7/Veyra-NRVideo
[veyra-terms]: https://github.com/Likely7/Veyra-NRVideo/blob/main/NOTICE.md
[data]: https://github.com/liusihang/Veyra-LocalizationPlus/releases/tag/localizationplus-db-2026.12.7
[gso]: https://github.com/jimokulou2-ops/gamesub-overlay
[gso-tag]: https://github.com/jimokulou2-ops/gamesub-overlay/releases/tag/v0.2.2
[gso-terms]: https://github.com/jimokulou2-ops/gamesub-overlay/blob/v0.2.2/NOTICE.md
[gso-license]: https://github.com/jimokulou2-ops/gamesub-overlay/blob/v0.2.2/LICENSE
[gso-db]: https://github.com/jimokulou2-ops/gamesub-overlay/blob/v0.2.2/src/gamesub_overlay/database.py
[gso-hud]: https://github.com/jimokulou2-ops/gamesub-overlay/blob/v0.2.2/src/gamesub_overlay/hud_patch.py
[manifest]: https://github.com/jimokulou2-ops/gamesub-overlay/blob/v0.2.2/upstream/UPSTREAM.json
[base]: https://github.com/liusihang/Veyra-LocalizationPlus/commit/feab65c4dd46d5e2e627f53afda60c850f6b4051
[lyrics]: https://github.com/liusihang/Veyra-LocalizationPlus/blob/feab65c4dd46d5e2e627f53afda60c850f6b4051/qml/Veyra/overlay/RadioLyricsOverlay.qml
[police]: https://github.com/liusihang/Veyra-LocalizationPlus/blob/feab65c4dd46d5e2e627f53afda60c850f6b4051/qml/Veyra/overlay/PoliceChannelOverlay.qml
[metadata]: https://github.com/liusihang/Veyra-LocalizationPlus/blob/feab65c4dd46d5e2e627f53afda60c850f6b4051/scripts/gamesub/python/gamesub/police_ui_metadata.py
[tr]: https://github.com/liusihang/GTAVI-LocalizationPlus-Translations
[tr-terms]: https://github.com/liusihang/GTAVI-LocalizationPlus-Translations/blob/bebcf58453487e3a0ba07fa413c70fbf26a8996c/LICENSE-TRANSLATIONS.md
[conversion]: https://github.com/Rakanrkk/LeonidaSub/blob/main/scripts/installer_library.py
[text-fixes]: https://github.com/liusihang/GTAVI-LocalizationPlus-Translations/issues
[bugs]: https://github.com/Rakanrkk/LeonidaSub/issues/new/choose
[vh]: https://github.com/0x000NULL/vicehook
[vh-license]: https://github.com/0x000NULL/vicehook/blob/main/LICENSE
[pengvin]: https://github.com/vltg-g/VISF-PengVIn
[pengvin-mod]: https://github.com/vltg-g/VISF-PengVIn/tree/main/vendor/pengvin-mod
[pengvin-mod-license]: https://github.com/vltg-g/VISF-PengVIn/blob/main/vendor/pengvin-mod/Cargo.toml
[native-credits]: https://github.com/modpapi/scripthook-vi/blob/505c54aa90cecba32b4bcf3b325e5c89a20ca0d6/nativedb/README.md
[native-table]: https://github.com/modpapi/scripthook-vi/blob/505c54aa90cecba32b4bcf3b325e5c89a20ca0d6/nativedb/db/1794606036/native_table_full.json
[copy]: https://github.com/0x000NULL/vicehook/blob/496b2150291f2bfaa74271e2d0c8d391a270cc79/data/natives-1794606036.json
[cc-by]: https://creativecommons.org/licenses/by/4.0/
[cc-sa]: https://creativecommons.org/licenses/by-sa/4.0/
