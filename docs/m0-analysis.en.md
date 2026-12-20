# From audio playback to subtitles

English · [简体中文](m0-analysis.md)

These notes cover GTA VI 1.0.2.1 (PE timestamp `1794606036`). M0 refers to the initial static analysis and in-game sampling. In the logs, M1 covers radio, M2 covers NPC speech, and M3 covers police dispatch. The early samples come from `probe_capture_final.log` and `probe_capture_v2.log`. See [Audio anchors and offsets](m0-offsets.en.md) for static addresses, the NativeDB source and offline verification commands.

## Reading the runtime log

During normal gameplay, open `LeonidaSub.probe.log` in the plugin directory. Find the most recent startup line containing `ViceHook: hook=`, then look for `DB Ready:` and `Overlay: InlineDComp OK`. The default shortcut for a diagnostic snapshot is `Pause`. In the `[general]` section, set `probe_mode = true` to log additional candidates. Diagnostic output can contain local paths, process addresses and memory fragments. Share only the fields needed for a public report.

| Symptom | What to look for |
| --- | --- |
| Captions drift after a station or track change | Compare the slot, playback position and duration in `[RADIO_SLOTS]` and `[RADIO]`. `[M1_MUSIC_HIT]` and `[M1_RADIO_HIT]` indicate ID matches. Entries with `_DUR_HIT` indicate duration matches. `[RADIO_CANDIDATE]` lists diagnostic candidates only. |
| An NPC speaks but no caption appears | `[M2_NPC_EXACT]` gives the match method and timing. `[M2_NPC_MISS]` means the plugin could not select a track. `[M2_NPC_CANDIDATE]` only indicates that a value in the diagnostic sample also appeared in the database. |
| Police captions and the dispatch board appear out of sync | `[M3_WAIT]` means the sound is pending. `[M3_START]` records the first playback position and its clock source. `[M3_HIT]` indicates a track match. `[M3_DRAW]` records a change in the combination of visible layers or a manual snapshot. A report that only updates the wanted phase can produce `card=false banner=false caption=true`. |
| Captions stay on screen in preview mode | While `preview=true`, the plugin displays fixed examples and suspends live sampling. Press `End` again to return to live playback. |

Radio polling, speaker discovery and police dispatch share the interval check in [poll_elapsed](../crates/leonida-asi/src/probe.rs). Normal samples are at least 75 ms apart. The script scheduler determines the actual interval. Requesting a diagnostic snapshot or leaving preview mode triggers an immediate sample. Once the plugin has matched an NPC's speech to a track, it can keep updating the caption's position between samples.

## M1 Car radio and music

### Selecting the active slot

`audRadioAudioEntity + 0x1C0` points to the current station. `audRadioStation + 0x20/0x28/0x30/0x38` holds pointers to four rotating playback slots. In early samples, `station + 0x154` changed from `0x6394B600` to `0x02BC37D6` on a track change. Neither value matched the track index available at the time. For station index 2, the value at offset `+0x08` in the station metadata was `0x5869FB39`. This value identifies the station.

During one track change, the values at `station + 0x390/0x398` jumped from 0.202 seconds to 115.166 seconds. The current [poll_radio](../crates/leonida-asi/src/probe.rs) compares the value at `+0x398` with each slot's start time. It gives priority to a slot in playback state 2 when both times are positive and differ by less than 0.05 seconds. Other scoring factors include whether the playback position is in range, the stream object and the total duration.

| Playback slot offset | Current use |
| --- | --- |
| `+0x78` | Pointer to a clock reference. Offset `+0x08` in the referenced object holds the `u16 clock_id`. |
| `+0x80` | Start timestamp in seconds (`f64`). |
| `+0x88` | Tune-in offset (`f64`). Using it as a duration would hide cues once the clock advanced past the offset. |
| `+0x94` | Playback state (`u32`). Captions require state 2. |
| `+0x2F0` | Metadata pointer. A change triggers a fresh lookup. |
| `+0x2F8` | Entry pointer. Offset `+0x08` in the entry holds a `u32` hash. |
| `+0x318` | Active stream pointer. The plugin follows `+0x48 → +0xC0 → +0x04` to read the stream ID. |
| `+0x350` | Stream duration (`f64`). Values above 1 second and below 10,800 seconds allow shows longer than two hours. Other values mean the duration is unknown. |

### Playback position and track lookup

