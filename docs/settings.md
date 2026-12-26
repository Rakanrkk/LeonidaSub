# In-game settings

English · [简体中文](settings.zh-CN.md)

Open the six-tab settings panel with `\` or **LB + RB + D-Pad Down**. On native Linux, you can also use **Settings → PengVIn → Mods → LeonidaSub**. [Upgrading](../README.md#install) keeps your `LeonidaSub.toml` settings.

## Subtitles

Press `\` to open or close settings, even with subtitles hidden. **End** changes pages. **PgUp** and **PgDn** select a row. Use **−** or **=** to change it. The plugin saves the change immediately.

![](assets/settings-en-subtitles.png)

- **Interface language** follows your system locale by default and supports 15 languages: `en`, `zh-Hans`, `zh-Hant`, `ja`, `ko`, `ru`, `fr`, `de`, `it`, `pl`, `pt-BR`, `es`, `es-419`, `th`, and `tr`. Missing labels use English.
- **Subtitle language** cycles through installed translations. The middle column shows the library each channel uses. Non-Chinese locales fall back to clean English source lines when a channel translation is missing.
- Select a channel to show the original, translation, both or neither. Turning **Police dispatch** off also hides the board and event banner.

## Appearance

On [Appearance](assets/settings-en-appearance.png), choose the subtitle size for car radio and police dispatch. Pedestrian captions can use the same size and have their own scale control. You can also adjust the overall scale, outline, opacity and number of lyric lines, and show the song title and artist.

## Police

On [Police](assets/settings-en-police.png), switch dispatch captions, the tactical board and the event banner on or off independently. **Caption trigger** controls which calls get captions.

| Mode | When captions appear |
| --- | --- |
| Auto `auto` | All recognized calls while wanted. At zero stars, foreground radio audio must come from the vehicle you occupy. Getting in a vehicle alone is insufficient. A nearby spatial receiver on another person or vehicle can trigger captions independently. |
| When wanted `wanted_only` | Only while you have wanted stars. |
| Always `always` | All recognized calls, including background calls you may not hear. |

Choose the board position, banner duration and intel lifetime. **Keep until pursuit ends** retains reports until they change, are withdrawn or the pursuit ends. Turn it off to let reports expire on a timer. See [Police dispatch](police.en.md).

## Advanced

On [Advanced](assets/settings-en-advanced.png) (11 rows), switch immediately between Auto (`auto`), DirectComposition (`dcomp`), Single swap chain (`single_swapchain`), Layered window (`layered`), and ViceHook texture overlay (`vicehook`). You can also toggle **Hide when unfocused**, adjust pedestrian line-of-sight checks, **Speaker distance**, **Start fading at**, and **On-screen speakers**, toggle **Require Alt**, enable **Diagnostic logging**, trigger **Export diagnostics** to save a sanitized `LeonidaSub.diag.txt` report, configure **Auto update** (`Auto` / `Notify` / `Off`), and trigger **Check updates** to check and apply updates live in the background. Reducing the maximum distance brings the fade start within that range.

**Diagnostic logging** adds details about dispatch, nearby speech, car radio and performance to `LeonidaSub.probe.log`. To check reception, press **Pause** and look for `reason` in [`[M3_RX]`](police.en.md#reading-m3_rx).

With **Require Alt** enabled, hold Alt to use shortcuts, including the settings key. Navigation and adjustment keys inside the panel stay the same. If shortcuts conflict, rebind them on the Shortcuts page first.

## Shortcuts

With the panel closed, **PgUp** toggles visibility and the **semicolon** key changes subtitle language. **PgDn** switches translated and bilingual captions for car radio, pedestrians and police. It leaves lyrics, disabled channels and original-only text alone. **End** toggles the preview. **Pause** writes diagnostics.

On native Linux, rebind actions in PengVIn’s hotkey menu. For the ASI plugin, on [Shortcuts](assets/settings-en-shortcuts.png), select an action and press **=**. Hold Ctrl, Shift or Alt first if needed, then press the key. Press **−** to cancel or **=** again to clear the binding. Keep a key assigned to **Open settings**. If [Shortcut unavailable](assets/settings-en-conflict.png) appears, choose another key. The panel checks duplicate and reserved keys. Other mods may have custom bindings.

Select **Restore defaults** and press **=** to reset all panel options and shortcuts. Settings available only in the file are preserved.

## Layout

![Layout settings](assets/settings-en-layout.png)

Close settings and press **End**, or choose **Layout → Layout preview**. Drag the radio, lyrics or police dispatch frame with the left mouse button. Release to save its position. Right-click a frame to return it to its default position. Exit with **End**, **Esc** or the controller’s **B** button. Switching away from the game cancels an unfinished drag.

- **Layout** controls radio and lyrics placement, width, lyrics text size and background opacity. **Police** controls dispatch position and width. By default, dispatch follows the radio width.
- Position changes use a percentage of the screen dimensions. Negative values move left or up. If the pointer is unavailable, use **PgUp / PgDn** and **− / =**, or the D-pad. Use **LB / RB** to switch tabs.
- Use a channel’s reset to restore its position and appearance. **Reset all layouts** restores all three channels without changing language, key bindings or subtitle data.

## Editing the file

Use `LeonidaSub.toml` beside the ASI to set the database directory, font files and families, HDR paper white and overlay frame rate, and to fine-tune spacing, position and timing.

Under `[police]`, `caption_trigger` takes precedence over the old `show_ambient_captions` setting. With only the old setting present, `true` maps to `always` and `false` to `wanted_only`. With neither setting present, the default is `auto`.

See the [configuration example](../LeonidaSub.example.toml). Under `[general]`, `ui_language` accepts `auto` or any of the 15 supported BCP-47 tags (`en`, `zh-Hans`, `zh-Hant`, `ja`, `ko`, `ru`, `fr`, `de`, `it`, `pl`, `pt-BR`, `es`, `es-419`, `th`, `tr`). The separate `language` setting defaults to `zh-Hans`. On gamepad, **`LB + RB + D-Pad Down`** (PS `L1 + R1 + ↓`) toggles the panel by default; configure presets or disable it under **Shortcuts → Gamepad open**, or set `[hotkeys] panel_pad_mask` in `LeonidaSub.toml` (`0` disables). While the panel is open, gamepad `DPAD_UP/DOWN` picks a row, `DPAD_LEFT/RIGHT` adjusts it, `LB/RB` turns pages, `A` confirms, and `B` closes. If a previous binding already uses `\`, set `panel_vk` to a free Windows key code under `[hotkeys]`.

The ASI plugin checks the file about once a second. The native PengVIn plugin reads it at startup. Both preserve comments and unrelated settings when saving. If the file is invalid or changes during a save, check `LeonidaSub.probe.log` and correct the file before trying again. Reload the plugin after changing font families or files. To reopen a replaced subtitle database, assign **Reload files** or reload the plugin.
