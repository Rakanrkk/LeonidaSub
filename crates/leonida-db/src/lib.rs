//! Pure-subtitle zero-fingerprint SQLite loader & multi-language index.

pub mod music;
pub mod npc;
pub mod police;
pub mod police_fsm;
pub mod radio;

use anyhow::Result;
use leonida_core::joaat;
use std::collections::BTreeSet;
use std::path::Path;
use std::time::Instant;

pub use music::{MusicIndex, MusicTrack};
pub use npc::{NpcIndex, NpcTrack};
pub use police::{PoliceIndex, PoliceTrack};
pub use police_fsm::PoliceDispatchFsm;
pub use radio::{RadioIndex, RadioTrack};

#[derive(Debug, Clone, Default)]
pub struct DbLoadStats {
    pub active_language: String,
    pub available_languages: Vec<String>,
    pub music_tracks: usize,
    pub music_cues: usize,
    pub radio_tracks: usize,
    pub radio_cues: usize,
    pub npc_tracks: usize,
    pub npc_cues: usize,
    pub police_loaded: bool,
    pub police_tracks: usize,
    pub police_cues: usize,
    pub load_ms: u64,
}

#[derive(Debug, Default)]
pub struct SubtitleDatabase {
    pub music: MusicIndex,
    pub radio: RadioIndex,
    pub npc: NpcIndex,
    pub police: PoliceIndex,
    pub stats: DbLoadStats,
}

impl SubtitleDatabase {
    /// Open a subtitle database directory, auto-discovering available languages
    /// and falling back gracefully if `preferred_lang` is absent.
    pub fn open(db_root: &Path, preferred_lang: &str) -> Result<Self> {
        let t0 = Instant::now();
        let available_languages = discover_languages(db_root);
        let active_language = if available_languages.iter().any(|l| l == preferred_lang) {
            preferred_lang.to_string()
        } else {
            available_languages
                .first()
                .cloned()
                .unwrap_or_else(|| preferred_lang.to_string())
        };

        let music = MusicIndex::load(&db_root.join("music"), &active_language)?;
        let radio = RadioIndex::load(&db_root.join("radio"), &active_language)?;
        let npc = NpcIndex::load(&db_root.join("npc"), &active_language)?;
        let police = PoliceIndex::load(&db_root.join("police"), &active_language)?;

        let stats = DbLoadStats {
            active_language,
            available_languages,
            music_tracks: music.tracks.len(),
            music_cues: music.cue_count,
            radio_tracks: radio.tracks.len(),
            radio_cues: radio.cue_count,
            npc_tracks: npc.tracks.len(),
            npc_cues: npc.cues_pool.len(),
            police_loaded: police.loaded,
            police_tracks: police.track_count(),
            police_cues: police.cue_count,
            load_ms: t0.elapsed().as_millis() as u64,
        };

        Ok(Self {
            music,
            radio,
            npc,
            police,
            stats,
        })
    }
}

/// Scan `music/`, `radio/`, `npc/`, and `police/` for `subtitles.<lang>.sqlite`
/// (or `unified.subtitles.<lang>.sqlite` in `police/`).
pub fn discover_languages(db_root: &Path) -> Vec<String> {
    let mut langs = BTreeSet::new();
    for (sub_dir, prefix) in [
        ("music", "subtitles."),
        ("radio", "subtitles."),
        ("npc", "subtitles."),
        ("police", "unified.subtitles."),
    ] {
        let dir = db_root.join(sub_dir);
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                if let Some(name) = entry.file_name().to_str() {
                    if let Some(rest) = name.strip_prefix(prefix) {
                        if let Some(lang) = rest.strip_suffix(".sqlite") {
                            if !lang.is_empty() {
                                langs.insert(lang.to_string());
                            }
                        }
                    }
                }
            }
        }
    }
    langs.into_iter().collect()
}

#[inline]
pub(crate) fn parse_hex_u32(s: &str) -> Option<u32> {
    let trimmed = s.trim().trim_start_matches("0x").trim_start_matches("0X");
    if trimmed.is_empty() {
        return None;
    }
    u32::from_str_radix(trimmed, 16).ok()
}

#[inline]
pub(crate) fn parse_bank_key(s: &str) -> Option<u64> {
    let trimmed = s.trim().trim_start_matches("0x").trim_start_matches("0X");
    if trimmed.is_empty() {
        return None;
    }
    u64::from_str_radix(trimmed, 16)
        .ok()
        .or_else(|| Some(joaat(s) as u64))
}
