//! Pure-subtitle zero-fingerprint SQLite loader & multi-language index.

pub mod music;
pub mod npc;
pub mod police;
pub mod police_fsm;
pub mod radio;

use anyhow::{Context, Result};
use leonida_core::i18n::Locale;
use leonida_core::{joaat, SubtitleCue};
use rusqlite::{Connection, OpenFlags};
use rustc_hash::FxHashMap;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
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
    pub channel_source_only: BTreeMap<&'static str, bool>,
    pub warnings: Vec<String>,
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
    pub fn open(db_root: &Path, preferred_lang: &str) -> Result<Self> {
        let t0 = Instant::now();
        let mut warnings = Vec::new();
        let mut channel_languages = BTreeMap::new();
        let mut channel_source_only = BTreeMap::new();
        let mut plans = BTreeMap::new();

        for spec in CHANNELS {
            let plan = resolve_channel_plan(db_root, spec, preferred_lang, &mut warnings);
            if let Some(ref lang) = plan.active_lang {
                channel_languages.insert(spec.name, lang.clone());
            }
            if plan.source_only {
                channel_source_only.insert(spec.name, true);
            }
            plans.insert(spec.name, plan);
        }

        let available_languages = discover_languages(db_root);
        let active_language = resolve_active_language(&available_languages, preferred_lang);

        let music = MusicIndex::load_with_plan(
            &db_root.join("music"),
            plans.get("music").context("missing music plan")?,
        )?;
        let radio = RadioIndex::load_with_plan(
            &db_root.join("radio"),
            plans.get("radio").context("missing radio plan")?,
        )?;
        let npc = NpcIndex::load_with_plan(
            &db_root.join("npc"),
            plans.get("npc").context("missing npc plan")?,
        )?;
        let police = PoliceIndex::load_with_plan(
            &db_root.join("police"),
            plans.get("police").context("missing police plan")?,
        )?;

        let stats = DbLoadStats {
            active_language,
            available_languages,
            channel_languages,
            channel_source_only,
            warnings,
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

    pub fn police_locale(&self, ui_lang: &str) -> Locale {
        Locale::resolve(&self.stats.active_language, ui_lang)
    }
}

#[derive(Debug, Clone, Copy)]
struct ChannelSpec {
    name: &'static str,
    resource_id: &'static str,
    legacy_prefix: &'static str,
}

const CHANNELS: [ChannelSpec; 4] = [
    ChannelSpec {
        name: "music",
        resource_id: "music",
        legacy_prefix: "subtitles.",
    },
    ChannelSpec {
        name: "radio",
        resource_id: "radio",
        legacy_prefix: "subtitles.",
    },
    ChannelSpec {
        name: "npc",
        resource_id: "npc",
        legacy_prefix: "subtitles.",
    },
    ChannelSpec {
        name: "police",
        resource_id: "police_unified",
        legacy_prefix: "unified.subtitles.",
    },
];

#[derive(Debug, Clone)]
pub(crate) struct SubtitlePackSource {
    pub path: PathBuf,
    pub translated_col: &'static str,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct ChannelLoadPlan {
    pub primary: Option<SubtitlePackSource>,
    pub baseline: Option<SubtitlePackSource>,
    pub source_only: bool,
    pub active_lang: Option<String>,
}

pub(crate) fn single_legacy_plan(path: PathBuf, require_sources: bool) -> ChannelLoadPlan {
    if !path.is_file() {
        return ChannelLoadPlan::default();
    }
    let Some(col) = inspect_pack(&path, None, require_sources, None) else {
        return ChannelLoadPlan::default();
    };
    ChannelLoadPlan {
        primary: Some(SubtitlePackSource {
            path,
            translated_col: col,
        }),
        baseline: None,
        source_only: false,
        active_lang: None,
    }
}

pub(crate) fn load_cues_from_plan(
    plan: &ChannelLoadPlan,
    sanitize_speaker: fn(Option<String>) -> Option<String>,
) -> Result<(FxHashMap<String, Vec<SubtitleCue>>, usize)> {
    let mut cues_by_audio: FxHashMap<String, Vec<SubtitleCue>> = FxHashMap::default();
    let mut cue_count = 0usize;

    if let Some(ref primary) = plan.primary {
        let count = read_cues_into(
            primary,
            plan.source_only,
            false,
            sanitize_speaker,
            &mut cues_by_audio,
        )?;
        cue_count += count;
    }

    if let Some(ref baseline) = plan.baseline {
        let same_file = plan
            .primary
            .as_ref()
            .is_some_and(|p| p.path == baseline.path);
        if !same_file {
            let count = read_cues_into(baseline, true, true, sanitize_speaker, &mut cues_by_audio)?;
            cue_count += count;
        }
    }

    Ok((cues_by_audio, cue_count))
}

fn read_cues_into(
    src: &SubtitlePackSource,
    clear_translated: bool,
    only_missing_audio: bool,
    sanitize_speaker: fn(Option<String>) -> Option<String>,
    out: &mut FxHashMap<String, Vec<SubtitleCue>>,
) -> Result<usize> {
    let conn = Connection::open_with_flags(&src.path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let sql = if clear_translated {
        "SELECT audio_id, a, b, COALESCE(src, ''), speaker FROM subtitle_cue ORDER BY audio_id, a"
            .to_owned()
    } else {
        format!(
            "SELECT audio_id, a, b, COALESCE(src, ''), COALESCE({}, ''), speaker FROM subtitle_cue ORDER BY audio_id, a",
            src.translated_col
        )
    };
    let mut stmt = conn.prepare_cached(&sql)?;
    let mut rows = stmt.query([])?;
    let mut added = 0usize;
    let existing_keys: std::collections::HashSet<String> = if only_missing_audio {
        out.keys().cloned().collect()
    } else {
        std::collections::HashSet::new()
    };

    while let Some(row) = rows.next()? {
        let audio_id: String = row.get(0)?;
        if only_missing_audio && existing_keys.contains(&audio_id) {
            continue;
        }
        let (translated, raw_speaker): (String, Option<String>) = if clear_translated {
            (String::new(), row.get(4)?)
        } else {
            (row.get(4)?, row.get(5)?)
        };
        let cue = SubtitleCue {
            start_sec: row.get::<_, f64>(1)? as f32,
            end_sec: row.get::<_, f64>(2)? as f32,
            source: row.get(3)?,
            translated,
            speaker: sanitize_speaker(raw_speaker),
        };
        out.entry(audio_id).or_default().push(cue);
        added += 1;
    }
    Ok(added)
}

fn detect_translated_column(conn: &Connection) -> Option<&'static str> {
    let mut stmt = conn
        .prepare("SELECT name FROM pragma_table_info('subtitle_cue')")
        .ok()?;
    let mut rows = stmt.query([]).ok()?;
    let mut has_zh = false;
    let mut has_target = false;
    while let Ok(Some(row)) = rows.next() {
        if let Ok(name) = row.get::<_, String>(0) {
            if name.eq_ignore_ascii_case("zh") {
                has_zh = true;
            } else if name.eq_ignore_ascii_case("target") {
                has_target = true;
            }
        }
    }
    if has_zh {
        Some("zh")
    } else if has_target {
        Some("target")
    } else {
        None
    }
}

fn inspect_pack(
    path: &Path,
    expected_resource_id: Option<&str>,
    require_sources: bool,
    warnings: Option<&mut Vec<String>>,
) -> Option<&'static str> {
    let meta = std::fs::metadata(path).ok();
    if !meta.is_some_and(|m| m.is_file() && m.len() > 0) {
        if let Some(w) = warnings {
            w.push(format!("skipped empty or missing pack: {}", path.display()));
        }
        return None;
    }
    let conn = match Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY) {
        Ok(c) => c,
        Err(err) => {
            if let Some(w) = warnings {
                w.push(format!(
                    "skipped unreadable sqlite {}: {err}",
                    path.display()
                ));
            }
            return None;
        }
    };
    let _ = conn.busy_timeout(std::time::Duration::ZERO);

    if let Some(expected) = expected_resource_id {
        let has_meta = conn
            .query_row(
                "SELECT 1 FROM sqlite_master WHERE type='table' AND name='meta'",
                [],
                |_| Ok(()),
            )
            .is_ok();
        if has_meta {
            if let Ok(actual) = conn.query_row(
                "SELECT value FROM meta WHERE key = 'resource_id'",
                [],
                |row| row.get::<_, String>(0),
            ) {
                if actual.trim() != expected {
                    if let Some(w) = warnings {
                        w.push(format!(
                            "skipped {} due to meta.resource_id mismatch (expected {expected}, got {})",
                            path.display(),
                            actual.trim()
                        ));
                    }
                    return None;
                }
            }
        }
    }

    let Some(col) = detect_translated_column(&conn) else {
        if let Some(w) = warnings {
            w.push(format!(
                "skipped {}: missing subtitle_cue table or zh/target column",
                path.display()
            ));
        }
        return None;
    };

    let sql = format!("SELECT audio_id, a, b, src, {col}, speaker FROM subtitle_cue LIMIT 1");
    let valid_cue = conn
        .query_row(&sql, [], |row| {
            let id: String = row.get(0)?;
            let _: f64 = row.get(1)?;
            let _: f64 = row.get(2)?;
            Ok(!id.trim().is_empty())
        })
        .unwrap_or(false);
    if !valid_cue {
        if let Some(w) = warnings {
            w.push(format!(
                "skipped {}: subtitle_cue is empty or malformed",
                path.display()
            ));
        }
        return None;
    }

    if require_sources {
        let valid_sources = conn
            .query_row(
                "SELECT canonical_source_id FROM subtitle_sources LIMIT 1",
                [],
                |r| r.get::<_, String>(0),
            )
            .is_ok_and(|s| !s.trim().is_empty());
        if !valid_sources {
            if let Some(w) = warnings {
                w.push(format!(
                    "skipped {}: missing or empty subtitle_sources table",
                    path.display()
                ));
            }
            return None;
        }
    }

    Some(col)
}

