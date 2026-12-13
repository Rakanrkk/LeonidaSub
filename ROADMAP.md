# LeonidaSub Roadmap

## v0.1.0 (Current Release)
- Lock-free in-memory direct reading across all 4 channels (Music, Radio, NPC Ambient Speech, Police Scanner) on GTA VI 1.0.2.1 via 14 unique AOB signatures.
- 144 Hz DirectComposition GPU-interpolated 3D overhead NPC captions (`SKEL_Head` bone projection) styled to match GTA VI native subtitles.
- Right-side scrolling bilingual music lyrics, native-style borderless radio captions, and top-left 3-part police tactical dispatch card backed by a 1.11M-row on-demand B-tree SQLite index.
- Game-UI-thread non-topmost click-through overlay (`WS_EX_LAYERED | WS_EX_TRANSPARENT`, SDR/HDR10 MPO & scRGB, DLSS 4x MFG compatible).
- One-click pure-subtitle fetcher (`leonidasub-pack fetch` via HTTP Range, skipping ~1.9 GB of audio fingerprints).

## Planned Milestones (v0.2+)

1. **Performance & Smoothness Optimization**
   - Further reduce per-frame projection and D2D/DWrite text-layout overhead, optimize DirectComposition animation timing against variable base framerates and 4x MFG pacing, and eliminate residual scheduler jitter.
2. **Codebase Architecture & Refactoring**
   - Clean up module boundaries between `probe.rs` runtime polling, memory anchors, and rendering pipelines; reduce state duplication and increase unit/integration test coverage.
3. **Bug Fixes & Edge-Case Hardening**
   - Expand verified station hash coverage across all 29 radio stations, harden radio/song boundary transitions and live police scanner phrase matching across wanted levels 1–5, and handle multi-monitor / resolution switches seamlessly.
4. **Audibility-Based Overhead Subtitle Filtering**
   - Refine 3D overhead NPC display logic around **audibility rather than strict visual line-of-sight**: hide speakers the player cannot actually hear (distance attenuation / occluded audio rooms / muted state), while displaying subtitles for all audible ambient speakers even when temporarily out of direct sightlines.
5. **Full In-Game UI/UX Configuration & Control Panel**
   - Build a complete interactive configuration UI (in-game menu or companion settings panel) for live adjustment of per-channel display modes, font sizes, margins, opacity, HDR paper-white nits, hotkeys, and language switching without manually editing `LeonidaSub.toml`.
6. **End-to-End Display Pipeline Audit & Generalization**
   - Review the entire data-to-render chain (memory polling → state snapshots → layout solving → HDR compositing) for cleanliness, cross-layer universality (VODKA / LarpCity / Darner / VIctory), and extensibility to future game builds and community language packs.
