# LeonidaSub Architecture & Design Spec

## Scope
Cross-layer native in-memory multi-channel subtitle `.asi` mod for GTA VI PC (`1.0.2.1`, PE timestamp `1794606036`), supporting ViceHook `0.3.x` and `0.9.0+` across VODKA, LarpCity, Darner, and VIctory.

## Clean-Room & Compliance Boundaries
- Repository license: MIT (`LICENSE`). NativeDB references: CC BY 4.0 (`NOTICE.md`).
- Zero copyrighted game files, fonts, audio, or third-party subtitle databases in repository.
- Zero GPL code copied from upstream projects (`Veyra-LocalizationPlus`, `GtaSub`). Visual design tokens for radio lyrics, radio captions, and police dispatch are faithfully recreated in original Rust Direct2D/DirectWrite code; NPC 3D overhead subtitles use an original ultra-minimal GTA VI native subtitle aesthetic.

## Crate Architecture
- `leonida-core`: Shared domain types, `HudSnapshot`, `LeonidaConfig` (`LeonidaSub.toml` + mtime hot reload), multi-language selection.
- `leonida-db`: Pure-subtitle zero-fingerprint SQLite loader (`rusqlite` bundled), multi-language auto-discovery (`subtitles.<lang>.sqlite`), compatible with existing `GameSubOverlay/db/GameSub/` directories without touching `.npy` or fingerprint tables.
- `leonida-vicehook`: Dynamic `GetModuleHandleW("ViceHook.dll")` + `GetProcAddress` FFI (hard dependency restricted to 0.3.x 28 core exports; 0.9.0+ probed dynamically), verified 1.0.2.1 Native hashes, RAGE `scrVector3` ABI, safe memory read & PE-scoped AOB scanner.
- `leonida-render`: Hardware-accelerated DirectComposition (`IDCompositionDevice` + `DXGI_ALPHA_MODE_PREMULTIPLIED`) + Direct2D 1.1 + DirectWrite overlay.
  - HDR10: `DXGI_FORMAT_R16G16B16A16_FLOAT` (`DXGI_COLOR_SPACE_RGB_FULL_G10_NONE_P709` scRGB) scaled by `paper_white_nits / 80.0` (aligns with RenoDX `renodx_paper_white` or Windows SDR white level).
  - SDR fallback: `DXGI_FORMAT_B8G8R8A8_UNORM`.
  - Immune to 4x Ada MFG frame-gen ghosting and RenoDX tonemapping.
  - Runtime GTA VI native font discovery + automatic scaling from native in-game Subtitle Size setting.
- `leonida-asi`: Single-file `cdylib` (`LeonidaSub.asi`) orchestrating script-thread memory/native polling, lock-free snapshot swap, and DComp render thread.
- `leonida-pack`: CLI tool (`leonidasub-pack`) for inspecting and stripping fingerprint tables into compact pure-subtitle packs.

## Default Language Display Policy
- Car music lyrics: bilingual (source + target) by default.
- Car radio programs (DJ/podcast/ads/news): target language only by default (bilingual configurable).
- NPC 3D overhead captions: target language only by default, text-only native GTA VI styling (no borders/bubbles, soft outline/shadow, fade in/out only), font & base size synced with GTA VI native subtitle settings (bilingual configurable).
- Police scanner captions: target language only by default (bilingual configurable), top-left 3-part layout (tactical status card + transient major event banner + scrolling caption strip).
