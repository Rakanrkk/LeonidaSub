# LeonidaSub v1.0.0 多语种宣发与上架物料包

适用版本：`LeonidaSub v1.0.0`（GTA VI `1.0.2.1`，MIT 开源协议）
发行页：`https://github.com/Rakanrkk/LeonidaSub/releases/latest`

---

## 一、Nexus Mods 完整上架文案包

- **Mod Name**: `LeonidaSub - Real-Time 4-Channel Subtitles & Tactical Police HUD`
- **Summary**: `Zero-lag in-game subtitles for GTA VI (1.0.2.1): car radio, bilingual scrolling lyrics, 144Hz pedestrian overhead captions, and police dispatch with a tactical intel card. 15 UI languages, 100% English SDH fallback, Windows / Linux (PengVIn + Proton) / macOS support.`
- **Category**: `User Interface` / `Accessibility` / `Scripts & Plugins`
- **Tags**: `Subtitles`, `Accessibility`, `SDH`, `Radio`, `Lyrics`, `Police Dispatch`, `HUD`, `Multi-Language`, `PengVIn`, `ViceHook`, `VISE`, `Steam Deck`, `macOS`

### BBCode 版详情页（Nexus 编辑器直接粘贴）

```bbcode
[size=5][b]LeonidaSub v1.0.0[/b][/size]
[b]Real-time 4-channel in-game subtitles & tactical police dispatch HUD for GTA VI (1.0.2.1).[/b]
No speech recognition (ASR). No OCR. No external window stealing focus. LeonidaSub reads the game's audio state directly so captions stay in sync with zero recognition lag.

[size=4][b]What It Covers[/b][/size]
[list]
[*][b]Car Radio[/b]: Hosts, news, talk shows, and ads centered above native dialogue.
[*][b]Scrolling Lyrics[/b]: Right-side lyric panel with simultaneous original and translated lines.
[*][b]Pedestrian Overhead Captions[/b]: 144Hz sub-pixel head tracking that fades with distance and staggers when multiple NPCs talk at once.
[*][b]Police Radio & Tactical Intel Card[/b]: Dispatch radio captions below native dialogue, plus a top-left intel card tracking sighting status, vehicle color/type, suspect clothing, threats, and backup units (auto-clears when wanted level drops).
[/list]

[size=4][b]Built for Global Players & Accessibility[/b][/size]
[list]
[*][b]100% English SDH Fallback[/b]: Missing a translation pack for any channel? LeonidaSub cleanly outputs the original English source line with no blank boxes and no stray characters from other languages.
[*][b]15 UI & Tactical Card Languages[/b]: English, Simplified/Traditional Chinese, Japanese, Korean, Russian, French, German, Italian, Polish, Brazilian Portuguese, Spanish (ES / LatAm), Thai, and Turkish.
[*][b]One-Click Community Language Packs & Auto-Update[/b]: Fetch verified [url=https://github.com/liusihang/GTAVI-LocalizationPlus-Translations]GTAVI-LocalizationPlus-Translations[/url] packs straight from the installer or CLI; background auto-update (`Auto` / `Notify` / `Off`) keeps both the plugin and installed language packs current while preserving `LeonidaSub.toml`.
[/list]

[size=4][b]Full Platform Compatibility[/b][/size]
[list]
[*][b]Windows x64[/b]: Single `.asi` works on ViceHook (0.15+), pure VISE (0.7.1+), VODKA, Larp, Darner, VIctory, Kelvaroq, AmericasLauncher, and VILauncher.
[*][b]Linux / Steam Deck[/b]: Native [b]PengVIn (0.3.2 ABI 1.8) `.so` plugin[/b] with zero Wine overhead, plus Wine/Proton/Gamescope support via compact dirty-rect memory textures.
[*][b]macOS Apple Silicon[/b]: Florida Driving Sim (FDS) and WinMac support via [i]Install LeonidaSub.command[/i] or [i]install.sh[/i] with automatic backend selection.
[/list]

[size=4][b]Easy Installation[/b][/size]
[b]Option 1: Graphical Installer (Recommended)[/b]
Download [url=https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-Setup-windows-x64.exe]LeonidaSub-Setup-windows-x64.exe[/url] (Windows) or run the one-line installer on Linux/macOS:
[code]curl -fsSL https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/install.sh | sh[/code]

[b]Option 2: Let Your AI Agent Install It[/b]
Copy this sentence into Claude Code, Codex, Cursor, or Antigravity:
[code]Install LeonidaSub v1.0.0 for my GTA VI setup following https://raw.githubusercontent.com/Rakanrkk/LeonidaSub/main/llms.txt and verify with leonidasub-pack doctor --json.[/code]

[size=4][b]Default Keys[/b][/size]
[list]
[*][b]\[/b] / [b]LB + RB + D-Pad Down[/b]: Open / close the 5-page frosted-glass settings panel (43 options across 5 tabs; supports controller DPAD/A/B/LB/RB while open)
[*][b]End[/b]: Toggle layout preview
[*][b];[/b]: Cycle installed subtitle languages
[*][b]Page Up[/b]: Show / hide all subtitles
[*][b]Page Down[/b]: Switch between target-only and bilingual mode
[*][b]Pause[/b]: Write diagnostic log (`LeonidaSub.probe.log`)
[*][b]Insert[/b]: ViceHook hot-reload
[/list]

[size=4][b]Permissions & Credits[/b][/size]
LeonidaSub code is licensed under [b]MIT[/b]. No copyrighted game text or lyrics are bundled in this repository; subtitle databases are fetched at install time from upstream community releases.
[list]
[*]Early radio/podcast data: [url=https://github.com/liusihang/GTAVI-Radio-ZH]GTAVI-Radio-ZH[/url] by Richard Lew (@liusihang)
[*]Four-channel subtitle database releases: [url=https://github.com/liusihang/Veyra-LocalizationPlus]GameSub / LocalizationPlus[/url] (GPL-3.0, based on Veyra by Likely7 & community)
[*]Overlay layout inspiration: [url=https://github.com/jimokulou2-ops/gamesub-overlay]GameSub Overlay (GSO)[/url] by @jimokulou2-ops
[*]Script hook & native ecosystem: [url=https://github.com/0x000NULL/vicehook]ViceHook[/url] by Ethan Aldrich, [url=https://github.com/modpapi/scripthook-vi]ScriptHook VI NativeDB[/url], and [b]pengvin-mod[/b] (MIT)
[/list]
```

