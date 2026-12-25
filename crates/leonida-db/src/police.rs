use crate::NpcIndex;
use anyhow::Result;
use leonida_core::SubtitleCue;
use rusqlite::{Connection, OpenFlags};
use rustc_hash::{FxHashMap, FxHashSet};
use serde_json::Value;
use std::path::Path;
use std::sync::Mutex;

#[derive(Debug, Clone)]
pub struct PoliceTrack {
    pub n: i64,
    pub id: String,
    pub title: String,
    pub duration_sec: f32,
    pub cues: Vec<SubtitleCue>,
    pub ui_annotation: Option<String>,
}

impl PoliceTrack {
    fn is_officer(&self) -> bool {
        let Some(meta) = self
            .ui_annotation
            .as_deref()
            .and_then(|s| serde_json::from_str::<Value>(s).ok())
        else {
            return false;
        };
        // Installer packs retain category and event_system but omit speaker_role.
        meta["category"] == "police_radio"
            && (meta["event_system"].is_null() || meta["event_system"] == "SpeechContext")
            && meta["ui_annotation"]
                .get("speaker_role")
                .is_none_or(|role| role == "officer")
            && self
                .cues
                .iter()
                .all(|c| c.speaker.as_deref().is_none_or(|s| s.trim().is_empty()))
            && self.cues.iter().any(|c| {
                c.end_sec > c.start_sec
                    && (!c.source.trim().is_empty() || !c.translated.trim().is_empty())
            })
    }

    pub fn is_dispatch(&self) -> bool {
        if self.cues.iter().any(|cue| {
            cue.speaker
                .as_deref()
                .map(str::trim)
                .is_some_and(is_dispatch_speaker)
        }) {
            return true;
        }
        let Some(value) = self
            .ui_annotation
            .as_deref()
            .and_then(|raw| serde_json::from_str::<Value>(raw).ok())
        else {
            return false;
        };
        value["category"] == "dispatch_central"
            || value["event_system"] == "DispatchEvent"
            || value.get("ui_annotation").unwrap_or(&value)["effects"]
                .as_array()
                .is_some_and(|effects| !effects.is_empty())
    }
}

struct Variant {
    id: Box<str>,
    duration_ms: u32,
}

impl Variant {
    fn new(id: String) -> Self {
        Self {
            id: id.into_boxed_str(),
            duration_ms: 0,
        }
    }
}

const DURATION_MATCH_TOLERANCE_MS: u32 = 150;
const SAMPLE_ROUNDING_MS: u32 = 1;
const SOURCE_CACHE_CAP: usize = 256;

#[derive(Default)]
pub struct PoliceIndex {
    pub loaded: bool,
    pub tracks: Vec<PoliceTrack>,
    pub cue_count: usize,
    pub indexed_sources: usize,
    pub by_audio_id: FxHashMap<String, usize>,
    pub by_bank_hash: FxHashMap<u32, usize>,
    pub by_stream_id: FxHashMap<u32, usize>,
    pub by_wave_hash: FxHashMap<u32, usize>,
    /// Compact on-demand index for the 1.1M-row production police DB: `wave_hash(u32) -> bank(u64)`.
    /// Reconstructs `audio_<bank:x>_<wave:08x>` in O(1) without holding 3 GB of SQLite rows in RAM.
    wave_to_bank: FxHashMap<u32, u64>,
    alternate_sources: FxHashMap<u32, Vec<Variant>>,
    legacy_collisions: FxHashSet<u32>,
    sub_conn: Option<Mutex<Connection>>,
    sub_col: &'static str,
    source_only: bool,
    baseline_conn: Option<Mutex<Connection>>,
    meta_conn: Option<Mutex<Connection>>,
    source_cache: Mutex<FxHashMap<String, Option<PoliceTrack>>>,
}

impl std::fmt::Debug for PoliceIndex {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PoliceIndex")
            .field("loaded", &self.loaded)
            .field("tracks", &self.tracks.len())
            .field("indexed_sources", &self.indexed_sources)
            .field("wave_to_bank", &self.wave_to_bank.len())
            .finish()
    }
}

impl PoliceIndex {
    pub fn track_count(&self) -> usize {
        self.indexed_sources.max(self.tracks.len())
    }

