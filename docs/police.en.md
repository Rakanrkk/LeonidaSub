# Police radio and the dispatch board

English · [简体中文](police.md)

[Installation](../README.md#installation) · [Playback and rendering](design.md) · [Sources for the subtitles and dispatch board](../NOTICE.md#english)

Police speech and dispatch reports have separate timers. The board appears during a pursuit when a call adds useful information. It clears when the information expires or the pursuit ends. A change in wanted level alone leaves the board hidden. A new call can still have a caption at zero stars. Check `[M3_HIT]` for a matched recording and `[M3_DRAW]` for the layers the renderer displayed.

## In-game checks

During gameplay, press **End** to preview the layout. Press it again to return to live captions. **Page Up** toggles the overlay. **Page Down** switches between translation and bilingual text. **Pause** requests a diagnostic snapshot. **Insert** reloads all plugins with the default ViceHook binding.

| Symptom | What to check in `LeonidaSub.probe.log` beside the plugin |
| --- | --- |
| Nothing happens after replacing the plugin | Find the latest `ViceHook: hook=` startup line. A full match on build 1.0.2.1 shows `anchors=19/19` and the plugin version. |
| Preview or captions missing | Look for `Overlay: InlineDComp OK` and `[OVERLAY_ERR]`. Keep the game in the foreground and check that `render.opacity` exceeds 0.01. |
| Police speech has no captions | Check `DB Ready` for `police=true`, `[M3]` for active speech and `[M3_HIT]` for a match. Check `police.display` and `show_caption`. |
| A call plays without a board | `W` is the game’s wanted level. A phase change or a routine call can produce `card=false`. If a report adds information during an active pursuit, check `show_status_card`. |
| The log and screen seem to disagree | `[M3_DRAW]` records changes to the set of visible layers and manual snapshots. The preview sets `preview=true`. Leave the preview before checking live calls. |

## What appears and when

- Both radio channels follow the current speech. Car radio appears above the game’s dialogue and police radio below it. Bilingual captions put the translation above the source text.
- Dispatch annotations supply sightings, loss of visual contact, last known locations, vehicles and descriptions of people. Unconfirmed reports retain their source or uncertainty. Unit destinations and suspect locations are tracked separately.
- The game draws wanted stars. A dispatch phase alone leaves the board hidden. Times show the age of each report. By default, an individual fact lasts 45 seconds, the board closes after 30 seconds without news, deployment reports last 20 seconds and event banners last 6.5 seconds.
- When the wanted level clears, the plugin discards the current pursuit and suppresses speech left over from it. New calls can still display captions.
- `show_caption`, `show_status_card` and `show_major_event_banner` control captions, the board and event banners separately. Set `display = "off"` to disable the entire police channel.

## Matching a recording

| Object | Fields and checks |
| --- | --- |
| Scanner | The report pointer array is at `+0x5390`. Count and capacity are at `+0x5398/0x539A`. When the report has `+0x54 == 5`, read its sentence at `+0x70`. |
| Sentence | The phrase pointer array is at `+0x78`, with count and capacity at `+0x80/0x82`. Validate the current index at `+0x88`. |
| Phrase | Require speech phrase vtable RVA `0x631D310` and state `+0x54 == 5`. Only this type uses `+0x260` for active speech. |
| Active speech | Require `+0x214 == 5` and read the player at `+0x1C8`. Exclude preloaded and finished instances. |
| Player | Read the audio ID at `+0xA38`. Validate the sound handle against the bucket count, capacity, slot, generation, speech type and playback state. |
| Speech sound | The vtable RVA is `0x65F93A0`. Elapsed and total milliseconds are at `+0x114/0x118`. The request index is at `+0x128`. |

The scanner also exposes two groups of speech entities at `+0x248` and `+0x55C0`. If neither the queue nor the entities yield speech, the plugin checks the active speech pool when there is a wanted level or a report. A fallback match needs a police speaker or structured annotation. The speech instance, player, generation and ID identify duplicates.

In one live sample, the current index was 1 of 2 phrases. The player and request both returned `A978FF02` at sound slot 582, request 15 and 882/2940 ms. The low 29 bits `0978ff02` mapped to `audio_68c21000_0978ff02` with `wantedPhase=reported`. When IDs collide, the plugin uses duration and skips any remaining ambiguity. Regression fixtures cover ID `193af0ca` shared across libraries and suffix variants of `0d94db51` within one library.

## Local regression tests

Run the synthetic tests on Windows x64 with Rust, Python 3.12 and the Windows SDK. The second command loads the actual DLL on an isolated desktop using a temporary database created by the script.

```text
cargo build --release --locked -p leonida-asi
python scripts/smoke_asi.py target/release/LeonidaSub.dll
cargo test --workspace --locked --release
```

For additional Rust tests, set `LEONIDASUB_TEST_GAME_EXE` to a local 1.0.2.1 executable and `LEONIDASUB_TEST_DB_DIR` to a four-channel GameSub directory. Pass that directory as the second positional argument to `smoke_asi.py` to check the real database. The fixture simulates 6 audio addresses and covers captions without a board, vehicle reports, clearing a pursuit, preview, pause, reload and unload.

Run `python scripts/probe_rvas.py --exe <game-exe> verify-all` for static checks with Capstone. After starting the game, run `python scripts/smoke_asi.py --verify-log <probe.log>` to check the plugin version and 19 resolved addresses. Verify actual voice matches and on-screen placement separately.

[Playback observations and fields](m0-analysis.en.md) · [Backup, installation and rollback](releasing.md)
