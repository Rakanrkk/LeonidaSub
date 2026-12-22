<p align="center">
  <img src="docs/assets/cover.svg" alt="LeonidaSub" width="100%">
</p>

<p align="center">
  <a href="README.md">简体中文</a> · <b>English</b>
</p>

<p align="center">
  <a href="https://github.com/Rakanrkk/LeonidaSub/releases"><img alt="Latest release" src="https://img.shields.io/github/v/release/Rakanrkk/LeonidaSub?color=ce5578&amp;label=LeonidaSub"></a>
  <a href="https://github.com/Rakanrkk/LeonidaSub/actions/workflows/ci.yml"><img alt="Build status" src="https://github.com/Rakanrkk/LeonidaSub/actions/workflows/ci.yml/badge.svg?branch=main"></a>
  <a href="LICENSE"><img alt="MIT" src="https://img.shields.io/badge/license-MIT-5466a4"></a>
  <img alt="GTA VI 1.0.2.1" src="https://img.shields.io/badge/GTA%20VI-1.0.2.1-3c3c3c">
</p>

<p align="center">
  <a href="https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-Setup-windows-x64.exe"><b>Download the Windows installer</b></a> ·
  <a href="#install">Install</a> · <a href="#default-keys">Keys</a> · <a href="#issues-and-prs-welcome">Contribute</a> · <a href="#origins-and-credits">Credits</a>
</p>

**LeonidaSub** is an in-game subtitle `.asi` mod for GTA VI on PC (`1.0.2.1`). It shows four channels at once: car radio talk, bilingual lyrics scrolling on the right, captions that follow pedestrians above their heads, and police radio with a tactical intel card in the top-left corner. It reads the game's audio state directly and draws on a local layered DirectComposition overlay. No external window steals focus, and there is no speech recognition, so there is no recognition lag.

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
| Pedestrians | Follows the speaker, fades with distance, staggers when several people talk |
| Car radio | Hosts, news and ads centered above native dialogue |
| Police radio | Centered below native dialogue; sightings, vehicles, clothing and backup collect on the intel card, cleared when the wanted level drops |
| Lyrics | Scroll on the right; the current line can show original and translation together |

## Compatibility

