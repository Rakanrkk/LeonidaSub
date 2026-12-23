# Audio anchors and offsets for GTA VI 1.0.2.1

English · [简体中文](m0-offsets.md)

M0 was the codename for the early probe. This page lists static addresses and structure offsets for this build and explains how to verify them. For details on the audio IDs, playback clocks and log tags used in subtitle matching, see [From audio playback to subtitles](m0-analysis.en.md).

## Checking the game executable

The target is the Xbox Series build of `game_scarlett_master.exe`, a PE32+ executable with timestamp `1794606036`, preferred image base `0x140000000`, image size `0xB06D000` and file size 120,181,760 bytes. Use the game executable itself. The launcher and compatibility layer have separate PE section tables.

Run [probe_rvas.py](../scripts/probe_rvas.py) from the repository root with Python 3 and Capstone. You can replace the filenames below with full paths in quotes.

```text
python scripts/probe_rvas.py --exe game_scarlett_master.exe sections
python scripts/probe_rvas.py --exe game_scarlett_master.exe search-strings font_lib_efigs.swf
python scripts/probe_rvas.py --exe game_scarlett_master.exe verify-all
python scripts/probe_rvas.py --exe game_scarlett_master.exe --db natives-1794606036.json list-natives
python scripts/probe_rvas.py --exe game_scarlett_master.exe --db natives-1794606036.json disasm GET_PLAYER_WANTED_LEVEL --depth 0 --max-insns 12
```

