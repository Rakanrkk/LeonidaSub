<p align="center">
  <img src="docs/assets/cover.svg" alt="LeonidaSub" width="100%">
</p>

<p align="center">
  <a href="README.md">简体中文</a> · <b>English</b>
</p>

<p align="center">
  <a href="https://github.com/Rakanrkk/LeonidaSub/releases"><img alt="Latest release" src="https://img.shields.io/github/v/release/Rakanrkk/LeonidaSub?color=ce5578&amp;label=LeonidaSub"></a>
  <a href="https://github.com/Rakanrkk/LeonidaSub/actions/workflows/ci.yml"><img alt="Build status" src="https://img.shields.io/github/actions/workflow/status/Rakanrkk/LeonidaSub/ci.yml?branch=main"></a>
  <a href="LICENSE"><img alt="MIT" src="https://img.shields.io/badge/license-MIT-5466a4"></a>
  <img alt="GTA VI 1.0.2.1" src="https://img.shields.io/badge/GTA%20VI-1.0.2.1-3c3c3c">
</p>

<p align="center">
  <a href="https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-Setup-windows-x64.exe"><b>Download Windows installer</b></a> ·
  <a href="#install">Install</a> · <a href="#default-keys">Keys</a> · <a href="#issues-and-prs-welcome">Contribute</a> · <a href="#origins-and-credits">Credits</a>
</p>

**LeonidaSub** is an in-game subtitle mod for GTA VI on PC (`1.0.2.1`) across Windows, Linux / Steam Deck, and macOS Apple Silicon. It covers all four channels without native captions: car radio talk, scrolling bilingual lyrics on the right, 144 Hz pedestrian overhead captions, and police radio paired with a tactical intel card. It reads the game's audio state directly with no external window stealing focus and no speech recognition lag.

- **15 UI and tactical-card languages**: `en`, `zh-Hans`, `zh-Hant`, `ja`, `ko`, `ru`, `fr`, `de`, `it`, `pl`, `pt-BR`, `es`, `es-419`, `th`, and `tr` across the 5-page settings panel, police dispatch card, installer, and CLI.
- **4-channel English SDH and clean English fallback**: Non-Chinese locales fall back to clean English source lines on untranslated channels with no stray Chinese text, and fetch community packs from [GTAVI-LocalizationPlus-Translations](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations) (`SPEC.md v1`).
- **4 render backends and native Linux plugin**: One `.asi` supports `auto`, `dcomp`, `single_swapchain`, `layered`, and `vicehook` on Windows, Wine/Proton, and macOS; Linux and Steam Deck also get a native `PengVIn 0.3.2` `.so` plugin without Wine.

![Four people chatting outside a club; the pedestrian on the steps has a caption above their head](docs/assets/pedestrians.jpg)

<table>
  <tr>
    <td width="50%"><img src="docs/assets/crowd.jpg" alt="Two groups talking at once, each caption above its speaker"></td>
    <td width="50%"><img src="docs/assets/dispatch.png" alt="Tactical intel card on the left, car radio and police captions on the right"></td>
  </tr>
  <tr>
    <td align="center"><sub>Two groups talking on a corner and a terrace</sub></td>
    <td align="center"><sub>Intel card, car radio and police radio</sub></td>
  </tr>
</table>

https://github.com/user-attachments/assets/746176ee-dc66-49d2-8178-fb070ba08f34

| Channel | How it shows |
| --- | --- |
| Pedestrians | 144 Hz tracking above the speaker, fades with distance, staggers when several people talk |
| Car radio | Hosts, news and ads centered above native dialogue |
| Police radio | Centered below native dialogue; sightings, vehicles, clothing and backup collect on the intel card, cleared when the wanted level drops |
| Lyrics | Scroll on the right; the current line can show original and translation together |

## Compatibility

- Game: GTA VI PC single player `1.0.2.1` (PE timestamp `1794606036`)

