# Changelog

## v0.1.1 (2026-12-14)

### Rendering & UX
- **Native 120/144/240 Hz Hardware Scrolling Lyrics**: Decoupled the right-side car lyrics panel into an independent DirectComposition visual subtree (`chrome_visual` + hardware-clipped `viewport_visual` + 9 per-line `IDCompositionSurface` slots) driven by Cubic Ease-Out `IDCompositionAnimation` ramps (0.36s standard, 0.26s rapid-fire) with right-edge scale anchoring and zero 4K main swapchain redraws during playback.
- **Zero-Overlap Multi-Line Lyrics Layout**: Replaced fixed row spacing with DirectWrite measured-height cumulative stacking (`solve_lyrics_layout`), supporting 2–3 line wrapped bilingual active stanzas and wrapped neighbor lines with guaranteed vertical breathing gaps.
- **Native Radio Speaker Outline**: Fixed DirectWrite `SetDrawingEffect` order so speaker prefixes retain full dark outline contrast over bright daylight skies.
- **DPI & Z-Order Fixes**: Scoped `DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2` around all `SetWindowPos` / `CreateWindowExW` calls (fixing 150% DPI window blowup) and enforced `HWND_TOPMOST` strictly while the game is foreground with active content, immediately demoting to `HWND_NOTOPMOST` + `SW_HIDE` on focus loss, `Win` key, or `Alt+Tab`.

### Stability & Runtime Engine
- **Eliminated Pause/Alt-Tab `Application Hang` & Duplicate Loads**: Fixed `SetWindowsHookExW(WH_GETMESSAGE)` to pass `hMod = None` per Win32 same-process hook rules, added non-blocking multi-frame `GameThreadHwndSpawner` retry (never falling back to script-thread HWNDs), and added a process-wide Win32 named semaphore single-instance guard (`Local\LeonidaSub_Singleton_<pid>`).
- **Fixed Overhead Caption Freeze & NPC Line Matching**: Fixed `IDCompositionSurface::EndDraw` COM release order so grow-only overhead surfaces redraw cleanly across consecutive lines; removed the `small_vars` heuristic that biased matches toward `_01`, dereferenced `audSpeechSound` (`*(act + 0x1C8)`, `+0x1C0`, `+0xD00..+0xE20`), gated playback on `state == 5`, excluded scripted story dialogue bit `0x4`, added teleport `> 50 m` pointer invalidation, and prevented post-duration cue snap-back.
- **M1 / M3 Hardening**: Hid car lyrics/radio captions during cutscenes (`!is_gameplay_cam_rendering`), fixed M3 2-star+ multi-report oscillation via active `(rep, wave_id)` set tracking, and fixed `prev_wanted` / `prev_police_count` tracking.
- **Memory & Window Safety**: Switched `anchors.rs` to safe `PeImageBounds::text_slice()`, removed `PAGE_EXECUTE` from readable mask with 4s VQ TTL, prioritized `sgaWindowClass` while excluding `ConsoleWindowClass`, and wired `HotkeysConfig.reload_config_vk`.

### Packaging & Self-Updater
- **Fixed `update-leonidasub.bat` Argument Quoting**: Stripped trailing `\` from `%~dp0` before passing `"%SCRIPT_DIR%"`.
- **Rate-Limit-Proof Self-Updater & Strict Verification**: Added automatic `github.com/.../releases/latest` 302 redirect fallback when unauthenticated `api.github.com` hits HTTP 403, enforced mandatory SHA-256 verification (BOM/blank-line safe), checked ZIP offsets, semver no-downgrade comparison, HTTP 206 verification in `fetch`, and atomic `.part` swap with RAII cleanup.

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
