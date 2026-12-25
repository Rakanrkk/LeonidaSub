<div align="center">

<img src="docs/assets/cover.svg" alt="LeonidaSub" width="100%">

<br/>

<a href="README.md">简体中文</a> &nbsp;&middot;&nbsp; <b>English</b>

<br/>

<a href="https://github.com/Rakanrkk/LeonidaSub/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/Rakanrkk/LeonidaSub?style=flat-square&amp;color=ce5578&amp;label=Release"></a>
<a href="https://github.com/Rakanrkk/LeonidaSub/releases"><img alt="Total downloads" src="https://img.shields.io/github/downloads/Rakanrkk/LeonidaSub/total?style=flat-square&amp;color=2ab7a9&amp;label=Downloads"></a>
<a href="https://github.com/Rakanrkk/LeonidaSub/actions/workflows/ci.yml"><img alt="CI status" src="https://img.shields.io/github/actions/workflow/status/Rakanrkk/LeonidaSub/ci.yml?branch=main&amp;style=flat-square&amp;label=Win%20%7C%20Linux%20%7C%20macOS%20CI"></a>
<img alt="GTA VI 1.0.2.1" src="https://img.shields.io/badge/GTA%20VI-1.0.2.1%20(1794606036)-3c3c3c?style=flat-square">
<img alt="4-Channel Subtitles" src="https://img.shields.io/badge/Cues-1.26M%2B%20%C2%B7%204%20Channels-0ea5e9?style=flat-square">
<img alt="15 UI Languages" src="https://img.shields.io/badge/i18n-15%20UI%20Languages%20%2B%20English%20SDH-6366f1?style=flat-square">
<a href="LICENSE"><img alt="MIT" src="https://img.shields.io/badge/License-MIT-10b981?style=flat-square"></a>

<br/>

<a href="https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-Setup-windows-x64.exe"><b>Download Windows Installer</b></a> &nbsp;&middot;&nbsp;
<a href="#install">Install</a> &nbsp;&middot;&nbsp;
<a href="#supported-platforms--launchers">Platforms</a> &nbsp;&middot;&nbsp;
<a href="#languages--subtitle-packs">Languages</a> &nbsp;&middot;&nbsp;
<a href="#controls--gamepad">Controls</a> &nbsp;&middot;&nbsp;
<a href="#runtime-overhead">Overhead</a> &nbsp;&middot;&nbsp;
<a href="#feedback--bug-reports">Feedback</a> &nbsp;&middot;&nbsp;
<a href="#faq">FAQ</a>

</div>

---

GTA VI only includes native subtitles for story missions and cutscenes—car radio talk shows/news/ads, song lyrics, street pedestrian conversations, and police scanner dispatch have no native captions.

**LeonidaSub** reads audio playback state and speaker positions directly inside the game process to render real-time subtitles across all four channels alongside a compact police dispatch summary card. Built for offline single-player mode on Xbox Series build `1.0.2.1` (PE timestamp `1794606036`), across **Windows x64**, **Linux / Steam Deck** (native `PengVIn` `.so` plugin and Wine/Proton), and **macOS Apple Silicon**.

<p align="center">
  <img src="docs/assets/overview-en.png" alt="LeonidaSub 4-Channel Subtitles and Police Card Overview" width="100%">
</p>

![Four people chatting outside a nightclub; the pedestrian sitting on the steps has an overhead caption](docs/assets/pedestrians.jpg)

<table>
  <tr>
    <td width="50%"><img src="docs/assets/crowd.jpg" alt="Two groups talking at once, each caption above its speaker"></td>
    <td width="50%"><img src="docs/assets/dispatch.png" alt="Tactical intel card on the left, car radio and police captions on the right"></td>
  </tr>
  <tr>
    <td align="center"><sub>Multiple street conversations tracked above each speaker's head with automatic staggering</sub></td>
    <td align="center"><sub>Top-left dispatch card tracks sightings, vehicle specs, outfits &amp; backup while radio &amp; police lines sit above/below dialogue</sub></td>
  </tr>
</table>

https://github.com/user-attachments/assets/746176ee-dc66-49d2-8178-fb070ba08f34