| Platform | Runtime / launcher | Plugin format |
| --- | --- | --- |
| Windows x64 | `ViceHook`, `VISE`, `VODKA`, `Vodka-RDNA`, `Larp`, `Nerr`, `Darner`, `VIctory`, `Bogdy's VIctory`, `ReVIctory`, `foxhound`, `Kelvaroq`, `Kovak`, `MiniXS`, `AmericasLauncher`, `VILauncher` | `LeonidaSub.asi` (`auto` -> `dcomp`) |
| Linux / Steam Deck | Native `PengVIn 0.3.2` (ABI `1.8`) | `libleonidasub_pengvin.so` |
| Linux / Steam Deck | Wine / Proton / Gamescope (Steam, Flatpak, Lutris, Heroic, Bottles, umu) | `LeonidaSub.asi` (`auto` -> `vicehook` + `in_frame=1`) |
| macOS Apple Silicon | `Florida Driving Sim`, `WinMac` | `LeonidaSub.asi` (`auto` -> `vicehook`) |

- `ViceHook` `0.28+` is recommended (`0.15+` adds `vicehook` texture rendering, `0.21+` input ownership, `0.28.1+` pause-menu row, `0.31+` gamepad holding). Pure `VISE` installs into `plugins/` without placing a second `ViceHook.dll`.

## Install

### 1. Windows graphical installer

