use anyhow::Result;
use leonida_core::{joaat, SubtitleCue};
use rusqlite::{Connection, OpenFlags};
use rustc_hash::FxHashMap;
use serde_json::Value;
use std::path::Path;

pub mod recordings;

#[derive(Debug, Clone)]
pub struct RadioTrack {
    pub n: i64,
    pub id: String,
    pub title: String,
    pub station_name: String,
    pub is_station_specific: bool,
    pub program_name: String,
    pub duration_sec: f32,
    pub cues: Vec<SubtitleCue>,
}

#[derive(Debug, Default)]
pub struct RadioIndex {
    pub tracks: Vec<RadioTrack>,
    pub cue_count: usize,
    pub by_bank_stream: FxHashMap<(u64, u32), usize>,
    pub by_stream_id: FxHashMap<u32, usize>,
    pub by_bank_hash: FxHashMap<u32, usize>,
    pub by_audio_id: FxHashMap<String, usize>,
    /// Slot entry hash -> (track, duration in ms). Only an entry can use this key.
    pub by_recording: FxHashMap<u32, (usize, u32)>,
    pub by_wave_hash: FxHashMap<u32, usize>,
    pub by_wave_name_joaat: FxHashMap<u32, usize>,
    pub by_trackid: FxHashMap<i64, usize>,
    pub station_by_bank_hash: FxHashMap<u32, String>,
    pub station_by_wave_hash: FxHashMap<u32, String>,
    /// Long radio segments (>=25s) whose 50ms-quantized raw duration is unique (`None` = collision).
    pub by_unique_dur_bucket: FxHashMap<u32, Option<usize>>,
}