    pub fn load(police_dir: &Path, lang: &str) -> Result<Self> {
        let plan = crate::single_legacy_plan(
            police_dir.join(format!("unified.subtitles.{lang}.sqlite")),
            legacy_catalog(police_dir).is_none(),
        );
        Self::load_with_plan(police_dir, &plan)
    }

    pub(crate) fn load_with_plan(police_dir: &Path, plan: &crate::ChannelLoadPlan) -> Result<Self> {
        let meta_path = police_dir.join("police-metadata.sqlite");

        if let Some(ref primary) = plan.primary {
            if let Ok(sub_conn) = open_ro(&primary.path) {
                let baseline_conn = plan
                    .baseline
                    .as_ref()
                    .filter(|b| b.path != primary.path)
                    .and_then(|b| open_ro(&b.path).ok());
                let primary_has_sources = sub_conn
                    .prepare("SELECT canonical_source_id FROM subtitle_sources LIMIT 1")
                    .is_ok();
                let baseline_has_sources = baseline_conn.as_ref().is_some_and(|c| {
                    c.prepare("SELECT canonical_source_id FROM subtitle_sources LIMIT 1")
                        .is_ok()
                });
                if primary_has_sources || baseline_has_sources {
                    let mut wave_to_bank: FxHashMap<u32, u64> = FxHashMap::default();
                    wave_to_bank.reserve(1_120_000);
                    let mut alternate_sources: FxHashMap<u32, Vec<Variant>> = FxHashMap::default();
                    let mut indexed_sources = 0usize;

                    let mut index_conn = |conn: &Connection, check_dup: bool| -> Result<()> {
                        if conn
                            .prepare("SELECT canonical_source_id FROM subtitle_sources LIMIT 1")
                            .is_err()
                        {
                            return Ok(());
                        }
                        let mut stmt =
                            conn.prepare("SELECT canonical_source_id FROM subtitle_sources")?;
                        let mut rows = stmt.query([])?;
                        while let Some(row) = rows.next()? {
                            if let Ok(aid) = row.get::<_, String>(0) {
                                if let Some((bank, wave)) = parse_audio_bank_wave(&aid) {
                                    if let Some(&existing_bank) = wave_to_bank.get(&wave) {
                                        if check_dup && existing_bank == bank {
                                            continue;
                                        }
                                        let list = alternate_sources.entry(wave).or_default();
                                        if check_dup && list.iter().any(|v| v.id.as_ref() == aid) {
                                            continue;
                                        }
                                        indexed_sources += 1;
                                        list.push(Variant::new(aid));
                                    } else {
                                        indexed_sources += 1;
                                        wave_to_bank.insert(wave, bank);
                                    }
                                } else if let Some(wave) = variant_stream(&aid) {
                                    let list = alternate_sources.entry(wave).or_default();
                                    if check_dup && list.iter().any(|v| v.id.as_ref() == aid) {
                                        continue;
                                    }
                                    indexed_sources += 1;
                                    list.push(Variant::new(aid));
                                }
                            }
                        }
                        Ok(())
                    };

                    if primary_has_sources {
                        index_conn(&sub_conn, false)?;
                    }
                    if let Some(ref base) = baseline_conn {
                        if baseline_has_sources {
                            index_conn(base, primary_has_sources)?;
                        }
                    }

                    for (&wave, variants) in &mut alternate_sources {
                        if let Some(bank) = wave_to_bank.remove(&wave) {
                            variants.push(Variant::new(format!("audio_{bank:x}_{wave:08x}")));
                        }
                    }
                    index_variant_durations(&sub_conn, &mut alternate_sources)?;
                    if let Some(ref base) = baseline_conn {
                        index_variant_durations(base, &mut alternate_sources)?;
                    }

                    let meta_conn = if meta_path.is_file() {
                        open_ro(&meta_path).ok().map(Mutex::new)
                    } else {
                        None
                    };

                    return Ok(Self {
                        loaded: indexed_sources > 0,
                        indexed_sources,
                        cue_count: indexed_sources,
                        wave_to_bank,
                        alternate_sources,
                        sub_conn: Some(Mutex::new(sub_conn)),
                        sub_col: primary.translated_col,
                        source_only: plan.source_only,
                        baseline_conn: baseline_conn.map(Mutex::new),
                        meta_conn,
                        ..Default::default()
                    });
                }
            }
        }

        if !police_dir.is_dir() {
            return Ok(Self::default());
        }
        let Some(conn) = legacy_catalog(police_dir) else {
            return Ok(Self::default());
        };
        let (mut cues_by_audio, cue_count) = crate::load_cues_from_plan(plan, |s| s)?;

        let metadata = meta_path
            .is_file()
            .then(|| open_ro(&meta_path).ok())
            .flatten();
        let mut annotation = metadata.as_ref().and_then(|db| {
            [
                "SELECT metadata_json FROM audio_metadata WHERE asset_id=?1",
                "SELECT ui_annotation FROM police_metadata WHERE audio_id=?1",
                "SELECT ui_annotation FROM metadata WHERE audio_id=?1",
            ]
            .into_iter()
            .find_map(|sql| db.prepare(sql).ok())
        });
        let mut index = Self {
            cue_count,
            ..Default::default()
        };

        let has_info = conn.prepare("SELECT info FROM tracks LIMIT 1").is_ok();
        let sql = if has_info {
            "SELECT n, id, COALESCE(title, ''), COALESCE(duration, 0.0), info FROM tracks"
        } else {
            "SELECT n, id, COALESCE(title, ''), COALESCE(duration, 0.0), NULL FROM tracks"
        };

        if let Ok(mut stmt) = conn.prepare_cached(sql) {
            if let Ok(mut rows) = stmt.query([]) {
                while let Ok(Some(row)) = rows.next() {
                    let n: i64 = row.get(0)?;
                    let id: String = row.get(1)?;
                    let title: String = row.get(2)?;
                    let duration_sec = row.get::<_, f64>(3)? as f32;
                    let info_str: Option<String> = row.get(4)?;
                    let idx = index.tracks.len();

                    if let Some(ref s) = info_str {
                        if let Ok(v) = serde_json::from_str::<Value>(s) {
                            if let Some(bh) = v
                                .get("bank")
                                .and_then(|x| x.as_str())
                                .and_then(crate::parse_hex_u32)
                            {
                                index.by_bank_hash.entry(bh).or_insert(idx);
                            }
                            if let Some(sid) = v
                                .get("stream_id")
                                .and_then(|x| x.as_str())
                                .and_then(crate::parse_hex_u32)
                            {
                                if *index.by_stream_id.entry(sid).or_insert(idx) != idx {
                                    index.legacy_collisions.insert(sid);
                                }
                            }
                            if let Some(wh) = v
                                .get("wave_hash")
                                .and_then(|x| x.as_str())
                                .and_then(crate::parse_hex_u32)
                            {
                                if *index.by_wave_hash.entry(wh).or_insert(idx) != idx {
                                    index.legacy_collisions.insert(wh);
                                }
                            }
                        }
                    }

                    index.by_audio_id.entry(id.clone()).or_insert(idx);
                    let cues = cues_by_audio.remove(&id).unwrap_or_default();
                    let ui_annotation = annotation
                        .as_mut()
                        .and_then(|stmt| stmt.query_row([&id], |row| row.get(0)).ok());
                    index.tracks.push(PoliceTrack {
                        n,
                        id,
                        title,
                        duration_sec,
                        cues,
                        ui_annotation,
                    });
                }
            }
        }

        index.indexed_sources = index.tracks.len();
        index.loaded = !index.tracks.is_empty();
        Ok(index)
    }

