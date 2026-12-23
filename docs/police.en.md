# Police radio and the dispatch board

English · [简体中文](police.md)

[Installation](../README.md#installation) · [Playback and rendering](design.md) · [Sources for the subtitles and dispatch board](../NOTICE.md#english)

By default, recognized police calls get captions while you are wanted. At zero stars, captions follow an active in-car scanner or a spatial radio on a nearby officer or police vehicle. During a pursuit, the board opens when a call adds information and keeps the latest reports through radio silence. A change in wanted level alone leaves the board hidden.

Press `\` to open [settings](settings.md) and choose a caption trigger on the Police page. You can also edit `[police]` in `LeonidaSub.toml`.

| `caption_trigger` | When captions appear |
| --- | --- |
| `"auto"` | New calls and short replies qualify throughout a pursuit. At zero stars, entering range shows the current line and leaving range hides it. If the receiver data is unavailable, only wanted calls qualify. |
| `"wanted_only"` | Only while you have wanted stars. |
| `"always"` | All recognized calls, including silent background reports. |

The new key takes precedence. If only the old `show_ambient_captions` key is present, `true` selects `always` and `false` selects `wanted_only`. With neither key present, the default is `auto`.

Even in a safehouse, background playback can advance and the foreground mix can stay bound. At zero stars, Auto accepts foreground radio audio only when it can confirm the source is your vehicle. Occupancy alone or a pedestrian foreground sound is insufficient. Nearby spatial receivers qualify independently. While wanted stars flash, captions and the board still update without a nearby receiver.

Nearby officers speaking in person use the overhead captions under `[npc]`. Distance, screen position, the optional line-of-sight check and the speaker limit apply. A distant or obscured officer can still appear in the police channel over the radio. The two channels have separate controls. Speech already handled by the scanner stays off the overhead channel even if you hide police captions or filter zero-star calls.

## In-game checks

During gameplay, press **End** to preview the layout. Press it again to return to live captions. **Page Up** toggles the overlay. **Page Down** switches between translation and bilingual text. **Pause** requests a diagnostic snapshot. **Insert** reloads all plugins with the default ViceHook binding.

| Symptom | What to check in `LeonidaSub.probe.log` beside the plugin |
| --- | --- |
| Nothing happens after replacing the plugin | Find the latest `ViceHook: hook=` startup line. A full match on build 1.0.2.1 shows `anchors=25/25` and the plugin version. |
| Preview or captions missing | Look for `Overlay: host OK backend=` and `[OVERLAY_ERR]`. Keep the game in the foreground and check that `render.opacity` exceeds 0.01. |
| Police speech has no captions | Check `DB Ready` for `police=true`, `[M3]` for active speech and `[M3_HIT]` for a match. Check `police.display` and `show_caption`. |
| Checking calls at zero stars | Press **Pause** or enable `probe_mode`. In `[M3]`, `audible=fe` means in-car reception, `pos` means a nearby spatial receiver, `none` means no receiver qualifies, and `unavailable` indicates a missing signature or failed read. `[M3_AMBIENT]` records filtered calls. |
| A brief officer reply is missing | Enable `probe_mode`. Record the time, wanted level, `via`, `wave`, duration and words you heard. Check `[M3_START]`, `[M3_HIT]` or `[M3_MISS]` for radio calls and `[M2_NPC_EXACT]`, `[M2_NPC_OFFICER]` or `[M2_NPC_MISS]` for nearby speakers. |
| Captions appear at the wrong time | `[M3_WAIT]` means playback is pending. Check `clock`, `elapsed_ms` and `wait_s` in `[M3_START]`, then compare `[M3_HIT]` for the same `wave` with `[M3_DRAW]`. `sound_ms` is the recording length. |
| A call plays without a board | `W` is the game’s wanted level. A phase change or a routine call can produce `card=false`. If a report adds information during an active pursuit, check `show_status_card`. |
| The log and screen seem to disagree | `[M3_DRAW]` records changes to the set of visible layers and manual snapshots. The preview sets `preview=true`. Leave the preview before checking live calls. |

### Reading `[M3_RX]`

Press **Pause** on foot, inside a vehicle and away from police vehicles. Compare `[M3]` and `[M3_RX]` at each timestamp.

- Start with `reason`. `vehicle_fe` identifies foreground sound from your vehicle. `vehicle_pos` and `ped_pos` identify spatial receivers on a nearby vehicle and pedestrian, respectively.
- A missing player object (`vehicle=no_player`) or unresolved vehicle (`vehicle=unavailable`) rules out foreground reception only. If this blocks a call, the log shows `reason=no_player` or `reason=vehicle_unavailable`, respectively.
- `fe` and `pos` count mix bindings. Even with `fe=1`, `ped_fe_only`, `other_vehicle` or `stopping` can keep captions hidden. `raw_local_fe` counts decodable foreground handles on your character. `local_fe` counts those that pass the sound checks.
- `path` identifies one sample and can differ from `reason`. `listener_m` gives the distance to the nearest active listener, rounded to metres. Spatial receivers beyond `max_m` are excluded (`out_of_range`). `no_listener` means no valid listener was found. `db` gives the configured volume and `request` the request flags. The log cannot measure final output volume.

## What appears and when

- Both radio channels follow the current speech. Car radio appears above the game’s dialogue and police radio below it. Bilingual captions put the translation above the source text.
- Dispatch annotations supply sightings, loss of visual contact, last known locations, vehicles and descriptions of people. Unconfirmed reports retain their source or uncertainty. Unit destinations and suspect locations are tracked separately.
- The game draws wanted stars. A dispatch phase alone leaves the board hidden. Report ages switch from seconds to minutes after one minute. Location and movement from separate calls can have separate rows and timestamps.
- `keep_intel_until_clear` defaults to `true` in `[police]`, including for older configurations. Locations, vehicles, people, risks and the latest report from each unit stay until a correction, a withdrawal or the end of the pursuit.
- By default, a clock replaces the colored indicator 30 seconds after a sighting. New clothing or vehicle details cannot light up an older sighting again. A unit report switches to a clock after 20 seconds. Event banners have their own 6.5-second timer (`major_event_duration_sec`).
- Set `keep_intel_until_clear = false` to remove individual facts after 45 seconds (`fact_expire_sec`), close the board after 30 seconds without new reports (`status_idle_timeout_sec`) and remove unit reports after 20 seconds (`deployment_duration_sec`). When reports are retained, the shorter of the first two timers controls the sighting highlight. The third controls unit highlights.
- The board clears as soon as you lose your wanted level. The zero-star trigger applies to the rest of the current call. Queued calls can start during a new pursuit. A silent call that started earlier and still has no receiver stays hidden.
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

The three direct sources are the current report phrase (`Phrase`), standalone speech registered at `+0x53A0` (`OneShot`) and the scanner's own entity at `+0x248` (`Scanner`). Each speech instance is counted once. All three can match recordings without speaker or event labels. When none is playing and a wanted level or report exists, `SpeechPool` checks only speech owned by `+0x248` and requires a police speaker label or structured annotation. See [offsets and call sites](m0-offsets.en.md).

Older logs used `via=Auxiliary` for a shared speech entity in an adjacent global object. Pedestrians, scripts and some radio calls use it. Neither that label nor `playing=1` or `W=0` identifies an officer reply. The report and registration paths can still pick up scanner calls on the shared entity.

For nearby speakers, the plugin checks the NPC library first. On a miss, it looks up the container, voice, wave and duration in the police library. An officer match requires suitable metadata, a valid cue and live playback progress. Conflicting voice or container information, an overlapping NPC stream or an ambiguous recording prevents a fallback. Overhead captions never update the dispatch board.

For standalone scanner speech and nearby officers, a known bank narrows the search. Only one candidate may fall within 150 ms of the sound's duration. Without a bank, a stream with multiple recordings also requires a match within 1 ms. The same 1 ms rule applies to single recordings during overhead fallback without a bank. Only a single scanner recording can match without a duration.

Both the phrase and the active speech can reach state 5 while audio is still queued. With sound pool support, the plugin waits for a valid positive playback position from the same sound generation. It selects the cue at that position, respects gaps, holds a stalled line and skips past missed lines on a seek. Each recording applies its report once. A game build missing the sound pool anchors uses a local timer, logged as `clock=local`.

In one live sample, the current index was 1 of 2 phrases. The player and request both returned `A978FF02` at sound slot 582, request 15 and 882/2940 ms. The low 29 bits `0978ff02` mapped to `audio_68c21000_0978ff02` with `wantedPhase=reported`. When IDs collide, the plugin uses duration and skips any remaining ambiguity. Regression fixtures cover ID `193af0ca` shared across libraries and suffix variants of `0d94db51` within one library.

## Local regression tests

Run the synthetic tests on Windows x64 with Rust, Python 3.12 and the Windows SDK. The second command loads the actual DLL on an isolated desktop using a temporary database created by the script.

```text
cargo build --release --locked -p leonida-asi
python scripts/smoke_asi.py target/release/LeonidaSub.dll
cargo test --workspace --locked --release
```

For additional Rust tests, set `LEONIDASUB_TEST_GAME_EXE` to a local 1.0.2.1 executable and `LEONIDASUB_TEST_DB_DIR` to a four-channel GameSub directory. Pass that directory as the second positional argument to `smoke_asi.py` to check the real database. The fixture simulates 12 audio addresses (`anchors=12/25`). Without a player object, simulated occupancy alone must leave foreground captions hidden. An active spatial receiver in range still qualifies. Rust tests verify foreground reception when the sound owner matches the occupied vehicle exactly.

Other tests cover persistent foreground bindings, stopping sound requests, moving out of and back into radio range, saved settings, live renderer changes, unregistered shared speech, standalone calls without reports, queued speech, stalled playback, missed samples, gaps between lines, retained and withdrawn reports, clearing a pursuit, preview, pause, reload and unload. Run `python scripts/audit_officers.py <original-GameSub-dir> 38495C41 F1AFCF0F` to check officer sources and count candidates for specific IDs in both libraries.

Run `python scripts/probe_rvas.py --exe <game-exe> verify-all` to check 22 runtime signatures, 5 diagnostic signatures and 17 audio references with Capstone. After starting the game, run `python scripts/smoke_asi.py --verify-log <probe.log>` to check the plugin version and 25 resolved addresses. After a call, add `--require-dispatch` to check for audio progress, a matching recording and a live caption layer since the latest startup. Check audible timing and placement in the game. The log cannot measure speaker latency.

[Playback observations and fields](m0-analysis.en.md) · [Backup, installation and rollback](releasing.md)
