<div align="center">

<img src="docs/assets/cover.svg" alt="LeonidaSub" width="100%">

<br/>

<a href="README.md">简体中文</a> &nbsp;&middot;&nbsp; <b>English</b>

<br/>

<a href="https://github.com/Rakanrkk/LeonidaSub/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/Rakanrkk/LeonidaSub?style=flat-square&amp;color=ce5578&amp;label=Release"></a>
<a href="https://github.com/Rakanrkk/LeonidaSub/releases"><img alt="Total downloads" src="https://img.shields.io/github/downloads/Rakanrkk/LeonidaSub/total?style=flat-square&amp;color=2ab7a9&amp;label=Downloads"></a>
<a href="https://github.com/Rakanrkk/LeonidaSub/actions/workflows/ci.yml"><img alt="CI status" src="https://img.shields.io/github/actions/workflow/status/Rakanrkk/LeonidaSub/ci.yml?branch=main&amp;style=flat-square&amp;label=Win%20%7C%20Linux%20%7C%20macOS%20CI"></a>
<img alt="GTA VI 1.0.2.1" src="https://img.shields.io/badge/GTA%20VI-1.0.2.1%20(1794606036)-3c3c3c?style=flat-square">
<img alt="1.26M+ Cues across 4 Channels" src="https://img.shields.io/badge/Cues-1.26M%2B%20%C2%B7%204%20Channels-0ea5e9?style=flat-square">
<img alt="15 UI Languages + English SDH" src="https://img.shields.io/badge/i18n-15%20UI%20Languages%20%2B%20English%20SDH-6366f1?style=flat-square">
<a href="LICENSE"><img alt="MIT" src="https://img.shields.io/badge/License-MIT-10b981?style=flat-square"></a>

<br/>

<a href="https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-Setup-windows-x64.exe"><b>Download Windows Installer</b></a> &nbsp;&middot;&nbsp;
<a href="#install-30-seconds">30s Install</a> &nbsp;&middot;&nbsp;
<a href="#1-line-ai-agent-install">AI Agent Install</a> &nbsp;&middot;&nbsp;
<a href="#platform-compatibility--verification-matrix">Compatibility Matrix</a> &nbsp;&middot;&nbsp;
<a href="#15-languages--english-sdh-packs">Languages &amp; SDH</a> &nbsp;&middot;&nbsp;
<a href="#performance--overhead-benchmarks">Benchmarks</a> &nbsp;&middot;&nbsp;
<a href="#controls--gamepad-support">Controls</a> &nbsp;&middot;&nbsp;
<a href="#call-for-live-testers--feedback">Call for Testers</a> &nbsp;&middot;&nbsp;
<a href="#troubleshooting-faq">FAQ</a>

</div>

---

**LeonidaSub** is a native in-process real-time 4-channel subtitle and tactical police dispatch HUD mod for offline single-player GTA VI (Xbox Series build `1.0.2.1`, PE timestamp `1794606036`) across **Windows x64**, **Linux / Steam Deck (native `PengVIn` `.so` and Wine/Proton)**, and **macOS Apple Silicon**.

GTA VI only ships native captions for story missions and cutscenes—leaving **car radio talk shows/news/ads, 830+ song lyrics, street pedestrian banter, and police scanner transmissions** completely uncaptioned. LeonidaSub reads RAGE audio playback state and spatial entities directly in process to render all four channels simultaneously:

<p align="center">
  <img src="docs/assets/overview-en.png" alt="LeonidaSub v1.0.0 4-Channel Real-Time Subtitles Overview" width="100%">
</p>

### Why Direct Engine Audio State Instead of Speech Recognition (ASR) or Screen OCR?

- **Zero Recognition Latency**: Reads active playback slots, sound handles, and millisecond audio clocks directly from memory. Captions appear on the exact syllable playback starts, hide automatically on pause/alt-tab/cutscenes, and stay visible in Cinematic Camera mode.
- **Zero Extra GPU VRAM**: Runs no local Whisper, ONNX, or OCR models and consumes no inference VRAM—critical on 8 GB GPUs running DLSS or FSR Frame Generation.
- **No Focus-Stealing Windows or Audio Loopback**: Requires no virtual audio cables or PipeWire loopback hacks. Uses a dedicated 144 Hz click-through DirectComposition layer by default on Windows 11, with seamless in-frame rendering on Linux `PengVIn`, Proton/Gamescope, macOS Metal bridges, and OBS Game Capture.
- **Live Receiver-Based Police Audibility (`caption_trigger = "auto"`)**: Verifies active police vehicle/officer scanner receivers, player vehicle ownership, and audio listener distance—keeping silent background broadcasts hidden indoors or on quiet zero-star streets while automatically surfacing audible scanner chatter when you sit in a police cruiser or walk near a responding officer (including mid-line pickup and exit hiding), with full coverage during pursuits and flashing-star escapes.