    pub fn lookup_any_u32(&self, val: u32) -> Option<(&'static str, &PoliceTrack)> {
        if let Some(&idx) = self.by_wave_hash.get(&val) {
            return Some(("wave_hash", &self.tracks[idx]));
        }
        if let Some(&idx) = self.by_stream_id.get(&val) {
            return Some(("stream_id", &self.tracks[idx]));
        }
        if let Some(&idx) = self.by_bank_hash.get(&val) {
            return Some(("bank_hash", &self.tracks[idx]));
        }
        None
    }

    /// Diagnostic lookup, including legacy bank identifiers.
    pub fn resolve_u32(&self, val: u32) -> Option<(&'static str, PoliceTrack)> {
        if let Some((kind, tr)) = self.lookup_any_u32(val) {
            return Some((kind, tr.clone()));
        }
        let kind =
            if self.wave_to_bank.contains_key(&val) || self.alternate_sources.contains_key(&val) {
                "wave_hash"
            } else {
                "stream_id"
            };
        Some((kind, self.resolve_dispatch(val, None)?))
    }

    /// The upper three bits of a runtime wave are absent from the audio archive stream ID.
    /// Colliding streams need an independent match on the playing sound's duration.
    pub fn resolve_dispatch(&self, wave: u32, duration_ms: Option<u32>) -> Option<PoliceTrack> {
        if wave == 0 || wave == u32::MAX {
            return None;
        }
        let stream = wave & 0x1FFF_FFFF;
        for key in [wave, stream] {
            if let Some(&index) = self
                .by_wave_hash
                .get(&key)
                .or_else(|| self.by_stream_id.get(&key))
            {
                return self.tracks.get(index).cloned();
            }
        }
        let key = if self.wave_to_bank.contains_key(&wave)
            || self.alternate_sources.contains_key(&wave)
        {
            wave
        } else {
            stream
        };
        if let Some(bank) = self.wave_to_bank.get(&key) {
            return self.load_source(format!("audio_{bank:x}_{key:08x}"));
        }
        let variants = self.alternate_sources.get(&key)?;
        if let [single] = variants.as_slice() {
            return self.load_source(single.id.to_string());
        }
        let expected = duration_ms.filter(|&ms| ms > 0)?;
        let unique = select_variant_by_duration(variants, expected)?;
        self.load_source(unique.id.to_string())
    }

