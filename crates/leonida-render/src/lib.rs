//! Hardware-accelerated DirectComposition + Direct2D/DirectWrite HDR10/SDR subtitle renderer.

pub mod dcomp;
pub mod hdr;
pub mod host;
pub mod inline;
pub mod layered;
mod layout;
pub mod lyrics;
pub mod overhead;
pub mod police;
pub mod radio;
mod settings;
pub mod text;
pub mod vicehook_backend;

pub use hdr::{compute_white_scale, resolve_paper_white_nits, srgb_to_linear, DisplayColorInfo};
pub use host::{OverlayHost, OverlayHostOptions, OverlayInitReport};
pub use inline::{
    cancel_pending_game_thread_hook, emergency_hide_overlay_hwnd, GameThreadHwndSpawner,
    InlineOverlay, SpawnerPoll,
};
pub use overhead::{
    compute_overhead_font_px, solve_overhead_layout, OverheadAnimator, OverheadBoxInput,
    PlacedOverheadBox, ScreenRect,
};
pub use vicehook_backend::{
    backend_fallback_chain, resolve_auto_backend, EnvironmentProbe, VicehookRenderer,
    VicehookTextureOps,
};
