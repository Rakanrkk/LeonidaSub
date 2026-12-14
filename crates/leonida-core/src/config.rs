use crate::snapshot::NativeSubtitleSize;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChannelDisplayMode {
    Off,
    TargetOnly,
    SourceOnly,
    Bilingual,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OverlayAnchor {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    AboveMinimap,
    BelowWanted,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "mode", content = "nits", rename_all = "snake_case")]
pub enum HdrWhiteLevelMode {
    /// Follow Windows DISPLAYCONFIG_SDR_WHITE_LEVEL automatically.
    #[default]
    Auto,
    /// Fixed paper white in nits (e.g. 500.0 to match RenoDX renodx_paper_white=500).
    FixedNits(f32),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct GeneralConfig {
    /// Preferred target language code (matches `subtitles.<lang>.sqlite`, e.g. "zh-Hans", "zh-Hant", "en").
    pub language: String,
    /// Optional explicit directory containing `music/`, `radio/`, `npc/`, `police/`.
    /// When None, auto-discovers relative to ASI directory and sibling `tools/GameSubOverlay/db/GameSub`.
    pub db_dir: Option<PathBuf>,
    /// Enable M0 live probe logging to `LeonidaSub.probe.log`.
    pub probe_mode: bool,
    /// Hide overlay when game window is not focused/visible.
    pub hide_when_unfocused: bool,
}

impl Default for GeneralConfig {
    fn default() -> Self {
        Self {
            language: "zh-Hans".to_string(),
            db_dir: None,
            probe_mode: false,
            hide_when_unfocused: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct RenderConfig {
    /// HDR10 scRGB white level strategy.
    pub hdr_white_level: HdrWhiteLevelMode,
    /// Global UI scale multiplier (1.0 = native 4K/DPI scaled reference).
    pub ui_scale: f32,
    /// Global overlay opacity multiplier (0.0..=1.0).
    pub opacity: f32,
    /// Optional custom font path (`.ttf`/`.otf`) for GTA VI native subtitle styling.
    pub native_font_path: Option<PathBuf>,
    /// Preferred font family name for native GTA VI subtitle style (NPC overhead).
    pub native_font_family: Option<String>,
    /// Preferred font family name for HUD panels (radio lyrics / police card).
    pub ui_font_family: Option<String>,
    /// Target max overlay refresh rate in Hz (0 = match DWM composition rate).
    pub max_fps: u32,
}

impl Default for RenderConfig {
    fn default() -> Self {
        Self {
            hdr_white_level: HdrWhiteLevelMode::Auto,
            ui_scale: 1.0,
            opacity: 1.0,
            native_font_path: None,
            native_font_family: None,
            ui_font_family: None,
            max_fps: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct MusicLyricsConfig {
    pub display: ChannelDisplayMode,
    pub max_visible_lines: usize,
    pub right_margin_px: f32,
    pub width_px: f32,
    pub show_header_card: bool,
}

impl Default for MusicLyricsConfig {
    fn default() -> Self {
        Self {
            display: ChannelDisplayMode::Bilingual,
            max_visible_lines: 5,
            right_margin_px: 36.0,
            width_px: 440.0,
            show_header_card: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct RadioCaptionConfig {
    pub display: ChannelDisplayMode,
    pub bottom_margin_px: f32,
    pub max_width_px: f32,
}

impl Default for RadioCaptionConfig {
    fn default() -> Self {
        Self {
            display: ChannelDisplayMode::TargetOnly,
            bottom_margin_px: 130.0,
            max_width_px: 920.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct NpcOverheadConfig {
    pub display: ChannelDisplayMode,
    /// Native GTA VI subtitle size preset (`small`, `medium`, `large`) mirrored by overhead text.
    pub native_subtitle_size: NativeSubtitleSize,
    /// Automatically scale base font size from GTA VI native Subtitle Size preset.
    pub follow_native_subtitle_size: bool,
    /// Additional user scale multiplier on top of native subtitle size.
    pub scale_multiplier: f32,
    /// Max world distance in meters to display overhead text.
    pub max_distance_m: f32,
    /// Distance at which fade-out begins in meters.
    pub fade_start_distance_m: f32,
    /// Hide overhead text when line-of-sight is blocked.
    pub require_line_of_sight: bool,
    /// Maximum simultaneous overhead speakers shown on screen.
    pub max_simultaneous: usize,
    /// Fade-in duration in milliseconds.
    pub fade_in_ms: u32,
    /// Fade-out duration in milliseconds.
    pub fade_out_ms: u32,
    /// Vertical world offset above `SKEL_Head` bone in meters.
    pub head_z_offset_m: f32,
}

impl Default for NpcOverheadConfig {
    fn default() -> Self {
        Self {
            display: ChannelDisplayMode::TargetOnly,
            native_subtitle_size: NativeSubtitleSize::Medium,
            follow_native_subtitle_size: true,
            scale_multiplier: 1.0,
            max_distance_m: 22.0,
            fade_start_distance_m: 15.0,
            require_line_of_sight: true,
            max_simultaneous: 4,
            fade_in_ms: 160,
            fade_out_ms: 280,
            head_z_offset_m: 0.34,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PoliceLayoutConfig {
    pub display: ChannelDisplayMode,
    pub show_caption: bool,
    pub caption_bottom_margin_px: f32,
    pub show_status_card: bool,
    pub show_major_event_banner: bool,
    pub anchor: OverlayAnchor,
    pub fact_expire_sec: f32,
    pub status_idle_timeout_sec: f32,
    pub major_event_duration_sec: f32,
    pub deployment_duration_sec: f32,
}

impl Default for PoliceLayoutConfig {
    fn default() -> Self {
        Self {
            display: ChannelDisplayMode::TargetOnly,
            show_caption: true,
            caption_bottom_margin_px: 12.0,
            show_status_card: true,
            show_major_event_banner: true,
            anchor: OverlayAnchor::TopLeft,
            fact_expire_sec: 45.0,
            status_idle_timeout_sec: 30.0,
            major_event_duration_sec: 6.5,
            deployment_duration_sec: 20.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct HotkeysConfig {
    /// Require Alt modifier for hotkeys (default: false; Alt is bound to RightStickMouse in VODKA).
    pub require_alt: bool,
    /// Virtual-Key code to toggle entire overlay (default: PageUp = 0x21).
    pub toggle_overlay_vk: u32,
    /// Virtual-Key code to cycle bilingual mode (default: PageDown = 0x22).
    pub cycle_bilingual_vk: u32,
    /// Virtual-Key code to toggle visual layout preview (default: End = 0x23).
    pub preview_vk: u32,
    /// Virtual-Key code to trigger a manual probe dump (default: Pause = 0x13).
    pub probe_dump_vk: u32,
    /// Virtual-Key code to force config reload (default: 0 = disabled, automatic mtime reload).
    pub reload_config_vk: u32,
}

impl Default for HotkeysConfig {
    fn default() -> Self {
        Self {
            require_alt: false,
            toggle_overlay_vk: 0x21,
            cycle_bilingual_vk: 0x22,
            preview_vk: 0x23,
            probe_dump_vk: 0x13,
            reload_config_vk: 0,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct LeonidaConfig {
    pub general: GeneralConfig,
    pub render: RenderConfig,
    pub music: MusicLyricsConfig,
    pub radio: RadioCaptionConfig,
    pub npc: NpcOverheadConfig,
    pub police: PoliceLayoutConfig,
    pub hotkeys: HotkeysConfig,
}

impl LeonidaConfig {
    pub fn load_or_default(path: &Path) -> Result<Self> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let text = std::fs::read_to_string(path)?;
        let cfg: Self = toml::from_str(&text)?;
        Ok(cfg)
    }

    pub fn save_default_if_missing(path: &Path) -> Result<bool> {
        if path.exists() {
            return Ok(false);
        }
        let rendered = toml::to_string_pretty(&Self::default())?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(path, rendered)?;
        Ok(true)
    }

    /// Resolve external subtitle DB root directory with sensible fallback search.
    pub fn resolve_db_dir(&self, asi_dir: &Path) -> Option<PathBuf> {
        if let Some(ref explicit) = self.general.db_dir {
            if explicit.is_dir() {
                return Some(explicit.clone());
            }
        }
        let candidates = [
            asi_dir.join("LeonidaSub").join("db"),
            asi_dir.join("db"),
            asi_dir
                .parent()
                .map(|p| p.join("LeonidaSub").join("db"))
                .unwrap_or_default(),
            // Auto-compatibility with existing GameSubOverlay installation under GTA6PC/tools/
            asi_dir
                .parent()
                .and_then(|p| p.parent())
                .map(|p| p.join("tools").join("GameSubOverlay").join("db").join("GameSub"))
                .unwrap_or_default(),
        ];
        candidates.into_iter().find(|p| !p.as_os_str().is_empty() && p.is_dir())
    }
}

/// Lightweight mtime-based config watcher for lock-free hot reload.
#[derive(Debug)]
pub struct ConfigWatcher {
    path: PathBuf,
    last_mtime: Option<SystemTime>,
}

impl ConfigWatcher {
    pub fn new(path: PathBuf) -> Self {
        let last_mtime = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
        Self { path, last_mtime }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn poll_reload(&mut self) -> Option<LeonidaConfig> {
        let mtime = std::fs::metadata(&self.path).and_then(|m| m.modified()).ok()?;
        if self.last_mtime != Some(mtime) {
            self.last_mtime = Some(mtime);
            if let Ok(cfg) = LeonidaConfig::load_or_default(&self.path) {
                return Some(cfg);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_channels_and_language() {
        let cfg = LeonidaConfig::default();
        assert_eq!(cfg.general.language, "zh-Hans");
        assert_eq!(cfg.music.display, ChannelDisplayMode::Bilingual);
        assert_eq!(cfg.radio.display, ChannelDisplayMode::TargetOnly);
        assert_eq!(cfg.npc.display, ChannelDisplayMode::TargetOnly);
        assert_eq!(cfg.police.display, ChannelDisplayMode::TargetOnly);
        assert!(cfg.npc.follow_native_subtitle_size);
    }

    #[test]
    fn older_layouts_keep_the_independent_dispatch_line() {
        let cfg: LeonidaConfig = toml::from_str("[police]\nshow_status_card = false").unwrap();
        assert!(!cfg.police.show_status_card);
        assert!(cfg.police.show_caption);
        assert_eq!(cfg.police.caption_bottom_margin_px, 12.0);
    }

    #[test]
    fn roundtrip_toml_serialization() {
        let cfg = LeonidaConfig::default();
        let text = toml::to_string_pretty(&cfg).unwrap();
        let parsed: LeonidaConfig = toml::from_str(&text).unwrap();
        assert_eq!(parsed.music.max_visible_lines, cfg.music.max_visible_lines);
        assert_eq!(parsed.police.anchor, OverlayAnchor::TopLeft);
    }
}