fn has_non_empty_src(path: &Path) -> bool {
    let Ok(conn) = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY) else {
        return false;
    };
    let _ = conn.busy_timeout(std::time::Duration::ZERO);
    conn.query_row(
        "SELECT 1 FROM subtitle_cue WHERE src IS NOT NULL AND TRIM(src) != '' LIMIT 1",
        [],
        |_| Ok(()),
    )
    .is_ok()
}

struct DiscoveredPack {
    lang: String,
    path: PathBuf,
    translated_col: &'static str,
    is_new_layout: bool,
}

fn scan_channel_packs(
    db_root: &Path,
    spec: ChannelSpec,
    mut warnings: Option<&mut Vec<String>>,
) -> Vec<DiscoveredPack> {
    let channel_dir = db_root.join(spec.name);
    let require_sources = spec.name == "police" && police::legacy_catalog(&channel_dir).is_none();
    let mut found = Vec::new();

    let languages_dir = db_root.join("languages");
    if let Ok(entries) = std::fs::read_dir(&languages_dir) {
        for item in entries.flatten() {
            if !item.file_type().is_ok_and(|ft| ft.is_dir()) {
                continue;
            }
            let Some(lang) = item.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            if lang.is_empty() {
                continue;
            }
            let pack_path = item.path().join(format!("{}.sqlite", spec.resource_id));
            if !pack_path.exists() {
                continue;
            }
            if let Some(col) = inspect_pack(
                &pack_path,
                Some(spec.resource_id),
                require_sources,
                warnings.as_deref_mut(),
            ) {
                found.push(DiscoveredPack {
                    lang,
                    path: pack_path,
                    translated_col: col,
                    is_new_layout: true,
                });
            }
        }
    }

    if let Ok(entries) = std::fs::read_dir(&channel_dir) {
        for item in entries.flatten() {
            let name = item.file_name();
            let Some(lang) = name
                .to_str()
                .and_then(|s| s.strip_prefix(spec.legacy_prefix))
                .and_then(|s| s.strip_suffix(".sqlite"))
            else {
                continue;
            };
            if lang.is_empty() {
                continue;
            }
            let pack_path = item.path();
            if let Some(col) =
                inspect_pack(&pack_path, None, require_sources, warnings.as_deref_mut())
            {
                found.push(DiscoveredPack {
                    lang: lang.to_owned(),
                    path: pack_path,
                    translated_col: col,
                    is_new_layout: false,
                });
            }
        }
    }

    found.sort_by(|a, b| {
        b.is_new_layout
            .cmp(&a.is_new_layout)
            .then_with(|| a.lang.cmp(&b.lang))
    });
    found
}

