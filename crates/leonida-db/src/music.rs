use anyhow::Result;
use leonida_core::{LyricsLine, LyricsPanelState, SubtitleCue};
use rusqlite::{Connection, OpenFlags};
use rustc_hash::FxHashMap;
use serde_json::Value;
use std::path::Path;

#[derive(Debug, Clone)]
pub struct MusicTrack {
    pub n: i64,
    pub id: String,
    pub title: String,
    pub artists: String,
    pub duration_sec: f32,
    pub cues: Vec<SubtitleCue>,
}

#[derive(Debug, Default)]
pub struct MusicIndex {
    pub tracks: Vec<MusicTrack>,
    pub cue_count: usize,
    pub by_game_recording_hash: FxHashMap<u32, usize>,
    pub by_sound_hash: FxHashMap<u32, usize>,
    pub by_bank_stream: FxHashMap<(u64, u32), usize>,
    pub by_container_wave: FxHashMap<(u32, u32), usize>,
    pub by_wave_hash: FxHashMap<u32, usize>,
    pub by_stream_id: FxHashMap<u32, usize>,
    pub by_track_id: FxHashMap<String, usize>,
    /// Tracks whose `game_recording.duration_ms` is unique across the music catalog (`None` = collision).
    pub by_unique_duration_ms: FxHashMap<u32, Option<usize>>,
}

