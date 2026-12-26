# Playback and rendering

English · [简体中文](design.zh-CN.md)

LeonidaSub runs as a Windows x64 / Wine / macOS `.asi` plugin (`ViceHook` and pure `VISE`) and as a native Linux `PengVIn 0.3.2` `.so` plugin (`libleonidasub_pengvin.so`). Both share the cross-platform `leonida-probe` core and match audio playback state to a local SQLite database. The runtime plugins do not record desktop audio or contact a server. The separate `leonidasub-pack` utility and installers access GitHub only when the player requests a download, language pack, or update.

## From a sound to the screen

```mermaid
flowchart LR
    game[Game playback] --> hook[ViceHook script]
    pack[(Local SQLite)] --> lookup[Channel indexes]
    hook --> lookup
    lookup --> frame[HUD snapshot]
    frame --> captions[Radio and dispatch]
    frame --> people[Pedestrian text]
    frame --> music[Lyrics]
    captions --> dcomp[DirectComposition]
    people --> dcomp
    music --> dcomp
```

| Source | Match | What reaches the screen |
| --- | --- | --- |
| [Car radio](../crates/leonida-probe/src/engine.rs) | Station, current slot, entry hash or stream ID. A unique duration can resolve some remaining tracks. | The playing cue or the active song's lyric window. A late ID invalidates the previous match even when the player object is reused. |
| [Ambient speech](../crates/leonida-probe/src/engine/npc.rs) | Match the active sound instance and its audio identifiers. Ignore ambiguous tracks. | Time the cue and project the speaker each frame. The nearby-pedestrian fallback can check line of sight when a native entity handle exists. The spatial grid alone cannot. |
| [Dispatch](../crates/leonida-probe/src/engine/police.rs) | Match the scanner phrase and sound instance, then wait for playback to advance. Use duration to resolve shared IDs. | Audio progress selects the caption. A report updates [pursuit details](../crates/leonida-db/src/police_fsm/mod.rs) once. Major events have their own timer. |

At zero stars, Auto [checks scanner receivers](../crates/leonida-probe/src/engine/police/receiver.rs) in the vehicle and pedestrian pools. Mix bindings identify candidate paths. Each sound must have a current handle, an active owner and a running request. The foreground sound owner must match the vehicle identified through the player’s `CPed`. A missing player or vehicle pointer rules out foreground reception only. For a spatial receiver on a vehicle or another pedestrian, the nearest active listener must be within its configured range (`distance² ≤ max²`).

## Display rules

The [radio renderer](../crates/leonida-render/src/radio.rs) measures both channels with DirectWrite. It uses the same outlines, line spacing and speaker tint above and below the game's dialogue. Long captions wrap, then scale to the available height. The default layout keeps radio captions above 78% of the screen height and places dispatch below the dialogue area. Lyrics stay above the radio band. It does not read the game's dialogue text or its exact bounding rectangle.

The [board](../crates/leonida-render/src/police.rs) measures each row before placement. Its left side starts below the top 15.5% of the screen. Right-side anchors start below 26%. The panel and event strip end by 69% of screen height, or 65.5% for `above_minimap`. A right-side board moves to the corresponding left edge while the [lyrics panel](../crates/leonida-render/src/lyrics.rs) is visible. These margins target the standard HUD. They are fixed proportions, so custom HUDs may need another anchor.

[DirectComposition](../crates/leonida-render/src/dcomp/mod.rs) gives lyrics and overhead text separate visuals on native Windows. The `auto` backend selects `dcomp` on native Windows (falling back through `single_swapchain` → `layered` → `vicehook` on failure), and selects the compact bounding-box `vicehook` texture backend on Wine/Proton/Gamescope, macOS `Florida Driving Sim`, and `WinMac`. Only changed slots call `setTexturePixels`, keeping movement and fades free of pixel uploads. Native Linux `PengVIn` renders text with `cosmic-text` onto GPU `Overlay` canvases. SDR and HDR display paths are separate. The paper-white option controls luminance on the HDR path.

## Lifetime and compatibility

The script resolves ViceHook exports dynamically. There are 19 required exports. `gameInView` is optional. In its absence the overlay can still check its owner window and foreground state. This ABI check is separate from the 22 runtime signatures used to resolve **25 game addresses** on the tested game build. See the [build notes](m0-offsets.en.md) for addresses and test commands.

- The [loader](../crates/leonida-asi/src/loader.rs) builds indexes on a worker with a retained module reference. It accepts the latest requested source. A failed replacement leaves the active database in use. Language selection is per channel.
- The [overlay host](../crates/leonida-render/src/host.rs) binds to the game window and reacts to visibility, resize and owner replacement. Menus and a false `gameInView` result hide the overlay. The focus setting controls the separate Windows foreground check. A heartbeat also hides it if script ticks stop.
- [Fiber-local cleanup](../crates/leonida-asi/src/lifetime.rs) releases the active session on script deletion. Workers finish independently. A second loaded copy cannot register a second active session.

## In-game settings on main

The [settings panel](settings.md) shares the HUD surface. It stays usable with subtitles hidden or fully transparent. The [ViceHook callback](../crates/leonida-asi/src/input.rs) queues key presses for the script thread without activating a window. It checks focus, text input, modifiers and key repeats. Focus loss closes the panel. A paused script discards pending input when it resumes.

The [configuration watcher](../crates/leonida-core/src/config.rs) validates edits, updates only changed fields and checks for outside edits before replacing the file. Invalid reloads leave the active settings in place. The [interface catalog](../crates/leonida-core/src/i18n.rs) resolves the menu language independently of the database. Each channel tries the requested translation, Simplified Chinese, a matching language family and finally the first available library in tag order.

## Verification

[Build instructions](../CONTRIBUTING.md) cover synthetic input and the standalone preview. [Pixel tests](../crates/leonida-asi/src/pixels_tests/pixels.rs) read back the Direct2D surface via WARP. [ASI integration tests](../scripts/smoke_asi.py) load the actual binary with two versions of a test ABI on a private Windows desktop. The fixtures exercise 12 audio addresses (`anchors=12/25`). Live startup and [dispatch checks](police.en.md) cover the game itself.

[From playback to captions](m0-analysis.en.md) · [Dispatch and display checks](police.en.md) · [Release process](releasing.md) · [GameSub / LocalizationPlus and GameSub Overlay credits](../NOTICE.md#english)