| Channel | On-Screen Placement &amp; Behavior |
| --- | --- |
| **Pedestrian Overhead** | Reads active speech instances and head bone coordinates at 144 Hz, scaling and fading with distance; staggers overlapping speakers away from the reticle and native dialogue band, with optional 3D line-of-sight (LOS) checks |
| **Car Radio** | Matches radio playback slots, stream IDs, and local `audio.rpf` recording hashes (distinguishing equal-length ads, news bulletins, and 2-hour+ shows), centered above native dialogue |
| **Police Radio + Dispatch Card** | Centered below native dialogue; default `caption_trigger = "auto"` only displays lines during active pursuits/flashing-star escapes, or at zero stars when you are inside a police vehicle or within earshot of a nearby cruiser/officer (staying silent indoors or on quiet streets, and deduplicating nearby officer overhead speech). The top-left card summarizes sighting state, vehicle color/class, suspect outfits, and backup stages, clearing when stars drop |
| **Scrolling Lyrics** | Right-side lyric layer highlighting the current line with smooth scrolling; supports source-only, translated, or bilingual display plus an optional track/artist header |

Captions hide automatically on pause, focus loss, or scripted cutscenes, and remain visible in Cinematic Camera mode.

---

## Install

### Windows Installer

1. Install [ViceHook](https://github.com/0x000NULL/vicehook) (or [VISE](https://github.com/letilav0/VISE)), exit the game, and run [**LeonidaSub-Setup-windows-x64.exe**](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-Setup-windows-x64.exe) ([SHA-256 & release notes](https://github.com/Rakanrkk/LeonidaSub/releases/latest)).
2. Setup locates your launchers and `mods/` folder (`plugins/` for pure VISE). Pick your subtitle language and click **Install**. Existing databases are reused; otherwise Setup downloads and verifies the base library (~165 MiB download, ~3 GiB unpacked), fetches any selected community language pack, and indexes local `audio.rpf`.
3. In game, press `End` to preview the four regions and press `\` to open the 5-page settings panel (42 options).

> **Auto-Update, Offline Reuse & Removal**: By default LeonidaSub checks and stages verified updates in the background (configurable under `\` → **Advanced** → **Auto update** as `Auto` / `Notify` / `Off`, or trigger **Check updates** anytime; updates hot-swap cleanly while the game is running and apply on reload or next launch). Running a newer installer manually also preserves `LeonidaSub.toml` and downloaded databases. On slow connections, place upstream subtitle ZIPs next to Setup with their original filenames to reuse local files and download only missing ranges ([details](docs/installer.md#slow-or-interrupted-connections)). Setup also includes offline repair, diagnostic export, and uninstall.

### Linux / Steam Deck (Native `PengVIn` & Wine / Proton)

Run in a terminal:

```bash
curl -fsSL https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/install.sh | sh
```

- Verifies `SHA256SUMS.txt` and runs the native Linux installer binary (no Wine needed to run Setup).
- Detects native **`PengVIn 0.3.2`** (`~/.config/PengVIn/config.toml` → installs `leonidasub/mod.toml` + `libleonidasub_pengvin.so` and enables `.pengvin/state.toml`) as well as **Steam Proton, Flatpak, Lutris, Heroic, Bottles, umu, and AmericasLauncher** Wine prefixes (deploys `LeonidaSub.asi` and sets `[overlay] in_frame=1` in `ViceHook.ini`).
- Shares a single subtitle database across prefixes; pass `-- -s -- --yes --lang zh-Hans` or `-- -s -- --yes --mods-folder <path> --json` for non-interactive runs.

### macOS Apple Silicon (`Florida Driving Sim` & `WinMac`)

Run the same `install.sh` command above, or download [`LeonidaSub-macos-arm64.zip`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-macos-arm64.zip), extract it, and double-click **`Install LeonidaSub.command`**.

### Install via AI Coding Agent

If you use Claude Code, Codex, Antigravity, Cursor, or OpenCode, send this prompt so your agent follows [`llms.txt`](llms.txt) to detect launchers, install the plugin, fetch databases, and verify with `doctor --json`:

```text
Install or update LeonidaSub for my GTA VI setup by following https://raw.githubusercontent.com/Rakanrkk/LeonidaSub/main/llms.txt and verify it with leonidasub-pack doctor --json.
```

<details>
<summary><b>Launcher Packages (ViceHook Drag-and-Drop / VISE <code>.vmod</code>) &amp; <code>leonidasub-pack</code> CLI</b></summary>

- **ViceHook `install.bat` drag-and-drop**: Drop [`LeonidaSub-vicehook-mod.zip`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-vicehook-mod.zip) (`vicemod.json` format) onto ViceHook's `install.bat`, then run `leonidasub-pack fetch` once for the subtitle database.
- **VISE package**: Install [`LeonidaSub-vise.vmod`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-vise.vmod) (`vise.vmod.v1` format) via `vise-manage` into `plugins/`.
- **Manual Windows ZIP**: Extract [`LeonidaSub-windows-x64.zip`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-windows-x64.zip) next to `ViceHook.dll` and run `install-subtitles.bat` (**1** for all four channels, **2** to skip police radio at ~30 MiB). Use `update-leonidasub.bat` for updates.
- **`leonidasub-pack` commands** (pass `--help` for full usage):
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

## Supported Platforms & Launchers

Target executable: **Xbox Series `1.0.2.1`** (`game_scarlett_master.exe`, PE timestamp `1794606036`; Series X and Series S profiles share the same image). Offline single-player only.

### Compatibility Layers & Launchers

| Platform | Runtime / Launcher | Auto-Detected Path | Notes | Default Backend | Status |
| --- | --- | --- | --- | --- | --- |
| **Windows x64** | **larp (LarpCity)** / **larp-more-better** / **CNF-Larp-Community** | `mods/` beside `bin/` or `larp.exe`, `%LOCALAPPDATA%\larp\mods` | Force-killing boots the next session into Safe Mode (mods disabled); exit normally once to recover | `dcomp` (`auto`) | Verified |
| **Windows x64** | **VODKA** / **Vodka-RDNA** | `launcher-config.json` dir, `%LOCALAPPDATA%\VODKA\mods`, `%APPDATA%\app.vglalala.vodka-rdna\mods` | Preserves `.off` / `.disabled` plugin suffixes across updates | `dcomp` / `layered` | Verified |
| **Windows x64** | **VIctory** / **VIctory-NVIDIA** / **Bogdy's VIctory** / **foxhound** | `%VICTORY_HOME%\mods`, `%LOCALAPPDATA%\victory\mods`, `mods/` beside `victory-*.exe` | For OBS Game Capture with DLSS FG, switch to `vicehook` + `in_frame=1` | `dcomp` (`auto`) | Verified |
| **Windows x64** | **VISE (`letilav0/VISE`)** | `plugins/` beside runner `.exe` (when `vise_core.dll` is present) | Do not add a second `ViceHook.dll` in `mods/`; compatible with VISE `0.30.0-compat` exports | `dcomp` / `vicehook` | Supported, testing welcome |
| **Windows x64** | **AmericasLauncher** / **VILauncher** | Reads `%LOCALAPPDATA%\AmericasLauncher\config.json` & `%APPDATA%\VILauncher\settings.json` | Detects managed and source-built runner `mods/` folders | `dcomp` (`auto`) | Supported, testing welcome |
| **Windows x64** | **ReVIctory** / **Nerr** | Game folder `mods/`, `%LOCALAPPDATA%\revictory\mods`, `mods/` beside `larp-nerr.exe` | ReVIctory requires `VICTORY_MODS=1`; Nerr requires **Load local DLL and ASI mods** (`LARP_LOAD_MODS=1`) | `dcomp` (`auto`) | Supported, testing welcome |
| **Windows x64** | **darner** / **Kelvaroq** / **Kovak** / **MiniXS** | `%DARNER_HOME%\mods`, `%LOCALAPPDATA%\darner\mods`, or explicit path | Kelvaroq requires adding `ViceHookKelvaroq.dll` under Mods; stock `CNF-Larp`/`GIMZZY` require `xinput1_4.dll` | `dcomp` (`auto`) | Supported, testing welcome |
| **Linux / Steam Deck** | **Native `PengVIn 0.3.2`** (RADV / Vulkan) | `[title].mods` in `~/.config/PengVIn/config.toml` or `~/.local/share/PengVIn/mods/leonidasub/` | Native `libleonidasub_pengvin.so` (`ABI 1.8`); settings and binds appear under `Pause → Settings → PengVIn → Mods` | Native Vulkan `Overlay` | Supported, testing welcome |
| **Linux / Steam Deck** | **Wine / Proton / Gamescope** (Steam, Lutris, Heroic, Bottles, umu) | Scans launcher and Flatpak Wine prefixes | Installer sets `[overlay] in_frame=1` in `ViceHook.ini` to avoid Wine+DXVK D2D aborts and Gamescope black windows | `vicehook` (`auto`) | Supported, testing welcome |
| **macOS (M1–M5)** | **Florida Driving Sim (FDS)** | `~/Library/Application Support/Florida Driving Sim/mods/LeonidaSub/` | Requires `ViceHook 0.33.0+` (`FdsGetModHostApi` Metal bridge); restart game after plugin updates | `vicehook` (`auto`) | Supported, testing welcome |
| **macOS (M1–M5)** | **WinMac** | `$WINMAC_DIR` or `~/WinMac*/target/*/release/mods/` | Launch with `WINMAC_MODS=1`; upstream requires `WINMAC_GPU=d3d12` + `in_frame=1` (`WinMac-flash` supports `metal`) | `vicehook` (`auto`) | Supported, testing welcome |

> `ScarlettMac`, `Silvex` (macOS), and `Vesper` (Windows) do not currently expose a public plugin loader interface.

### Render Backends (Hot-Swappable in `\` → Advanced → Renderer)

| Backend | Pipeline | Use Case | OBS Game Capture |
| --- | --- | --- | --- |
| **`auto` (default)** | Environment selection & fallback | Uses `dcomp` on native Windows (falling back through `single_swapchain → layered → vicehook` on init failure) and selects `vicehook` on Wine/Proton, macOS FDS, and WinMac | Follows active backend |
| **`dcomp`** | Multi-layer DirectComposition | Default Windows 11 path; 144 Hz visual layers for overhead captions and scrolling lyrics, with auto or fixed-nit HDR paper white | No (use Window/Display Capture) |
| **`single_swapchain`** | Single-swapchain DirectComposition | Fallback for GPU drivers with multi-surface `IDCompositionSurface` issues | No |
| **`layered`** | Win32 `UpdateLayeredWindow` | Bypasses DirectComposition and DWM MPO/Flip pipelines on drivers with overlay washout or flicker | No |
| **`vicehook`** | Offscreen WIC/D2D + `setTexturePixels` sub-rect cache | Caches one sub-rectangle texture per active caption/panel (re-uploading pixels only when text changes, not during head movement or fades); used for Wine/Proton/Gamescope, macOS Metal bridges, and exclusive fullscreen | Yes (when `in_frame=1` is set in `ViceHook.ini`) |
| **PengVIn Vulkan** (Linux `.so`) | `cosmic-text` shaping + `Overlay::canvas_draw` | Native Linux `PengVIn` path without Windows GDI/DirectWrite dependencies; renders CJK, Thai, Cyrillic, and Latin scripts | Yes (composited inside the game's Vulkan frame) |

---

## Languages & Subtitle Packs

### 15 UI & Dispatch Card Languages

The 5-page settings panel (42 options), police dispatch card terms (sightings, mobility modes, vehicle/clothing colors, vehicle classes, threat tags, backup units, and major event alerts), installer prompts, and diagnostics include 15 languages (`ui_language = "auto"` follows your OS language by default, or select one in the first panel row):

`English (en)` · `简体中文 (zh-Hans)` · `繁體中文 (zh-Hant)` · `日本語 (ja)` · `한국어 (ko)` · `Русский (ru)` · `Français (fr)` · `Deutsch (de)` · `Italiano (it)` · `Polski (pl)` · `Português - Brasil (pt-BR)` · `Español (es)` · `Español - Latinoamérica (es-419)` · `ไทย (th)` · `Türkçe (tr)`

Under non-Chinese languages, any channel or line without a translation displays the original English text (deduplicated to a single line in bilingual mode), and street/vehicle names on the dispatch card stay in English.

### Subtitle Databases & Community Packs

LeonidaSub loads upstream [GTAVI-LocalizationPlus-Translations](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations) `SPEC.md v1` packs (`<db_root>/languages/<locale>/{music,radio,npc,police_unified}.sqlite`) and queries its `index.json` catalog:

| Subtitle Language | Tag | Car Radio (`radio`) | Pedestrians (`npc`) | Police Scanner (`police`) | Song Lyrics (`music`) | Notes |
| --- | --- | --- | --- | --- | --- | --- |
| **English (SDH)** | `en` | 33,728 cues (100%) | 82,134 cues (100%) | 1,114,648 cues (100%) | 33,918 cues (100%) | Included in the base database across all four channels |
| **Simplified Chinese** | `zh-Hans` | 33,728 cues (100%) | 82,134 cues (100%) | 1,114,648 cues (100%) | 33,800+ cues (99.6%) | Downloaded by default |
| **Traditional Chinese** | `zh-Hant` | 33,728 cues (100%) | 82,134 cues (100%) | 1,114,648 cues (100%) | 33,800+ cues (99.6%) | Select in Setup or run `leonidasub-pack fetch <db> --lang zh-Hant` |
| **Korean (`한국어`)** | `ko` | 33,728 cues (100%) | 82,134 cues (100%) | 1,114,648 cues (100%) | Falls back to English | Select in Setup or run `leonidasub-pack fetch <db> --lang ko` |
| **Russian (`Русский`)** | `ru` | 1,214 cues (updating) | Falls back to English | Falls back to English | Falls back to English | Run `leonidasub-pack fetch <db> --lang ru`; untranslated cues display original English text |
| **Other Community Packs** | Any BCP-47 | Per pack | Per pack | Per pack | Per pack | Place under `LeonidaSub/db/languages/<locale>/`; missing rows or channels fall back to English |

When building a custom translation pack, run `leonidasub-pack verify-pack <dir_or_zip>` to check SQLite schema, `meta` fields, UTF-8 encoding, and cue timestamps locally—see [CONTRIBUTING.md](CONTRIBUTING.md#data-and-translation).

---

## Controls & Gamepad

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

| Key / Input | Action |
| --- | --- |
| `\` (Backslash) | Open or close the 5-page [in-game settings panel](docs/settings.md) (`End` switches tabs, `PgUp` / `PgDn` select rows, `-` / `=` adjust or bind) |
| **Pause Menu Entry** | Under native `PengVIn`, select **Settings → PengVIn → Mods → LeonidaSub** directly from the game's Pause Menu |
| **Gamepad (panel open only)** | `D-Pad Up/Down` select rows, `D-Pad Left/Right` adjust, `LB` / `RB` switch tabs, `A` (Cross) toggle, `B` (Circle) back/close; gamepad input is neither read nor blocked while the panel is closed |
| `End` | Toggle 4-channel layout preview |
| `;` (Semicolon) | Cycle installed subtitle languages (including `en` English SDH) |
| `Page Up` | Show or hide all subtitles |
| `Page Down` | Toggle car radio, pedestrians, and police between target-only and bilingual |
| `Pause` | Write a probe snapshot to `LeonidaSub.probe.log` |
| `Insert` | ViceHook hot-reload of all plugins |

Changes take effect immediately and write back atomically to [`LeonidaSub.toml`](LeonidaSub.example.toml) with comments preserved. On hosts supporting `inputOwnerPush` (`ViceHook 0.21+`), opening the panel isolates keyboard and gamepad input from trainer menus behind it.

---

## Runtime Overhead

Script-thread polling uses lock-free memory checks (avoiding per-frame speech natives that contend on `g_AudioScriptLock`), skips active-speech pool scans while not wanted, amortizes 3D pedestrian LOS raycasts across frames (600 ms cache), and caches readable VAD memory ranges. The 1.11M-row police database keeps only a compact `wave_hash -> bank` map in RAM and reads matched SQLite rows on demand (~90–110 MiB RSS delta).

In-process Windows x64 benchmark (`cargo test --release --locked -p leonida-probe scanner_poll_cost -- --nocapture`):

| Sampled Path | Median | P95 | Share of 60 FPS Frame (16,667 µs) |
| --- | ---: | ---: | ---: |
| Police receiver audibility check only (unbound) | 0.76 µs | 0.81 µs | < 0.005% |
| Full poll (0 stars, no active receiver) | 1.05 µs | 1.12 µs | < 0.007% |
| Full poll (wanted, officer one-shot reply) | 1.70 µs | 2.19 µs | 0.01% |
| Full poll (0 stars, nearby cruiser/officer spatial reception) | 4.80 µs | 4.86 µs | 0.03% |
| Full poll (128 slots with 16 peds + foreign car frontend + last-slot spatial hit) | 12.03 µs | 12.90 µs | 0.07% |

Regular polling runs at ≥ 75 ms intervals while the render thread interpolates 144 Hz head tracking and lyric scrolling independently.

---

## Feedback & Bug Reports

Reports—both bug reports and working confirmations—are especially helpful on setups with limited test coverage so far:

- **Linux / Steam Deck**: Native `PengVIn 0.3.2` (SteamOS / RADV) multi-script font rendering and frame pacing; Proton / GE-Proton + Gamescope fullscreen behavior with `vicehook` (`in_frame=1`).
- **macOS Apple Silicon**: `Florida Driving Sim` (`ViceHook 0.33.0+` Metal bridge) and `WinMac` (`WINMAC_MODS=1`) scaling and controller menu navigation.
- **GPUs, Displays & Capture**: AMD RDNA, Intel Arc, dual-GPU laptops, 21:9 and 32:9 ultrawide layouts, HDR (including RenoDX), DLSS / FSR Frame Generation, and OBS Game Capture.
- **Other Launchers**: Pure `VISE` (`plugins/` layout), `AmericasLauncher`, `VILauncher`, `Kelvaroq`, `ReVIctory`, `Nerr`, and `Vodka-RDNA`.

### Exporting Diagnostics

1. In game, press `\` → **Advanced** → select **Export diagnostics** and press `=` (or run Setup / `leonidasub-pack diag` outside the game).
2. This writes `LeonidaSub.diag.txt` (versions, host layer, render backend, language pack status, all 25 memory anchor results, and recent errors, with OS usernames and personal paths scrubbed).
3. Attach `LeonidaSub.diag.txt` (and a screenshot if visual) to a [GitHub Issue](https://github.com/Rakanrkk/LeonidaSub/issues/new/choose) or [Discussion](https://github.com/Rakanrkk/LeonidaSub/discussions).

- Pull requests for matching logic, HUD layout, and 15-language UI phrasing are welcome—see [CONTRIBUTING.md](CONTRIBUTING.md).
- For typos or phrasing issues in external subtitle packs, open an issue on [GTAVI-LocalizationPlus-Translations](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations/issues).

---

## FAQ

<details>
<summary><b>1. Windows Defender or antivirus flags the installer or <code>.asi</code>?</b></summary>

`.asi` plugins load into the game process and read game memory, which commonly triggers heuristic warnings on unsigned open-source binaries. Release binaries are built directly from public source on [GitHub Actions CI](.github/workflows/ci.yml) with SHA-256 checksums (`SHA256SUMS.txt`). Download only from [GitHub Releases](https://github.com/Rakanrkk/LeonidaSub/releases).
</details>

<details>
<summary><b>2. Pressing <code>\</code> does nothing in game and no subtitles appear?</b></summary>

Run `leonidasub-pack doctor` first, or check:
1. **`larp` Safe Mode**: After a crash or force-kill, `larp` disables all plugins on the next launch. Exit the game normally once and restart.
2. **Launcher mod flag disabled**: `ReVIctory` needs `VICTORY_MODS=1`; `Nerr` needs **Load local DLL and ASI mods** (`LARP_LOAD_MODS=1`); macOS `WinMac` needs `WINMAC_MODS=1`; Linux `PengVIn` needs `LeonidaSub` enabled under **Mods**.
3. **Pure `VISE` folder placement**: When `vise_core.dll` is present, `LeonidaSub.asi` goes in `plugins/`—do not place an extra `ViceHook.dll` inside `mods/`.
4. **Non-US keyboard layout**: On some layouts (such as Italian), `\` sits left of `1` and is captured by ViceHook's console key. Change `[hotkeys] panel_vk` in `LeonidaSub.toml` to `0x79` (`F10`).
</details>

<details>
<summary><b>3. OBS Game Capture misses subtitles, or Steam Deck Gaming Mode shows a black box or flicker?</b></summary>

1. Press `\` → **Advanced** → set **Renderer** to `vicehook` (`auto` already selects this on Linux and macOS).
2. In `ViceHook.ini` beside `ViceHook.dll`, confirm:
   ```ini
   [overlay]
   in_frame=1
   ```
   Subtitles are then drawn directly into the presented game frame for OBS Game Capture, Steam Game Recording, and Gamescope.
</details>

<details>
<summary><b>4. Song lyrics work, but some radio DJ segments, news bulletins, or ads lack captions?</b></summary>

GTA VI reuses radio streams across equal-length ads, news, and long talk shows, requiring a recording hash index of your local `audio.rpf`. Setup and `leonidasub-pack install / update` generate this automatically; if your game folder moved, run once and restart the game:
```text
leonidasub-pack index-radio "D:\Games\Example\audio.rpf" "./LeonidaSub/db"
```
</details>

<details>
<summary><b>5. Transparent overlay shows white blocks or washed-out colors on Windows 11 24H2?</b></summary>

`v0.2.8+` fixes dual-GPU cross-adapter composition and Windows Auto Color Management (ACM) washout. If a driver still misbehaves, press `\` → **Advanced** → switch **Renderer** to `layered` or `vicehook` (applies live without restarting).
</details>

---

## Documentation

- [In-Game 5-Page Settings & Configuration Reference](docs/settings.md) · [简体中文](docs/settings.zh-CN.md)
- [Installer, Offline Reuse, Repair & Removal Guide](docs/installer.md)
- [Architecture: From Audio State to Presentation](docs/design.md) · [简体中文](docs/design.zh-CN.md)
- [4-Channel Playback Matching Analysis](docs/m0-analysis.md) · [English](docs/m0-analysis.en.md)
- [Build 1.0.2.1 25 Memory Anchors & Offsets](docs/m0-offsets.en.md) · [简体中文](docs/m0-offsets.md)
- [Police Receiver Verification & Log Guide](docs/police.en.md) · [简体中文](docs/police.md)
- [AI Agent Headless Installation Guide (`llms.txt`)](llms.txt)
- [Building & Contributing Guide](CONTRIBUTING.md) · [简体中文](CONTRIBUTING.zh-CN.md)
- [Release Verification](docs/releasing.md) · [Roadmap](ROADMAP.md) · [Changelog](CHANGELOG.md)

---

## Origins, Licenses & Credits

LeonidaSub targets offline single-player story mode only and is released under the [MIT License](LICENSE). **This repository contains no game binaries, audio, dialogue text, lyrics, or subtitle database archives.** Each part of the ecosystem carries its own license:

| Component | Author / Upstream | License |
| --- | --- | --- |
| Early radio & podcast subtitle data, [GTAVI-Radio-ZH](https://github.com/liusihang/GTAVI-Radio-ZH) | Richard Lew (`@liusihang`) | See upstream |
| Four-channel subtitle database releases, [GameSub / LocalizationPlus](https://github.com/liusihang/Veyra-LocalizationPlus) & community translations, [GTAVI-LocalizationPlus-Translations](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations) | LocalizationPlus team (built on [Veyra](https://github.com/Likely7/Veyra-NRVideo) by Likely7 & community) and community translators | Software GPL-3.0 / community translations CC BY-SA 4.0; not distributed in this repository and downloaded on demand at install time |
| Four-channel overlay layout reference, [GameSub Overlay (GSO)](https://github.com/jimokulou2-ops/gamesub-overlay) | `@jimokulou2-ops` | See upstream |
| Rust in-process probes, 4-backend renderer, Linux `PengVIn` plugin & 3-OS installers | LeonidaSub | [MIT](LICENSE) |

LeonidaSub started from GSO's database preparation, bilingual display, and police panel layout. Upstream versions and third-party dependency licenses are listed in [NOTICE.md](NOTICE.md#english).

Credits: Ethan Aldrich for [ViceHook](https://github.com/0x000NULL/vicehook), the ScriptHook VI contributors behind [GTA VI NativeDB](https://github.com/modpapi/scripthook-vi/blob/505c54aa90cecba32b4bcf3b325e5c89a20ca0d6/nativedb/README.md) (CC BY 4.0), the `pengvin-mod` (MIT) authors, `@zeke-chin` for lyric typography, the translators in the community translation project, and `@life2015`, `@rimu2222`, `@3035444613a-cmyk`, `@macjasontk`, and `@hl1944059072-stack` for bug fixes and diagnostics.

[Build and contribute](CONTRIBUTING.md) · [Architecture](docs/design.md) · [Roadmap](ROADMAP.md) · [Security](SECURITY.md)