![Four people chatting outside a nightclub; the pedestrian sitting on the steps has an overhead caption](docs/assets/pedestrians.jpg)

<table>
  <tr>
    <td width="50%"><img src="docs/assets/crowd.jpg" alt="Two groups talking at once, each caption above its speaker"></td>
    <td width="50%"><img src="docs/assets/dispatch.png" alt="Tactical intel card on the left, car radio and police captions on the right"></td>
  </tr>
  <tr>
    <td align="center"><sub>Multiple street conversations tracked at 144 Hz with automatic crowd staggering</sub></td>
    <td align="center"><sub>Top-left tactical card collects sightings, vehicle specs, outfits &amp; backup while radio &amp; dispatch sit above/below dialogue</sub></td>
  </tr>
</table>

https://github.com/user-attachments/assets/746176ee-dc66-49d2-8178-fb070ba08f34

| Channel | Matching &amp; On-Screen Behavior |
| --- | --- |
| **Pedestrian Overhead** | Resolves active speech instances and `SKEL_Head` bone world positions with 144 Hz velocity dead-reckoning; scales and fades with distance, staggers overlapping speakers clear of the reticle and native dialogue band, with optional amortized 3D line-of-sight (LOS) raycasts |
| **Car Radio** | Matches active radio slots, entry hashes, stream IDs, and offline `audio.rpf` recording hashes (distinguishing equal-length ads, news, and 2-hour+ talk shows), centered above native dialogue |
| **Police Radio + Tactical Intel Card** | Tracks scanner phrases and registered officer one-shot replies (`OneShot`), timed to live audio progress below native dialogue; sightings, vehicle color/class, multi-suspect clothing, threats, and backup stages aggregate on the tactical card and clear when stars drop |
| **Scrolling Lyrics** | Dedicated high-refresh right-hand lyric panel highlighting the active line with smooth scrolling; supports source-only, translated, or bilingual lines plus an optional song/artist header card |

---

## Install (30 Seconds)

### 1-Line AI Agent Install

Using Claude Code, Codex, Antigravity, Cursor, or OpenCode? Paste this single sentence into your agent—it follows [`llms.txt`](llms.txt) to auto-detect your launchers, install the plugin, fetch subtitle databases, index `audio.rpf`, and verify health via `doctor --json`:

```text
Install or update LeonidaSub for my GTA VI setup by following https://raw.githubusercontent.com/Rakanrkk/LeonidaSub/main/llms.txt and verify it with leonidasub-pack doctor --json.
```

### Windows: Graphical Installer (Recommended)

