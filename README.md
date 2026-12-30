<div align="center">

<img src="docs/assets/cover.svg" alt="LeonidaSub" width="100%">

<br/>

<b>English</b> &nbsp;&middot;&nbsp;
<a href="README.zh-CN.md">简体中文</a> &nbsp;&middot;&nbsp;
<a href="docs/i18n/README.zh-Hant.md">繁體中文</a> &nbsp;&middot;&nbsp;
<a href="docs/i18n/README.ja.md">日本語</a> &nbsp;&middot;&nbsp;
<a href="docs/i18n/README.ko.md">한국어</a> &nbsp;&middot;&nbsp;
<a href="docs/i18n/README.ru.md">Русский</a> &nbsp;&middot;&nbsp;
<a href="docs/i18n/README.fr.md">Français</a> &nbsp;&middot;&nbsp;
<a href="docs/i18n/README.de.md">Deutsch</a>
<br/>
<a href="docs/i18n/README.it.md">Italiano</a> &nbsp;&middot;&nbsp;
<a href="docs/i18n/README.pl.md">Polski</a> &nbsp;&middot;&nbsp;
<a href="docs/i18n/README.pt-BR.md">Português (Brasil)</a> &nbsp;&middot;&nbsp;
<a href="docs/i18n/README.es.md">Español</a> &nbsp;&middot;&nbsp;
<a href="docs/i18n/README.es-419.md">Español (Latinoamérica)</a> &nbsp;&middot;&nbsp;
<a href="docs/i18n/README.th.md">ไทย</a> &nbsp;&middot;&nbsp;
<a href="docs/i18n/README.tr.md">Türkçe</a>

<br/>
<br/>

<a href="https://github.com/Rakanrkk/LeonidaSub/releases/latest"><img alt="Release" src="https://img.shields.io/github/v/release/Rakanrkk/LeonidaSub?style=flat-square&amp;color=ce5578&amp;label=Release"></a>
<a href="https://github.com/Rakanrkk/LeonidaSub/releases"><img alt="Downloads" src="https://img.shields.io/github/downloads/Rakanrkk/LeonidaSub/total?style=flat-square&amp;color=2ab7a9&amp;label=Downloads"></a>
<a href="https://github.com/Rakanrkk/LeonidaSub/actions/workflows/ci.yml"><img alt="CI" src="https://img.shields.io/github/actions/workflow/status/Rakanrkk/LeonidaSub/ci.yml?branch=main&amp;style=flat-square&amp;label=Win%20%7C%20Linux%20%7C%20macOS%20CI"></a>
<img alt="GTA VI 1.0.2.1" src="https://img.shields.io/badge/GTA%20VI-1.0.2.1%20(1794606036)-3c3c3c?style=flat-square">
<img alt="Cues" src="https://img.shields.io/badge/Cues-1.26M%2B%20%C2%B7%204%20Channels-0ea5e9?style=flat-square">
<img alt="i18n" src="https://img.shields.io/badge/i18n-15%20UI%20Languages%20%2B%20English%20SDH-6366f1?style=flat-square">
<a href="LICENSE"><img alt="MIT" src="https://img.shields.io/badge/License-MIT-10b981?style=flat-square"></a>
<a href="https://qm.qq.com/q/NOtXjDYGAM"><img alt="QQ 群 1141623969" src="https://img.shields.io/badge/QQ%E7%BE%A4-1141623969-12b7f5?style=flat-square"></a>
<br/>

<a href="https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-Setup-windows-x64.exe"><b>Download Windows Installer</b></a> &nbsp;&middot;&nbsp;
<a href="#install">Install</a> &nbsp;&middot;&nbsp;
<a href="#auto-update">Auto-Update</a> &nbsp;&middot;&nbsp;
<a href="#supported-platforms--launchers">Platforms</a> &nbsp;&middot;&nbsp;
<a href="#languages--subtitle-packs">Languages</a> &nbsp;&middot;&nbsp;
<a href="#controls--gamepad">Controls</a> &nbsp;&middot;&nbsp;
<a href="#performance--resource-overhead">Performance</a> &nbsp;&middot;&nbsp;
<a href="#testing--bug-reports">Feedback</a> &nbsp;&middot;&nbsp;
<a href="#faq">FAQ</a>

</div>

---

