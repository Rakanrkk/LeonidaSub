//! Pure-subtitle zero-fingerprint SQLite loader & multi-language index.

pub mod music;
pub mod npc;
pub mod police;
pub mod police_fsm;
pub mod radio;

use anyhow::Result;
use leonida_core::joaat;
use std::collections::{BTreeMap, BTreeSet};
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
    pub channel_languages: BTreeMap<&'static str, String>,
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
        let mut all = BTreeSet::new();
        let mut channel_languages = BTreeMap::new();
        for (name, prefix) in CHANNELS {
            let langs = languages_in(&db_root.join(name), prefix);
            if let Some(lang) = language_for(&langs, preferred_lang) {
                channel_languages.insert(name, lang.to_owned());
            }
            all.extend(langs);
        }
        let active_language = language_for(&all, preferred_lang)
            .unwrap_or(preferred_lang)
            .to_owned();
        let available_languages = all.into_iter().collect();
        let lang = |name: &str| {
            channel_languages
                .get(name)
                .map(String::as_str)
                .unwrap_or_default()
        };
        let music = MusicIndex::load(&db_root.join("music"), lang("music"))?;
        let radio = RadioIndex::load(&db_root.join("radio"), lang("radio"))?;
        let npc = NpcIndex::load(&db_root.join("npc"), lang("npc"))?;
        let police = PoliceIndex::load(&db_root.join("police"), lang("police"))?;

        let stats = DbLoadStats {
            active_language,
            available_languages,
            channel_languages,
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

const CHANNELS: [(&str, &str); 4] = [
    ("music", "subtitles."),
    ("radio", "subtitles."),
    ("npc", "subtitles."),
    ("police", "unified.subtitles."),
];

fn cue_database(path: &Path) -> Option<rusqlite::Connection> {
    let Ok(conn) =
        rusqlite::Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
    else {
        return None;
    };
    let _ = conn.busy_timeout(std::time::Duration::ZERO);
    conn.query_row(
        "SELECT audio_id, a, b, src, zh, speaker FROM subtitle_cue LIMIT 1",
        [],
        |row| {
            let id: String = row.get(0)?;
            let _: f64 = row.get(1)?;
            let _: f64 = row.get(2)?;
            Ok(!id.trim().is_empty())
        },
    )
    .ok()?
    .then_some(conn)
}

/// Check the subtitle schema and sample a cue without creating a missing file.
pub fn usable_cues(path: &Path) -> bool {
    cue_database(path).is_some()
}

/// Unified scanner packs also need the canonical source index.
pub fn usable_police_cues(path: &Path) -> bool {
    cue_database(path)
        .and_then(|conn| {
            conn.query_row(
                "SELECT canonical_source_id FROM subtitle_sources LIMIT 1",
                [],
                |r| r.get::<_, String>(0),
            )
            .ok()
        })
        .is_some_and(|s| !s.trim().is_empty())
}

fn languages_in(dir: &Path, prefix: &str) -> BTreeSet<String> {
    let valid: fn(&Path) -> bool =
        if prefix == "unified.subtitles." && police::legacy_catalog(dir).is_none() {
            usable_police_cues
        } else {
            usable_cues
        };
    let mut langs = BTreeSet::new();
    if let Ok(entries) = std::fs::read_dir(dir) {
        for item in entries.flatten() {
            let name = item.file_name();
            let Some(lang) = name
                .to_str()
                .and_then(|s| s.strip_prefix(prefix))
                .and_then(|s| s.strip_suffix(".sqlite"))
            else {
                continue;
            };
            if !lang.is_empty()
                && item
                    .metadata()
                    .is_ok_and(|info| info.is_file() && info.len() > 0)
                && valid(&item.path())
            {
                langs.insert(lang.to_owned());
            }
        }
    }
    langs
}

fn language_for<'a>(available: &'a BTreeSet<String>, preferred: &str) -> Option<&'a str> {
    fn family(tag: &str) -> &str {
        tag.split(['-', '_']).next().unwrap_or_default()
    }
    let preferred_family = family(preferred);
    available
        .iter()
        .find(|s| s.eq_ignore_ascii_case(preferred))
        .or_else(|| available.get("zh-Hans"))
        .or_else(|| {
            available
                .iter()
                .find(|s| family(s).eq_ignore_ascii_case(preferred_family))
        })
        .or_else(|| available.first())
        .map(String::as_str)
}

/// Return only languages backed by a readable subtitle table with at least one cue.
pub fn discover_languages(db_root: &Path) -> Vec<String> {
    CHANNELS
        .iter()
        .flat_map(|(name, prefix)| languages_in(&db_root.join(name), prefix))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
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