`read_slot_play_time_sec` mirrors a function in the playback slot vtable at `0x61DA120`, identified in early samples as `slot[17]` (`0x51D3B90`). The maximum clock ID is `0xCC`. The calculation uses the pointer read from `g_RadioClockMgr_slot` as `clock_manager`.

```text
entry = clock_manager + 0x1660 + clock_id × 0x468
now_sec = f64(entry + 0x3030)
position_sec = max(now_sec - f64(slot + 0x80) + offset_sec, 0)
```

The validity flag at `entry + 0x3490` must be nonzero. The plugin reads `offset_sec` from `slot + 0x88` and uses zero if the read fails or the value is nonfinite. An early interpretation treated `+0x80` as the playback position and always used `+0x88` as the duration. This caused captions to drift on track changes.

The game can reuse both the playback slot and the stream object. Each poll reads the entry hash and stream ID again. A change in either value triggers a fresh lookup. See [radio_tests.rs](../crates/leonida-asi/src/probe/radio_tests.rs) for regression tests.

Some news bulletins share the same duration and the active stream ID may be reused. The optional [index-radio command](../crates/leonida-pack/src/index_radio.rs) reads three SHA-256-checked metadata ranges. It follows recording → sound → wave and joins the low 29 bits of the wave ID to a unique radio track using the bank, duration and any available wave references. It stops on an ambiguous or missing match. The local index stores only the audio revision, entry hashes, durations and audio IDs.

The [loader](../crates/leonida-db/src/radio/recordings.rs) validates the whole file against the installed tracks when the database opens. Only the entry hash can select an indexed program. An exact music recording keeps priority. A known program supplies a missing duration. If the reported duration disagrees by more than 100 ms or the track has no cues, the plugin waits without falling through to a stale stream. Broadcast captions stop at the end of the indexed program. Losing the playback clock hides the text until timing recovers.

With no usable index or no indexed entry, the usual lookup applies.

1. The plugin tries the entry hash, then the full ID of the active stream, then its low 29 bits. For each key it checks the [music index](../crates/leonida-db/src/music.rs) first, followed by the [radio program index](../crates/leonida-db/src/radio.rs). If the known slot duration exceeds 1 second, a music ID match also requires the track duration to be within 6 seconds of the slot duration.
2. If no ID matches and the slot duration is greater than 10 seconds and less than 3,600 seconds, the music lookup tries the duration in milliseconds, then 1 millisecond less, then 1 millisecond more. Radio programs require at least 25 seconds and use durations rounded to the nearest 50 milliseconds. Each index accepts a duration only if it identifies a single track.
3. Display also requires a valid gameplay camera, audible radio, a valid station index and a slot that is playing. For radio programs, a subtitle cue must also cover the current playback position.

Early notes on the slot object also identified `slot[7/8/9/11]` (`0x80EBB0`, `0x80EAC0`, `0x80EA80`, `0x126F60`), a lock at `+0x2D0` and sound handles at `+0x340/+0x348`. Those notes traced a path from `0x4DA31B0` to the sound pool. The current radio lookup uses the entry and stream IDs in the table above.

## M2 NPC speech and overhead captions

### Matching active speech

The [NPC probe](../crates/leonida-asi/src/probe/npc.rs) skips the player character and scripted dialogue, then checks the playback state of active speech. The two occurrences of `+0x1C8` in the table use different base addresses, one for the speech instance and one for the audio player.

| Source | Reads and checks |
| --- | --- |
| `audSpeechAudioEntity` | When the bitmask at `+0x58` satisfies `(flags & 0x6) == 0x2`, the probe selects active speech from the array at `+0x10`. |
| Active speech instance | Requires `+0x214 == 5` and the flag at `+0x2AC` to include `0x02`. Offset `+0x1C8` holds the audio player pointer. |
| Audio player | The handle at `+0x1C8` distinguishes playback instances. Starting at `+0xA30`, five consecutive `u32` fields hold `voice0`, `voice1`, `wave`, `context` and `take`, in that order. |
| [Sound pool](../crates/leonida-asi/src/probe/audio.rs) | The probe tries the handles at `+0x1C8/+0x08/+0x10` in the audio player. It checks the bucket, slot, generation, speech type and playback state before reading the elapsed time and request. In the request, offsets `+0x00/+0x08` hold the audio and container IDs, respectively. |

When both the audio player and the request provide valid audio IDs, their low 29 bits must agree. The probe uses the audio ID from the player when available and falls back to the ID from the request. The probe skips a sample if the instance state, pointer or handle changes between reads.