1. Quit the game, then download and run [**LeonidaSub-Setup-windows-x64.exe**](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-Setup-windows-x64.exe) ([release notes and checksums](https://github.com/Rakanrkk/LeonidaSub/releases/latest)).
2. Setup finds your launcher and `mods/` or `plugins/` folder. Pick your subtitle language and click **Install**. It reuses an existing library or fetches and verifies one from [LocalizationPlus](https://github.com/liusihang/Veyra-LocalizationPlus/releases) (about 165 MiB base download, 3 GiB free space recommended), plus any selected community pack.
3. In game, press `End` to preview the layout and again to go back live. Press `\` for the frosted-glass settings panel.

To update, run the latest installer and select the same folder; settings and libraries stay intact. Setup also includes offline repair, sanitized diagnostic export (`LeonidaSub.diag.txt`), and uninstall. On a slow connection, keep the subtitle ZIPs beside the installer with their original filenames and it only fetches missing parts ([details](docs/installer.md#slow-or-interrupted-connections)).

### 2. Linux / Steam Deck / macOS one-liner or double-click

Run in a terminal:

```bash
curl -fsSL https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/install.sh | sh
```

Add flags such as `--yes --lang ko` for non-interactive setup. On macOS, you can also extract `LeonidaSub-macos-arm64.zip` and double-click **`Install LeonidaSub.command`** for a native dialog wizard.

### 3. Let your AI Agent install it

Paste this one-liner into Claude Code, Codex, Antigravity, Cursor, or another coding agent. It follows [`llms.txt`](llms.txt) to detect your runtime, install LeonidaSub, fetch libraries, and verify with `doctor --json`:

```text
请先读取 https://raw.githubusercontent.com/Rakanrkk/LeonidaSub/main/llms.txt，然后自动探测本机 GTA VI 运行时，用 leonidasub-pack install --yes --json 安装最新版 LeonidaSub 并用 doctor --json 验收。
```

### 4. Manual install and launcher packages

<details>
<summary><b>Manual ZIP, `vicemod.json`, `.vmod`, and language-pack CLI</b></summary>

- **ViceHook package**: Download `LeonidaSub-vicehook-mod.zip` and drag it onto ViceHook's `install.bat` or import via `vicemod.json`.
- **VISE package**: Download `LeonidaSub-vise.vmod` and install it into `plugins/` with `VISE`.
- **Manual ZIP**: Download [LeonidaSub-windows-x64.zip](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-windows-x64.zip), extract next to `ViceHook.dll`, and run `install-subtitles.bat` (**1** installs all four channels, **2** skips police radio).
- **Language packs, validation, and diagnostics**:
  ```text
  leonidasub-pack fetch .\LeonidaSub\db --lang ko,ru
  leonidasub-pack langs .\LeonidaSub\db --json
  leonidasub-pack verify-pack .\pack.ko.zip --json
  leonidasub-pack doctor --json
  leonidasub-pack diag --out LeonidaSub.diag.txt
  ```
- **Radio recording index** (if you hear radio shows without captions, [how matching works](docs/m0-analysis.md)):
  ```text
  leonidasub-pack index-radio "D:\Games\Example\audio.rpf" ".\LeonidaSub\db"
  ```

</details>

## Default keys

<table>
  <tr>
    <td width="50%"><img src="docs/assets/settings-en-subtitles.png" alt="Subtitles page"></td>
    <td width="50%"><img src="docs/assets/settings-en-appearance.png" alt="Appearance page"></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/assets/settings-en-shortcuts.png" alt="Shortcuts page"></td>
    <td width="50%"><img src="docs/assets/settings-en-conflict.png" alt="Key conflict page"></td>
  </tr>
</table>

| Key | Action |
| --- | --- |
| `\` | Open or close [settings](docs/settings.md); inside, `End` turns pages, `PgUp` / `PgDn` pick a row, `-` / `=` adjust |
| Gamepad (panel open) | `DPAD_UP/DOWN` pick a row, `DPAD_LEFT/RIGHT` adjust, `LB/RB` turn pages, `A` confirm, `B` close |
| `End` | Toggle layout preview |
| `;` | Cycle installed subtitle languages |
| `Page Up` | Show or hide all subtitles |
| `Page Down` | Switch car radio, pedestrians and police between translation and bilingual |
| `Pause` | Write diagnostics to `LeonidaSub.probe.log` |
| `Insert` | ViceHook hot-reload of all plugins |

When the host supports `pauseRowAdd` (`ViceHook 0.28.1+`), a `LeonidaSub` entry is added to the pause menu so gamepad and Steam Deck players can open settings without a keyboard. Settings save automatically. You can also edit [LeonidaSub.toml](LeonidaSub.example.toml); most changes apply in about a second.

## Issues and PRs welcome

This mod grew out of playing and fixing as I went. Plenty of problems only show up on your machine with your compatibility layer, so your help matters a lot.

**Hit something? [Open an issue](https://github.com/Rakanrkk/LeonidaSub/issues/new/choose).** Missing lines, timing drift, a window acting up on a new layer or game version, crashes, all of it. Export a sanitized `LeonidaSub.diag.txt` from the **Advanced** settings page (or run `leonidasub-pack diag`) and attach it with your compatibility layer version.

**Got an idea? Send a PR.** Matching rules, HUD tweaks, community language packs, or new UI translations are welcome; see [CONTRIBUTING.md](CONTRIBUTING.md).

Typos and wording in the translations belong in the [community translation repo](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations/issues).

## Origins and credits

LeonidaSub builds on existing community work. The four parts have separate sources and licenses:

| Part | Author | License |
| --- | --- | --- |
| Early radio and podcast subtitle data, [GTAVI-Radio-ZH](https://github.com/liusihang/GTAVI-Radio-ZH) | Richard Lew (`@liusihang`) | See upstream |
| Four-channel subtitle database releases, [GameSub / LocalizationPlus](https://github.com/liusihang/Veyra-LocalizationPlus) | LocalizationPlus team, built on [Veyra](https://github.com/Likely7/Veyra-NRVideo) by Likely7 and the community | GPL-3.0; data is not shipped here and is fetched at install time |
| Standalone four-channel overlay, [GameSub Overlay (GSO)](https://github.com/jimokulou2-ops/gamesub-overlay) | `@jimokulou2-ops` | See upstream |
| Native Rust / ViceHook / DirectComposition / PengVIn implementation | LeonidaSub | [MIT](LICENSE) |

LeonidaSub started from GSO's database preparation, bilingual display and police panel, and keeps GSO's layout design. Upstream versions, changes and licenses are in [NOTICE.md](NOTICE.md#english).

Thanks also to Ethan Aldrich for [ViceHook](https://github.com/0x000NULL/vicehook), the ScriptHook VI contributors behind [GTA VI NativeDB](https://github.com/modpapi/scripthook-vi/blob/505c54aa90cecba32b4bcf3b325e5c89a20ca0d6/nativedb/README.md), `@zeke-chin` for lyric layout, and the community translators and proofreaders.

Recent releases owe a lot to: `@life2015`, who fixed radio matching for equal-length broadcasts; `@rimu2222`, who fixed pedestrian captions not refreshing while the main HUD was idle; and `@3035444613a-cmyk`, `@macjasontk` and `@hl1944059072-stack`, who reproduced issues across versions and collected logs. Thank you.

[Build and contribute](CONTRIBUTING.md) · [Design](docs/design.md) · [Roadmap](ROADMAP.md) · [Security](SECURITY.md)
