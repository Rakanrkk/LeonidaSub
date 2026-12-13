# Changelog

## v0.1.0 (2026-12-14)

Initial public release of **LeonidaSub** for GTA VI PC (Xbox Series 1.0.2.1 build `1794606036` via VODKA / LarpCity / Darner / VIctory + ViceHook `0.3.x` / `0.9.0+`).

### Highlights
- **Zero-Fingerprint Direct Memory Engine**: Reads all 4 subtitle channels directly from game memory using 14 unique AOB anchors and a 256-slot + 16-slot MRU `VirtualQuery` page cache (~0.02 ms/tick average, zero audio capture, zero `g_AudioScriptLock` contention).
- **Car Music & Synchronized Bilingual Lyrics**: O(1) `slot.p2F8+0x08` track hash resolution + exact lock-free radio clock (`g_RadioClockMgr_slot`), engine-on/radio-on gating (`ent+0x3D7` / `ent+0x38C`), and active ring-slot verification (`slot+0x80 == station+0x398`).
- **Native-Style Radio Program Captions**: Clean borderless text matching GTA VI native bottom subtitle styling and size presets, with automatic speaker/station sanitization and multi-tier hash/stream/duration resolution across 5,109 radio segments.
- **144 Hz GPU-Interpolated 3D Overhead NPC Subtitles**: Projects speaking pedestrians' `SKEL_Head` bone (`idx 218`) at native game frame rate (`script_wait(0)`) into 4 independent DirectComposition hardware visuals (`IDCompositionAnimation` C0 continuous ramp, 2 px font quantization, 2D anti-overlap).
- **Police Scanner Tactical HUD**: On-demand B-tree SQLite lookup across 1.11M police dispatch entries (~17 MB RAM, ~450 ms total 4-channel startup) driving a 13-domain state machine for visual lock/lost, location, mobility, threat tags, suspect clothing color bars, reinforcement countdowns, and major-event banners.
- **Game-UI-Thread Click-Through Overlay**: Hosted on the game's 120 Hz UI thread (`user32.dll!DefWindowProcW`), non-topmost `HWND_TOP` with `WS_EX_LAYERED | WS_EX_TRANSPARENT`, SDR MPO `BGRA8` / HDR10 `scRGB FP16`, deadlock-free `Insert` hot-reload, and zero pause-menu hangs.
- **One-Click Installer & Self-Updater**: `leonidasub-pack fetch` + `install-subtitles.bat` download only SQLite subtitle & metadata tables via HTTP Range requests (~30 MB 3-channel / ~165 MB 4-channel vs 2.1 GB upstream fingerprint packs); `leonidasub-pack update` + `update-leonidasub.bat` check GitHub Releases, verify SHA-256, and hot-update `LeonidaSub.asi` while preserving user configs.