[resolve_speech_exact](../crates/leonida-db/src/npc.rs) first pairs the low 29 bits of the audio ID with the container or voice ID. If the matching keys point to different tracks, the probe skips the sample. If no pair matches, it tries the full ID against unique name hashes. Only when there is no valid audio ID does it try the voice ID, context and take number. This keeps the previous line's context from carrying over into the next one. Timing uses elapsed milliseconds from the same playback instance when available, with a local clock as the fallback.

### Early diagnostic fields

- NativeDB lists the return type of `GET_AMBIENT_VOICE_NAME_HASH` (`0x4BF3B80`) as `uint`. In this build, the function calls `0x5B6A230` and then executes `mov qword ptr [rcx], rax`, writing a 64-bit value. The low 32 bits of the early samples were too similar to establish that they represented voice hashes. The underlying object type remains unknown.
- The value at `audSpeechAudioEntity + 0x94` passes through the JOAAT finalizer at `0x5E8FF40`. Press `Pause` to compare the raw and finalized values in `[SPEECH]`. The subobject at `+0x168` has vtable `0x65AB560`. Its `slot[3]` (`0x4128900`) reads the controller pointer at offset `+0x1A0` in the speech entity. During diagnostics, the probe attempts to capture the first `0x100` bytes of the controller.
- In the event submission path at `0x1799880`, the queue starts at `q = base + 0x7BC8E00`. Its first two `u32` fields hold capacity and count. Each entry begins at `q + 0x10 + i × 0x1E0`, and its parameters begin at `q + 0x20 + i × 0x1E0`. The entry header occupies 16 bytes. When the count is valid, `[SPEECH_Q]` contains a diagnostic snapshot of the last entry.

### Finding nearby pedestrians and locating bones

`PAT_PED_SPATIAL_GRID` matched at `0x4BEB93B`. The `E8` call instruction is at `+0x3F` (`0x4BEB97A`). Its `rel32` field starts at `+0x40` and the call targets `FindPedsInSphere` (`0x4F8D270`). The function reads the center coordinates with `vmovaps`, so the input must be aligned to 16 bytes. The following excerpt shows the Win64 interface.

```rust
use core::ffi::c_void;

#[repr(C, align(16))]
struct AlignedVec4([f32; 4]);

#[repr(C)]
struct PedSphereHit {
    node: usize,
    dist_sq: f32,
    _pad: u32,
}

type FindPedsInSphereFn = unsafe extern "C" fn(
    grid: *mut c_void,          // RCX
    center: *const AlignedVec4, // RDX
    radius: f32,                // XMM2
    out_buf: *mut PedSphereHit, // R9
    max_count: i32,             // Argument 5 on the caller's stack, currently 0x400
    flag: u8,                   // Argument 6 on the caller's stack, currently 0
) -> i32;
```

`PedSphereHit` occupies 16 bytes on Win64. The released probe no longer calls the internal grid or `GET_CLOSEST_PED` path. It uses the ViceHook-protected `GET_PED_NEARBY_PEDS` managed-array result and applies the native line-of-sight check to each candidate.

An early probe called `GET_PED_BONE_COORDS` (`0x4BCBF70 → 0x4BEA2A0 → 0xA8D6A0 → 0x6E840`) with bone tag `0x796E`. The returned point had zero height difference from the entity position. The current implementation calls `GET_ENTITY_BONE_INDEX_BY_NAME` (`0x3C09B00`, ID `0x3893EDB145357016`) on the player model. It tries the full and partial JOAAT hashes of `SKEL_Head` first, then `IK_Head`. It caches the first index for which `0.30 m < dz < 1.25 m` and falls back to 218 if none qualifies.

- The grid path retrieves the skeleton through the `CPed` vtable at `+0xA8` and checks the bone index against the count at `skel + 0x1D4`. It then calls `GetBoneWorldPos` (`0x4FB4F10`, located via the jump at `0x5DAADAE + 0x30`). If the coordinates are invalid, the plugin skips that pedestrian.
- A nearby candidate uses `GET_WORLD_POSITION_OF_ENTITY_BONE` (`0x3C0CCF0 → 0x5DAAD60`, ID `0xCB97E35A7D305AF1`). If the call yields no coordinates, the plugin tries a point 0.72 meters above the entity position.

Both paths add `npc.head_z_offset_m` before using the game's projection API to calculate the screen position. The plugin sorts and fades captions by distance from the camera and limits the number on screen to `npc.max_simultaneous`.

