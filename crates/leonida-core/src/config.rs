use crate::snapshot::NativeSubtitleSize;
use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::{self, Read, Write};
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
    /// Add detailed police diagnostics to the normal startup and event log.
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
    /// Paper white on HDR displays. SDR output keeps its normal white level.
    pub hdr_white_level: HdrWhiteLevelMode,
    /// UI scale relative to a 1920 × 1080 reference. The renderer uses 0.5–2.5.
    pub ui_scale: f32,
    /// Global overlay opacity multiplier (0.0..=1.0).
    pub opacity: f32,
    /// Custom .ttf/.otf for NPC, radio and dispatch captions. Reload the plugin to change fonts.
    pub native_font_path: Option<PathBuf>,
    /// Caption font family, overriding the first family in the custom file.
    pub native_font_family: Option<String>,
    /// Font for the police panel and CJK lyrics.
    pub ui_font_family: Option<String>,
    /// Standalone preview animation cap in Hz (0 selects 30). The ASI follows the game.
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
            show_header_card: false,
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
            bottom_margin_px: 142.0,
            max_width_px: 920.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct NpcOverheadConfig {
    pub display: ChannelDisplayMode,
    /// Manual size preset shared by radio, dispatch and optionally overhead captions.
    pub native_subtitle_size: NativeSubtitleSize,
    /// Apply the preset above to overhead captions.
    pub follow_native_subtitle_size: bool,
    /// Additional user scale multiplier on top of native subtitle size.
    pub scale_multiplier: f32,
    /// Max world distance in meters to display overhead text.
    pub max_distance_m: f32,
    /// Distance at which fade-out begins in meters.
    pub fade_start_distance_m: f32,
    /// Check visibility when the nearest-ped fallback has a native handle.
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
    /// Switch NPC, radio and police between target_only and bilingual.
    pub cycle_bilingual_vk: u32,
    /// Virtual-Key code to toggle visual layout preview (default: End = 0x23).
    pub preview_vk: u32,
    /// Virtual-Key code to trigger a manual probe dump (default: Pause = 0x13).
    pub probe_dump_vk: u32,
    /// Force a config and database reload (0 disables the shortcut).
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
        match read_snapshot(path) {
            Ok((_, text)) => Self::parse(&text),
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(err) => Err(err.into()),
        }
    }

    fn parse(text: &str) -> Result<Self> {
        let input = text.parse::<toml::Table>()?;
        let cfg: Self = input.clone().try_into()?;
        let fields = toml::Table::try_from(&cfg)?;
        ensure!(
            input.iter().any(|(section, options)| {
                let Some(known) = fields.get(section).and_then(toml::Value::as_table) else {
                    return false;
                };
                options
                    .as_table()
                    .is_some_and(|values| values.keys().any(|name| known.contains_key(name)))
            }),
            "no recognized configuration settings"
        );
        cfg.validate()?;
        Ok(cfg)
    }

    fn validate(&self) -> Result<()> {
        ensure!(
            !self.general.language.trim().is_empty(),
            "general.language cannot be blank"
        );
        if let Some(dir) = &self.general.db_dir {
            ensure!(
                !dir.as_os_str().is_empty(),
                "general.db_dir cannot be empty"
            );
        }
        if let HdrWhiteLevelMode::FixedNits(nits) = self.render.hdr_white_level {
            ensure!(
                nits.is_finite() && nits > 0.0,
                "render.hdr_white_level.nits must be finite and positive"
            );
        }
        ensure!(
            (0.0..=1.0).contains(&self.render.opacity),
            "render.opacity must be between 0 and 1"
        );
        ensure!(
            self.npc.head_z_offset_m.is_finite(),
            "npc.head_z_offset_m must be finite"
        );
        for (name, value) in [
            ("render.ui_scale", self.render.ui_scale),
            ("music.width_px", self.music.width_px),
            ("radio.max_width_px", self.radio.max_width_px),
            ("npc.scale_multiplier", self.npc.scale_multiplier),
        ] {
            ensure!(
                value.is_finite() && value > 0.0,
                "{name} must be finite and positive"
            );
        }
        for (name, value) in [
            ("music.right_margin_px", self.music.right_margin_px),
            ("radio.bottom_margin_px", self.radio.bottom_margin_px),
            ("npc.max_distance_m", self.npc.max_distance_m),
            ("npc.fade_start_distance_m", self.npc.fade_start_distance_m),
            (
                "police.caption_bottom_margin_px",
                self.police.caption_bottom_margin_px,
            ),
            ("police.fact_expire_sec", self.police.fact_expire_sec),
            (
                "police.status_idle_timeout_sec",
                self.police.status_idle_timeout_sec,
            ),
            (
                "police.major_event_duration_sec",
                self.police.major_event_duration_sec,
            ),
            (
                "police.deployment_duration_sec",
                self.police.deployment_duration_sec,
            ),
        ] {
            ensure!(
                value.is_finite() && value >= 0.0,
                "{name} must be finite and nonnegative"
            );
        }
        for (name, key) in [
            ("toggle_overlay_vk", self.hotkeys.toggle_overlay_vk),
            ("cycle_bilingual_vk", self.hotkeys.cycle_bilingual_vk),
            ("preview_vk", self.hotkeys.preview_vk),
            ("probe_dump_vk", self.hotkeys.probe_dump_vk),
            ("reload_config_vk", self.hotkeys.reload_config_vk),
        ] {
            ensure!(
                key <= 0xff,
                "hotkeys.{name} must be a Windows virtual-key code or 0"
            );
        }
        Ok(())
    }

    pub fn save_default_if_missing(path: &Path) -> Result<bool> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut file = match fs::File::create_new(path) {
            Ok(file) => file,
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => return Ok(false),
            Err(err) => return Err(err.into()),
        };
        file.write_all(include_bytes!("../../../LeonidaSub.example.toml"))?;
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
                .map(|p| {
                    p.join("tools")
                        .join("GameSubOverlay")
                        .join("db")
                        .join("GameSub")
                })
                .unwrap_or_default(),
        ];
        candidates
            .into_iter()
            .find(|p| !p.as_os_str().is_empty() && p.is_dir())
    }
}