    /// Nearby speech only. An ambiguous NPC match must not turn into a police caption.
    pub fn resolve_officer(
        &self,
        npc: &NpcIndex,
        container: u32,
        voices: [u32; 2],
        wave: u32,
        duration_ms: Option<u32>,
    ) -> Option<PoliceTrack> {
        let expected = duration_ms.filter(|&ms| ms != 0 && ms != u32::MAX)?;
        if npc.by_stream_id.contains_key(&(wave & 0x1fff_ffff))
            || npc.by_name_joaat.contains_key(&wave)
        {
            return None;
        }
        let bank = npc.speech_bank(container, voices).ok()?;
        let track = self.resolve_recording(wave, Some(expected), bank)?;
        if npc.by_audio_id.contains_key(&track.id) || !track.is_officer() {
            return None;
        }
        if bank.is_none() && track_ms(&track).abs_diff(expected) > SAMPLE_ROUNDING_MS {
            return None;
        }
        Some(track)
    }

    /// Safe fallback for nearby civilian lines stored in the unified police subtitle DB
    /// without `police_radio` metadata. Requires unique bank/duration disambiguation and
    /// excludes dispatch speakers.
    pub fn resolve_ped_fallback(
        &self,
        npc: &NpcIndex,
        container: u32,
        voices: [u32; 2],
        wave: u32,
        duration_ms: Option<u32>,
    ) -> Option<PoliceTrack> {
        let expected = duration_ms.filter(|&ms| ms != 0 && ms != u32::MAX)?;
        if npc.by_stream_id.contains_key(&(wave & 0x1fff_ffff))
            || npc.by_name_joaat.contains_key(&wave)
        {
            return None;
        }
        let bank = npc.speech_bank(container, voices).ok()?;
        let track = self.resolve_recording(wave, Some(expected), bank)?;
        if npc.by_audio_id.contains_key(&track.id) || track.is_dispatch() {
            return None;
        }
        if !track.cues.iter().any(|c| {
            c.end_sec > c.start_sec
                && (!c.source.trim().is_empty() || !c.translated.trim().is_empty())
        }) {
            return None;
        }
        if bank.is_none() && track_ms(&track).abs_diff(expected) > SAMPLE_ROUNDING_MS {
            return None;
        }
        Some(track)
    }

    pub fn resolve_one_shot(
        &self,
        npc: &NpcIndex,
        container: u32,
        voices: [u32; 2],
        wave: u32,
        duration_ms: Option<u32>,
    ) -> Option<PoliceTrack> {
        let bank = npc.speech_bank(container, voices).ok()?;
        self.resolve_recording(
            wave,
            duration_ms.filter(|&ms| ms != 0 && ms != u32::MAX),
            bank,
        )
    }

