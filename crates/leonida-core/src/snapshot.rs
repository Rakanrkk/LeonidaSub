use serde::{Deserialize, Serialize};

/// Mirrors GTA VI in-game Subtitle Size accessibility setting.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NativeSubtitleSize {
    Small,
    #[default]
    Medium,
    Large,
    /// Custom or unknown value mapped to an explicit scale factor.
    Custom(u8),
}

impl NativeSubtitleSize {
    /// Returns font-size multiplier aligned with GTA VI native subtitle presets.
    pub fn scale_factor(self) -> f32 {
        match self {
            Self::Small => 0.85,
            Self::Medium => 1.00,
            Self::Large => 1.22,
            Self::Custom(v) => (0.75 + (v as f32) * 0.12).clamp(0.70, 1.60),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubtitleCue {
    pub start_sec: f32,
    pub end_sec: f32,
    pub source: String,
    pub translated: String,
    pub speaker: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LyricsLine {
    pub index: usize,
    pub start_sec: f32,
    pub end_sec: f32,
    pub source: String,
    pub translated: String,
    pub is_active: bool,
    /// Progress within the active line (0.0..=1.0) for optional smooth sweep/scroll.
    pub progress: f32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LyricsPanelState {
    pub visible: bool,
    pub station_name: String,
    pub track_title: String,
    pub artist: String,
    pub position_sec: f32,
    pub duration_sec: f32,
    pub active_index: Option<usize>,
    pub lines: Vec<LyricsLine>,
    /// Overall panel opacity (0.0..=1.0) for smooth enter/exit fade.
    pub alpha: f32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RadioCaptionState {
    pub visible: bool,
    pub station_name: String,
    pub program_name: String,
    pub speaker: Option<String>,
    pub source: String,
    pub translated: String,
    pub alpha: f32,
}

/// Minimalist native GTA VI styled 3D overhead pedestrian subtitle.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OverheadCaption {
    /// Stable entity handle or hashed speaker ID for smooth fade/position tracking.
    pub entity_id: u32,
    /// Normalized screen X in [0.0, 1.0].
    pub screen_x: f32,
    /// Normalized screen Y in [0.0, 1.0] (head anchor point).
    pub screen_y: f32,
    /// World distance from active camera in meters.
    pub distance_m: f32,
    /// Distance-based scale multiplier (near = 1.0, far tapers smoothly).
    pub distance_scale: f32,
    /// Combined fade opacity (fade-in/out * distance fade) in [0.0, 1.0].
    pub alpha: f32,
    pub source: String,
    pub translated: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PoliceVisualState {
    #[default]
    None,
    VisualConfirmed,
    VisualLost,
    Searching,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ClothingSnapshot {
    pub top: Option<String>,
    pub top_color_hex: Option<u32>,
    pub bottom: Option<String>,
    pub bottom_color_hex: Option<u32>,
    pub full_body: Option<String>,
    pub headgear: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PoliceSuspectCard {
    pub label: String,
    pub appearance: String,
    pub clothing: ClothingSnapshot,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DeploymentItem {
    pub unit_label: String,
    pub stage_label: String,
    pub direction: Option<String>,
    #[serde(default)]
    pub age_sec: f32,
    pub remaining_sec: f32,
    pub is_urgent: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MajorEventBanner {
    pub visible: bool,
    pub title: String,
    pub detail: String,
    pub alpha: f32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PoliceHudState {
    pub visible: bool,
    pub wanted_level: u8,
    pub visual_state: PoliceVisualState,
    pub visual_headline: String,
    pub visual_age_sec: f32,
    #[serde(default)]
    pub report_age_sec: f32,
    pub mobility_text: Option<String>,
    #[serde(default)]
    pub mobility_age_sec: f32,
    pub location_text: Option<String>,
    pub location_age_sec: f32,
    #[serde(default)]
    pub tracker_text: Option<String>,
    #[serde(default)]
    pub tracker_age_sec: f32,
    pub threat_tags: Vec<String>,
    pub suspects_count_label: Option<String>,
    pub suspects: Vec<PoliceSuspectCard>,
    pub deployments: Vec<DeploymentItem>,
    pub major_event: MajorEventBanner,
    pub caption_source: String,
    pub caption_translated: String,
    pub caption_visible: bool,
    pub card_alpha: f32,
    pub caption_alpha: f32,
}

impl PoliceHudState {
    pub fn has_sighting(&self) -> bool {
        match self.visual_state {
            PoliceVisualState::VisualConfirmed | PoliceVisualState::VisualLost => true,
            PoliceVisualState::Searching => !self.visual_headline.trim().is_empty(),
            PoliceVisualState::None => false,
        }
    }

    pub fn has_dispatch_facts(&self) -> bool {
        self.has_sighting()
            || [
                &self.location_text,
                &self.mobility_text,
                &self.tracker_text,
                &self.suspects_count_label,
            ]
            .into_iter()
            .any(|s| s.as_ref().is_some_and(|t| !t.trim().is_empty()))
            || self.threat_tags.iter().any(|t| !t.trim().is_empty())
            || !self.suspects.is_empty()
            || !self.deployments.is_empty()
    }
}

/// Frame shared by the live script loop and the standalone preview.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct HudSnapshot {
    #[serde(skip)]
    pub layout_cursor: Option<(f32, f32)>,
    #[serde(skip)]
    pub settings: Option<crate::panel::PanelView>,
    /// Monotonic frame/tick counter.
    pub revision: u64,
    /// Master visibility toggle (user hotkey / pause / unfocused).
    pub visible: bool,
    /// Native GTA VI in-game Subtitle Size setting.
    pub native_subtitle_size: NativeSubtitleSize,
    pub lyrics: LyricsPanelState,
    pub radio_caption: RadioCaptionState,
    pub overhead_captions: Vec<OverheadCaption>,
    pub police: PoliceHudState,
    /// Optional subtle M0 diagnostic telemetry line (disabled in normal play).
    pub probe_status: Option<String>,
}