impl MusicIndex {
    pub fn load(music_dir: &Path, lang: &str) -> Result<Self> {
        let tracks_path = music_dir.join("tracks.sqlite");
        if !tracks_path.is_file() {
            return Ok(Self::default());
        }

        let sub_path = music_dir.join(format!("subtitles.{lang}.sqlite"));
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
                let cue = SubtitleCue {
                    start_sec: row.get::<_, f64>(1)? as f32,
                    end_sec: row.get::<_, f64>(2)? as f32,
                    source: row.get(3)?,
                    translated: row.get(4)?,
                    speaker: row.get(5)?,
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
            let mut artists = String::new();
            let mut gr_hash: Option<u32> = None;
            let mut sound_hash: Option<u32> = None;

            let idx = index.tracks.len();

            if let Some(ref s) = info_str {
                if let Ok(v) = serde_json::from_str::<Value>(s) {
                    if let Some(t) = v
                        .get("display_title")
                        .and_then(|x| x.as_str())
                        .filter(|x| !x.is_empty())
                    {
                        title = t.to_string();
                    } else if let Some(t) = v
                        .get("title")
                        .and_then(|x| x.as_str())
                        .filter(|x| !x.is_empty())
                    {
                        title = t.to_string();
                    }
                    if let Some(a) = v.get("artist").and_then(|x| x.as_str()) {
                        artists = a.to_string();
                    }
                    if let Some(gr) = v.get("game_recording") {
                        if let Some(dur_ms) = gr.get("duration_ms").and_then(|x| x.as_u64()) {
                            if dur_ms > 1000 && dur_ms < u32::MAX as u64 {
                                let key = dur_ms as u32;
                                index
                                    .by_unique_duration_ms
                                    .entry(key)
                                    .and_modify(|slot| *slot = None)
                                    .or_insert(Some(idx));
                            }
                        }
                        if let Some(h) = gr
                            .get("hash")
                            .and_then(|x| x.as_str())
                            .and_then(crate::parse_hex_u32)
                        {
                            gr_hash = Some(h);
                        }
                        if let Some(sh) = gr
                            .get("sound_hash")
                            .and_then(|x| x.as_str())
                            .and_then(crate::parse_hex_u32)
                        {
                            sound_hash = Some(sh);
                        }
                        if artists.is_empty() {
                            if let Some(arr) = gr.get("artists").and_then(|x| x.as_array()) {
                                let joined: Vec<&str> =
                                    arr.iter().filter_map(|x| x.as_str()).collect();
                                if !joined.is_empty() {
                                    artists = joined.join(", ");
                                }
                            }
                        }
                        if let Some(streams) = gr.get("streams").and_then(|x| x.as_array()) {
                            for pair in streams {
                                if let Some(arr) = pair.as_array() {
                                    if arr.len() >= 2 {
                                        if let (Some(b), Some(st)) =
                                            (arr[0].as_str(), arr[1].as_str())
                                        {
                                            if let (Some(bk), Some(sid)) =
                                                (crate::parse_bank_key(b), crate::parse_hex_u32(st))
                                            {
                                                index
                                                    .by_bank_stream
                                                    .entry((bk, sid))
                                                    .or_insert(idx);
                                                index.by_stream_id.entry(sid).or_insert(idx);
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        if let Some(waves) = gr.get("waves").and_then(|x| x.as_array()) {
                            for w in waves {
                                let (c, wh) = if let Some(arr) = w.as_array() {
                                    (
                                        arr.first()
                                            .and_then(|x| x.as_str())
                                            .and_then(crate::parse_hex_u32),
                                        arr.get(1)
                                            .and_then(|x| x.as_str())
                                            .and_then(crate::parse_hex_u32),
                                    )
                                } else {
                                    (
                                        w.get("container_hash")
                                            .and_then(|x| x.as_str())
                                            .and_then(crate::parse_hex_u32),
                                        w.get("wave_hash")
                                            .and_then(|x| x.as_str())
                                            .and_then(crate::parse_hex_u32),
                                    )
                                };
                                if let Some(wh_val) = wh {
                                    index.by_wave_hash.entry(wh_val).or_insert(idx);
                                    index
                                        .by_stream_id
                                        .entry(wh_val & 0x1FFF_FFFF)
                                        .or_insert(idx);
                                }
                                if let (Some(ch), Some(wh_val)) = (c, wh) {
                                    index.by_container_wave.entry((ch, wh_val)).or_insert(idx);
                                }
                            }
                        }
                        if let Some(audio_arr) = gr.get("audio").and_then(|x| x.as_array()) {
                            for a in audio_arr {
                                if let Some(st) = a
                                    .get("stream")
                                    .and_then(|x| x.as_str())
                                    .and_then(crate::parse_hex_u32)
                                {
                                    index.by_stream_id.entry(st).or_insert(idx);
                                    if let Some(b) = a
                                        .get("bank")
                                        .and_then(|x| x.as_str())
                                        .and_then(crate::parse_bank_key)
                                    {
                                        index.by_bank_stream.entry((b, st)).or_insert(idx);
                                    }
                                }
                            }
                        }
                    }
                }
            }

            if let Some(h) = gr_hash {
                index.by_game_recording_hash.entry(h).or_insert(idx);
            }
            if let Some(sh) = sound_hash {
                index.by_sound_hash.entry(sh).or_insert(idx);
            }
            index.by_track_id.entry(id.clone()).or_insert(idx);

            let cues = cues_by_audio.remove(&id).unwrap_or_default();
            index.tracks.push(MusicTrack {
                n,
                id,
                title,
                artists,
                duration_sec,
                cues,
            });
        }

        Ok(index)
    }

    pub fn get_by_game_recording_hash(&self, hash: u32) -> Option<(usize, &MusicTrack)> {
        self.by_game_recording_hash
            .get(&hash)
            .map(|&i| (i, &self.tracks[i]))
    }

    pub fn get_by_sound_hash(&self, hash: u32) -> Option<(usize, &MusicTrack)> {
        self.by_sound_hash.get(&hash).map(|&i| (i, &self.tracks[i]))
    }

    pub fn get_by_bank_stream(&self, bank: &str, stream_id: u32) -> Option<(usize, &MusicTrack)> {
        let bk = crate::parse_bank_key(bank)?;
        self.by_bank_stream
            .get(&(bk, stream_id))
            .map(|&i| (i, &self.tracks[i]))
    }

    pub fn get_by_container_wave(
        &self,
        container_hash: u32,
        wave_hash: u32,
    ) -> Option<(usize, &MusicTrack)> {
        self.by_container_wave
            .get(&(container_hash, wave_hash))
            .map(|&i| (i, &self.tracks[i]))
    }

    pub fn get_by_track_id(&self, track_id: &str) -> Option<(usize, &MusicTrack)> {
        self.by_track_id
            .get(track_id)
            .map(|&i| (i, &self.tracks[i]))
    }

    /// Match a streaming track by exact (or ±1 ms) `game_recording.duration_ms` when unique across the catalog.
    pub fn get_by_unique_duration_ms(&self, dur_ms: u32) -> Option<(usize, &MusicTrack)> {
        for cand in [dur_ms, dur_ms.saturating_sub(1), dur_ms.saturating_add(1)] {
            if let Some(Some(i)) = self.by_unique_duration_ms.get(&cand) {
                return Some((*i, &self.tracks[*i]));
            }
        }
        None
    }

    /// Fast O(1) multi-key u32 match across recording hash, sound hash, wave hash, and stream id.
    pub fn lookup_any_u32(&self, hash: u32) -> Option<(&'static str, usize, &MusicTrack)> {
        if let Some(&i) = self.by_game_recording_hash.get(&hash) {
            return Some(("gr", i, &self.tracks[i]));
        }
        if let Some(&i) = self.by_sound_hash.get(&hash) {
            return Some(("snd", i, &self.tracks[i]));
        }
        if let Some(&i) = self.by_wave_hash.get(&hash) {
            return Some(("wave", i, &self.tracks[i]));
        }
        if let Some(&i) = self.by_stream_id.get(&hash) {
            return Some(("stream", i, &self.tracks[i]));
        }
        None
    }

    pub fn build_lyrics_panel(
        &self,
        track_idx: usize,
        station_name: &str,
        pos_sec: f32,
        max_visible_lines: usize,
    ) -> LyricsPanelState {
        let Some(track) = self.tracks.get(track_idx) else {
            return LyricsPanelState::default();
        };

        let cues = &track.cues;
        let active_index = if cues.is_empty() {
            None
        } else {
            // Find the last cue whose start_sec <= pos_sec and end_sec >= pos_sec
            let pos = cues.partition_point(|c| c.start_sec <= pos_sec);
            if pos > 0 && pos_sec <= cues[pos - 1].end_sec {
                Some(pos - 1)
            } else {
                None
            }
        };

        let visible_cap = max_visible_lines.max(1);
        let (win_start, win_end) = if cues.is_empty() {
            (0, 0)
        } else if cues.len() <= visible_cap {
            (0, cues.len())
        } else {
            let center = active_index.unwrap_or_else(|| {
                cues.partition_point(|c| c.start_sec <= pos_sec)
                    .min(cues.len().saturating_sub(1))
            });
            let half = visible_cap / 2;
            let start = center.saturating_sub(half).min(cues.len() - visible_cap);
            (start, start + visible_cap)
        };

        let lines = (win_start..win_end)
            .map(|i| {
                let c = &cues[i];
                let is_active = active_index == Some(i);
                let progress = if is_active {
                    let span = (c.end_sec - c.start_sec).max(0.001);
                    ((pos_sec - c.start_sec) / span).clamp(0.0, 1.0)
                } else if active_index.is_some_and(|a| i < a) {
                    1.0
                } else {
                    0.0
                };
                LyricsLine {
                    index: i,
                    start_sec: c.start_sec,
                    end_sec: c.end_sec,
                    source: c.source.clone(),
                    translated: c.translated.clone(),
                    is_active,
                    progress,
                }
            })
            .collect();

        LyricsPanelState {
            visible: true,
            station_name: station_name.to_string(),
            track_title: track.title.clone(),
            artist: track.artists.clone(),
            position_sec: pos_sec,
            duration_sec: track.duration_sec,
            active_index,
            lines,
            alpha: 1.0,
        }
    }
}