    fn resolve_recording(
        &self,
        wave: u32,
        duration_ms: Option<u32>,
        bank: Option<u64>,
    ) -> Option<PoliceTrack> {
        let stream = wave & 0x1fff_ffff;
        if stream == 0 || wave == u32::MAX {
            return None;
        }
        if let Some(variants) = self.alternate_sources.get(&stream).filter(|v| v.len() > 1) {
            let expected = duration_ms?;
            let mut selected = None;
            for candidate in variants {
                if bank.is_some_and(|b| source_bank(&candidate.id) != Some(b)) {
                    continue;
                }
                // An unmeasured sibling or a second plausible length makes the choice unsafe.
                if candidate.duration_ms == 0 {
                    return None;
                }
                if candidate.duration_ms.abs_diff(expected) <= DURATION_MATCH_TOLERANCE_MS
                    && selected.replace(candidate).is_some()
                {
                    return None;
                }
            }
            let winner = selected?;
            if bank.is_none() && winner.duration_ms.abs_diff(expected) > SAMPLE_ROUNDING_MS {
                return None;
            }
            return self.load_source(winner.id.to_string());
        }
        let track = if self.tracks.is_empty() {
            self.resolve_dispatch(stream, None)?
        } else {
            let mut selected = None;
            for key in [wave, stream] {
                if self.legacy_collisions.contains(&key) {
                    return None;
                }
                for id in [self.by_wave_hash.get(&key), self.by_stream_id.get(&key)]
                    .into_iter()
                    .flatten()
                {
                    if selected.replace(id).is_some_and(|prev| prev != id) {
                        return None;
                    }
                }
            }
            self.tracks.get(*selected?)?.clone()
        };
        let actual = track_ms(&track);
        if bank.is_some_and(|b| source_bank(&track.id) != Some(b))
            || duration_ms
                .is_some_and(|ms| actual == 0 || actual.abs_diff(ms) > DURATION_MATCH_TOLERANCE_MS)
        {
            return None;
        }
        Some(track)
    }

    fn load_source(&self, audio_id: String) -> Option<PoliceTrack> {
        if let Ok(cache) = self.source_cache.lock() {
            if let Some(cached) = cache.get(&audio_id) {
                return cached.clone();
            }
        }
        let mut cues = Vec::new();
        let mut max_end: f32 = 0.0;

        if let Some(ref conn_mtx) = self.sub_conn {
            if let Ok(conn) = conn_mtx.lock() {
                query_cues_for_audio(
                    &conn,
                    &audio_id,
                    self.sub_col,
                    self.source_only,
                    &mut cues,
                    &mut max_end,
                );
            }
        }
        if cues.is_empty() {
            if let Some(ref base_mtx) = self.baseline_conn {
                if let Ok(conn) = base_mtx.lock() {
                    query_cues_for_audio(&conn, &audio_id, "zh", true, &mut cues, &mut max_end);
                }
            }
        }

        let mut ui_annotation = None;
        if let Some(ref meta_mtx) = self.meta_conn {
            if let Ok(conn) = meta_mtx.lock() {
                if let Ok(mut stmt) = conn.prepare_cached(
                    "SELECT metadata_json FROM audio_metadata WHERE asset_id = ?1 LIMIT 1",
                ) {
                    if let Ok(mj) = stmt.query_row([&audio_id], |r| r.get::<_, String>(0)) {
                        ui_annotation = Some(mj);
                    }
                }
            }
        }

        let result = if cues.is_empty() && ui_annotation.is_none() {
            None
        } else {
            Some(PoliceTrack {
                n: 0,
                title: audio_id.clone(),
                id: audio_id.clone(),
                duration_sec: max_end,
                cues,
                ui_annotation,
            })
        };
        if let Ok(mut cache) = self.source_cache.lock() {
            if cache.len() >= SOURCE_CACHE_CAP {
                cache.clear();
            }
            cache.insert(audio_id, result.clone());
        }
        result
    }
}

fn is_dispatch_speaker(speaker: &str) -> bool {
    if matches!(
        speaker,
        "Central/heli dispatch" | "空中警用扩音" | "机场塔台" | "调度中心" | "警务调度"
    ) {
        return true;
    }
    let low = speaker.to_lowercase();
    low.contains("dispatch")
        || low.contains("control tower")
        || low == "central"
        || low == "atc"
        || low.contains("диспетчер")
        || low.contains("무전")
        || low.contains("관제")
        || low.contains("無線")
        || low.contains("管制")
        || low.contains("centrale")
        || low.contains("leitstelle")
        || low.contains("dyspozytor")
        || low.contains("ศูนย์วิทยุ")
        || low.contains("telsiz")
}

