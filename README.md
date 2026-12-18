<p align="center">
  <img src="docs/assets/cover.svg" alt="LeonidaSub" width="100%">
</p>

<p align="center">
  <b>English</b> · <a href="README.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <a href="https://github.com/Rakanrkk/LeonidaSub/releases"><b>Windows x64 downloads</b></a> &nbsp;·&nbsp;
  <a href="#installation">Installation</a>
</p>

<p align="center">
  <a href="https://github.com/Rakanrkk/LeonidaSub/releases"><img alt="Release" src="https://img.shields.io/github/v/release/Rakanrkk/LeonidaSub?color=ce5578&amp;label=LeonidaSub"></a>
  <a href="https://github.com/Rakanrkk/LeonidaSub/actions/workflows/ci.yml"><img alt="Windows CI" src="https://github.com/Rakanrkk/LeonidaSub/actions/workflows/ci.yml/badge.svg?branch=main"></a>
  <a href="LICENSE"><img alt="MIT" src="https://img.shields.io/badge/license-MIT-5466a4"></a>
</p>

**LeonidaSub** adds subtitles for the parts of Grand Theft Auto VI you hear while exploring. Follow a radio interview, read a passing remark above the speaker or catch a police call without losing the main dialogue. The plugin reads playback state and looks up timed text locally. It works offline after installation.

