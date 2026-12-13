<div align="center">

# LeonidaSub

**Native in-memory 4-channel subtitle & 3D overhead caption `.asi` mod for Grand Theft Auto VI (PC)**

Zero audio fingerprinting · Sub-millisecond direct memory read · 144 Hz GPU DirectComposition · 4K HDR10 & DLSS 4x MFG ready

[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![CI](https://github.com/Rakanrkk/LeonidaSub/actions/workflows/ci.yml/badge.svg)](https://github.com/Rakanrkk/LeonidaSub/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/Rakanrkk/LeonidaSub?include_prereleases)](https://github.com/Rakanrkk/LeonidaSub/releases)
[![Game Build](https://img.shields.io/badge/GTA%20VI-1.0.2.1%20(1794606036)-green.svg)](#compatibility-matrix)
[![Rust](https://img.shields.io/badge/Rust-1.80%2B-orange.svg)](Cargo.toml)

**English** | [简体中文](README.zh-CN.md)

</div>

---

## Why LeonidaSub?

External subtitle overlays capture desktop audio and run continuous acoustic fingerprinting against multi-gigabyte index blobs, introducing latency, heavy CPU load, and false matches during gunfights or engine noise.

**LeonidaSub** runs natively as a single Rust `.asi` plugin inside the game process, reading active radio tracks, playback clocks, speaking pedestrians' 3D head bones, and police dispatch queues directly from memory via 14 unique AOB anchors.

| Aspect | Audio-Fingerprinting Overlays | **LeonidaSub (Native `.asi`)** |
| --- | --- | --- |
| Identification Latency | 1 – 3 seconds (breaks during gunfire/explosions) | **0 ms** (lock-free memory direct read) |
| Runtime CPU Overhead | 15 – 30% CPU + continuous audio capture | **~0.02 ms / tick** (256-slot `VirtualQuery` cache) |
| Subtitle Data Download | ~2.1 GB (mostly `.npy`/`.bin` fingerprints) | **~30 MB** (3-ch) / **~165 MB** (all 4-ch via HTTP Range) |
| 3D Pedestrian Subtitles | Bottom screen text only (unknown speaker) | **144 Hz GPU-interpolated 3D overhead text** (`SKEL_Head`) |
| Police Dispatch RAM | ~3 GB (in-memory fingerprint index) | **~17 MB** (on-demand B-tree SQLite across 1.11M entries) |
| HDR10 & DLSS 4x MFG | Can disrupt MPO / Frame Gen pacing | **MPO BGRA8 / scRGB FP16**, zero `g_AudioScriptLock` stalls |

---

## Core Features

1. **Car Radio & Synchronized Bilingual Lyrics (Music + Talk/News/Ads)**
   - Reads the active `audRadioTrackSlot` directly via lock-free `g_RadioManager` + `g_RadioClockMgr_slot` (0.01s playhead accuracy), gated strictly on vehicle radio power (`+0x3D7`) and playing state (`+0x94 == 2`) so lyrics never appear when the engine or radio is off.
   - Right-side scrolling bilingual lyrics panel with equalizer header (`798` tracks / `32,172` cues).
   - Borderless bottom captions for talk shows, podcasts, news, DJ banter, and ads (`5,109` tracks / `33,728` cues), styled to match GTA VI native subtitles with automatic garbled-speaker sanitization.
2. **Minimalist GTA VI Native-Style 3D Overhead NPC Subtitles**
   - Queries `g_PedSpatialGrid` (`FindPedsInSphere`) and projects speaking pedestrians' real `SKEL_Head` bone (`idx 218`) to screen space every game frame (`35,485` tracks / `82,134` cues).
   - Pure text + soft outline/drop shadow (no boxes or badges), following GTA VI's `small` / `medium` / `large` subtitle scale with 2D anti-overlap avoiding the center crosshair and bottom official story subtitles.
   - Each speaker renders onto a cached compact `IDCompositionSurface` driven by C0-continuous **144 Hz GPU `IDCompositionAnimation`** ramps in `dwm.exe` without redrawing the 4K main canvas.
3. **Police Scanner Radio & Top-Left Tactical Dispatch Card**
   - Reads lock-free `GetPedWantedLevel` and `g_PoliceScanner` phrases against an on-demand B-tree index covering **1,112,690** dispatch lines and structured `police-metadata.sqlite` annotations (~450 ms total 4-channel startup).
   - Drives a clean-room 13-domain tactical state machine: visual lock/lost rail, mobility/vehicle class, location, threat tags, suspect clothing color swatches, reinforcement countdowns, transient red major-event banners, and instant clear at 0 stars.
4. **Click-Through, Pause-Safe & Hot-Reloadable Overlay**
   - Creates a non-topmost `WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOREDIRECTIONBITMAP` window on the game's own 120 Hz UI thread (`user32.dll!DefWindowProcW`), preventing both pause-menu hangs and desktop click interception while remaining 100% safe across ViceHook `Insert` plugin reloads.

---

## 60-Second Installation

1. **Download** `LeonidaSub-windows-x64.zip` from [GitHub Releases](https://github.com/Rakanrkk/LeonidaSub/releases).
2. **Extract** all files directly into your GTA VI compatibility layer's `mods/` directory (e.g. `GTA6PC/Larp/mods/` or `mods/`).
3. **Install pure subtitles (one click)**: double-click **`install-subtitles.bat`** inside `mods/`.
   - Choose **`[1]` Full 4-Channel** (Music + Radio + NPC + Police, ~165 MB download) or **`[2]` Fast 3-Channel** (Music + Radio + NPC, ~30 MB download).
   - `leonidasub-pack.exe` fetches only the SQLite subtitle & metadata files from upstream GitHub Releases via HTTP Range requests, skipping ~1.9 GB of audio fingerprints automatically.
4. **Launch GTA VI** — LeonidaSub loads automatically via ViceHook.
5. **Updating later (one click)**: double-click **`update-leonidasub.bat`** inside `mods/` (or run `leonidasub-pack.exe update`). It verifies `SHA256SUMS.txt`, atomically updates `LeonidaSub.asi` (even while GTA VI is running — press `Insert` to hot-reload), and preserves your `LeonidaSub.toml` and `LeonidaSub/db/`.

> Already have a local `GameSubOverlay` database folder? Strip out the redundant audio fingerprints instead of downloading:
> ```powershell
> leonidasub-pack.exe strip path\to\GameSub mods\LeonidaSub\db
> ```

Expected layout after setup:

```text
mods/
├── LeonidaSub.asi
├── LeonidaSub.toml
├── leonidasub-pack.exe
├── install-subtitles.bat
├── update-leonidasub.bat
└── LeonidaSub/
    └── db/
        ├── music/
        ├── radio/
        ├── npc/
        └── police/
```

---

## Compatibility Matrix

| Component | Supported |
| --- | --- |
| Game Build | GTA VI Xbox Series `1.0.2.1` (PE timestamp `1794606036`) |
| PC Compatibility Layers | VODKA, LarpCity (`larp`), Darner, VIctory |
| Script Hook ABI | ViceHook `0.3.x` / `0.9.0+` (zero `.lib`, dynamic `GetProcAddress`) |
| Display & Upscalers | 1080p–4K, SDR & HDR10 (MPO `BGRA8` / `FP16 scRGB`), DLSS 4x MFG, RenoDX |

---

## Hotkeys & Configuration

All defaults avoid `F1`–`F12`, `Alt`, `[`, `]`, and `` ` `` used by VODKA, Kerosene, and ViceHook.

| Hotkey | Action |
| --- | --- |
| `PageUp` | Toggle overlay visibility |
| `PageDown` | Cycle display mode (`target_only` ↔ `bilingual`) for radio, NPC, and police |
| `End` | Toggle full 4-channel layout preview |
| `Pause` | Write one-shot memory diagnostic dump to `LeonidaSub.probe.log` |
| `Insert` | ViceHook plugin hot-reload |

Edit `mods/LeonidaSub.toml` (see [LeonidaSub.example.toml](LeonidaSub.example.toml)) — changes hot-reload automatically within 1 second:

- `general.language`: `"zh-Hans"`, `"zh-Hant"`, or any installed `subtitles.<lang>.sqlite` code.
- `render.hdr_white_level`: `{ mode = "auto" }` (MPO `BGRA8`, OS SDR white) or `{ mode = "fixed_nits", nits = 500.0 }` (`FP16 scRGB` matching RenoDX paper white).
- `music.display` / `radio.display` / `npc.display` / `police.display`: `"off"`, `"target_only"`, `"source_only"`, `"bilingual"`.
- `npc.native_subtitle_size`: `"small"`, `"medium"`, or `"large"` (mirrors GTA VI native subtitle size presets).

---

## Architecture

```mermaid
flowchart LR
    MEM["GTA VI 1.0.2.1 Memory<br/>14 Unique AOB Anchors<br/>(Lock-Free + 256-Slot Page Cache)"] --> ASI["leonida-asi<br/>Dual-Rate Script Loop<br/>40 Hz Bones · 12.5 Hz Discovery"]
    DB["leonida-db<br/>Zero-Fingerprint SQLite<br/>Music · Radio · NPC · 1.11M Police"] --> ASI
    ASI --> SNAP["leonida-core<br/>HudSnapshot & Hot-Reload TOML"]
    SNAP --> HUD["leonida-render (4K SwapChain)<br/>Lyrics · Radio · Police Card"]
    SNAP --> OV["leonida-render (4x DComp Surfaces)<br/>144 Hz C0 GPU Overhead Visuals"]
```

Workspace crates:
- `crates/leonida-core`: Config schema, hot watcher, snapshot contracts, JOAAT hashing.
- `crates/leonida-db`: Pure-subtitle SQLite indexes, on-demand 1.11M police resolver, 13-domain `PoliceDispatchFsm`.
- `crates/leonida-vicehook`: Dynamic `ViceHook.dll` ABI loader, RAGE 9 16-byte `Entity`/`Vector3` bindings, cached PE/AOB memory reader.
- `crates/leonida-render`: DirectComposition + Direct2D 1.1 + DirectWrite HDR10/SDR renderer + standalone `leonida-preview` smoke binary.
- `crates/leonida-asi`: Single-file `cdylib` (`LeonidaSub.asi`) runtime host.
- `crates/leonida-pack`: Standalone `leonidasub-pack.exe` CLI (`fetch`, `inspect`, `strip`).

---

## Roadmap

See [ROADMAP.md](ROADMAP.md) for the full v0.2+ plan, including:
1. Smoothness & performance optimization
2. Codebase refactoring & architectural cleanup
3. Bug fixes & station/scanner edge-case hardening
4. Audibility-based overhead subtitle filtering (hide inaudible speakers; show all audible ones)
5. Full in-game UI/UX configuration & control panel
6. End-to-end display pipeline universality & elegance audit

---

## Building from Source

Requires Rust `1.80+` (stable) on Windows x64:

```powershell
cargo test --workspace
cargo build --release -p leonida-asi -p leonida-pack -p leonida-render
```

Rename `target/release/LeonidaSub.dll` to `LeonidaSub.asi`. To verify the real 4-channel database integration test locally, set `LEONIDASUB_TEST_DB_DIR` to your local `db/` folder before running `cargo test`.

---

## License & Acknowledgments

- **LeonidaSub**: [MIT License](LICENSE)
- **ViceHook** ([`0x000NULL/vicehook`](https://github.com/0x000NULL/vicehook)): MIT License
- **GTA VI NativeDB** (via ViceHook): CC BY 4.0
- **Community Subtitle Datasets & HUD Inspiration**: [`liusihang/Veyra-LocalizationPlus`](https://github.com/liusihang/Veyra-LocalizationPlus) & [`liusihang/GTAVI-LocalizationPlus-Translations`](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations) (external runtime SQLite subtitle data; LeonidaSub is an independent clean-room MIT implementation)

See [NOTICE.md](NOTICE.md) for complete third-party notices.