impl RadioIndex {
    pub fn load(radio_dir: &Path, lang: &str) -> Result<Self> {
        let tracks_path = radio_dir.join("tracks.sqlite");
        if !tracks_path.is_file() {
            return Ok(Self::default());
        }

        let sub_path = radio_dir.join(format!("subtitles.{lang}.sqlite"));
        let mut cues_by_audio: FxHashMap<String, Vec<SubtitleCue>> = FxHashMap::default();
        let mut cue_count = 0usize;

        if sub_path.is_file() {
            let sub_conn =
                Connection::open_with_flags(&sub_path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
            let mut stmt = sub_conn.prepare_cached(
                "SELECT audio_id, a, b, COALESCE(src, ''), COALESCE(zh, ''), speaker FROM subtitle_cue ORDER BY audio_id, a",
            )?;
            let mut rows = stmt.query([])?;
            while let Some(row) = rows.next()? {
                let audio_id: String = row.get(0)?;
                let raw_speaker: Option<String> = row.get(5)?;
                let cue = SubtitleCue {
                    start_sec: row.get::<_, f64>(1)? as f32,
                    end_sec: row.get::<_, f64>(2)? as f32,
                    source: row.get(3)?,
                    translated: row.get(4)?,
                    speaker: sanitize_db_speaker(raw_speaker),
                };
                cues_by_audio.entry(audio_id).or_default().push(cue);
                cue_count += 1;
            }
        }

        let conn = Connection::open_with_flags(&tracks_path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let mut stmt = conn.prepare_cached(
            "SELECT n, id, COALESCE(title, ''), COALESCE(duration, 0.0), info FROM tracks",
        )?;
        let mut rows = stmt.query([])?;

        let mut index = Self {
            cue_count,
            ..Default::default()
        };

        while let Some(row) = rows.next()? {
            let n: i64 = row.get(0)?;
            let id: String = row.get(1)?;
            let raw_title: String = row.get(2)?;
            let duration_sec = row.get::<_, f64>(3)? as f32;
            let info_str: Option<String> = row.get(4)?;

            let mut title = raw_title;
            let mut program_name = String::new();
            let mut station_name_owned = String::new();
            let mut is_station_specific = false;
            let mut raw_dur_est: Option<f32> = None;
            let idx = index.tracks.len();

            if let Some(ref s) = info_str {
                if let Ok(v) = serde_json::from_str::<Value>(s) {
                    if let Some(est) = v.get("duration_estimate").and_then(|x| x.as_f64()) {
                        raw_dur_est = Some(est as f32);
                    }
                    if let Some(t) = v
                        .get("display_title")
                        .and_then(|x| x.as_str())
                        .filter(|x| !x.is_empty())
                    {
                        title = t.to_string();
                    }
                    let mut station_name: Option<String> = None;
                    if let Some(refs) = v.get("refs").and_then(|x| x.as_array()) {
                        if let Some(first_ref) = refs.first() {
                            if let Some(p) = first_ref.get("program").and_then(|x| x.as_str()) {
                                program_name = p.to_string();
                            }
                            if let Some(st) = first_ref
                                .get("station")
                                .and_then(|x| x.as_str())
                                .filter(|s| !s.is_empty())
                            {
                                station_name = Some(st.to_string());
                                station_name_owned = st.to_string();
                                let cat = first_ref
                                    .get("category")
                                    .and_then(|x| x.as_str())
                                    .unwrap_or_default();
                                is_station_specific = !matches!(cat, "advert" | "news");
                            }
                        }
                    }
                    if let (Some(b), Some(st)) = (
                        v.get("bank").and_then(|x| x.as_str()),
                        v.get("stream_id").and_then(|x| x.as_str()),
                    ) {
                        if let (Some(bk), Some(sid)) =
                            (crate::parse_bank_key(b), crate::parse_hex_u32(st))
                        {
                            index.by_bank_stream.entry((bk, sid)).or_insert(idx);
                            index.by_stream_id.entry(sid).or_insert(idx);
                        }
                        if let (Some(bh), Some(ref st_name)) =
                            (crate::parse_hex_u32(b), &station_name)
                        {
                            index
                                .station_by_bank_hash
                                .entry(bh)
                                .or_insert_with(|| st_name.clone());
                        }
                    }
                    if let Some(tid) = v.get("trackid").and_then(|x| x.as_i64()) {
                        index.by_trackid.entry(tid).or_insert(idx);
                    }
                    if let Some(waves) = v.get("wave_references").and_then(|x| x.as_array()) {
                        for w in waves {
                            if let Some(bh) = w
                                .get("bank_hash")
                                .and_then(|x| x.as_str())
                                .and_then(crate::parse_hex_u32)
                            {
                                index.by_bank_hash.entry(bh).or_insert(idx);
                                if let Some(ref st_name) = station_name {
                                    index
                                        .station_by_bank_hash
                                        .entry(bh)
                                        .or_insert_with(|| st_name.clone());
                                }
                            }
                            if let Some(wh) = w
                                .get("wave_hash")
                                .and_then(|x| x.as_str())
                                .and_then(crate::parse_hex_u32)
                            {
                                index.by_wave_hash.entry(wh).or_insert(idx);
                                if let Some(ref st_name) = station_name {
                                    index
                                        .station_by_wave_hash
                                        .entry(wh)
                                        .or_insert_with(|| st_name.clone());
                                }
                            }
                            if let Some(name) = w
                                .get("resolved_wave_name")
                                .and_then(|x| x.as_str())
                                .filter(|x| !x.is_empty())
                            {
                                index.by_wave_name_joaat.entry(joaat(name)).or_insert(idx);
                            }
                        }
                    }
                }
            }

            let raw_sec = raw_dur_est.unwrap_or_else(|| (duration_sec - 0.04).max(0.0));
            if (25.0..7200.0).contains(&raw_sec) {
                let bucket = (raw_sec * 20.0).round() as u32;
                index
                    .by_unique_dur_bucket
                    .entry(bucket)
                    .and_modify(|slot| *slot = None)
                    .or_insert(Some(idx));
            }

            index.by_audio_id.entry(id.clone()).or_insert(idx);
            let cues = cues_by_audio.remove(&id).unwrap_or_default();

            index.tracks.push(RadioTrack {
                n,
                id,
                title,
                station_name: station_name_owned,
                is_station_specific,
                program_name,
                duration_sec,
                cues,
            });
        }

        index.by_recording = recordings::load(radio_dir, &conn, &index).unwrap_or_default();
        Ok(index)
    }

    pub fn recording(&self, entry: u32) -> Option<(usize, u32, &RadioTrack)> {
        let &(idx, ms) = self.by_recording.get(&entry)?;
        Some((idx, ms, self.tracks.get(idx)?))
    }

    pub fn get_by_bank_stream(&self, bank: &str, stream_id: u32) -> Option<(usize, &RadioTrack)> {
        let bk = crate::parse_bank_key(bank)?;
        self.by_bank_stream
            .get(&(bk, stream_id))
            .map(|&i| (i, &self.tracks[i]))
    }

    pub fn get_by_audio_id(&self, audio_id: &str) -> Option<(usize, &RadioTrack)> {
        self.by_audio_id
            .get(audio_id)
            .map(|&i| (i, &self.tracks[i]))
    }

    pub fn get_by_wave_hash(&self, wave_hash: u32) -> Option<(usize, &RadioTrack)> {
        self.by_wave_hash
            .get(&wave_hash)
            .map(|&i| (i, &self.tracks[i]))
    }

    pub fn get_by_wave_name(&self, resolved_wave_name: &str) -> Option<(usize, &RadioTrack)> {
        self.by_wave_name_joaat
            .get(&joaat(resolved_wave_name))
            .map(|&i| (i, &self.tracks[i]))
    }

    pub fn get_by_trackid(&self, trackid: i64) -> Option<(usize, &RadioTrack)> {
        self.by_trackid.get(&trackid).map(|&i| (i, &self.tracks[i]))
    }

    /// Fast O(1) multi-key u32 match across wave hash, stream id, wave name JOAAT, and bank hash.
    pub fn lookup_any_u32(&self, hash: u32) -> Option<(&'static str, usize, &RadioTrack)> {
        if let Some(&i) = self.by_wave_hash.get(&hash) {
            return Some(("wave", i, &self.tracks[i]));
        }
        if let Some(&i) = self.by_stream_id.get(&hash) {
            return Some(("stream", i, &self.tracks[i]));
        }
        if let Some(&i) = self.by_wave_name_joaat.get(&hash) {
            return Some(("wname", i, &self.tracks[i]));
        }
        if let Some(&i) = self.by_bank_hash.get(&hash) {
            return Some(("bank", i, &self.tracks[i]));
        }
        None
    }

    pub fn lookup_cue_at(&self, track_idx: usize, pos_sec: f32) -> Option<&SubtitleCue> {
        let track = self.tracks.get(track_idx)?;
        let pos = track.cues.partition_point(|c| c.start_sec <= pos_sec);
        if pos > 0 && pos_sec <= track.cues[pos - 1].end_sec {
            Some(&track.cues[pos - 1])
        } else {
            None
        }
    }

    pub fn resolve_station_name_by_bank_hash(&self, bank_hash: u32) -> Option<&str> {
        self.station_by_bank_hash
            .get(&bank_hash)
            .map(|s| s.as_str())
    }

    pub fn resolve_station_name_by_wave_hash(&self, wave_hash: u32) -> Option<&str> {
        self.station_by_wave_hash
            .get(&wave_hash)
            .map(|s| s.as_str())
    }

    /// Fallback lookup for unique long radio programs (>=25s) by 50ms-quantized raw duration.
    pub fn get_by_unique_duration_sec(&self, dur_sec: f32) -> Option<(usize, &RadioTrack)> {
        if !(25.0..7200.0).contains(&dur_sec) {
            return None;
        }
        let b = (dur_sec * 20.0).round() as u32;
        if let Some(Some(i)) = self.by_unique_dur_bucket.get(&b) {
            return Some((*i, &self.tracks[*i]));
        }
        None
    }
}

fn sanitize_db_speaker(raw: Option<String>) -> Option<String> {
    let s = raw?.trim().to_string();
    if s.is_empty() {
        return None;
    }
    let low = s.to_ascii_lowercase();
    if matches!(low.as_str(), "unknown" | "none" | "null" | "n/a")
        || low.contains("0x")
        || s.starts_with("ST#")
    {
        return None;
    }
    Some(s)
}