fn is_english_tag(tag: &str) -> bool {
    let norm = tag.trim().replace('_', "-").to_ascii_lowercase();
    norm == "en" || norm.starts_with("en-")
}

fn is_chinese_tag(tag: &str) -> bool {
    let norm = tag.trim().replace('_', "-").to_ascii_lowercase();
    norm == "zh" || norm.starts_with("zh-")
}

fn candidate_locales(preferred: &str) -> Vec<String> {
    let norm = preferred.trim().replace('_', "-");
    if norm.is_empty() {
        return Vec::new();
    }
    let mut cands = Vec::new();
    let mut push_unique = |s: String| {
        if !s.is_empty() && !cands.iter().any(|c: &String| c.eq_ignore_ascii_case(&s)) {
            cands.push(s);
        }
    };
    push_unique(norm.clone());
    if let Some((parent, _)) = norm.rsplit_once('-') {
        if !parent.eq_ignore_ascii_case("zh") {
            push_unique(parent.to_owned());
        }
    }
    if is_chinese_tag(&norm) {
        let lower = norm.to_ascii_lowercase();
        let is_hant = lower.contains("hant")
            || lower.contains("-tw")
            || lower.contains("-hk")
            || lower.contains("-mo");
        if is_hant {
            push_unique("zh-Hant".to_owned());
            push_unique("zh-Hans".to_owned());
        } else {
            push_unique("zh-Hans".to_owned());
            push_unique("zh-Hant".to_owned());
        }
    }
    cands
}