### Markdown 版详情页

LeonidaSub v1.0.0 adds real-time, zero-ASR subtitles for the four GTA VI PC (`1.0.2.1`) audio channels that lack native captions: car radio, right-side scrolling lyrics, 144Hz pedestrian overhead captions, and police radio paired with a top-left tactical intel card.

- **15 UI & Tactical Card Languages**: Native interface and dispatch card localization across `en`, `zh-Hans`, `zh-Hant`, `ja`, `ko`, `ru`, `fr`, `de`, `it`, `pl`, `pt-BR`, `es`, `es-419`, `th`, and `tr`.
- **100% English SDH Fallback**: Any untranslated channel falls back cleanly to original English text (`subtitle_source_only`), never leaving blank boxes or unintended languages.
- **Windows / Linux / Steam Deck / macOS**: One `.asi` supports ViceHook and pure VISE across Windows, Wine/Proton, and macOS (FDS/WinMac), plus a native Linux **PengVIn `.so`** plugin (`ABI 1.8`).
- **One-Click Install & Background Auto-Update**: Use the native graphical installer, `install.sh`, or paste the `llms.txt` line into your AI coding agent (`discover → install --yes --json → doctor --json`). Background auto-update verifies `SHA256SUMS.txt`, hot-swaps updates live, and refreshes installed community translation packs (`Auto` / `Notify` / `Off`).

---

## 二、LibertyCity 英文 + 俄语（Русский）双语上架文案包

### English

**LeonidaSub v1.0.0** — Real-time 4-channel subtitles for GTA VI PC (`1.0.2.1`): car radio talks, scrolling lyrics, 144Hz pedestrian overhead captions, and police radio with a tactical intel card. Reads audio state directly (no speech recognition lag). Includes full Russian UI & tactical card support, one-click Russian community radio pack download (untranslated lines smoothly display the original English text), and native installers for Windows (ViceHook / VISE), Linux (PengVIn `.so` & Proton/Steam Deck), and macOS (FDS / WinMac).

### Русский

**LeonidaSub v1.0.0** — внутриигровые субтитры в реальном времени для GTA VI PC (`1.0.2.1`) сразу по четырём каналам, где нет штатных субтитров: автомобильное радио, прокручивающиеся тексты песен справа, субтитры над головами прохожих (144 Гц) и полицейский эфир с тактической карточкой в левом верхнем углу.

Мод читает состояние аудио напрямую из игры — без распознавания речи и задержек.

