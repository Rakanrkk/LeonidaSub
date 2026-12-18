# In-game settings

English · [简体中文](settings.zh-CN.md)

The panel is part of the [unreleased main branch](../CONTRIBUTING.md#build-on-windows-x64). In [v0.1.6](https://github.com/Rakanrkk/LeonidaSub/releases/tag/v0.1.6), edit `LeonidaSub.toml` beside the ASI to save preferences. Visibility and bilingual shortcuts in that release last for the session.

## Quick tips

Press `\` to open or close settings, even with subtitles hidden. **End** changes pages. **PgUp** and **PgDn** select a row. Use **−** or **=** to change it. The plugin saves the change immediately.

![Subtitles page with Traditional Chinese selected and Simplified Chinese for pedestrians and police](assets/settings-en-subtitles.png)

- **Interface language** defaults to Simplified Chinese on Chinese-language Windows and English elsewhere. Choose English or 简体中文 to override it. Missing labels use English.
- **Subtitle language** cycles through installed translations. The middle column shows the library each channel uses. In the screenshot, lyrics and car radio use Traditional Chinese. Pedestrians and police fall back to Simplified Chinese.
- Select a channel to show the original, translation, both or neither. Turning **Police dispatch** off also hides the board and event banner.
- [Appearance](assets/settings-en-appearance.png) controls subtitle size, scale, text outline, opacity, speaker distance, speaker count and lyric lines.

## Shortcuts

With the panel closed, **PgUp** toggles visibility and the **semicolon** key changes subtitle language. **PgDn** switches translated and bilingual captions for car radio, pedestrians and police. It leaves lyrics, disabled channels and original-only text alone. **End** toggles the preview. **Pause** writes diagnostics.

On [Shortcuts](assets/settings-en-shortcuts.png), select an action and press **=**. Hold Ctrl, Shift or Alt first if needed, then press the key. Press **−** to cancel or **=** again to clear the binding. Keep a key assigned to **Open settings**. If [Shortcut unavailable](assets/settings-en-conflict.png) appears, choose another key. The panel checks duplicate and reserved keys. Other mods may have custom bindings.

Select **Restore defaults** and press **=** to reset panel options and shortcuts. This keeps advanced settings such as the database folder and custom fonts.

## Editing the file

See the [configuration example](../LeonidaSub.example.toml). Under `[general]`, `ui_language` accepts `auto`, `en` or `zh-Hans`. The separate `language` setting defaults to `zh-Hans`. If a previous binding already uses `\`, set `panel_vk` to a free Windows key code under `[hotkeys]`.

The plugin checks the file about once a second. It keeps comments and unrelated settings when saving. If the file is invalid or changes during a save, check `LeonidaSub.probe.log` and correct the file before trying again. Reload the plugin after changing font families or files. To reopen a replaced subtitle database, assign **Reload files** or reload the plugin.