1. Install [ViceHook](https://github.com/0x000NULL/vicehook) (or [VISE](https://github.com/letilav0/VISE)), close the game, and run [**LeonidaSub-Setup-windows-x64.exe**](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-Setup-windows-x64.exe) ([release notes & SHA-256](https://github.com/Rakanrkk/LeonidaSub/releases/latest)).
2. Setup automatically locates your launchers and `mods/` folder (or `plugins/` for pure VISE). Select your preferred subtitle language and click **Install**. It reuses any existing 4-channel database or fetches and verifies one via HTTP Range (~165 MiB base download; reserve ~3 GiB disk space), downloads any selected community language pack, and indexes local `audio.rpf` automatically.
3. Launch the game, press `End` to toggle the 4-channel layout preview, and press `\` to open the 5-page frosted-glass settings panel (41 rows total, including 10 under Advanced).

> **Updates, Slow Connections & Removal**: Run the latest installer on the same folder to update while keeping `LeonidaSub.toml` and your subtitle libraries. On unstable connections, place upstream subtitle ZIPs beside the EXE with their original filenames and Setup will only fetch missing ranges ([guide](docs/installer.md#slow-or-interrupted-connections)). Setup also provides **Offline Repair**, **Export Diagnostics**, and clean **Uninstall**.

### Linux / Steam Deck (Native `PengVIn` & Wine / Proton)

Run one command in your terminal (verifies `SHA256SUMS.txt` and runs the native Linux installer binary—no Wine required to run Setup):

```bash
curl -fsSL https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/install.sh | sh
```

- Automatically discovers native **`PengVIn 0.3.2`** (`~/.config/PengVIn/config.toml` → deploys `leonidasub/mod.toml` + `libleonidasub_pengvin.so` and enables `.pengvin/state.toml`) as well as **Steam Proton, Flatpak, Lutris, Heroic, Bottles, umu, and AmericasLauncher** Wine prefixes (deploys `LeonidaSub.asi` and non-destructively ensures `[overlay] in_frame=1` in `ViceHook.ini`).
- Shares one subtitle database across multiple prefixes so disk space is never wasted; pass `-- -s -- --yes --lang en` (or `-- -s -- --yes --mods-folder <path> --json`) for non-interactive installs.

### macOS Apple Silicon (`Florida Driving Sim` & `WinMac`)

Run the same `install.sh` one-liner above, or download [`LeonidaSub-macos-arm64.zip`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-macos-arm64.zip), extract it, and double-click **`Install LeonidaSub.command`** for a native macOS dialog wizard.

<details>
<summary><b>Launcher Packages (ViceHook Drag-and-Drop / VISE `.vmod`) &amp; `leonidasub-pack` CLI Reference</b></summary>

- **ViceHook `install.bat` drag-and-drop**: Download [`LeonidaSub-vicehook-mod.zip`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-vicehook-mod.zip) (`vicemod.json` format) and drop it onto ViceHook's `install.bat` (then run `leonidasub-pack fetch` once for the subtitle database).
- **VISE package**: Download [`LeonidaSub-vise.vmod`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-vise.vmod) (`vise.vmod.v1` format) and install via `vise-manage` into `plugins/`.
- **Manual Windows ZIP**: Extract [`LeonidaSub-windows-x64.zip`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-windows-x64.zip) next to `ViceHook.dll` and run `install-subtitles.bat` (**1** for all 4 channels, **2** to skip police radio at ~30 MiB). Run `update-leonidasub.bat` for future self-updates.
- **`leonidasub-pack` CLI commands** (pass `--help` for full flag details):
  ```text
  leonidasub-pack discover --json
  leonidasub-pack install --yes --lang ko --json
  leonidasub-pack install "<mods_dir>" --yes --json
  leonidasub-pack doctor --json
  leonidasub-pack langs ./LeonidaSub/db
  leonidasub-pack fetch ./LeonidaSub/db --lang ko,ru
  leonidasub-pack verify-pack ./pack.ko.zip
  leonidasub-pack index-radio "D:\Games\Example\audio.rpf" "./LeonidaSub/db"
  leonidasub-pack update
  leonidasub-pack diag --out LeonidaSub.diag.txt
  ```

</details>

---

## Platform Compatibility & Verification Matrix

Target game executable: **Xbox Series `1.0.2.1`** (`game_scarlett_master.exe`, PE timestamp `1794606036`; Series X and Series S profiles share the same executable image). Offline single-player only.

### Runtimes & Launchers

| Platform | Runtime / Launcher | Auto-Detected Target | Required Flags / Notes | Default Backend | Status |
| --- | --- | --- | --- | --- | --- |
| **Windows x64** | **larp (LarpCity)** / **larp-more-better** / **CNF-Larp-Community** | `mods/` beside `bin/` or `larp.exe`, `%LOCALAPPDATA%\larp\mods` | Force-closing triggers larp Safe Mode (mods off) on the next boot; close normally and restart | `dcomp` (`auto`) | ✅ Verified |
| **Windows x64** | **VODKA** / **Vodka-RDNA** | `launcher-config.json` custom dir, `%LOCALAPPDATA%\VODKA\mods`, `%APPDATA%\app.vglalala.vodka-rdna\mods` | Preserves `.off` / `.disabled` plugin suffixes set in VODKA Launcher across updates | `dcomp` / `layered` | ✅ Verified |
| **Windows x64** | **VIctory** / **VIctory-NVIDIA** / **Bogdy's VIctory** / **foxhound** | `%VICTORY_HOME%\mods`, `%LOCALAPPDATA%\victory\mods`, `mods/` beside `victory-*.exe` | With DLSS FG 2x, switch to `vicehook` + `in_frame=1` if capturing via OBS Game Capture | `dcomp` (`auto`) | ✅ Verified |
| **Windows x64** | **VISE (`letilav0/VISE`)** | `plugins/` beside runner `.exe` (auto-selected when `vise_core.dll` is present) | Do **not** place a second `ViceHook.dll` in `mods/`; single `.asi` targets `<= 0.20.0` named exports supported by VISE `0.30.0-compat` | `dcomp` / `vicehook` | 🧪 Ready for more reports |
| **Windows x64** | **AmericasLauncher** / **VILauncher** | Parses `%LOCALAPPDATA%\AmericasLauncher\config.json` & `%APPDATA%\VILauncher\settings.json` | Locates both managed and source-built runner `mods/` directories | `dcomp` (`auto`) | 🧪 Ready for more reports |
| **Windows x64** | **ReVIctory** / **Nerr** | Game folder `mods/`, `%LOCALAPPDATA%\revictory\mods`, `mods/` beside `larp-nerr.exe` | ReVIctory requires `VICTORY_MODS=1`; Nerr requires **Load local DLL and ASI mods** (`LARP_LOAD_MODS=1`) | `dcomp` (`auto`) | 🧪 Ready for more reports |
| **Windows x64** | **darner** / **Kelvaroq** / **Kovak** / **MiniXS** | `%DARNER_HOME%\mods`, `%LOCALAPPDATA%\darner\mods`, custom hook dir | Kelvaroq requires adding `ViceHookKelvaroq.dll` under Mods; stock `CNF-Larp`/`GIMZZY` require ViceHook's `xinput1_4.dll` loader | `dcomp` (`auto`) | 🧪 Ready for more reports |
| **Linux / Steam Deck** | **Native `PengVIn 0.3.2`** (RADV / Vulkan) | `[title].mods` in `~/.config/PengVIn/config.toml` or `~/.local/share/PengVIn/mods/leonidasub/` | Native `libleonidasub_pengvin.so` (`ABI 1.8`); integrates live settings & keybinds into `Pause → Settings → PengVIn → Mods` | Native Vulkan `Overlay` canvas | 🧪 Call for live testers |
| **Linux / Steam Deck** | **Wine / Proton / Gamescope** (Steam, Lutris, Heroic, Bottles, umu) | Scans all launcher & Flatpak Wine prefixes | Auto-enables `[overlay] in_frame=1` in `ViceHook.ini` to avoid Wine+DXVK D2D aborts and Gamescope black/unfocused windows | `vicehook` (`auto`) | 🧪 Call for live testers |
| **macOS (M1–M5)** | **Florida Driving Sim (FDS)** | `~/Library/Application Support/Florida Driving Sim/mods/LeonidaSub/` | Requires `ViceHook 0.33.0+` (bridges BGRA overlay to Metal via `FdsGetModHostApi`); restart game instead of `Insert` reload | `vicehook` (`auto`) | 🧪 Call for live testers |
| **macOS (M1–M5)** | **WinMac** | `$WINMAC_DIR` or `~/WinMac*/target/*/release/mods/` | Launch with `WINMAC_MODS=1`; upstream requires `WINMAC_GPU=d3d12` + `in_frame=1` (`WinMac-flash` supports `metal`) | `vicehook` (`auto`) | 🧪 Call for live testers |

> Note: `ScarlettMac`, `Silvex` (macOS), and `Vesper` (Windows) currently expose no `.asi` or native plugin loader interface.

### Render Backends (Hot-Swappable Live in `\` → Advanced → Renderer)

| Backend | Pipeline | Best For | OBS Game Capture |
| --- | --- | --- | --- |
| **`auto` (default)** | Environment detection & step-down fallback | Selects `dcomp` on native Windows 10/11 (stepping down `dcomp → single_swapchain → layered → vicehook` on failure) and automatically selects `vicehook` on Wine/Proton, macOS FDS, and WinMac | Follows active backend |
| **`dcomp`** | Multi-layer zero-copy DirectComposition | Primary Windows 11 path; dedicated 144 Hz visual layers for overhead captions and scrolling lyrics, plus auto or fixed-nit HDR paper white (matching RenoDX) | No (use Window/Display Capture) |
| **`single_swapchain`** | Single-swapchain DirectComposition | Workaround for GPU drivers sensitive to multi-surface `IDCompositionSurface` sublayers | No |
| **`layered`** | Classic Win32 `UpdateLayeredWindow` | Bypasses DirectComposition and DWM MPO/Flip pipelines completely on problematic drivers | No |
| **`vicehook`** | Offscreen WIC/D2D + `setTexturePixels` dirty-box cache | Caches one compact bounding-box texture per active line/card (**0 pixel uploads** during 144 Hz head movement or fades); works across **Wine/Proton/Gamescope**, **macOS Metal bridges**, and **exclusive fullscreen** | **Yes** (with `[overlay] in_frame=1` in `ViceHook.ini`) |
| **PengVIn Vulkan** (Linux `.so`) | Pure-Rust `cosmic-text` shaping + `Overlay::canvas_draw` & GPU vectors | Native Linux `PengVIn` path; zero Windows GDI/DirectWrite dependency with crisp multi-script shaping (Latin, Cyrillic, CJK, Korean, Thai) | **Yes** (composited in game's Vulkan frame) |

---

## 15 Languages & English SDH Packs

### 15 Built-In UI & Tactical Police Card Languages

All 41 settings across 5 tabs (including 10 rows under Advanced), tactical intel card synthesis terms (sighting states, 8 mobility modes, vehicle/clothing colors, vehicle classes, threat tags, backup units/stages, major event banners), installer prompts, and diagnostic notices are localized across **15 languages** (`ui_language = "auto"` follows your OS by default, or pick manually in the first panel row):

`English (en)` · `简体中文 (zh-Hans)` · `繁體中文 (zh-Hant)` · `日本語 (ja)` · `한국어 (ko)` · `Русский (ru)` · `Français (fr)` · `Deutsch (de)` · `Italiano (it)` · `Polski (pl)` · `Português - Brasil (pt-BR)` · `Español (es)` · `Español - Latinoamérica (es-419)` · `ไทย (th)` · `Türkçe (tr)`

> **Zero Unexpected Chinese Leakage**: Under all 13 non-Chinese locales, any channel without a matching translation pack automatically enables `subtitle_source_only` to display clean original English lines (deduplicated to a single line in bilingual mode, never blank boxes or duplicate lines); street and fictional vehicle names on the police card likewise stay in original English.

### 4-Channel Subtitle Coverage & Community Packs

LeonidaSub natively loads upstream [GTAVI-LocalizationPlus-Translations](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations) `SPEC.md v1` packs (`<db_root>/languages/<locale>/{music,radio,npc,police_unified}.sqlite`) and queries its live `index.json` catalog:

| Subtitle Language | Tag | Car Radio (`radio`) | Pedestrians (`npc`) | Police Scanner (`police`) | Song Lyrics (`music`) | How to Enable &amp; Fallback |
| --- | --- | --- | --- | --- | --- | --- |
| **English (Original / SDH)** | `en` | **33,728** cues (100%) | **82,134** cues (100%) | **1,114,648** cues (100%) | **33,918** cues (100%) | Works out of the box with the base DB—full 4-channel English accessibility captions for Deaf/HoH and native players |
| **Simplified Chinese** | `zh-Hans` | **33,728** cues (100%) | **82,134** cues (100%) | **1,114,648** cues (100%) | **33,800+** cues (99.6%) | Fetched automatically by default |
| **Traditional Chinese** | `zh-Hant` | **33,728** cues (100%) | **82,134** cues (100%) | **1,114,648** cues (100%) | **33,800+** cues (99.6%) | Select in Setup or run `leonidasub-pack fetch <db> --lang zh-Hant` |
| **Korean (`한국어`)** | `ko` | **33,728** cues (100%) | **82,134** cues (100%) | **1,114,648** cues (100%) | Falls back to English | Select in Setup or run `leonidasub-pack fetch <db> --lang ko` (1.23M translated lines) |
| **Russian (`Русский`)** | `ru` | **1,214** cues (expanding) | Falls back to English | Falls back to English | Falls back to English | Run `leonidasub-pack fetch <db> --lang ru`; untranslated cues seamlessly show English source text |
| **Custom / Community Packs** | Any BCP-47 | Per pack coverage | Per pack coverage | Per pack coverage | Per pack coverage | Drop into `LeonidaSub/db/languages/<locale>/`; missing rows or channels automatically backfill from English |

Authoring a community translation pack? Validate SQLite integrity, `meta` keys, UTF-8 encoding, and cue timestamps locally with `leonidasub-pack verify-pack <path_or_zip>`—see [Data and translation](CONTRIBUTING.md#data-and-translation).

---

## Performance & Overhead Benchmarks

LeonidaSub is engineered to avoid script-thread stalls during dense street scenes, 5-star pursuits, and high-speed map streaming:

- **Microsecond Lock-Free Probing**: Replaces per-frame `is_ambient_speech_playing` native calls that contend on `g_AudioScriptLock` with lock-free memory checks; skips full active-speech pool scans at zero stars (`W=0`); amortizes 3D pedestrian LOS raycasts across frames with a 600 ms cache; caches `VirtualQuery` / `regions.query` results in a **64-slot MRU + 2048-slot 4-way set-associative VAD range cache + negative page cache**.
- **On-Demand O(1) Police Lookups**: Indexes the 1.11M-row unified police database via a compact `wave_hash -> bank` map and queries single SQLite B-tree rows on demand instead of holding gigabytes of strings in game RAM.

In-process Windows x64 benchmark (`cargo test --release --locked -p leonida-probe scanner_poll_cost -- --nocapture`; each full sample includes wanted check, receiver verification, sound handle & clock decoding, dispatch FSM update, and HUD snapshot generation):

| Benchmark Path | Median Cost | P95 Cost | Share of 60 FPS Frame Budget (16,667 µs) |
| --- | ---: | ---: | ---: |
| Police receiver audibility check only (unbound) | **0.76 µs** | 0.81 µs | < 0.005% |
| Full poll (0 stars, no active receiver) | **1.05 µs** | 1.12 µs | < 0.007% |
| Full poll (wanted, standalone officer one-shot reply) | **1.70 µs** | 2.19 µs | 0.01% |
| Full poll (0 stars, nearby police cruiser/officer spatial reception) | **4.80 µs** | 4.86 µs | 0.03% |
| Full poll (128 slots with 16 peds + foreign car frontend + last-slot spatial hit) | **12.03 µs** | 12.90 µs | **0.07%** |

(Normal polls run at ≥ 75 ms intervals while the render host interpolates 144 Hz head tracking and lyric scrolling independently.)

---

## Controls & Gamepad Support

<table>
  <tr>
    <td width="50%"><img src="docs/assets/settings-en-subtitles.png" alt="Subtitles settings page"></td>
    <td width="50%"><img src="docs/assets/settings-en-appearance.png" alt="Appearance settings page"></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/assets/settings-en-police.png" alt="Police settings page"></td>
    <td width="50%"><img src="docs/assets/settings-en-advanced.png" alt="Advanced settings page"></td>
  </tr>
</table>

| Key / Input | Function |
| --- | --- |
| `\` (Backslash) | Open or close the 5-page [in-game settings panel](docs/settings.md) (`End` turns pages, `PgUp` / `PgDn` select rows, `-` / `=` adjust or bind) |
| **Pause Menu Entry** | Under `ViceHook 0.28.1+` or native `PengVIn`, open the game's Pause Menu (`Esc` / Controller `Start`) and pick **LeonidaSub** (can be toggled in Advanced settings) |
| **Gamepad (panel open only)** | `D-Pad Up/Down` select rows, `D-Pad Left/Right` adjust, `LB` / `RB` switch tabs, `A` (Cross) confirm/toggle, `B` (Circle) back/close (**zero gamepad interception while the panel is closed**—never interferes with driving or aiming) |
| `End` | Toggle live 4-channel layout preview |
| `;` (Semicolon) | Cycle installed subtitle languages (including `en` full English SDH) |
| `Page Up` | Master toggle to show or hide all subtitles |
| `Page Down` | Toggle car radio, pedestrians, and police between target-only and bilingual |
| `Pause` | Write a live probe snapshot to `LeonidaSub.probe.log` |
| `Insert` | ViceHook hot-reload of all plugins (handled by ViceHook) |

Changes apply immediately and save atomically to [`LeonidaSub.toml`](LeonidaSub.example.toml) with comments preserved. Under `ViceHook 0.21+`, opening the panel pushes top-level input ownership (`inputOwnerPush`) so navigation keys do not trigger other trainer menus behind it.

---

## Call for Live Testers & Feedback

GTA VI runs across more than twenty combinations of compatibility layers, OS graphics stacks, GPUs, and frame-generation setups across Windows, Linux, Steam Deck, and macOS. **Whether you hit a bug or everything works cleanly on your setup, we want to hear from you!**

### Setups We Especially Need Community Confirmation On

1. **Linux & Steam Deck**:
   - Native **`PengVIn 0.3.2`** (`libleonidasub_pengvin.so` on AMD RADV / RDNA 1–4 / SteamOS Gaming Mode): multi-script text sharpness, tactical card layout, and frame pacing;
   - **Proton / GE-Proton + Gamescope**: `vicehook` memory-texture backend stability with `[overlay] in_frame=1`.
2. **macOS Apple Silicon (M1–M5)**:
   - **`Florida Driving Sim`** (with `ViceHook 0.33.0+` Metal frame bridge) and **`WinMac`** (`WINMAC_MODS=1`): overlay rendering, DPI scaling, and controller settings navigation.
3. **GPUs, HDR, Ultrawide, Frame Generation & Capture**:
   - AMD RDNA, Intel Arc, Optimus dual-GPU laptops, 21:9 / 32:9 ultrawide safe-zone margins, and HDR paper-white matching (including RenoDX setups);
   - DLSS / FSR Frame Generation and **OBS Game Capture** recording using the `vicehook` (`in_frame=1`) backend.
4. **Launchers & Pure VISE Setups**:
   - Auto-discovery and installation on `letilav0/VISE` (`plugins/` layout), `AmericasLauncher`, `VILauncher`, `Kelvaroq`, `ReVIctory`, `Nerr`, and `Vodka-RDNA`.
5. **Multi-Language & Long-Session Play**:
   - English SDH (`en`), Korean (`ko`), Russian (`ru`), Traditional Chinese (`zh-Hant`), and all 15 UI languages across crowded districts, extended 5-star pursuits (vehicle switches, helicopters, retracted roadblocks), and 2-hour+ radio broadcasts.

### How to Send a Clean Report in 10 Seconds

1. In game, press `\` → go to **Advanced** → select **Export diagnostics** and press `=` (or run Setup / `leonidasub-pack diag` outside the game).
2. This writes **`LeonidaSub.diag.txt`**—recording versions, host layer, active/fallback render backend, language pack coverage, all 25 memory anchor statuses, and recent log lines, with **your OS username and personal paths automatically scrubbed**.
3. Open a [**GitHub Issue**](https://github.com/Rakanrkk/LeonidaSub/issues/new/choose) (or post in [Discussions](https://github.com/Rakanrkk/LeonidaSub/discussions)) with `LeonidaSub.diag.txt` and a screenshot. Confirmed setups get marked ✅ in the compatibility matrix above and credited in release notes!

- **Pull Requests**: Matching improvements, HUD refinements, community language packs, and native phrasing fixes across any of the 15 UI languages are welcome—see [CONTRIBUTING.md](CONTRIBUTING.md) for Windows MSVC and Linux/macOS cross-compilation instructions.
- **Subtitle Translation Wording Fixes**: Report phrasing or typo fixes for external subtitle packs to [GTAVI-LocalizationPlus-Translations](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations/issues).

---

## Troubleshooting FAQ

<details>
<summary><b>1. Windows Defender / Antivirus flags the installer or `.asi`?</b></summary>

Like all Script Hook / ViceHook plugins, `.asi` files load into the game process and read game memory, which often triggers heuristic warnings on unsigned open-source binaries. Every release is built directly from public source on [GitHub Actions CI](.github/workflows/ci.yml) with published SHA-256 digests (`SHA256SUMS.txt`). Download only from official [GitHub Releases](https://github.com/Rakanrkk/LeonidaSub/releases).
</details>

<details>
<summary><b>2. Pressing <code>\</code> does nothing in game and no subtitles appear?</b></summary>

Check these four common causes (or run `leonidasub-pack doctor` for automatic diagnosis):
1. **`larp` Safe Mode**: After a crash or force-kill, `larp` boots into Safe Mode with all mods disabled. Exit the game normally once and start it again.
2. **Launcher mod switch disabled**: `ReVIctory` needs `VICTORY_MODS=1`; `Nerr` needs **Load local DLL and ASI mods** (`LARP_LOAD_MODS=1`); macOS `WinMac` needs `WINMAC_MODS=1`; Linux `PengVIn` needs `LeonidaSub` enabled under **Mods** (enabled automatically by `install.sh`).
3. **Pure `VISE` folder conflict**: When `vise_core.dll` is present, `LeonidaSub.asi` belongs in `plugins/`—do **not** put an extra `ViceHook.dll` inside `mods/`.
4. **Non-US keyboard layout**: On some layouts (e.g. Italian), `\` sits left of `1` and is intercepted by ViceHook as the console key. Rebind `panel_vk` in `LeonidaSub.toml` (e.g. `0x79` for `F10`) or open the panel via **LeonidaSub** in the game's Pause Menu.
</details>

<details>
<summary><b>3. OBS Game Capture doesn't record subtitles, or Frame Gen / Steam Deck Gamescope shows a black box or flicker?</b></summary>

1. Press `\` → **Advanced** → set **Renderer** to `vicehook` (selected automatically by `auto` on Linux and macOS).
2. Open `ViceHook.ini` beside `ViceHook.dll` and ensure:
   ```ini
   [overlay]
   in_frame=1
   ```
   Captions are then composited directly into the presented game frame after frame generation, visible to OBS Game Capture, Steam Game Recording, and Gamescope.
</details>

<details>
<summary><b>4. Song lyrics appear, but some radio DJ segments, ads, or long talk shows have no captions?</b></summary>

GTA VI reuses radio streams across equal-length ads, news bulletins, and 2-hour+ shows, requiring a hash index of your local `audio.rpf` to disambiguate them. Both the graphical installer and `leonidasub-pack install / update` build this automatically; if your game folder was moved or sits on another drive, run once and restart the game:
```text
leonidasub-pack index-radio "D:\Games\Example\audio.rpf" "./LeonidaSub/db"
```
</details>

<details>
<summary><b>5. Transparent overlay shows white blocks or washed-out colors on Windows 11 24H2?</b></summary>

`v0.2.8+` matches the target monitor's DXGI adapter and forces SDR `G22_NONE_P709` to prevent Windows Auto Color Management (ACM) washout. If a specific driver still misbehaves, press `\` → **Advanced** → switch **Renderer** to `layered` or `vicehook` (hot-swaps live without restarting).
</details>

---

## Documentation

- [In-Game 5-Page Settings & Configuration Reference](docs/settings.md) · [简体中文](docs/settings.zh-CN.md)
- [Installer, Offline Reuse, Repair & Removal Guide](docs/installer.md)
- [Architecture: From Audio State to Presentation](docs/design.md) · [简体中文](docs/design.zh-CN.md)
- [4-Channel Playback Matching Analysis](docs/m0-analysis.md) · [English](docs/m0-analysis.en.md)
- [Build 1.0.2.1 25 Memory Anchors & Offsets](docs/m0-offsets.en.md) · [简体中文](docs/m0-offsets.md)
- [Police Receiver Verification & Log Guide](docs/police.en.md) · [简体中文](docs/police.md)
- [AI Agent Headless Installation Contract (`llms.txt`)](llms.txt)
- [Building, Cross-Compiling & Translation Guide](CONTRIBUTING.md) · [简体中文](CONTRIBUTING.zh-CN.md)
- [Release Verification](docs/releasing.md) · [Roadmap](ROADMAP.md) · [Changelog](CHANGELOG.md)

---

## Origins, Licenses & Credits

LeonidaSub is built strictly for offline single-player story mode under the [MIT License](LICENSE). **This repository contains zero copyrighted game binaries, audio, dialogue transcripts, lyrics, or subtitle database archives.** The ecosystem components carry independent licenses:

| Component | Author / Upstream | License |
| --- | --- | --- |
| Early radio & podcast subtitle data, [GTAVI-Radio-ZH](https://github.com/liusihang/GTAVI-Radio-ZH) | Richard Lew (`@liusihang`) | See upstream |
| Four-channel subtitle databases, [GameSub / LocalizationPlus](https://github.com/liusihang/Veyra-LocalizationPlus) & community packs, [GTAVI-LocalizationPlus-Translations](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations) | LocalizationPlus team (built on [Veyra](https://github.com/Likely7/Veyra-NRVideo) by Likely7 & community) and community translators | Software GPL-3.0 / original community translations CC BY-SA 4.0; data is not distributed here and is fetched on demand at install time |
| Standalone four-channel overlay reference, [GameSub Overlay (GSO)](https://github.com/jimokulou2-ops/gamesub-overlay) | `@jimokulou2-ops` | See upstream |
| Native Rust cross-platform probes, DirectComposition / ViceHook 4-backend renderer, native Linux `PengVIn` plugin & 3-OS installers | LeonidaSub | [MIT](LICENSE) |

LeonidaSub started from GSO's database preparation, bilingual display, and police panel layout. Full upstream versions, adaptations, and third-party dependency notices are documented in [NOTICE.md](NOTICE.md#english).

Special thanks to Ethan Aldrich for [ViceHook](https://github.com/0x000NULL/vicehook), the ScriptHook VI contributors behind [GTA VI NativeDB](https://github.com/modpapi/scripthook-vi/blob/505c54aa90cecba32b4bcf3b325e5c89a20ca0d6/nativedb/README.md) (CC BY 4.0), the `pengvin-mod` (MIT) authors, `@zeke-chin` for lyric typography, and every translator and reviewer in the community translation project.

Thank you to `@life2015` (equal-length radio broadcast matching), `@rimu2222` (overhead caption refresh while the main HUD is static), and `@3035444613a-cmyk`, `@macjasontk`, and `@hl1944059072-stack` for cross-version testing and probe logs.

If LeonidaSub improves your time in Leonida, a **Star** at the top right helps other players find it!

[Build and contribute](CONTRIBUTING.md) · [Design](docs/design.md) · [Roadmap](ROADMAP.md) · [Security](SECURITY.md)