> **[v1.2.3](https://github.com/Rakanrkk/LeonidaSub/releases/tag/v1.2.3)** eliminates DLSS 5 Frame Generation `DComp` flashing during radio/police cue gaps and fixes `vicehook` / `single_swapchain` / `layered` crashes on Native launchers (auto-bypassing DX12 `presentRegister` under `sl.dlss_g`, 8-frame deferred texture release, in-place `DComp <-> SingleSwapchain` switching, WARP `layered` fallback), plus 24 cm stable overhead ordering, occlusion/boundary grace windows, `GET_GAME_TIMER` pause continuity, and `larp-game-dir.txt` / `DARNER_GAME_DIR` discovery. [Layout controls](docs/settings.md#layout)

Out of the box, GTA VI only captions main story dialogue and cutscenes—car radio hosts and news breaks, hundreds of song lyrics, street conversations you walk past, and police radio chatter during pursuits all play without subtitles.

**LeonidaSub** reads active audio state and speaker positions directly inside the game process, bringing real-time captions for all four channels onto the screen alongside a compact top-left police dispatch card. Runs on **Windows x64**, **Linux / Steam Deck** (native `PengVIn` `.so` plugin and Wine / Proton), and **macOS Apple Silicon** (offline single-player only, targeting build `1.0.2.1`, PE timestamp `1794606036`).

<p align="center">
  <img src="docs/assets/overview-en.png" alt="" width="100%">
</p>

![](docs/assets/pedestrians.jpg)

<table>
  <tr>
    <td width="50%"><img src="docs/assets/crowd.jpg" alt=""></td>
    <td width="50%"><img src="docs/assets/dispatch.png" alt=""></td>
  </tr>
</table>

https://github.com/user-attachments/assets/746176ee-dc66-49d2-8178-fb070ba08f34

| Channel | How It Behaves |
| --- | --- |
| **Pedestrian Overhead** | Tracks each speaker's head smoothly at 144 Hz, scaling down and fading with distance; staggers overlapping conversations away from your crosshair and native dialogue, and optionally hides behind walls |
| **Car Radio** | Shows DJ banter, news, talk segments, and ads centered above native dialogue; uses a local `audio.rpf` recording index to tell apart equal-length ads and 2-hour+ radio shows |
| **Police Radio + Dispatch Card** | Centered below native dialogue. By default it only appears during active pursuits, flashing-star searches, or at zero stars when you are in a police car or within earshot of a nearby cruiser/officer—staying quiet indoors or on ordinary streets. The top-left card summarizes sighting status, vehicle details, suspect outfits, and backup units, clearing automatically when stars drop |
| **Scrolling Lyrics** | Highlights the current sung line on the right side of the screen with smooth scrolling; supports original, translated, or bilingual lines plus an optional track/artist card |

Captions hide automatically when you pause, alt-tab, or enter a cutscene, and stay visible in Cinematic Camera mode.

---

<a id="install"></a>
<a id="installation"></a>

## Install & Auto-Update

### Windows Installer

If Windows reports that `VCRUNTIME140.dll` is missing, install the [Microsoft Visual C++ x64 Redistributable](https://aka.ms/vc14/vc_redist.x64.exe).

1. Install [ViceHook](https://github.com/0x000NULL/vicehook) (or [VISE](https://github.com/letilav0/VISE)), close the game, and run [**LeonidaSub-Setup-windows-x64.exe**](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-Setup-windows-x64.exe) ([SHA-256 & release notes](https://github.com/Rakanrkk/LeonidaSub/releases/latest)).
2. Setup finds your launchers and `mods/` folder automatically (`plugins/` for pure VISE). Pick your subtitle language and click **Install**—it reuses any existing database or downloads and verifies one (~165 MiB download, ~3 GiB unpacked), fetches your chosen community language pack, and indexes local `audio.rpf`.
3. Press `End` in game. Drag an outlined region to move it, right-click to reset its position and press `End` again to exit. Open the six-tab settings panel with `\`.

**VIctoryBogdy** — Choose the active version’s `mods` folder, such as `v3.1.1\mods`. If you imported the mod ZIP before, disable it in the launcher, start the game once and exit before using Setup. [Installation and recovery](docs/installer.md#victorybogdy)

> **Offline & Unstable-Network Reuse**: On unstable connections, drop upstream subtitle ZIPs beside Setup with their original filenames and it will reuse local data and only fetch missing ranges ([guide](docs/installer.md#slow-or-interrupted-connections)).

### Linux / Steam Deck (Native `PengVIn` & Wine / Proton)

The native Linux tools and plugin are tested on Ubuntu 24.04 (glibc 2.39). If v1.0.1 failed to load with a `GLIBC_2.43` error, rerun the installer to upgrade in place.

Run one command in your terminal (verifies `SHA256SUMS.txt` and runs the native Linux installer—no Wine needed to run Setup):

```bash
curl -fsSL https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/install.sh | sh
```

- Detects native **`PengVIn 0.3.2`** (`~/.config/PengVIn/config.toml` → installs `leonidasub/mod.toml` + `libleonidasub_pengvin.so` and enables `.pengvin/state.toml`) as well as **Steam Proton, Flatpak, Lutris, Heroic, Bottles, umu, and AmericasLauncher** Wine prefixes (installs `LeonidaSub.asi` and sets `[overlay] in_frame=1` in `ViceHook.ini`).
- Shares a single subtitle database across prefixes; append `-- -s -- --yes --lang zh-Hans` or `-- -s -- --yes --mods-folder <path> --json` for non-interactive runs.

### macOS Apple Silicon (`Florida Driving Sim` & `WinMac`)

Run the same `install.sh` command above, or download [`LeonidaSub-macos-arm64.zip`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-macos-arm64.zip), extract it, and double-click **`Install LeonidaSub.command`**.

### Let Your AI Coding Agent Install It

If you use Claude Code, Codex, Antigravity, Cursor, or OpenCode, send it this line—it will follow [`llms.txt`](llms.txt) to locate your launchers, install the plugin, fetch databases, and verify everything with `doctor --json`:

```text
Install or update LeonidaSub for my GTA VI setup by following https://raw.githubusercontent.com/Rakanrkk/LeonidaSub/main/llms.txt and verify it with leonidasub-pack doctor --json.
```

<a id="updating-and-removal"></a>

### Auto-Update

- **Background checks & live hot-swap**: On Windows (`.asi`) and native Linux `PengVIn` (`.so`), LeonidaSub checks GitHub Releases quietly in the background after launch (throttled to once every 6 hours so startup stays fast), verifies `SHA256SUMS.txt`, swaps program files in place even while the game is running, and shows an in-game notice—active on `Insert` reload or next launch.
- **Language-pack sync & config preservation**: Update checks also refresh any installed community translation packs (`zh-Hans`, `zh-Hant`, `ko`, `ru`, etc.) when upstream checksums change, while leaving your `LeonidaSub.toml`, base `db/`, and launcher `.off` / `.disabled` toggles untouched.
- **Modes & manual updates**: Switch between `Auto`, `Notify`, and `Off` under `\` → **Advanced** → **Auto update** (or **Settings → PengVIn → Mods → LeonidaSub** on Linux, or set `LEONIDASUB_DISABLE_AUTO_UPDATE=1`), or trigger **Check updates** anytime. On Wine / Proton, macOS, or outside the game, run `leonidasub-pack update` in your mods folder (or `update-leonidasub.bat` / Setup on Windows, or re-run `install.sh` on Linux and macOS).

### Uninstall

- **Windows Installer (VODKA / LARP / Bogdy, etc.)**: Close the game, run `LeonidaSub-Setup-windows-x64.exe`, select your `mods` folder, and click **Uninstall** (silent: `LeonidaSub-Setup-windows-x64.exe --silent --uninstall --dir "<mods>"`; append `--purge` to also delete `LeonidaSub.toml` and `LeonidaSub/db/`).
- **Windows Manual ZIP / CLI**: Double-click `uninstall-leonidasub.bat` in the plugin folder, or run `leonidasub-pack.exe uninstall "<mods>"` (append `--purge` to also remove configuration and subtitle databases).
- **Linux / Steam Deck / macOS**: Run `curl -fsSL https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/install.sh | sh -s -- --uninstall --yes` (append `--purge` to also remove configuration and subtitle databases, or run `leonidasub-pack uninstall` directly). Native PengVIn uninstall automatically removes the `leonidasub` entry from `.pengvin/state.toml`.
- **Manual removal**: Close the game and delete `LeonidaSub.asi` (or `leonidasub/` on PengVIn), `LeonidaSub.install.json`, `leonidasub-pack(.exe)`, and the related `.bat` scripts inside `mods/` (`plugins/` for pure VISE). To remove configuration and subtitle databases as well, also delete `LeonidaSub.toml` and the `LeonidaSub/` folder (the game, `ViceHook.dll`, and other mods are unaffected).

<details>
<summary><b>Launcher Packages (ViceHook Drag-and-Drop / VISE <code>.vmod</code>) &amp; <code>leonidasub-pack</code> CLI</b></summary>

- **Drop onto ViceHook `install.bat`**: Drag [`LeonidaSub-vicehook-mod.zip`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-vicehook-mod.zip) (`vicemod.json` format) onto ViceHook's `install.bat`, then run `leonidasub-pack fetch ./LeonidaSub/db` once for the subtitle database.
- **Import into VISE**: Install [`LeonidaSub-vise.vmod`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-vise.vmod) (`vise.vmod.v1` format) into `plugins/` via `vise-manage`.
- **Manual Windows ZIP**: Extract [`LeonidaSub-windows-x64.zip`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-windows-x64.zip) beside `ViceHook.dll` and run `install-subtitles.bat` (**1** for all four channels, **2** to skip police radio at ~30 MiB). You can also run `update-leonidasub.bat` to update or `uninstall-leonidasub.bat` to uninstall anytime.
- **`leonidasub-pack` commands** (pass `--help` for full flags):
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
  leonidasub-pack uninstall [--purge] [--check] --json
  leonidasub-pack diag --out LeonidaSub.diag.txt
  ```

</details>

---

## Supported Platforms & Launchers

Target game executable: **Xbox Series `1.0.2.1`** (`game_scarlett_master.exe`, PE timestamp `1794606036`; Series X and Series S profiles use the same executable).

### Compatibility Layers & Launchers

| Platform | Runtime / Launcher | Auto-Detected Path | Notes | Default Backend | Status |
| --- | --- | --- | --- | --- | --- |
| **Windows x64** | **larp (LarpCity)** / **larp-more-better** / **CNF-Larp-Community** | `mods/` beside `bin/` or `larp.exe`, `%LOCALAPPDATA%\larp\mods` | Force-killing boots the next session into Safe Mode (mods disabled); close normally once to recover | `dcomp` (`auto`) | Verified |
| **Windows x64** | **VODKA** / **Vodka-RDNA** | `launcher-config.json` dir, `%LOCALAPPDATA%\VODKA\mods`, `%APPDATA%\app.vglalala.vodka-rdna\mods` | Preserves `.off` / `.disabled` plugin states across updates | `dcomp` / `layered` | Verified |
| **Windows x64** | **VIctory** / **VIctory-NVIDIA** / **Bogdy's VIctory** / **foxhound** | `%VICTORY_HOME%\mods`, `%LOCALAPPDATA%\victory\mods`, `mods/` beside `victory-*.exe` | When recording DLSS Frame Gen via OBS Game Capture, switch to `vicehook` + `in_frame=1` | `dcomp` (`auto`) | Verified |
| **Windows x64** | **VISE (`letilav0/VISE`)** | `plugins/` beside runner `.exe` (when `vise_core.dll` is present) | Do not put a second `ViceHook.dll` in `mods/`; works directly with VISE `0.30.0-compat` exports | `dcomp` / `vicehook` | Supported, feedback welcome |
| **Windows x64** | **AmericasLauncher** / **VILauncher** | Parses `%LOCALAPPDATA%\AmericasLauncher\config.json` & `%APPDATA%\VILauncher\settings.json` | Finds both managed and locally built runner `mods/` folders | `dcomp` (`auto`) | Supported, feedback welcome |
| **Windows x64** | **ReVIctory** / **Nerr** | Game folder `mods/`, `%LOCALAPPDATA%\revictory\mods`, `mods/` beside `larp-nerr.exe` | ReVIctory requires `VICTORY_MODS=1`; Nerr requires **Load local DLL and ASI mods** (`LARP_LOAD_MODS=1`) | `dcomp` (`auto`) | Supported, feedback welcome |
| **Windows x64** | **darner** / **Kelvaroq** / **Kovak** / **MiniXS** | `%DARNER_HOME%\mods`, `%LOCALAPPDATA%\darner\mods`, or explicit path | Kelvaroq requires adding `ViceHookKelvaroq.dll` under Mods; stock `CNF-Larp`/`GIMZZY` require `xinput1_4.dll` | `dcomp` (`auto`) | Supported, feedback welcome |
| **Linux / Steam Deck** | **Native `PengVIn 0.3.2`** (RADV / Vulkan) | `[title].mods` in `~/.config/PengVIn/config.toml` or `~/.local/share/PengVIn/mods/leonidasub/` | Native `libleonidasub_pengvin.so` (`ABI 1.8`); settings and binds live under `Pause → Settings → PengVIn → Mods` | Native Vulkan `Overlay` | Supported, feedback welcome |
| **Linux / Steam Deck** | **Wine / Proton / Gamescope** (Steam, Lutris, Heroic, Bottles, umu) | Scans launcher and Flatpak Wine prefixes | Installer sets `[overlay] in_frame=1` in `ViceHook.ini` to avoid Wine+DXVK D2D aborts and Gamescope black windows | `vicehook` (`auto`) | Supported, feedback welcome |
| **macOS (M1–M5)** | **Florida Driving Sim (FDS)** | `~/Library/Application Support/Florida Driving Sim/mods/LeonidaSub/` | Requires `ViceHook 0.33.0+` (`FdsGetModHostApi` Metal bridge); restart game after plugin updates | `vicehook` (`auto`) | Supported, feedback welcome |
| **macOS (M1–M5)** | **WinMac** | `$WINMAC_DIR` or `~/WinMac*/target/*/release/mods/` | Launch with `WINMAC_MODS=1`; upstream requires `WINMAC_GPU=d3d12` + `in_frame=1` (`WinMac-flash` supports `metal`) | `vicehook` (`auto`) | Supported, feedback welcome |

> `ScarlettMac`, `Silvex` (macOS), and `Vesper` (Windows) do not currently expose a public plugin loader interface.

### Render Backends (Hot-Swappable in `\` → Advanced → Renderer)

| Backend | Threading & Rasterization | Overhead & Capabilities | OBS Game Capture |
| --- | --- | --- | --- |
| **`auto` (default)** | Picks by environment with automatic fallback | Native Windows picks `dcomp` (fallback `single_swapchain → layered → vicehook`); Wine/Proton and macOS FDS/WinMac pick `vicehook` | Follows active backend |
| **`dcomp`** (lowest overhead on native Windows) | Dedicated background thread + GPU Direct2D + DirectComposition multi-layer visuals | Zero game-script blocking (`Present(0, DO_NOT_WAIT)`); GPU sub-layer animation for 144/240 Hz lyrics and overhead movement without redrawing the main 4K buffer; HDR support (`BGRA8` MPO in `auto` HDR) | No (use Window/Display Capture) |
| **`single_swapchain`** | Dedicated background thread + GPU Direct2D + single swapchain | Up to 240 Hz and HDR; slightly higher cost than `dcomp` because moving overhead captions or scrolling lyrics redraws the full swapchain; fallback for drivers with multi-layer quirks | No |
| **`vicehook`** | Synchronous on game script fiber + CPU WIC/D2D offscreen rasterization + tight sub-rectangle textures (`createTextureFromPixels` + `releaseTexture`); on hosts supporting `presentRegister` (ViceHook 0.35+ with `in_frame=1`), overhead captions automatically draw per-present via `D3D11On12` + `Direct2D` | Recreates a slot only when text/style changes (zero uploads while idle, moving, or fading); `presentRegister` locks overhead captions to native game VRR frame rate with zero external HWND (ideal for VRR monitors); smallest VRAM footprint, supports Wine/Proton/Gamescope, macOS, and exclusive fullscreen; SDR only | Yes (when `in_frame=1` is set in `ViceHook.ini`) |
| **`layered`** | Dedicated background thread + full-screen `UpdateLayeredWindow` | Hard-capped at 60 FPS, SDR only; highest composition cost on Windows, last-resort fallback to bypass DComp/MPO washout or flicker | No |
| **PengVIn Vulkan** (Linux `.so`) | `cosmic-text` shaping + `Overlay::canvas_draw` | Native Linux `PengVIn` renderer with zero Windows font dependencies; renders CJK, Thai, Cyrillic, and Latin scripts cleanly | Yes (composited inside the game's Vulkan frame) |

On native Windows, leave it on `auto` (`dcomp`) for the lowest overhead, highest smoothness (up to 240 Hz, now suppressing idle/stationary commits), and HDR. For VRR monitors wanting zero external HWND or OBS Game Capture, use `vicehook` (`in_frame=1` on ViceHook 0.35+); also use `vicehook` for exclusive fullscreen or Wine/macOS.

---

## Languages & Subtitle Packs

### 15 UI & Dispatch Card Languages

All six settings pages, the top-left dispatch card (sightings, mobility modes, vehicle/clothing colors, vehicle classes, threat tags, backup units, and major alerts), installer dialogs, and diagnostics support 15 languages (following your OS language by default, or selectable in the first panel row):

`English (en)` · `简体中文 (zh-Hans)` · `繁體中文 (zh-Hant)` · `日本語 (ja)` · `한국어 (ko)` · `Русский (ru)` · `Français (fr)` · `Deutsch (de)` · `Italiano (it)` · `Polski (pl)` · `Português - Brasil (pt-BR)` · `Español (es)` · `Español - Latinoamérica (es-419)` · `ไทย (th)` · `Türkçe (tr)`

When using a non-Chinese language, any channel or line without a translation falls back to clean original English text (collapsed to a single line in bilingual mode instead of duplicating English twice), and street/vehicle names on the dispatch card stay in English.

### Subtitle Databases & Community Packs

Compatible with upstream [GTAVI-LocalizationPlus-Translations](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations) `SPEC.md v1` language packs (`<db_root>/languages/<locale>/{music,radio,npc,police_unified}.sqlite`) and its online `index.json` catalog:

| Subtitle Language | Tag | Car Radio (`radio`) | Pedestrians (`npc`) | Police Scanner (`police`) | Song Lyrics (`music`) | Notes |
| --- | --- | --- | --- | --- | --- | --- |
| **English (SDH)** | `en` | 33,728 cues (100%) | 82,134 cues (100%) | 1,114,648 cues (100%) | 33,918 cues (100%) | Included in the base database across all four channels |
| **Simplified Chinese** | `zh-Hans` | 33,728 cues (100%) | 82,134 cues (100%) | 1,114,648 cues (100%) | 36,213 cues (830 songs, 100%) | ~1,266,723 total cues; downloaded by default |
| **Traditional Chinese** | `zh-Hant` | 33,728 cues (100%) | 82,134 cues (100%) | 1,114,648 cues (100%) | 36,213 cues (830 songs, 100%) | ~1,266,723 total cues; select in Setup or run `leonidasub-pack fetch <db> --lang zh-Hant` |
| **Korean (`한국어`)** | `ko` | 33,728 cues (100%) | 82,134 cues (100%) | 1,114,648 cues (100%) | Falls back to English | 1,230,510 total cues (3 channels); select in Setup or run `leonidasub-pack fetch <db> --lang ko` |
| **Russian (`Русский`)** | `ru` | 33,728 cues | 81,631 cues | 1,114,590 cues | 36,213 cues | 1,266,162 total cues across 4 channels; select in Setup or run `leonidasub-pack fetch <db> --lang ru` (a few untranslated lines fall back to English) |
| **Custom Packs** | Any BCP-47 | Per pack | Per pack | Per pack | Per pack | Drop into `LeonidaSub/db/languages/<locale>/`; missing lines fall back to English |

Building a translation pack for another language? Run `leonidasub-pack verify-pack <dir_or_zip>` locally to check SQLite tables, `meta` keys, UTF-8 encoding, and timestamps—see [CONTRIBUTING.md](CONTRIBUTING.md#data-and-translation).

---

## Controls & Gamepad

<table>
  <tr>
    <td width="50%"><img src="docs/assets/settings-en-subtitles.png" alt=""></td>
    <td width="50%"><img src="docs/assets/settings-en-appearance.png" alt=""></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/assets/settings-en-police.png" alt=""></td>
    <td width="50%"><img src="docs/assets/settings-en-advanced.png" alt=""></td>
  </tr>
</table>

| Key / Input | Action |
| --- | --- |
| `\` (Backslash) | Open or close the six-tab [in-game settings panel](docs/settings.md) (`Tab` / `Shift+Tab` switches tabs, `↑ / ↓` selects rows, `← / →` adjusts, `Enter` confirms, `Esc` closes or cancels, `Backspace / Delete` unbinds; `End`, `PgUp/PgDn`, `- / =` still work) |
| **Gamepad Open & Nav** | **`LB + RB + D-Pad Down`** (PS `L1 + R1 + ↓`, "bumpers + down/subtitles"; change preset or disable under **Shortcuts → Gamepad open**) opens or closes the settings panel anytime; while open, `D-Pad Up/Down` selects rows, `D-Pad Left/Right` adjusts, `LB` / `RB` switches tabs, `A` (Cross) confirms, and `B` (Circle) goes back/closes; completely untouched while closed |
| **PengVIn Menu** | On native Linux `PengVIn`, options and keybinds are also available under **Settings → PengVIn → Mods → LeonidaSub** |
| `End` | Open or close layout preview. Drag to move a frame and right-click to reset it. |
| `;` (Semicolon) | Cycle installed subtitle languages (including `en` English SDH) |
| `Page Up` | Show or hide all subtitles |
| `Page Down` | Toggle car radio, pedestrians, and police between target-only and bilingual |
| `Pause` | Write a live probe snapshot to `LeonidaSub.probe.log` |
| `Insert` | ViceHook hot-reload of all plugins |

Changes apply right away and save back to [`LeonidaSub.toml`](LeonidaSub.example.toml) without stripping your comments. On hosts supporting `inputOwnerPush` (`ViceHook 0.21+`), opening the panel isolates input so navigation keys don't trigger other trainer menus behind it.

---

## Performance & Resource Overhead

Built to stay out of the way in dense crowds, 5-star chases, and high-speed map streaming: audio polling uses lock-free memory reads, skips global speech scans at zero stars, and spreads pedestrian line-of-sight raycasts across frames; the 1.11M-row unified speech index keeps only a compact lookup map in RAM (~90–110 MiB RSS delta) and reads matched SQLite rows on demand. Architecture details live in [Design](docs/design.md).

In-process Windows x64 benchmark (`cargo test --release --locked -p leonida-probe scanner_poll_cost -- --nocapture`):

| Scenario | Median | P95 | Share of 60 FPS Frame (16,667 µs) |
| --- | ---: | ---: | ---: |
| Police receiver audibility check only (unbound) | 0.76 µs | 0.81 µs | < 0.005% |
| Full poll (0 stars, no active receiver) | 1.05 µs | 1.12 µs | < 0.007% |
| Full poll (wanted, officer one-shot reply) | 1.70 µs | 2.19 µs | 0.01% |
| Full poll (0 stars, nearby cruiser/officer spatial reception) | 4.80 µs | 4.86 µs | 0.03% |
| Full poll (128 slots with 16 peds + foreign car frontend + last-slot spatial hit) | 12.03 µs | 12.90 µs | 0.07% |

Regular polls run at ≥ 75 ms intervals while the render thread interpolates 144 Hz head tracking and lyric scrolling independently.

---

## Testing & Bug Reports

Mainstream Windows setups are well tested, while hardware coverage on the combinations below is still limited—if you run one of them, both bug reports and working-setup confirmations are welcome:

- **Linux / Steam Deck**: Native `PengVIn 0.3.2` (SteamOS / RADV) multi-script font sharpness and frame pacing; Proton / GE-Proton + Gamescope fullscreen stability with `vicehook` (`in_frame=1`).
- **macOS Apple Silicon**: `Florida Driving Sim` (`ViceHook 0.33.0+` Metal bridge) and `WinMac` (`WINMAC_MODS=1`) scaling and controller menu navigation.
- **GPUs, Ultrawide & Capture**: AMD RDNA, Intel Arc, dual-GPU laptops, 21:9 and 32:9 ultrawide aspect ratios, HDR (including RenoDX), DLSS / FSR Frame Generation, and OBS Game Capture.
- **Other Launchers**: Pure `VISE` (`plugins/` layout), `AmericasLauncher`, `VILauncher`, `Kelvaroq`, `ReVIctory`, `Nerr`, and `Vodka-RDNA`.

### Exporting Diagnostics

1. In game, press `\` → **Advanced** → select **Export diagnostics** and press `=` (or run Setup / `leonidasub-pack diag` outside the game).
2. This saves `LeonidaSub.diag.txt` beside the plugin—recording versions, host layer, render backend, language packs, all 25 memory anchor statuses, and recent errors, while automatically scrubbing your OS username and personal paths.
3. Attach `LeonidaSub.diag.txt` (plus a screenshot for visual glitches) to a [GitHub Issue](https://github.com/Rakanrkk/LeonidaSub/issues/new/choose) or [Discussion](https://github.com/Rakanrkk/LeonidaSub/discussions).

- Pull requests for matching logic, HUD tweaks, and UI phrasing across any of the 15 languages are welcome—see [CONTRIBUTING.md](CONTRIBUTING.md).
- For translation typos inside external subtitle packs, report them upstream at [GTAVI-LocalizationPlus-Translations](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations/issues).

---

## FAQ

<details>
<summary><b>1. Windows Defender or antivirus flags the installer or <code>.asi</code>?</b></summary>

`.asi` plugins load into the game process and read audio memory, which routinely triggers heuristic warnings on unsigned open-source mod binaries. Every release is built directly from public source on [GitHub Actions CI](.github/workflows/ci.yml) with `SHA256SUMS.txt`—stick to official [GitHub Releases](https://github.com/Rakanrkk/LeonidaSub/releases).
</details>

<details>
<summary><b>2. Pressing <code>\</code> does nothing in game and no subtitles show up?</b></summary>

Run `leonidasub-pack doctor` for a quick check, or walk through these four common causes:
1. **`larp` Safe Mode**: After a crash or force-kill, `larp` disables all plugins on the next boot. Exit the game normally once and start it again.
2. **Launcher mod switch off**: `ReVIctory` needs `VICTORY_MODS=1`; `Nerr` needs **Load local DLL and ASI mods** (`LARP_LOAD_MODS=1`); macOS `WinMac` needs `WINMAC_MODS=1`; Linux `PengVIn` needs `LeonidaSub` toggled on under **Mods**.
3. **Pure `VISE` folder placement**: When `vise_core.dll` is present, `LeonidaSub.asi` belongs in `plugins/`—do not add a separate `ViceHook.dll` inside `mods/`.
4. **Non-US keyboard layout**: On some European layouts (such as Italian), `\` sits left of `1` and is intercepted by ViceHook's console key. Set `[hotkeys] panel_vk` in `LeonidaSub.toml` to `0x79` (`F10`).
</details>

<details>
<summary><b>3. OBS Game Capture misses subtitles, or Steam Deck Gaming Mode shows a black box or flicker?</b></summary>

1. Press `\` → **Advanced** → set **Renderer** to `vicehook` (`auto` already picks this on Linux and macOS).
2. In `ViceHook.ini` beside `ViceHook.dll`, make sure you have:
   ```ini
   [overlay]
   in_frame=1
   ```
   Captions are then drawn directly into the presented game frame so OBS Game Capture, Steam Game Recording, and Gamescope see them natively.
</details>

<a id="optional-fix-for-missing-radio-programs"></a>
<details>
<summary><b>4. Song lyrics work, but some radio DJ segments, news bulletins, or ads have no captions?</b></summary>

GTA VI reuses the same radio streams across equal-length ads, news, and 2-hour+ talk shows, so LeonidaSub needs a hash table of your local `audio.rpf` to tell them apart. Setup and `leonidasub-pack install / update` build this automatically; if you moved your game folder afterward, run once and restart the game:
```text
leonidasub-pack index-radio "D:\Games\Example\audio.rpf" "./LeonidaSub/db"
```
</details>

<details>
<summary><b>5. Transparent overlay shows white blocks or washed-out colors on Windows 11 24H2?</b></summary>

`v0.2.8+` fixes dual-GPU cross-adapter composition and Windows Auto Color Management (ACM) washout. If a specific driver still misbehaves, press `\` → **Advanced** → switch **Renderer** to `layered` or `vicehook` (takes effect right away without restarting).
</details>

---

## Documentation

- [In-Game Settings & Configuration Reference](docs/settings.md) · [简体中文](docs/settings.zh-CN.md)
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

LeonidaSub is for offline single-player story mode only and is open-sourced under the [MIT License](LICENSE). **This repository contains no game binaries, audio, dialogue text, lyrics, or subtitle database files**; each part of the ecosystem carries its own license:

| Component | Author / Upstream | License |
| --- | --- | --- |
| Early radio & podcast subtitle data, [GTAVI-Radio-ZH](https://github.com/liusihang/GTAVI-Radio-ZH) | Richard Lew (`@liusihang`) | See upstream |
| Four-channel subtitle database releases, [GameSub / LocalizationPlus](https://github.com/liusihang/Veyra-LocalizationPlus) & community translations, [GTAVI-LocalizationPlus-Translations](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations) | LocalizationPlus team (built on [Veyra](https://github.com/Likely7/Veyra-NRVideo) by Likely7 & community) and community translators | Software GPL-3.0 / community translations CC BY-SA 4.0; not distributed in this repository and downloaded on demand at install time |
| Four-channel overlay layout reference, [GameSub Overlay (GSO)](https://github.com/jimokulou2-ops/gamesub-overlay) | `@jimokulou2-ops` | See upstream |
| Rust in-process probes, 4-backend renderer, Linux `PengVIn` plugin & 3-OS installers | LeonidaSub | [MIT](LICENSE) |

LeonidaSub started from GSO's database preparation, bilingual display, and police panel layout. Full upstream versions and third-party dependency licenses are listed in [NOTICE.md](NOTICE.md#english).

Thanks to Ethan Aldrich for [ViceHook](https://github.com/0x000NULL/vicehook), the ScriptHook VI contributors behind [GTA VI NativeDB](https://github.com/modpapi/scripthook-vi/blob/505c54aa90cecba32b4bcf3b325e5c89a20ca0d6/nativedb/README.md) (CC BY 4.0), the `pengvin-mod` (MIT) authors, `@zeke-chin` for lyric typography, everyone in the community translation project, and `@life2015`, `@rimu2222`, `@3035444613a-cmyk`, `@macjasontk`, and `@hl1944059072-stack` for bug fixes and diagnostics.

[Build and contribute](CONTRIBUTING.md) · [Architecture](docs/design.md) · [Roadmap](ROADMAP.md) · [Security](SECURITY.md)