fn query_cues_for_audio(
    conn: &Connection,
    audio_id: &str,
    col: &str,
    source_only: bool,
    cues: &mut Vec<SubtitleCue>,
    max_end: &mut f32,
) {
    let sql = if source_only {
        "SELECT a, b, COALESCE(src, ''), speaker FROM subtitle_cue WHERE audio_id = ?1 ORDER BY a"
            .to_owned()
    } else {
        format!(
            "SELECT a, b, COALESCE(src, ''), COALESCE({col}, ''), speaker FROM subtitle_cue WHERE audio_id = ?1 ORDER BY a"
        )
    };
    if let Ok(mut stmt) = conn.prepare_cached(&sql) {
        if let Ok(mut rows) = stmt.query([audio_id]) {
            while let Ok(Some(row)) = rows.next() {
                let parsed = if source_only {
                    match (
                        row.get::<_, f64>(0),
                        row.get::<_, f64>(1),
                        row.get::<_, String>(2),
                        row.get::<_, Option<String>>(3),
                    ) {
                        (Ok(a), Ok(b), Ok(src), Ok(speaker)) => {
                            Some((a, b, src, String::new(), speaker))
                        }
                        _ => None,
                    }
                } else {
                    match (
                        row.get::<_, f64>(0),
                        row.get::<_, f64>(1),
                        row.get::<_, String>(2),
                        row.get::<_, String>(3),
                        row.get::<_, Option<String>>(4),
                    ) {
                        (Ok(a), Ok(b), Ok(src), Ok(zh), Ok(speaker)) => {
                            Some((a, b, src, zh, speaker))
                        }
                        _ => None,
                    }
                };
                if let Some((a, b, src, translated, speaker)) = parsed {
                    let end_f = b as f32;
                    if end_f > *max_end {
                        *max_end = end_f;
                    }
                    cues.push(SubtitleCue {
                        start_sec: a as f32,
                        end_sec: end_f,
                        source: src,
                        translated,
                        speaker,
                    });
                }
            }
        }
    }
}

fn source_bank(id: &str) -> Option<u64> {
    let base = id.split_once("_s").map_or(id, |(base, _)| base);
    parse_audio_bank_wave(base).map(|(bank, _)| bank)
}

fn track_ms(track: &PoliceTrack) -> u32 {
    (track.duration_sec * 1000.0).round() as u32
}

fn select_variant_by_duration(variants: &[Variant], expected: u32) -> Option<&Variant> {
    let mut best: Option<(u32, &Variant)> = None;
    let mut tied = false;
    for variant in variants {
        if variant.duration_ms == 0 {
            continue;
        }
        let diff = variant.duration_ms.abs_diff(expected);
        if diff > DURATION_MATCH_TOLERANCE_MS {
            continue;
        }
        match best {
            None => {
                best = Some((diff, variant));
                tied = false;
            }
            Some((best_diff, _)) if diff < best_diff => {
                best = Some((diff, variant));
                tied = false;
            }
            Some((best_diff, _)) if diff == best_diff => {
                tied = true;
            }
            _ => {}
        }
    }
    (!tied).then(|| best.map(|(_, v)| v)).flatten()
}

fn index_variant_durations(
    conn: &Connection,
    variants: &mut FxHashMap<u32, Vec<Variant>>,
) -> Result<()> {
    if variants.is_empty()
        || conn
            .prepare("SELECT audio_id, b FROM subtitle_cue LIMIT 0")
            .is_err()
    {
        return Ok(());
    }
    let indexed: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM pragma_index_list('subtitle_cue') i, pragma_index_info(i.name) c
            WHERE i.partial=0 AND c.seqno=0 AND c.name='audio_id')",
        [],
        |row| row.get(0),
    )?;
    if !indexed {
        let mut query = conn.prepare("SELECT audio_id, b FROM subtitle_cue")?;
        let mut rows = query.query([])?;
        while let Some(row) = rows.next()? {
            let Ok(id) = row.get_ref(0)?.as_str() else {
                continue;
            };
            let wave = parse_audio_bank_wave(id)
                .map(|(_, wave)| wave)
                .or_else(|| variant_stream(id));
            let Some(shared) = wave.and_then(|w| variants.get_mut(&w)) else {
                continue;
            };
            if let Some(variant) = shared.iter_mut().find(|v| v.id.as_ref() == id) {
                let duration = row.get::<_, f32>(1).unwrap_or_default();
                variant.duration_ms = variant.duration_ms.max((duration * 1000.0).round() as u32);
            }
        }
        return Ok(());
    }
    // Read in B-tree order on the loader thread. The script thread only fetches the winning row.
    let mut shared: Vec<_> = variants
        .values_mut()
        .filter(|v| v.len() > 1)
        .flatten()
        .filter(|v| v.duration_ms == 0)
        .collect();
    shared.sort_unstable_by(|a, b| a.id.cmp(&b.id));
    let tx = conn.unchecked_transaction()?;
    {
        let mut query = tx.prepare("SELECT MAX(b) FROM subtitle_cue WHERE audio_id = ?1")?;
        for variant in shared {
            let end: Option<f32> =
                query.query_row([variant.id.as_ref()], |row| Ok(row.get(0).ok()))?;
            if let Some(sec) = end {
                variant.duration_ms = (sec * 1000.0).round() as u32;
            }
        }
    }
    tx.commit()?;
    Ok(())
}