type FileStamp = (SystemTime, u64);

fn file_stamp(path: &Path) -> io::Result<FileStamp> {
    let meta = fs::metadata(path)?;
    Ok((meta.modified()?, meta.len()))
}

fn read_snapshot(path: &Path) -> io::Result<(FileStamp, String)> {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // Defer until the writer closes, while still allowing atomic file replacement.
        const FILE_SHARE_READ: u32 = 1;
        const FILE_SHARE_DELETE: u32 = 4;
        options.share_mode(FILE_SHARE_READ | FILE_SHARE_DELETE);
    }
    let mut file = options.open(path)?;
    let meta = file.metadata()?;
    let stamp = (meta.modified()?, meta.len());
    let mut text = String::new();
    file.read_to_string(&mut text)?;
    if text.len() as u64 != stamp.1 || file_stamp(path)? != stamp {
        return Err(io::Error::new(
            io::ErrorKind::Interrupted,
            "configuration changed while reading",
        ));
    }
    Ok((stamp, text))
}

#[derive(Debug)]
pub struct ConfigWatcher {
    path: PathBuf,
    last_read: Option<FileStamp>,
}

impl ConfigWatcher {
    pub fn new(path: PathBuf) -> Self {
        let last_read = file_stamp(&path).ok();
        Self { path, last_read }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn reload(&mut self) -> Result<LeonidaConfig> {
        let (stamp, text) = read_snapshot(&self.path)?;
        let cfg = LeonidaConfig::parse(&text)?;
        self.last_read = Some(stamp);
        Ok(cfg)
    }

    pub fn poll_reload(&mut self) -> Option<LeonidaConfig> {
        let Ok(stamp) = file_stamp(&self.path) else {
            self.last_read = None;
            return None;
        };
        if self.last_read == Some(stamp) {
            return None;
        }
        self.reload().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXAMPLE: &str = include_str!("../../../LeonidaSub.example.toml");

    struct TestFile(PathBuf);

    impl TestFile {
        fn new() -> Self {
            use std::sync::atomic::{AtomicUsize, Ordering};
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            Self(std::env::temp_dir().join(format!(
                "LeonidaSub-config-{}-{}.toml",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            )))
        }
    }

    impl Drop for TestFile {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }

    #[test]
    fn default_channels_and_language() {
        let cfg = LeonidaConfig::default();
        assert_eq!(cfg.general.language, "zh-Hans");
        assert_eq!(cfg.music.display, ChannelDisplayMode::Bilingual);
        assert!(!cfg.music.show_header_card);
        assert_eq!(cfg.radio.display, ChannelDisplayMode::TargetOnly);
        assert_eq!(cfg.npc.display, ChannelDisplayMode::TargetOnly);
        assert_eq!(cfg.police.display, ChannelDisplayMode::TargetOnly);
        assert!(cfg.npc.follow_native_subtitle_size);
    }

    #[test]
    fn example_and_generated_config_match_every_default() {
        let tmp = TestFile::new();
        assert!(LeonidaConfig::save_default_if_missing(&tmp.0).unwrap());
        assert_eq!(fs::read_to_string(&tmp.0).unwrap(), EXAMPLE);
        let defaults = toml::Table::try_from(LeonidaConfig::default()).unwrap();
        let example = EXAMPLE.parse::<toml::Table>().unwrap();
        assert!(example.keys().eq(defaults.keys()));
        for (name, section) in &defaults {
            let actual = example[name].as_table().unwrap();
            assert!(
                actual.keys().eq(section.as_table().unwrap().keys()),
                "{name}"
            );
        }
        let loaded = LeonidaConfig::load_or_default(&tmp.0).unwrap();
        assert_eq!(toml::Table::try_from(loaded).unwrap(), defaults);
    }

    #[test]
    fn older_layouts_keep_user_choices_and_gain_the_independent_dispatch_line() {
        let tmp = TestFile::new();
        let legacy = r#"
            [radio]
            bottom_margin_px = 130.0
            display = "source_only"
            [npc]
            head_z_offset_m = -0.1
            [police]
            show_status_card = false
            anchor = "below_wanted"
            unknown_old_option = false
            [hotkeys]
            toggle_overlay_vk = 0
            [extra_section]
            custom = true
        "#;
        fs::write(&tmp.0, legacy).unwrap();
        assert!(!LeonidaConfig::save_default_if_missing(&tmp.0).unwrap());
        assert_eq!(fs::read_to_string(&tmp.0).unwrap(), legacy);
        let cfg = LeonidaConfig::load_or_default(&tmp.0).unwrap();
        assert_eq!(cfg.radio.bottom_margin_px, 130.0);
        assert_eq!(cfg.radio.display, ChannelDisplayMode::SourceOnly);
        assert_eq!(cfg.npc.head_z_offset_m, -0.1);
        assert_eq!(cfg.hotkeys.toggle_overlay_vk, 0);
        assert_eq!(cfg.police.anchor, OverlayAnchor::BelowWanted);
        assert!(!cfg.police.show_status_card);
        assert!(cfg.police.show_caption);
        assert_eq!(cfg.police.caption_bottom_margin_px, 12.0);
    }

    #[test]
    fn rejects_nonfinite_numbers_in_every_float_setting() {
        for (section, table) in EXAMPLE.parse::<toml::Table>().unwrap() {
            for (name, value) in table.as_table().unwrap() {
                if value.is_float() {
                    for bad in ["nan", "+inf", "-inf", "1e100"] {
                        let text = format!("[{section}]\n{name} = {bad}");
                        assert!(LeonidaConfig::parse(&text).is_err(), "{text}");
                    }
                }
            }
        }
        for nits in ["nan", "inf", "-inf", "0.0"] {
            let text =
                format!("[render]\nhdr_white_level = {{ mode = 'fixed_nits', nits = {nits} }}");
            assert!(LeonidaConfig::parse(&text).is_err(), "{text}");
        }
    }

    #[test]
    fn rejects_invalid_settings_without_imposing_screen_or_distance_limits() {
        for invalid in [
            "[general]\nlanguage = ' '",
            "[general]\ndb_dir = ''",
            "[render]\nopacity = 1.01",
            "[render]\nui_scale = 0",
            "[police]\nmajor_event_duration_sec = -1",
            "[npc]\nmax_distance_m = -1",
            "[hotkeys]\npreview_vk = 256",
        ] {
            assert!(LeonidaConfig::parse(invalid).is_err(), "{invalid}");
        }
        let valid = "[radio]\nmax_width_px = 4096.0\n[npc]\nmax_distance_m = 200.0\n[police]\nfact_expire_sec = 0.0";
        assert!(LeonidaConfig::parse(valid).is_ok());
    }

    #[test]
    fn failed_reads_keep_active_settings_and_retry_the_same_timestamp() {
        let tmp = TestFile::new();
        fs::write(&tmp.0, "[general]\nlanguage = 'zh-Hant'").unwrap();
        let mut watcher = ConfigWatcher::new(tmp.0.clone());
        let original = watcher.last_read;
        for bad in [
            "",
            "# writing...",
            "[police]",
            "[unknown]\nx = 1",
            "[npc]\ndisplay =",
            "[render]\nopacity = nan",
        ] {
            fs::write(&tmp.0, bad).unwrap();
            assert!(watcher.poll_reload().is_none(), "{bad}");
            assert!(watcher.reload().is_err(), "{bad}");
            assert_eq!(watcher.last_read, original);
        }
        let modified = file_stamp(&tmp.0).unwrap().0;
        let mut writer = fs::File::create(&tmp.0).unwrap();
        writer.write_all(b"[render]\nopacity = 0.5").unwrap();
        writer.set_modified(modified).unwrap();
        drop(writer);
        assert_eq!(watcher.poll_reload().unwrap().render.opacity, 0.5);
        assert!(watcher.poll_reload().is_none());
        fs::remove_file(&tmp.0).unwrap();
        assert!(watcher.reload().is_err());
        assert!(watcher.poll_reload().is_none());
        fs::write(&tmp.0, "[general]\nlanguage = 'zh-Hant'").unwrap();
        assert_eq!(watcher.reload().unwrap().general.language, "zh-Hant");
        assert!(watcher.poll_reload().is_none());
    }

    #[cfg(windows)]
    #[test]
    fn an_open_writer_cannot_publish_a_valid_but_truncated_prefix() {
        let tmp = TestFile::new();
        fs::write(&tmp.0, EXAMPLE).unwrap();
        let mut watcher = ConfigWatcher::new(tmp.0.clone());
        let mut writer = fs::File::create(&tmp.0).unwrap();
        writer
            .write_all(b"[general]\nlanguage = 'zh-Hant'\n")
            .unwrap();
        assert!(watcher.poll_reload().is_none());
        assert!(watcher.reload().is_err());
        writer.write_all(b"[police]\nshow_caption = false").unwrap();
        drop(writer);
        let cfg = watcher.poll_reload().unwrap();
        assert_eq!(cfg.general.language, "zh-Hant");
        assert!(!cfg.police.show_caption);
    }

    #[test]
    fn roundtrip_toml_serialization() {
        let cfg = LeonidaConfig::default();
        let text = toml::to_string_pretty(&cfg).unwrap();
        let parsed = LeonidaConfig::parse(&text).unwrap();
        assert_eq!(parsed.music.max_visible_lines, cfg.music.max_visible_lines);
        assert_eq!(parsed.police.anchor, OverlayAnchor::TopLeft);
    }
}