## M3 Police radio and the dispatch board

### Reports and sentences

The early `audScannerReport` samples shared vtable `0x61DDD90`. The relevant functions were `slot[5]=0x2438120`, `slot[6]=0x127BE0`, `slot[10]=0x1B37210` and `slot[11]=0x2438160`. The [current_phrase](../crates/leonida-asi/src/probe/police.rs) implementation reads the state and current sentence from the report. The table includes the other fields for historical comparison.

| Offset | Type | Interpretation | Evidence |
| --- | --- | --- | --- |
| `+0x00` | `void*` | Vtable pointer (RVA `0x61DDD90`) | The same in all 9 early samples |
| `+0x54` | `uint32_t` | Current playback state. The value was `5` during live dispatch. | Cross-checked against the current phrase, the playback state of the speech instance and the sound request |
| `+0x70` | `audScannerSentence*` | Current sentence pointer. The interface at `+0x10` is passed to `0x1272F0` / `0x364940`. | `slot[5]` / `slot[10]` / `slot[11]` |
| `+0xA0` | `void*` | Possible secondary sentence pointer | `slot[10] @ 0x1B3725A` |
| `+0xA8` | `audScannerReportMetadata*` | Metadata pointer. Observed checks compared the field at `+0x18` in the target object with `0x10` and tested bits 1 and 4 at `+0x20`. | `slot[6]` / `slot[10]` / `slot[11]` |
| `+0xB0` | `uint8_t` | Dispatch control flags forwarded to `*(+0x70) + 0x10` | `slot[5] @ 0x243812B` |
| `+0xB8` | `uint32_t` | Possible subtype ID. `slot[10]` compares it with `0x117`. | `slot[10] @ 0x1B3724A` |

`sentence = *(report + 0x70)` points to the main object (vtable `0x631D4E0`). A second interface at `sentence + 0x10` has vtable `0x631D500`. The phrase table at `+0x78`, the count and capacity at `+0x80/+0x82` and the current index at `+0x88` are all relative to the main object.

An early probe misread the clock values at offset `+0x2C` in the secondary interface and in the global table at `0xAA282E0 + 0x979C + slot × 0x20` as audio IDs. These values produced no subtitle matches. The current probe reads `+0x260` only when the current phrase contains speech. It follows `+0x1C8` in the active speech instance to the audio player. The field at `+0xA38` in the player and the sound request from the same generation supply the audio ID. A ready phrase can still be queued. Caption selection waits for a valid positive elapsed time at sound offset `+0x114` and follows it through stalls and seeks. See [Police radio and the dispatch board](police.en.md) for the full sampling and fallback conditions.

### Two reproducible dispatch cases

| Audio ID from the player | Subtitle database ID | Expected result at two wanted stars |
| --- | --- | --- |
| `0xA978FF02` | `audio_68c21000_0978ff02` | Updates only `wantedPhase=reported`. If no other information is active, only the dispatch caption appears. |
| `0x9CE70DA3` | `audio_28960000_1ce70da3` | Vehicle information includes “肌肉车” (muscle car). The dispatch caption and vehicle information appear together. |

On Windows x64, install Rust and Python 3.11 or later. After the build, the first test run uses a synthetic database and the second uses an external GameSub database. Replace `GameSub` with the directory containing the police subtitles and metadata.

```text
cargo build --locked -p leonida-asi
python scripts/smoke_asi.py target/debug/LeonidaSub.dll
python scripts/smoke_asi.py target/debug/LeonidaSub.dll GameSub
```

The [test script](../scripts/smoke_asi.py) loads a copy of the plugin on a separate Windows desktop and simulates speech instances and wanted levels. It checks track matches and layer submissions. Assessing actual placement, occlusion and naturally occurring dispatch calls still requires in-game observation.

## Subtitle size settings

In `LeonidaSub.toml`, `npc.native_subtitle_size` accepts `"small"`, `"medium"` and `"large"`. The default is `"medium"`. The corresponding [scale factors](../crates/leonida-core/src/snapshot.rs) are 0.85, 1.00 and 1.22. Car radio and police dispatch captions share this preset. `npc.follow_native_subtitle_size` controls whether overhead captions use it too.

The graphics settings file examined during early analysis exposed no subtitle size setting. NativeDB for this build listed no corresponding getter. The plugin uses the manual preset and does not read personal settings from the player's save file.

[Playback and rendering](design.md) · [Releasing LeonidaSub](releasing.md)