// Modern catalogs hold aliases, not the standalone row IDs required by legacy packs.
pub(super) fn legacy_catalog(dir: &Path) -> Option<Connection> {
    let path = dir.join("unified.tracks.sqlite");
    if !path.is_file() {
        return None;
    }
    let db = open_ro(&path).ok()?;
    if db
        .prepare("SELECT * FROM reference_sources LIMIT 0")
        .is_ok()
    {
        return None;
    }
    db.prepare("SELECT n,id,title,duration FROM tracks LIMIT 0")
        .ok()?;
    Some(db)
}

fn open_ro(path: &Path) -> Result<Connection> {
    let conn = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    let _ = conn.execute_batch("PRAGMA query_only = ON; PRAGMA cache_size = -4096;");
    Ok(conn)
}

#[inline]
fn parse_audio_bank_wave(aid: &str) -> Option<(u64, u32)> {
    let rest = aid.strip_prefix("audio_")?;
    let (bank_str, wave_str) = rest.rsplit_once('_')?;
    if wave_str.len() != 8 {
        return None;
    }
    let bank = u64::from_str_radix(bank_str, 16).ok()?;
    let wave = u32::from_str_radix(wave_str, 16).ok()?;
    Some((bank, wave))
}

fn variant_stream(aid: &str) -> Option<u32> {
    let (base, suffix) = aid.rsplit_once("_s")?;
    suffix.parse::<u32>().ok()?;
    parse_audio_bank_wave(base).map(|(_, wave)| wave)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn variant_duration_matching_allows_tolerance_and_rejects_ties() {
        let variants = vec![
            Variant {
                id: "audio_a_00000001".into(),
                duration_ms: 1500,
            },
            Variant {
                id: "audio_b_00000001".into(),
                duration_ms: 1800,
            },
        ];
        assert_eq!(
            select_variant_by_duration(&variants, 1580).map(|v| v.id.as_ref()),
            Some("audio_a_00000001")
        );
        assert!(select_variant_by_duration(&variants, 1650).is_none());
        assert!(select_variant_by_duration(&variants, 2100).is_none());
    }

    #[test]
    fn load_source_returns_cached_track_without_db_connection() {
        let index = PoliceIndex::default();
        let track = PoliceTrack {
            n: 0,
            id: "audio_1_00000002".into(),
            title: "audio_1_00000002".into(),
            duration_sec: 1.5,
            cues: vec![SubtitleCue {
                start_sec: 0.0,
                end_sec: 1.5,
                source: "Copy that.".into(),
                translated: "收到。".into(),
                speaker: None,
            }],
            ui_annotation: None,
        };
        index
            .source_cache
            .lock()
            .unwrap()
            .insert(track.id.clone(), Some(track.clone()));
        let loaded = index.load_source(track.id.clone()).expect("cached hit");
        assert_eq!(loaded.id, track.id);
        assert_eq!(loaded.cues.len(), 1);
    }

    #[test]
    fn dual_db_preserves_primary_only_colliding_variant_duration() {
        let dir = std::env::temp_dir().join(format!(
            "leonida_police_dual_db_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let primary_path = dir.join("primary.sqlite");
        let baseline_path = dir.join("baseline.sqlite");

        {
            let conn = Connection::open(&primary_path).unwrap();
            conn.execute_batch(
                "CREATE TABLE subtitle_sources(canonical_source_id TEXT PRIMARY KEY);
                 CREATE TABLE subtitle_cue(audio_id TEXT, a REAL, b REAL, src TEXT, ko TEXT, speaker TEXT);
                 CREATE INDEX cue_time ON subtitle_cue(audio_id, a);
                 INSERT INTO subtitle_sources VALUES ('audio_1_00001234'), ('audio_2_00001234');
                 INSERT INTO subtitle_cue VALUES ('audio_1_00001234', 0.0, 1.2, 'Line A', '라인 A', 'dispatch');
                 INSERT INTO subtitle_cue VALUES ('audio_2_00001234', 0.0, 2.5, 'Line B', '라인 B', 'dispatch');",
            )
            .unwrap();
        }
        {
            let conn = Connection::open(&baseline_path).unwrap();
            conn.execute_batch(
                "CREATE TABLE subtitle_sources(canonical_source_id TEXT PRIMARY KEY);
                 CREATE TABLE subtitle_cue(audio_id TEXT, a REAL, b REAL, src TEXT, zh TEXT, speaker TEXT);
                 CREATE INDEX cue_time ON subtitle_cue(audio_id, a);
                 INSERT INTO subtitle_sources VALUES ('audio_1_00001234');
                 INSERT INTO subtitle_cue VALUES ('audio_1_00001234', 0.0, 1.2, 'Line A', '台词 A', 'dispatch');",
            )
            .unwrap();
        }

        let plan = crate::ChannelLoadPlan {
            primary: Some(crate::SubtitlePackSource {
                path: primary_path,
                translated_col: "ko",
            }),
            baseline: Some(crate::SubtitlePackSource {
                path: baseline_path,
                translated_col: "zh",
            }),
            active_lang: Some("ko".into()),
            source_only: false,
        };
        let index = PoliceIndex::load_with_plan(&dir, &plan).unwrap();
        assert_eq!(index.indexed_sources, 2);
        let hit = index
            .resolve_dispatch(0x0000_1234, Some(2500))
            .expect("primary-only variant duration must not be zeroed by baseline");
        assert_eq!(hit.id, "audio_2_00001234");
        assert_eq!(hit.cues[0].translated, "라인 B");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ped_fallback_recovers_non_dispatch_short_lines_and_blocks_dispatch() {
        let dir = std::env::temp_dir().join(format!(
            "leonida_police_ped_fallback_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let sub_path = dir.join("unified.subtitles.zh-Hans.sqlite");
        {
            let conn = Connection::open(&sub_path).unwrap();
            conn.execute_batch(
                "CREATE TABLE subtitle_sources(canonical_source_id TEXT PRIMARY KEY);
                 CREATE TABLE subtitle_cue(audio_id TEXT, a REAL, b REAL, src TEXT, zh TEXT, speaker TEXT);
                 CREATE INDEX cue_time ON subtitle_cue(audio_id, a);
                 INSERT INTO subtitle_sources VALUES
                   ('audio_306966000_13b709e8'),
                   ('audio_30a924000_13b709e8'),
                   ('audio_306966000_00000020');
                 INSERT INTO subtitle_cue VALUES
                   ('audio_306966000_13b709e8', 0.0, 0.85, 'Oh my god.', '天哪。', ''),
                   ('audio_30a924000_13b709e8', 0.0, 1.90, 'Other line.', '另一句。', ''),
                   ('audio_306966000_00000020', 0.0, 1.20, 'Dispatch.', '调度中心。', '调度中心');",
            )
            .unwrap();
        }
        let npc = NpcIndex::default();
        let police = PoliceIndex::load(&dir, "zh-Hans").unwrap();
        assert!(police
            .resolve_officer(&npc, 0, [0, 0], 0xF3B7_09E8, Some(850))
            .is_none());
        let hit = police
            .resolve_ped_fallback(&npc, 0, [0, 0], 0xF3B7_09E8, Some(850))
            .expect("exact-duration civilian short line should resolve");
        assert_eq!(hit.id, "audio_306966000_13b709e8");
        assert_eq!(hit.cues[0].translated, "天哪。");
        assert!(police
            .resolve_ped_fallback(&npc, 0, [0, 0], 0xF3B7_09E8, Some(900))
            .is_none());
        assert!(police
            .resolve_ped_fallback(&npc, 0, [0, 0], 0x0000_0020, Some(1200))
            .is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