- Game: GTA VI PC single player `1.0.2.1` (PE timestamp `1794606036`), Windows x64
- Compatibility layers: `VODKA` (`0.8` / `0.9+`), `VISE` (`0.9+`), `Larp`, `Darner`, `VIctory`
- Plugin loader: [ViceHook](https://github.com/0x000NULL/vicehook), `0.28+` recommended; press `Insert` in game to hot-reload

## Install

### Recommended: graphical installer

1. Quit the game, then download and run [**LeonidaSub-Setup-windows-x64.exe**](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-Setup-windows-x64.exe) ([release notes and checksums](https://github.com/Rakanrkk/LeonidaSub/releases/latest)).
2. The installer finds the game and the folder holding `ViceHook.dll`. Click **Install**. It reuses an existing four-channel library, or fetches and verifies one from [LocalizationPlus](https://github.com/liusihang/Veyra-LocalizationPlus/releases): about 165 MiB to download, 3 GiB of free space.
3. In game, press `End` to preview the layout and again to go back live. Press `\` for the frosted-glass settings panel.

To update, run the latest installer and pick the same folder; settings and libraries stay. The installer also offers offline repair and uninstall. On a slow connection, put the subtitle ZIPs next to the installer with their original names and it only fetches what is missing ([details](docs/installer.md#slow-or-interrupted-connections)).

<details>
<summary><b>Manual install: ZIP + command line</b></summary>

1. Download [LeonidaSub-windows-x64.zip](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-windows-x64.zip) and copy these files next to `ViceHook.dll`:
   ```text
   LeonidaSub.asi
   LeonidaSub.toml
   LeonidaSub.example.toml
   leonidasub-pack.exe
   install-subtitles.bat
   update-leonidasub.bat
   ```
2. Run `install-subtitles.bat`: **1** installs all four channels, **2** skips police radio (about 30 MiB). Libraries go to `LeonidaSub/db/`; point `general.db_dir` at an existing compatible library instead if you have one.
3. Update later with `update-leonidasub.bat` or the `leonidasub-pack.exe` command line.

If you hear radio shows without captions, build the recording index and restart the game ([how matching works](docs/m0-analysis.md)):

```powershell
.\leonidasub-pack.exe index-radio "D:\Games\Example\audio.rpf" ".\LeonidaSub\db"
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
| `End` | Toggle layout preview |
| `;` | Cycle installed subtitle languages |
| `Page Up` | Show or hide all subtitles |
| `Page Down` | Switch car radio, pedestrians and police between translation and bilingual |
| `Pause` | Write diagnostics to `LeonidaSub.probe.log` |
| `Insert` | ViceHook hot-reload of all plugins |

Settings save automatically. You can also edit [LeonidaSub.toml](LeonidaSub.example.toml); most changes apply in about a second.

## Issues and PRs welcome

This mod grew out of playing and fixing as I went. Plenty of problems only show up on your machine with your compatibility layer, so your help matters a lot.

**Hit something? [Open an issue](https://github.com/Rakanrkk/LeonidaSub/issues/new/choose).** Missing lines, timing drift, a window acting up on a new layer or game version, crashes, all of it. Attaching `mods/LeonidaSub.probe.log` (press `Pause` in game to write one) and your compatibility layer version makes it much faster to track down.

**Got an idea? Send a PR.** Better matching rules, HUD visual tweaks, another UI language, or any small fix. Both the Windows MSVC build and `x86_64-pc-windows-gnu` cross-compiling work, so setup is quick; see [CONTRIBUTING.md](CONTRIBUTING.md).

Typos and wording in the translations belong in the [community translation repo](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations/issues).

## Origins and credits

LeonidaSub builds on existing community work. The four parts have separate sources and licenses:

| Part | Author | License |
| --- | --- | --- |
| Early radio and podcast subtitle data, [GTAVI-Radio-ZH](https://github.com/liusihang/GTAVI-Radio-ZH) | Richard Lew (`@liusihang`) | See upstream |
| Four-channel subtitle database releases, [GameSub / LocalizationPlus](https://github.com/liusihang/Veyra-LocalizationPlus) | LocalizationPlus team, built on [Veyra](https://github.com/Likely7/Veyra-NRVideo) by Likely7 and the community | GPL-3.0; data is not shipped here and is fetched at install time |
| Standalone four-channel overlay, [GameSub Overlay (GSO)](https://github.com/jimokulou2-ops/gamesub-overlay) | `@jimokulou2-ops` | See upstream |
| Native Rust / ViceHook / DirectComposition implementation | LeonidaSub | [MIT](LICENSE) |

LeonidaSub started from GSO's database preparation, bilingual display and police panel, and keeps GSO's layout design. Upstream versions, changes and licenses are in [NOTICE.md](NOTICE.md#english).

Thanks also to Ethan Aldrich for [ViceHook](https://github.com/0x000NULL/vicehook), the ScriptHook VI contributors behind [GTA VI NativeDB](https://github.com/modpapi/scripthook-vi/blob/505c54aa90cecba32b4bcf3b325e5c89a20ca0d6/nativedb/README.md), `@zeke-chin` for lyric layout, and the community translators and proofreaders.

Recent releases owe a lot to: `@life2015`, who fixed radio matching for equal-length broadcasts; `@rimu2222`, who fixed pedestrian captions not refreshing while the main HUD was idle; and `@3035444613a-cmyk`, `@macjasontk` and `@hl1944059072-stack`, who reproduced issues across versions and collected logs. Thank you.

[Build and contribute](CONTRIBUTING.md) · [Design](docs/design.md) · [Roadmap](ROADMAP.md) · [Security](SECURITY.md)