**Особенности v1.0.0:**
- **Полный русский интерфейс и тактическая карточка полиции**: меню настроек (`\`), статусы погони, цвет/тип транспорта, приметы подозреваемых и подкрепления на русском языке.
- **Загрузка русского языкового пакета в один клик**: установщик автоматически подтягивает доступные русские субтитры радио из `GTAVI-LocalizationPlus-Translations`. Строки без перевода автоматически отображаются на английском оригинале — без пустых рамок и пропусков.
- **Все платформы из коробки**: Windows x64 (`ViceHook` / `VISE` / `VODKA` / `Larp` / `Darner` / `VIctory`), Linux и Steam Deck (нативный плагин `PengVIn .so` без Wine + поддержка Proton/Gamescope), macOS Apple Silicon (`Florida Driving Sim` / `WinMac`).
- **Простая установка**: запустите `LeonidaSub-Setup-windows-x64.exe` (Windows) или выполните `install.sh` (Linux/macOS).

---

## 三、海外社区首发帖（Reddit / GTAForums + 한국어）

### Reddit (`r/GTAVI` / `r/SteamDeck` / `r/linux_gaming`) & GTAForums

**Title:** `LeonidaSub v1.0.0: Zero-lag in-game subtitles for Car Radio, Lyrics, Pedestrians (144Hz), and Police Dispatch (Windows, native Linux PengVIn, Steam Deck & macOS)`

GTA VI's ambient world audio—car radio talk shows, music lyrics, street NPC banter, and police dispatch—doesn't ship with native captions. **LeonidaSub v1.0.0** reads the game's audio state directly (no ASR, no OCR, no external window stealing focus) and renders all four channels in game:

- **Car Radio & Scrolling Lyrics**: Talk/news/ads centered above dialogue, plus a scrolling lyric panel on the right.
- **144Hz Pedestrian Overhead Captions**: Follows each speaker's head with distance fade and automatic staggering in crowds.
- **Police Radio + Tactical Intel Card**: Dispatch captions plus a compact top-left card tracking sighting status, vehicle color/class, suspect clothing, and backup units.
- **100% English SDH Fallback**: If you're deaf/hard-of-hearing or just want clean English captions for every radio joke and dispatch callout, every channel works out of the box with original English text—plus 15 UI languages (`en`, `ko`, `ru`, `ja`, `de`, `fr`, `es`, `es-419`, `pt-BR`, `it`, `pl`, `th`, `tr`, `zh-Hans`, `zh-Hant`).
- **Linux / Steam Deck & macOS**: Ships a native **PengVIn `.so`** plugin (`ABI 1.8`, zero Wine overhead) alongside a single `.asi` supporting ViceHook, pure VISE, Proton/Gamescope, Florida Driving Sim, and WinMac.
- **MIT licensed** (subtitle databases are downloaded at install time from community releases).

Releases & installers: `https://github.com/Rakanrkk/LeonidaSub/releases/latest`

### 韩国社区（한국어）

**제목:** `LeonidaSub v1.0.0 — GTA VI 실시간 4채널 자막 모드 (라디오, 가사, 보행자 머리 위 자막, 경찰 무전 + 전술 카드)`

음성 인식(ASR)이나 OCR 없이 게임 내부 오디오 상태를 직접 읽어 지연 없이 4가지 채널 자막을 띄워 주는 오픈소스(MIT) 모드 **LeonidaSub v1.0.0**이 출시되었습니다.

- **네이티브 한국어 UI 및 경찰 전술 카드**: 설정 패널(`\`), 추격 상태, 차량 색상/차종, 용의자 인상착의, 지원 병력 정보가 한국어로 표시됩니다.
- **123만 개 한국어 자막 팩 원클릭 다운로드**: 설치기에서 `GTAVI-LocalizationPlus-Translations` 한국어 팩(라디오·보행자·경찰 무전 약 123만 줄)을 자동으로 받아옵니다. 아직 번역되지 않은 가사 등은 영문 원문으로 깔끔하게 표시되어 빈 칸이나 깨진 문자가 나오지 않습니다.
- **전 플랫폼 지원**: Windows(`ViceHook` / `VISE` / `VODKA` 등), Linux / Steam Deck(네이티브 `PengVIn .so` 및 Proton), macOS(`Florida Driving Sim` / `WinMac`).
- **설치**: `LeonidaSub-Setup-windows-x64.exe` 실행 또는 Linux/macOS에서 `curl -fsSL https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/install.sh | sh`

다운로드: `https://github.com/Rakanrkk/LeonidaSub/releases/latest`

---

## 四、中文社区首发帖（B站 / 小黑盒 / NGA / 贴吧 gta6吧 / TGFC）

**标题：** `GTA6 PC 实时四路字幕 LeonidaSub v1.0.0：车载电台 / 双语歌词 / 144Hz 路人头顶字幕 / 警频战术卡，全平台一键装`

GTA6 单机原生没给车载电台、歌曲歌词、街头路人和警用无线电做字幕。**LeonidaSub v1.0.0** 直接读取游戏音频状态，不走语音识别也没有识别延迟，进游戏就能同屏看到四路字幕：

1. **车载电台**：主持人吐槽、新闻、广告居中显示在原生对白上方。
2. **右侧滚动歌词**：当前句同时显示英文原文和译文。
3. **144Hz 路人头顶字幕**：跟着说话人脑袋走，随距离淡出，人多时自动错开不叠字。
4. **警用无线电 + 左上角战术情报卡**：追捕时的目击位置、车辆颜色/车型、衣着特征和增援单位汇总在左上角，消星自动清空。

**v1.0.0 重点更新：**
- **内置 15 国界面与战术板语言**，一键拉取社区多语言包；缺译频道自动显示干净的英文原文（也支持纯英文四路 SDH 无障碍字幕）。
- **全平台通吃**：Windows（`ViceHook` / `VISE` / `VODKA` / `Larp` / `Darner` / `VIctory` 等）、Linux 与 Steam Deck（原生 `PengVIn .so` 插件零 Wine 开销 + Proton/Gamescope 兼容）、macOS Apple Silicon（`Florida Driving Sim` / `WinMac`）。
- **装机与更新省心**：双击图形安装器自动找目录并配好字幕库（约 165 MiB，预留 3 GiB），进游戏后默认支持后台静默检查与热替换更新，并顺带同步已装社区翻译包的新增校对（可在 `\` → 高级页改为仅提示或关闭）。如果平时用 Claude Code / Codex / Cursor 这类 AI 助手，直接把下面这句话复制给它也能自动装完并自检：
  > `请按 https://raw.githubusercontent.com/Rakanrkk/LeonidaSub/main/llms.txt 为我的 GTA VI 安装 LeonidaSub v1.0.0，并用 leonidasub-pack doctor --json 验收。`

**常用快捷键**：`\` 或手柄 `LB + RB + 方向键下` 打开毛玻璃设置面板（支持手柄导航） / `End` 排布预览 / `;` 切换字幕语言 / `PgUp` 总开关 / `PgDn` 译文与双语切换。

开源地址与下载：`https://github.com/Rakanrkk/LeonidaSub/releases/latest`

---

## 五、B站 / 抖音 / YouTube Shorts 45 秒实机对比演示脚本

| 时间段 | 实机画面动作 | 原声采集点 | 同屏看点 | 屏幕简短花字 |
| --- | --- | --- | --- | --- |
| **0–5s** | 罪恶城夜晚霓虹街头切车内视角，左半屏无字幕 vs 右半屏 LeonidaSub 开启 | 车台主持人快速梗 + 背景音乐前奏 | 对比原生无字幕与车台+歌词瞬间同屏出现 | `GTA6 这些声音，原本没有字幕` |
| **5–15s** | 角色开车驶过街角，电台切歌 | 歌曲主歌与副歌切换 | 中上方车台对白切到右侧滚动双语歌词，零延迟对齐节奏 | `车载电台 + 右侧双语歌词` |
| **15–27s** | 下车走进夜店门口人群，快速左右甩视角 | 两拨路人同时交谈 | 144Hz 头顶字幕紧贴说话人头部移动，多人开口自动错开、随距离淡出 | `144Hz 跟随路人头顶，多人不叠字` |
| **27–37s** | 触发 2 星通缉驾车逃逸，再甩掉警车消星 | 警用无线电报出车型、颜色与位置 | 底部警频字幕 + 左上角战术情报卡实时汇总目击/车辆/衣着，消星瞬间清空 | `警频字幕 + 实时战术情报卡` |
| **37–45s** | 按 `\` 打开毛玻璃设置面板快速切中/英/韩/俄界面，最后切 GitHub Release 与安装器画面 | 轻音乐收尾 | 15 国语言切换、Windows / Steam Deck PengVIn / macOS 图标并列 | `开源免费 · 全平台一键安装 · LeonidaSub v1.0.0` |