`sections`, `search-strings` and `verify-all` need only the game executable and the repository source. `list-natives` and `disasm` also open [ViceHook’s copy of the NativeDB](https://github.com/0x000NULL/vicehook/blob/496b2150291f2bfaa74271e2d0c8d391a270cc79/data/natives-1794606036.json). The database contains 6,829 entries. The tables below include selected names, IDs, RVAs, signatures and confidence ratings. The [ScriptHook VI contributors](https://github.com/modpapi/scripthook-vi/blob/505c54aa90cecba32b4bcf3b325e5c89a20ca0d6/nativedb/README.md) released the original database under CC BY 4.0. See [Upstream credits](../NOTICE.md#english). Some signatures are inferred. Pay particular attention to the return value of `GET_AMBIENT_VOICE_NAME_HASH`.

| Check | What the count means |
| --- | --- |
| `verify-all` | The script checks that each of the 18 runtime signatures and 5 diagnostic signatures matches exactly once at the expected RVA. It also checks 11 audio references. |
| Plugin startup log `anchors=21/21` | The plugin resolved 21 addresses from the `.text` section of the loaded image. A single signature can yield several addresses, and two radio signatures share the same manager. |
| Private desktop test `anchors=9/21` | [smoke_asi.py](../scripts/smoke_asi.py) creates only the 9 targets needed for the police radio test. |

The startup count shows how many addresses the plugin resolved. Check the playback logs for subtitle matches on each channel.

### Selected PE sections

A runtime address equals the load base plus the RVA. For the section-relative offset `delta = RVA - VirtualAddress`, the condition `0 <= delta < RawSize` must hold before you can calculate the file offset as `RawOffset + delta`. The `.data` section occupies more space in memory than on disk, so some globals have storage only in the loaded image.

| Section | VirtualAddress | VirtualSize | RawOffset | RawSize | VirtualAddress − RawOffset |
| --- | --- | --- | --- | --- | --- |
| `.text` | `0x00001000` | `0x05F3F966` | `0x00000400` | `0x05F3FA00` | `0x0C00` |
| `.rdata` | `0x05F41000` | `0x008A0C0C` | `0x05F3FE00` | `0x008A0E00` | `0x1200` |
| `.data` | `0x067E2000` | `0x043EC398` | `0x067E0C00` | `0x00622E00` | `0x1400` |
| `.pdata` | `0x0ABCF000` | `0x0036CBAC` | `0x06E03A00` | `0x0036CC00` | `0x3DCB600` |

## Byte signatures and resolved addresses

The table below omits the `PAT_` prefix used in [anchors.rs](../crates/leonida-asi/src/anchors.rs). Both signature starts and targets are RVAs for 1.0.2.1. In the logs, `_slot` marks the address where a pointer is stored. For police radio, `g_PoliceScanner` points directly to the static object.

| Runtime signature | Start RVA | Targets and RVAs |
| --- | --- | --- |
| `IS_RADIO_RETUNING_INNER` | `0x4C064C0` | `g_RadioManager_slot` `0xAB5CDF8`, `GetPlayerRadioEntity` `0x4FD4560` |
| `GET_PLAYER_RADIO_IDX_INNER` | `0x4C07EA0` | Same manager, `GetCurrentRadioStation` `0x127200` |
| `AUDIO_IS_MUSIC_PLAYING_HASH` | `0x4BF58BE` | Via `0x4C07780` → `g_InteractiveMusicMgr_slot` `0xAB73228` |
| `RESOLVE_PED_HANDLE` | `0x526E340` | `ResolvePedHandle` `0x526E340` |
| `GET_LAST_PLAYED_SPEECH_INNER` | `0x5E8FF40` | `GetSpeechAudioEntity` `0x5009180` |
| `CANCEL_ALL_POLICE_REPORTS_HASH` | `0x4BF26EF` | Via `0x4C0E620` → `g_PoliceScanner` `0xA9F69E0` |
| `PED_SPATIAL_GRID` | `0x4BEB93B` | `g_PedSpatialGrid_slot` `0xAB72E08`, `FindPedsInSphere` `0x4F8D270` |
| `WAVE_SLOT_TABLE` | `0x36497E` | `g_WaveSlotTable` `0xAA282E0`, timing table |
| `SPEECH_EVENT_QUEUE` | `0x17998DF` | `g_SpeechEventQueue` `0x7BC8E00`, diagnostics only |
| `GET_BONE_WORLD_POS` | `0x5DAADAE` | `GetBoneWorldPos` `0x4FB4F10` |
| `GET_PED_WANTED_LEVEL` | `0x53C100` | `GetPedWantedLevel` `0x53C100` |
| `RADIO_CLOCK_MGR` | `0x4DA4590` | `g_RadioClockMgr_slot` `0xA924088` |
| `SOUND_POOL_BUCKETS` | `0x4DA31E2` | `g_SoundPoolBuckets_slot` `0xAB73AA0`, `g_SoundSlotStride` `0xAB73A88` |
| `SCANNER_SPEECH_PHRASE` | `0x172C20D` | `ScannerSpeechPhrase_vtable` `0x631D310` |
| `SPEECH_SOUND` | `0x20D7D0D` | `SpeechSound_vtable` `0x65F93A0` |
| `ACTIVE_SPEECH_POOL` | `0x5213461` | `g_ActiveSpeechPool_slot` `0x7BC85C8` |
| `SCANNER_SUBMIXES` | `0x5CB29B8` | `g_RadioClockMgr_slot` `0xA924088`, `ScannerFE` `0xAA3692E`, `ScannerPos` `0xAA36930` |
| `SUBMIX_REFCOUNT` | `0x13D554` | `g_RadioClockMgr_slot` `0xA924088` |

See `ResolvedAnchors::resolve` for the full byte patterns and relative displacement calculations. The script reads the signatures from the same file. `verify-all` also checks the scanner instance, sound pool, slot stride, vtables, active speech pool, mixer and receiver indices.

The next 5 signatures appear only in `DIAGNOSTIC_AOBS` in the static analysis script. They do not count toward the startup total. The plugin uses a reference near the report cancellation function to locate the police scanner instance. It does not cancel reports while collecting subtitles.

| Diagnostic signature | RVA | What it helps verify |
| --- | --- | --- |
| `GET_RADIO_STATION_NAME_inner` | `0x4C07DD0` | Radio manager and `GetStationByIndex` |
| `IsMusicPlaying` | `0x5DBCF0` | Interactive music manager |
| `IsSpeechPlaying` | `0x5009150` | Speech entity bitfield at `+0x58` |
| `audPoliceScanner::CancelAllReports` | `0x23FC580` | Report array |
| `audPoliceScanner::CancelReportAt` | `0x3658C0` | Index of an individual report |

## M1 Radio and music

### The 12 radio and music entries in the NativeDB

| Native name | 64-bit hash | RVA | NativeDB signature | Confidence |
| --- | --- | --- | --- | --- |
| `GET_PLAYER_RADIO_STATION_INDEX` | `0x3F95236C1750883B` | `0x4BF4920` | `() -> int` | corroborated |
| `GET_RADIO_STATION_NAME` | `0xFB9357464D7135EA` | `0x4BF4A40` | `(int) -> int` | corroborated |
| `GET_PLAYER_RADIO_STATION_GENRE` | `0x0329D4DB2FC4C2D5` | `0x4BF48C0` | `() -> int` | inferred-medium |
| `IS_RADIO_RETUNING` | `0xB5DEB19A5EAE58C6` | `0x4BF66A0` | `() -> bool` | corroborated |
| `DOES_PLAYER_VEH_HAVE_RADIO` | `0x0045375EEF69681D` | `0x4BF3610` | `() -> bool` | corroborated |
| `GET_NUM_UNLOCKED_RADIO_STATIONS` | `0xAF1FE2180E9DF134` | `0x4BF4630` | `() -> int` | corroborated |
| `SKIP_RADIO_FORWARD` | `0x71D163DA92244226` | `0x4BF9810` | `() -> void` | corroborated |
| `AUDIO_IS_MUSIC_PLAYING` | `0xB01105C17BA003C5` | `0x4BF5880` | `() -> bool` | corroborated |
| `GET_MUSIC_PLAYTIME` | `0x3BEBAF84185F2DC2` | `0x4BF45E0` | `() -> int` | corroborated |
| `_TRIGGER_MUSIC_EVENT_WITH_HASH` | `0x4B2BD70BFA29E6A0` | `0x4BFA2B0` | `(uint) -> bool` | guide |
| `RELEASE_SCRIPT_AUDIO_BANK` | `0x1AED1E50F066E3A8` | `0x4BF8310` | `() -> void` | inferred-medium |
| `SET_VEH_HAS_NORMAL_RADIO` | `0xF407B85AD006F6F0` | `0x4A93660` | `(entity) -> void` | inferred-medium |

### Managers and functions

| Symbol | RVA | Description |
| --- | --- | --- |
| `g_RadioManager` | `0xAB5CDF8` (`.data`) | Holds an `audRadioManager*` |
| `g_InteractiveMusicManager` | `0xAB73228` (`.data`) | Holds an `audInteractiveMusicManager*` |
| `GetPlayerRadioEntity` | `0x4FD4560` | `(g_RadioManager) -> audRadioAudioEntity*` |
| `GetCurrentRadioStation` | `0x127200` | `(g_RadioManager) -> audRadioStation*` |
| `GetStationIndex` | `0x17F1FF0` | `(g_RadioManager, audRadioStation*) -> int` (returns `0xFF` if no station matches) |
| `GetStationByIndex` | `0x5335960` | `(g_RadioManager, uint32_t idx) -> audRadioStation*` |
| `IsMusicPlaying` | `0x5DBCF0` | `(g_InteractiveMusicManager) -> bool` |
| `GetMusicPlaytime` | `0x4531960` | `(g_InteractiveMusicManager) -> int32_t` (ms, calculated by multiplying the seconds returned by `0x451E470` by a constant) |

Early analysis showed that some `AUDIO` handlers acquired and released `g_AudioScriptLock` (`0xAAD44E0`) by calling `0x4B40` and `0x4D9DAB0`, respectively. The [poll_radio](../crates/leonida-asi/src/probe.rs) function now reads playback progress from the radio entity and playback slots.

| Object | Offsets | Fields and use |
| --- | --- | --- |
| `audRadioManager` | `+0x40`, `+0x840` | Array of station pointers and a `u32` count. The plugin compares up to 256 entries to recover the station index. |
| Same as above | `+0xF90`, `+0xFA0/+0xFA8` | The first field supplies the entity pointer when `GetPlayerRadioEntity` is unavailable. Earlier observations identified the other two fields as inputs to `0x4FD45B0`. |
| `audRadioAudioEntity` | `+0x1C0`, `+0x38C`, `+0x3D7` | Current station, tuning state and power flag. The plugin skips the station if the state is 0 or 3, or if the power flag is 0. |
| `audRadioStation` | `+0x20/+0x28/+0x30/+0x38` | Pointers to four playback slots used in rotation. |
| Same as above | `+0x360`, `+0x370` | The first pointer leads to station metadata, with the station name hash at `+0x08`. The second helps detect track changes and identify the station. |
| Same as above | `+0x390/+0x398` | Two `f64` clock fields. The second helps select the active slot. |
| Same as above | `+0x3A8`, `+0x650` | Early observations showed `SkipForward` (`0x243D270` → `0x243D2D0`) incrementing the time offset when the flag was zero. |
| `audInteractiveMusicManager` | `+0x2BC4 + slot × 0x470`, `+0x30D8` | Duration field and lock observed in the original `GetMusicPlaytime` path. Slot selection occurs at `0x5B551D0`. Time conversion involves `0x451E470` and `0x4531960`. The corresponding constants are at `0x615BCC0` and `0x5FC6ED0`. |

## M2 NPC speech and spatial queries

### Selected NativeDB entries for speech

`list-natives` returns 34 entries in the speech keyword group. The NativeDB gives `uint` as the inferred return type of `GET_AMBIENT_VOICE_NAME_HASH`. At runtime the plugin reads speech identifiers from the audio player. See [NPC speech matching and projection](m0-analysis.en.md#m2-npc-speech-and-overhead-captions).

| Native name | 64-bit hash | RVA | NativeDB signature | Confidence |
| --- | --- | --- | --- | --- |
| `_GET_LAST_PLAYED_SPEECH_FOR_PED` | `0x897996699400483D` | `0x4BF44A0` | `(entity) -> uint` | guide |
| `IS_AMBIENT_SPEECH_PLAYING` | `0x66F840526F8D374B` | `0x4BF5270` | `(entity) -> bool` | corroborated |
| `IS_ANY_SPEECH_PLAYING` | `0xA05C61368D6F8DCA` | `0x4BF5580` | `(entity) -> bool` | corroborated |
| `IS_SCRIPTED_SPEECH_PLAYING` | `0x338F7B0B33655E72` | `0x4BF6A30` | `(entity) -> bool` | corroborated |
| `GET_AMBIENT_VOICE_NAME_HASH` | `0xAB0564C417F0A05F` | `0x4BF3B80` | `(entity) -> uint` | inferred-medium |
| `PLAY_PED_AMBIENT_SPEECH_NATIVE` | `0xD72BDB9D71FB0122` | `0x4BF3050` | `(entity, any) -> bool` | guide-order-conflict |
| `STOP_CURRENT_PLAYING_SPEECH` | `0x907E26F2862D0F19` | `0x4BF9AF0` | `(entity, int) -> void` | corroborated |

### Handles and speech objects

| Symbol | RVA | Description |
| --- | --- | --- |
| `ResolveEntityHandle` | `0x4372D0` | Generic entity handle → `CEntity*` |
| `ResolvePedHandle` | `0x526E340` | Calls `0x4372D0`, then checks `vtable+0x08(0x94821659)` to confirm a `CPed*` |
| `GetSpeechAudioEntity` | `0x5009180` | `(uint32_t pedAudioId) -> audSpeechAudioEntity*` (resolved through component table lookups at `0x4DD30B0` and `0x50091B0`) |
| `GetLastPlayedSpeech_inner` | `0x5E8FF40` | `(CPed*) -> uint32_t` |
| `IsSpeechPlaying` | `0x5009150` | `(audSpeechAudioEntity*, int typeBit, bool checkFlag) -> bool` |

The plugin reads the field at `CPed + 0x9C` as `u32 audioId` and passes it to `GetSpeechAudioEntity`. In the returned object, `+0x10` points to the array of active speech instances and `+0x18` holds the `u16` count. The bitfield at `+0x58` must satisfy `(flags & 0x6) == 0x2`, which means ambient speech is active and scripted speech is inactive. Scripts can query the value at `+0x94` after `0x5E8FF40` applies the JOAAT finalization step. The plugin uses this value only for diagnostics.

`GET_PED_NEARBY_PEDS` (handler `0x4BCB640` → inner function `0x4BEAD50`) uses a managed script array. The native writes the array object pointer into the first output cell. The count is at qword 2. Inline references start at qword 5 and occupy 16 bytes each. The released implementation validates those ranges before reading each candidate. It does not fall back to the unstable `GET_CLOSEST_PED` or `FindPedsInSphere` path.

## M3 Police radio and wanted levels

### Selected NativeDB entries for police dispatch

`list-natives` returns 26 entries in the police radio keyword group. The table includes functions used to locate the scanner during static analysis and the function that queries the wanted level.

| Native name | 64-bit hash | RVA | NativeDB signature | Confidence |
| --- | --- | --- | --- | --- |
| `CANCEL_ALL_POLICE_REPORTS` | `0x898F4E904B06F050` | `0x4BF26C0` | `() -> void` | corroborated |
| `_GET_CRIME_DISPATCH_TYPE_FOR_PLAYER` | `0xEBE3619BEB718537` | `0x3E84FA0` | `(entity, int, bool) -> uint` | guide |
| `REPORT_POLICE_SPOTTED_PLAYER` | `0x05963394343308C0` | `0x3E8F3C0` | `(entity, int) -> void` | corroborated |
| `GET_PLAYER_WANTED_LEVEL` | `0xF6740262543ACD06` | `0x3E885A0` | `(entity) -> int` | verified-medium |
| `REPORT_CRIME` | `0xF787567009FC7988` | `0x3E8F370` | `(int) -> void` | corroborated |

### Police scanner object

| Symbol | RVA | Description |
| --- | --- | --- |
| `g_PoliceScanner` | `0xA9F69E0` (`.data`) | Static `audPoliceScanner` instance. The instruction `lea rcx, [rip+...]` gives its address. |
| `audPoliceScanner::CancelAllReports` | `0x23FC580` | Clears all queued police reports |
| `audPoliceScanner::CancelReportAt` | `0x3658C0` | Cancels one report by index |

At `0x23FC484`, the deleting destructor supplies an object size of `0x5428`. The scanner owns a speech entity at `+0x160 + 0xE8 = +0x248`. Its active speech list is at entity offset `+0x10`. The next global object starts at `0xA9FBE08` and embeds a shared entity at `+0xB0 + 0xE8`, RVA `0xA9FBFA0`. Its distance from the scanner is `0x55C0`. Ordinary scripts can also send speech to this entity.

| Scanner offset | Contents |
| --- | --- |
| `+0x5390` | Report pointer array, with count and capacity at `+0x5398/+0x539A`, both `u16`. |
| `+0x53A0/+0x53A4/+0x53A8` | Standalone speech list with `u32` capacity, `u32` count and a pointer to entries of size `0x18`. Each entry stores an active speech pointer directly at `+0`, the argument at `+0x10` (`r9d`) and a flag at `+0x14` (`r9d == 1`). |
| `+0x5408` | Lock used by the game during registration and cleanup. The plugin leaves it alone. |

`0x2437EC0` checks the supplied entity and either switches to `+0x248` or keeps the original entity. The following 8 sites call it directly. Registration alone does not establish audibility.

| Direct call sites | Entity and branch |
| --- | --- |
| `0x35E635`, `0x2D5C7FC` | Pass the shared entity with `r9d=1` and `0`, respectively. |
| `0x2F54C44`, `0x2F55001` | Look up the entity dynamically. Ordinary speech branches call `0x3DA4B0` directly. |
| `0x4C0D844`, `0x4C0DF33` | Script entry points check the parameters first. The former accepts a dynamic or shared entity, the latter passes `+0x248` directly. |
| `0x59196E6`, `0x5919C5C` | Look up the entity dynamically. The low two flag bits must equal `01` for registration. Other branches play directly. |

`0x51DC190` checks for a non-null pointer and `+0x214 != 6` before `0x5BF43A0` registers the instance under the lock. The writer increments the count before filling a slot. Removal can move the last entry into a vacated slot. The probe bounds the count by capacity, addressable sound slots and readable bytes. It compares the header and entries before and after sampling, discarding the list sample if either changes. Captions additionally require active speech state `5`.

The phrase factory at `0x1A20750` constructs speech (vtable `0x631D310`) or task (`0x631D3B0`) phrases. At `0x127E34` a speech phrase can start playback without registration. Only the speech type exposes an active speech pointer at `+0x260`. For sound requests and subtitle lookup, see [Capturing and verifying police dispatch](police.en.md).

### Scanner receivers and mixing

`audPoliceScanner::Update` (`0x35B910`) tracks reports and speech progress. Playback can advance without a receiver. `0x5CB2CE0` creates `SpchDsp_0` through `SpchDsp_7`. `0x5CB2830` creates `ScannerPos` and `ScannerFE`. `verify-all` scans `.text` for direct RIP-relative references to both indices.

| Global index | Initialization write | Routing read | Receiver read |
| --- | --- | --- | --- |
| `ScannerFE` `0xAA3692E` | `0x5CB29CB` | `0x5CB2D86`, speech to foreground | `0xB9A3B6` |
| `ScannerPos` `0xAA36930` | `0x5CB288F` | `0x5CB29E7`, foreground to spatial | `0xB9A28C` |

The vehicle path at `0xC034E0` and pedestrian path at `0xB99F40` pass the emitter at audio entity offset `+0x68` to `0xB99F80`. At `0xC03505` the vehicle calls `0x506C6B0`. Both paths use `0x4DA28F0` to check audio entity flags. The foreground handle lives at `+0x18`. Leaving the foreground requests a stop at `0xB9A155`. The spatial path at `0xB99FDE` through `0xB99FEB` compares squared distance with the square of the maximum distance from settings offset `+0x14`. It creates a spatial sound at `+0x10` when in range and requests a stop at `0xB9A25C` when out of range.

The emitter writes the index at initialization parameter offset `+0x382`. `0x467655` takes the low byte. At internal parameter offset `+0x85`, `0x4FF8637` reads the byte for sign extension. `0x13D547` stores the result in the sound subclass with vtable `0x65F7E20` at offset `+0x234`. The field is specific to that subclass. Reading it directly on the shared `audSound` header or on `audSpeechSound` would be invalid.

| Mixer field | Interpretation |
| --- | --- |
| `[0xA924088]` | The radio clock, submix setup and counter increment must resolve to the same pointer slot. |
| `+0x14`, `+0x18` | Submix count and array pointer. Each record spans `0x820` bytes. Its index at `+0x7D4` must match the requested index. |
| `+0x7E0` | Sound binding count. `0x180E746` initializes it to zero, `0x13D566` increments it on binding and `0x4DE2D31` decrements it on destruction. `0x180E2B0` queues routing commands without increasing this count. |

The probe copies just the relevant fields from the mixer header and both records without taking game locks. Missing signatures, invalid indices, unreadable pointers or invalid counts limit Auto to wanted calls. Each sound pool bucket spans `0x8AD0` bytes. The bitmap at `+0x6000` is set at `0x25A258D` and cleared at `0x4DDE758`. Capacity is at `+0x8AA8` and the sound array pointer at `+0x8AB8`. A bitmap walk still visits active sounds. Reading the counters takes constant work regardless of the number of sounds.

Direct references show no separate foreground receiver activated by wanted stars. Speech has other outputs, so these counts alone cannot establish what players hear while stars flash. A binding can briefly precede playback or outlive a stop request. At `W>0`, new calls and tactical updates qualify regardless of receiver state.

## Subtitle size and font references

In this build of the NativeDB, the only entry whose name contains `SUBTITLE` is `GRAPHICS::ENABLE_MOVIE_SUBTITLES(bool)` (RVA `0x3C07EF0`). The database has no entry for `GET_PROFILE_SETTING`. The strings in `.rdata`, `font_lib_efigs.swf` (`0x678145C`) and `Applying FontMap: "` (`0x678A175`), establish only that font resources and mapping logic exist.

In `LeonidaSub.toml`, `npc.native_subtitle_size` selects the preset. See [Subtitle size settings](m0-analysis.en.md#subtitle-size-settings) for how the plugin applies it.