fn pick_baseline(packs: &[DiscoveredPack]) -> Option<SubtitlePackSource> {
    packs
        .iter()
        .find(|p| p.lang.eq_ignore_ascii_case("zh-Hans") && !p.is_new_layout)
        .or_else(|| {
            packs
                .iter()
                .find(|p| p.lang.eq_ignore_ascii_case("zh-Hans"))
        })
        .or_else(|| packs.iter().find(|p| has_non_empty_src(&p.path)))
        .or_else(|| packs.first())
        .map(|p| SubtitlePackSource {
            path: p.path.clone(),
            translated_col: p.translated_col,
        })
}

fn resolve_channel_plan(
    db_root: &Path,
    spec: ChannelSpec,
    preferred_lang: &str,
    warnings: &mut Vec<String>,
) -> ChannelLoadPlan {
    let packs = scan_channel_packs(db_root, spec, Some(warnings));
    if packs.is_empty() {
        return ChannelLoadPlan::default();
    }
    let baseline = pick_baseline(&packs);

    if is_english_tag(preferred_lang) {
        return ChannelLoadPlan {
            primary: baseline.clone(),
            baseline: None,
            source_only: true,
            active_lang: Some("en".to_owned()),
        };
    }

    for cand in candidate_locales(preferred_lang) {
        if let Some(found) = packs.iter().find(|p| p.lang.eq_ignore_ascii_case(&cand)) {
            return ChannelLoadPlan {
                primary: Some(SubtitlePackSource {
                    path: found.path.clone(),
                    translated_col: found.translated_col,
                }),
                baseline,
                source_only: false,
                active_lang: Some(found.lang.clone()),
            };
        }
    }

    if is_chinese_tag(preferred_lang) {
        if let Some(first) = packs.first() {
            return ChannelLoadPlan {
                primary: Some(SubtitlePackSource {
                    path: first.path.clone(),
                    translated_col: first.translated_col,
                }),
                baseline,
                source_only: false,
                active_lang: Some(first.lang.clone()),
            };
        }
    }

    ChannelLoadPlan {
        primary: baseline,
        baseline: None,
        source_only: true,
        active_lang: Some("en".to_owned()),
    }
}

fn resolve_active_language(available: &[String], preferred: &str) -> String {
    if is_english_tag(preferred) && available.iter().any(|l| l.eq_ignore_ascii_case("en")) {
        return "en".to_owned();
    }
    for cand in candidate_locales(preferred) {
        if let Some(found) = available.iter().find(|l| l.eq_ignore_ascii_case(&cand)) {
            return found.clone();
        }
    }
    if !is_chinese_tag(preferred) && available.iter().any(|l| l.eq_ignore_ascii_case("en")) {
        return "en".to_owned();
    }
    available
        .iter()
        .find(|l| l.eq_ignore_ascii_case("zh-Hans"))
        .or_else(|| available.first())
        .cloned()
        .unwrap_or_else(|| preferred.to_owned())
}

/// Check the subtitle schema and sample a cue without creating a missing file.
pub fn usable_cues(path: &Path) -> bool {
    inspect_pack(path, None, false, None).is_some()
}

/// Unified scanner packs also need the canonical source index.
pub fn usable_police_cues(path: &Path) -> bool {
    inspect_pack(path, None, true, None).is_some()
}

/// Return only languages backed by a readable subtitle table with at least one cue.
pub fn discover_languages(db_root: &Path) -> Vec<String> {
    let mut langs = BTreeSet::new();
    let mut has_src_baseline = false;
    for spec in CHANNELS {
        for pack in scan_channel_packs(db_root, spec, None) {
            if !has_src_baseline && has_non_empty_src(&pack.path) {
                has_src_baseline = true;
            }
            langs.insert(pack.lang);
        }
    }
    if has_src_baseline {
        langs.insert("en".to_owned());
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