LeonidaSub builds on [GameSub / LocalizationPlus](https://github.com/liusihang/Veyra-LocalizationPlus) and [GameSub Overlay (GSO)](https://github.com/jimokulou2-ops/gamesub-overlay). We started with the four subtitle libraries and layouts used by GSO, then adapted them for an in-game plugin. [Project origins and credits](#project-origins-and-credits)

![Dispatch board, car radio above a clear dialogue band and police radio below it](docs/assets/dispatch.png)

*Two crops from the in-game preview renderer. The space between the two broadcasts belongs to the game's own dialogue.*

| Channel | Where it appears |
| --- | --- |
| Car radio | News, ads and presenters above the game's dialogue. |
| Police radio | Centered below dialogue, with the same type, outline and speaker treatment as the car radio. |
| Pedestrians | Short lines follow the person speaking, with distance fading and overlap handling. |
| Music | Lyrics scroll on the right. The current line can show both languages. |

**Dispatch board.** Sightings, locations, vehicle descriptions, clothing and unit reports stay on screen during a pursuit, even when the radio goes quiet. A clock marks older reports. Corrections and withdrawals update the relevant details. The board clears when the pursuit ends. A change in wanted level alone leaves it hidden, and the game draws the stars.

## Installation

Tested in single-player on Windows x64 with GTA VI build `1.0.2.1` (PE timestamp `1794606036`), Larp and ViceHook `0.3.4`. Other builds and compatibility layers need separate testing.

### Windows installer (recommended from v0.1.5)

1. Close the game. Download and run **`LeonidaSub-Setup-windows-x64.exe`** from [Releases](https://github.com/Rakanrkk/LeonidaSub/releases). For older releases, use the ZIP below.
2. Setup looks for the game and ViceHook. Check the plugin directory and click **一键安装** (Install). If you have multiple copies, choose the one you launch the game with.
3. Start single-player gameplay. Press **End** to preview the layout and again to return to live subtitles.

Setup reuses a working four-channel library. To point it to GSO’s `db/GameSub`, click **选择已有字幕库** (Choose existing library). If no complete library is available, setup automatically downloads and verifies all four channels from [LocalizationPlus 2026.12.7](https://github.com/liusihang/Veyra-LocalizationPlus/releases/tag/localizationplus-db-2026.12.7). Allow about 165 MiB of network traffic and 3 GiB of free space.

**ViceHook not found?** Select the game or plugin folder containing `ViceHook.dll`. If ViceHook is missing, [install it for your compatibility layer](https://github.com/0x000NULL/vicehook#install), then run setup again.

Music and radio include Simplified and Traditional Chinese. Pedestrians and police use Simplified Chinese when Traditional Chinese is selected. Source text is available where the database provides it. [Credits and data terms](NOTICE.md#english)

<details>
<summary><b>Manual ZIP installation</b></summary>

1. Set up [ViceHook](https://github.com/0x000NULL/vicehook#install) for your compatibility layer. Find the active plugin directory containing `ViceHook.dll`. Install LeonidaSub in that directory only.
2. Download [LeonidaSub-windows-x64.zip](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-windows-x64.zip). Extract to a temporary folder. For a first install, copy these files into the plugin directory.
   ```text
   LeonidaSub.asi
   LeonidaSub.toml
   LeonidaSub.example.toml
   leonidasub-pack.exe
   install-subtitles.bat
   update-leonidasub.bat
   ```
3. Run `install-subtitles.bat` in that directory. Choose **1** for all channels (about 165 MiB to download, reserve 3 GiB) or **2** to skip police (about 30 MiB, reserve 200 MiB). The installer creates `LeonidaSub/db/`. To reuse a compatible GameSub library, set `general.db_dir` to its absolute path instead. For GSO, choose the prepared `db/GameSub` folder.
4. Start the game and return to gameplay. Press **End** to check the layout. Press it again to leave the sample and listen for a broadcast.

</details>

<details>
<summary><b>Optional fix for missing radio programs</b></summary>

If you hear news, ads or presenters but see no captions, run this once in PowerShell from the plugin directory after installing the databases. Replace the example paths with your local `audio.rpf` and the database root containing `radio`.

```powershell
.\leonidasub-pack.exe index-radio "D:\Games\Example\audio.rpf" ".\LeonidaSub\db"
```

Restart the game. The command reads metadata offline for the supported 1.0.2.1 layout and writes only `radio/recordings.v1.json` in the database folder. It leaves an existing index alone if the layout is unsupported. Rerun after an audio revision change. Move the JSON file out of that folder to return to the usual lookup. [How matching works](docs/m0-analysis.en.md#playback-position-and-track-lookup)

</details>

## Controls

| Key | Effect |
| --- | --- |
| **Page Up** | Show or hide the overlay. |
| **Page Down** | Switch radio, pedestrian and police text between translation and bilingual. Leaves lyrics, source-only and disabled channels alone. |
| **End** | Toggle the layout preview with original sample text. |
| **Pause** | Write diagnostics to `LeonidaSub.probe.log` during gameplay. |
| **Insert** | Reload **all** ViceHook plugins with the default ViceHook binding. |

Hotkey changes last for the session. Edit [LeonidaSub.toml](LeonidaSub.example.toml) to keep preferences. Most changes apply within about a second. Reload the plugin after changing fonts or replacing database files in place.

<details>
<summary><b>Languages, placement and independent switches</b></summary>

Each of `music`, `radio`, `npc` and `police` has a `display` option. Choose `target_only`, `source_only`, `bilingual` or `off`. Missing text falls back to the other available line.

From v0.1.6, calls that start at zero stars are hidden by default. If you hear dispatch outside a pursuit, set `show_ambient_captions = true` under `[police]`. The game can advance a call's timer even when you cannot hear it.

The board keeps the latest reports until the pursuit ends. For the previous timeout behavior, set `keep_intel_until_clear = false` in `[police]`.

To keep police speech alone, edit the existing section.

```toml
[police]
display = "bilingual"
show_caption = true
show_status_card = false
show_major_event_banner = false
```

Set the board's `anchor` to `top_left`, `top_right`, `bottom_left`, `bottom_right`, `above_minimap` or `below_wanted`. Right-side positions move left while lyrics occupy that space. Placement uses reserved screen areas. Custom HUDs and safe-zone settings can change the fit.

`general.language` defaults to `zh-Hans`. Use `zh-Hant` for Traditional Chinese. Match `npc.native_subtitle_size` to your game setting manually. Set `music.show_header_card = true` for track and artist names. If another mod uses the same keys, close its menu or adjust `[hotkeys]`.

</details>

## Updating and removal

Close the game and run the latest installer. It keeps your settings and existing libraries. If it needs to change the library path, it first backs up `LeonidaSub.toml` under `LeonidaSub/backup-*/`.

**ZIP updates.** From v0.1.2 onward, `update-leonidasub.bat` downloads and verifies the release ZIP against `SHA256SUMS.txt`. It updates the plugin only. For v0.1.0 and v0.1.1, avoid the old updater as it can overwrite unrelated files. Use the EXE or manually replace the files listed above, keeping `LeonidaSub.toml` and `LeonidaSub/db/`.

To uninstall, close the game and remove the six LeonidaSub files and its log. Keep your TOML and database for a future install, or remove them if no other plugin uses them.

## Troubleshooting

| Symptom | First check |
| --- | --- |
| **End** shows nothing | Return to gameplay, press **Page Up** once and try **End**. Look for `InlineDComp OK` in the log beside the ASI. Check that ViceHook loaded only one copy. |
| Preview works, live captions do not | Exit preview. Find `DB Ready` and the affected channel counts in the log. Verify `db_dir` points to the folder **containing** the channel directories. |
| Police captions appear without a board | A star change or a general call does not open the board. Check [dispatch matching and visibility](docs/police.en.md). |
| Download stopped | Run the EXE again to retry. The ZIP’s `install-subtitles.bat` can reuse completed files and keeps the police library when you choose option 2. |

[Report a problem](https://github.com/Rakanrkk/LeonidaSub/issues/new/choose) · [Contribute and build](CONTRIBUTING.md) · [Architecture](docs/design.md) · [Roadmap](ROADMAP.md) · [Security](SECURITY.md)

## Project origins and credits

- **Subtitles and interface.** Thank you to Richard Lew (`@liusihang`) for the early [GTAVI-Radio-ZH](https://github.com/liusihang/GTAVI-Radio-ZH) radio and podcast subtitles and for [LocalizationPlus](https://github.com/liusihang/Veyra-LocalizationPlus), built on [Veyra](https://github.com/Likely7/Veyra-NRVideo) by Likely7 and contributors. The LocalizationPlus team created the four libraries, timed lyrics and dispatch data. `@zeke-chin` contributed to the lyrics layout.
- **Standalone overlay.** Thank you to `@jimokulou2-ops` for [GameSub Overlay](https://github.com/jimokulou2-ops/gamesub-overlay). GSO brought the four channels together in a standalone Windows overlay. Its database setup, bilingual display and police panel gave us a working starting point.
- **Translation.** The LocalizationPlus team maintains Simplified Chinese and selected Traditional Chinese subtitles. Thanks to the [translation community](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations) for translations, terminology and review. [Suggest a wording correction](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations/issues).
- **In-game playback.** Ethan Aldrich’s [ViceHook](https://github.com/0x000NULL/vicehook) loads the plugin. Thanks to the [GTA VI NativeDB contributors at ScriptHook VI](https://github.com/modpapi/scripthook-vi/blob/505c54aa90cecba32b4bcf3b325e5c89a20ca0d6/nativedb/README.md) for the function names and IDs.

[Upstream versions, adaptations and licenses](NOTICE.md#english) · [MIT license for LeonidaSub’s own code](LICENSE)
