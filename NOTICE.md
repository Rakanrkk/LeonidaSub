# Third-party notices

LeonidaSub's own code is licensed under the [MIT License](LICENSE).
Release archives include `THIRD-PARTY-LICENSES.txt` for the dependencies of
`LeonidaSub.asi` and `leonidasub-pack.exe`.

## ViceHook and GTA VI NativeDB

[ViceHook](https://github.com/0x000NULL/vicehook) provides the plugin API and is installed separately.
© 2026 Ethan Aldrich. [MIT License](https://github.com/0x000NULL/vicehook/blob/main/LICENSE).

The [ScriptHook VI contributors](https://github.com/modpapi/scripthook-vi/blob/505c54aa90cecba32b4bcf3b325e5c89a20ca0d6/nativedb/README.md)
license the [GTA VI NativeDB for build 1794606036](https://github.com/modpapi/scripthook-vi/blob/505c54aa90cecba32b4bcf3b325e5c89a20ca0d6/nativedb/db/1794606036/native_table_full.json)
under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
LeonidaSub converts selected names and IDs from [ViceHook's copy](https://github.com/0x000NULL/vicehook/blob/main/data/natives-1794606036.json)
into Rust constants. The license covers the contributors' rights in the database.
Rockstar Games and Take-Two Interactive retain their rights in the game and its trademarks.

NativeDB rates the selected names as `corroborated` with the following exceptions.

| Rating | Names |
| --- | --- |
| `verified-medium` | `PLAYER_PED_ID`, `GET_ENTITY_COORDS`, `GET_PLAYER_WANTED_LEVEL` |
| `inferred-medium` | `GET_PLAYER_RADIO_STATION_GENRE`, `GET_AMBIENT_VOICE_NAME_HASH`, `ENABLE_MOVIE_SUBTITLES` |
| `guide` | `_GET_LAST_PLAYED_SPEECH_FOR_PED`, `_GET_CRIME_DISPATCH_TYPE_FOR_PLAYER` |

## Subtitle databases and HUD credits

[Veyra-LocalizationPlus](https://github.com/liusihang/Veyra-LocalizationPlus)
inspired the lyrics panel and police dispatch display.
[Richard Lew (`@liusihang`)](https://github.com/liusihang/Veyra-LocalizationPlus/blob/main/THIRD_PARTY_NOTICES.md)
authored LocalizationPlus, with contributions from `@zeke-chin` to the lyrics layout.
Veyra software © 2026 Likely7 and Veyra contributors.
[GPL-3.0-only](https://github.com/liusihang/Veyra-LocalizationPlus/blob/main/NOTICE.md).

Subtitle databases are installed separately. `leonidasub-pack` can extract data from the
[LocalizationPlus 2026.12.7 release](https://github.com/liusihang/Veyra-LocalizationPlus/releases/tag/localizationplus-db-2026.12.7)
or from a local GameSub installation.

[GTAVI-LocalizationPlus-Translations](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations/blob/main/LICENSE-TRANSLATIONS.md)
contributors license their original translations and glossary entries under
[CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/) to the extent they hold the rights.
The license excludes third-party material such as game dialogue, transcripts, lyrics and names.
