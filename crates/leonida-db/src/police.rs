use anyhow::Result;
use leonida_core::SubtitleCue;
use rusqlite::{Connection, OpenFlags};
use rustc_hash::FxHashMap;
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
    sub_conn: Option<Mutex<Connection>>,
    meta_conn: Option<Mutex<Connection>>,
}

impl Default for PoliceIndex {
    fn default() -> Self {
        Self {
            loaded: false,
            tracks: Vec::new(),
            cue_count: 0,
            indexed_sources: 0,
            by_audio_id: FxHashMap::default(),
            by_bank_hash: FxHashMap::default(),
            by_stream_id: FxHashMap::default(),
            by_wave_hash: FxHashMap::default(),
            wave_to_bank: FxHashMap::default(),
            sub_conn: None,
            meta_conn: None,
        }
    }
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
        if !police_dir.is_dir() {
            return Ok(Self::default());
        }

        let sub_path = police_dir.join(format!("unified.subtitles.{lang}.sqlite"));
        let meta_path = police_dir.join("police-metadata.sqlite");
        let tracks_path = police_dir.join("unified.tracks.sqlite");

        // Fast production path: 1.1M-row unified police DB with `subtitle_sources` + indexed B-trees.
        if sub_path.is_file() {
            if let Ok(sub_conn) = open_ro(&sub_path) {
                if sub_conn
                    .prepare("SELECT canonical_source_id FROM subtitle_sources LIMIT 1")
                    .is_ok()
                {
                    let mut wave_to_bank: FxHashMap<u32, u64> = FxHashMap::default();
                    wave_to_bank.reserve(1_120_000);
                    let mut indexed_sources = 0usize;

                    {
                        let mut stmt =
                            sub_conn.prepare("SELECT canonical_source_id FROM subtitle_sources")?;
                        let mut rows = stmt.query([])?;
                        while let Some(row) = rows.next()? {
                            if let Ok(aid) = row.get::<_, String>(0) {
                                indexed_sources += 1;
                                if let Some((bank, wave)) = parse_audio_bank_wave(&aid) {
                                    wave_to_bank.entry(wave).or_insert(bank);
                                }
                            }
                        }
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
                        sub_conn: Some(Mutex::new(sub_conn)),
                        meta_conn,
                        ..Default::default()
                    });
                }
            }
        }

        // Legacy/synthetic small-DB path (unit tests & custom lightweight packs)
        if !tracks_path.is_file() {
            return Ok(Self::default());
        }

        let mut cues_by_audio: FxHashMap<String, Vec<SubtitleCue>> = FxHashMap::default();
        let mut cue_count = 0usize;

        if sub_path.is_file() {
            if let Ok(sub_conn) = open_ro(&sub_path) {
                if let Ok(mut stmt) = sub_conn.prepare_cached(
                    "SELECT audio_id, a, b, COALESCE(src, ''), COALESCE(zh, ''), speaker FROM subtitle_cue ORDER BY audio_id, a",
                ) {
                    if let Ok(mut rows) = stmt.query([]) {
                        while let Ok(Some(row)) = rows.next() {
                            if let (Ok(audio_id), Ok(a), Ok(b), Ok(src), Ok(zh), Ok(speaker)) = (
                                row.get::<_, String>(0),
                                row.get::<_, f64>(1),
                                row.get::<_, f64>(2),
                                row.get::<_, String>(3),
                                row.get::<_, String>(4),
                                row.get::<_, Option<String>>(5),
                            ) {
                                cues_by_audio.entry(audio_id).or_default().push(SubtitleCue {
                                    start_sec: a as f32,
                                    end_sec: b as f32,
                                    source: src,
                                    translated: zh,
                                    speaker,
                                });
                                cue_count += 1;
                            }
                        }
                    }
                }
            }
        }

        let mut annotations_by_audio: FxHashMap<String, String> = FxHashMap::default();
        if meta_path.is_file() {
            if let Ok(meta_conn) = open_ro(&meta_path) {
                for sql in [
                    "SELECT asset_id, metadata_json FROM audio_metadata WHERE metadata_json IS NOT NULL",
                    "SELECT audio_id, ui_annotation FROM police_metadata WHERE ui_annotation IS NOT NULL",
                    "SELECT audio_id, ui_annotation FROM metadata WHERE ui_annotation IS NOT NULL",
                ] {
                    if let Ok(mut stmt) = meta_conn.prepare_cached(sql) {
                        if let Ok(mut rows) = stmt.query([]) {
                            while let Ok(Some(row)) = rows.next() {
                                if let (Ok(aid), Ok(ann)) =
                                    (row.get::<_, String>(0), row.get::<_, String>(1))
                                {
                                    annotations_by_audio.entry(aid).or_insert(ann);
                                }
                            }
                            break;
                        }
                    }
                }
            }
        }

        let conn = open_ro(&tracks_path)?;
        let mut index = Self {
            loaded: true,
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
                                index.by_stream_id.entry(sid).or_insert(idx);
                            }
                            if let Some(wh) = v
                                .get("wave_hash")
                                .and_then(|x| x.as_str())
                                .and_then(crate::parse_hex_u32)
                            {
                                index.by_wave_hash.entry(wh).or_insert(idx);
                            }
                        }
                    }

                    index.by_audio_id.entry(id.clone()).or_insert(idx);
                    let cues = cues_by_audio.remove(&id).unwrap_or_default();
                    let ui_annotation = annotations_by_audio.remove(&id);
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

    /// Resolve a 32-bit (or 29-bit stream) police wave hash across both in-memory small packs and
    /// the 1.1M-row on-demand B-tree SQLite database (< 0.2 ms per dispatch hit).
    pub fn resolve_u32(&self, val: u32) -> Option<(&'static str, PoliceTrack)> {
        if let Some((kind, tr)) = self.lookup_any_u32(val) {
            return Some((kind, tr.clone()));
        }
        let (kind, wave, bank) = if let Some(&bank) = self.wave_to_bank.get(&val) {
            ("wave_hash", val, bank)
        } else {
            let masked = val & 0x1FFF_FFFF;
            if masked != val {
                let &bank = self.wave_to_bank.get(&masked)?;
                ("stream_id", masked, bank)
            } else {
                return None;
            }
        };

        let audio_id = format!("audio_{bank:x}_{wave:08x}");
        let mut cues = Vec::new();
        let mut max_end: f32 = 0.0;

        if let Some(ref conn_mtx) = self.sub_conn {
            if let Ok(conn) = conn_mtx.lock() {
                if let Ok(mut stmt) = conn.prepare_cached(
                    "SELECT a, b, COALESCE(src, ''), COALESCE(zh, ''), speaker FROM subtitle_cue WHERE audio_id = ?1 ORDER BY a",
                ) {
                    if let Ok(mut rows) = stmt.query([&audio_id]) {
                        while let Ok(Some(row)) = rows.next() {
                            if let (Ok(a), Ok(b), Ok(src), Ok(zh), Ok(speaker)) = (
                                row.get::<_, f64>(0),
                                row.get::<_, f64>(1),
                                row.get::<_, String>(2),
                                row.get::<_, String>(3),
                                row.get::<_, Option<String>>(4),
                            ) {
                                let end_f = b as f32;
                                if end_f > max_end {
                                    max_end = end_f;
                                }
                                cues.push(SubtitleCue {
                                    start_sec: a as f32,
                                    end_sec: end_f,
                                    source: src,
                                    translated: zh,
                                    speaker,
                                });
                            }
                        }
                    }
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

        Some((
            kind,
            PoliceTrack {
                n: 0,
                title: audio_id.clone(),
                id: audio_id,
                duration_sec: max_end.max(3.0),
                cues,
                ui_annotation,
            },
        ))
    }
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
