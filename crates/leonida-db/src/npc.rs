use anyhow::Result;
use leonida_core::{joaat, SubtitleCue};
use rusqlite::{Connection, OpenFlags};
use rustc_hash::FxHashMap;
use serde_json::Value;
use std::path::Path;

#[derive(Debug, Clone)]
pub struct NpcTrack {
    pub n: i64,
    pub audio_id: String,
    pub title: String,
    pub original_name: String,
    pub duration_sec: f32,
    pub cue_start: u32,
    pub cue_len: u32,
}

#[derive(Debug, Default)]
pub struct NpcIndex {
    pub tracks: Vec<NpcTrack>,
    pub cues_pool: Vec<SubtitleCue>,
    pub has_conversations_json: bool,
    pub by_bank_stream: FxHashMap<(u64, u32), usize>,
    pub by_container_stream: FxHashMap<(u32, u32), usize>,
    pub by_stream_id: FxHashMap<u32, usize>,
    pub by_container_hash: FxHashMap<u32, usize>,
    pub by_context_hash: FxHashMap<u32, usize>,
    pub by_unique_context_hash: FxHashMap<u32, Option<usize>>,
    pub by_voice_hash: FxHashMap<u32, usize>,
    pub by_voice_context: FxHashMap<(u32, u32), usize>,
    pub by_voice_ctx_var: FxHashMap<(u32, u32, u16), usize>,
    pub by_name_joaat: FxHashMap<u32, usize>,
    pub by_audio_id: FxHashMap<String, usize>,
}

impl NpcIndex {
    pub fn load(npc_dir: &Path, lang: &str) -> Result<Self> {
        // Prefer stripped `tracks.sqlite`, fallback to original `fingerprints.sqlite` (reading ONLY `tracks` table).
        let tracks_path = {
            let stripped = npc_dir.join("tracks.sqlite");
            if stripped.is_file() {
                stripped
            } else {
                npc_dir.join("fingerprints.sqlite")
            }
        };
        if !tracks_path.is_file() {
            return Ok(Self::default());
        }

        let sub_path = npc_dir.join(format!("subtitles.{lang}.sqlite"));
        let mut cues_by_audio: FxHashMap<String, Vec<SubtitleCue>> = FxHashMap::default();
        let mut total_cues = 0usize;

        if sub_path.is_file() {
            let sub_conn = Connection::open_with_flags(&sub_path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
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
                total_cues += 1;
            }
        }

        let conn = Connection::open_with_flags(&tracks_path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let mut stmt = conn.prepare_cached(
            "SELECT n, id, COALESCE(title, ''), COALESCE(duration, 0.0), info FROM tracks",
        )?;
        let mut rows = stmt.query([])?;

        let mut index = Self {
            cues_pool: Vec::with_capacity(total_cues),
            has_conversations_json: npc_dir.join("conversations.json").is_file(),
            ..Default::default()
        };

        while let Some(row) = rows.next()? {
            let n: i64 = row.get(0)?;
            let audio_id: String = row.get(1)?;
            let title: String = row.get(2)?;
            let duration_sec = row.get::<_, f64>(3)? as f32;
            let info_str: Option<String> = row.get(4)?;

            let mut original_name = String::new();
            let idx = index.tracks.len();

            if let Some(ref s) = info_str {
                if let Ok(v) = serde_json::from_str::<Value>(s) {
                    let mut parsed_sid: Option<u32> = None;
                    if let (Some(b), Some(st)) = (
                        v.get("bank").and_then(|x| x.as_str()),
                        v.get("stream_id").and_then(|x| x.as_str()),
                    ) {
                        if let (Some(bk), Some(sid)) = (crate::parse_bank_key(b), crate::parse_hex_u32(st)) {
                            parsed_sid = Some(sid);
                            index.by_bank_stream.entry((bk, sid)).or_insert(idx);
                            index.by_stream_id.entry(sid).or_insert(idx);
                        }
                    }
                    if let Some(ch) = v.get("container_hash").and_then(|x| x.as_str()).and_then(crate::parse_hex_u32) {
                        index.by_container_hash.entry(ch).or_insert(idx);
                        if let Some(sid) = parsed_sid {
                            index.by_container_stream.entry((ch, sid)).or_insert(idx);
                            index.by_container_stream.entry((ch, sid & 0x1FFF_FFFF)).or_insert(idx);
                        }
                    }
                    if let Some(orig) = v.get("original_name").and_then(|x| x.as_str()).filter(|x| !x.is_empty()) {
                        original_name = orig.to_string();
                        index.by_name_joaat.entry(joaat(orig)).or_insert(idx);
                    }
                    let variation = parse_trailing_variation(&original_name);
                    let ctx_hash = v.get("context_hash").and_then(|x| x.as_str()).and_then(crate::parse_hex_u32);
                    if let Some(ctx) = ctx_hash {
                        index.by_context_hash.entry(ctx).or_insert(idx);
                        index
                            .by_unique_context_hash
                            .entry(ctx)
                            .and_modify(|slot| *slot = None)
                            .or_insert(Some(idx));
                        if let Some(vhs) = v.get("voice_hashes").and_then(|x| x.as_array()) {
                            for vh in vhs {
                                if let Some(vh_u32) = vh.as_str().and_then(crate::parse_hex_u32) {
                                    index.by_voice_hash.entry(vh_u32).or_insert(idx);
                                    index.by_voice_context.entry((vh_u32, ctx)).or_insert(idx);
                                    if let Some(var) = variation {
                                        index.by_voice_ctx_var.entry((vh_u32, ctx, var)).or_insert(idx);
                                    }
                                }
                            }
                        }
                    }
                }
            }

            index.by_audio_id.entry(audio_id.clone()).or_insert(idx);

            let (cue_start, cue_len) = if let Some(mut cues) = cues_by_audio.remove(&audio_id) {
                let start = index.cues_pool.len() as u32;
                let len = cues.len() as u32;
                index.cues_pool.append(&mut cues);
                (start, len)
            } else {
                (0, 0)
            };

            index.tracks.push(NpcTrack {
                n,
                audio_id,
                title,
                original_name,
                duration_sec,
                cue_start,
                cue_len,
            });
        }

        Ok(index)
    }

    #[inline]
    pub fn track_cues(&self, track: &NpcTrack) -> &[SubtitleCue] {
        let start = track.cue_start as usize;
        let end = start + track.cue_len as usize;
        &self.cues_pool[start..end]
    }

    pub fn cue_at(&self, track: &NpcTrack, elapsed_sec: f32) -> Option<&SubtitleCue> {
        let cues = self.track_cues(track);
        if cues.is_empty() {
            return None;
        }
        let pos = cues.partition_point(|c| c.start_sec <= elapsed_sec);
        if pos > 0 && elapsed_sec <= cues[pos - 1].end_sec {
            Some(&cues[pos - 1])
        } else {
            None
        }
    }

    pub fn get_by_bank_stream(&self, bank: &str, stream_id: u32) -> Option<(usize, &NpcTrack)> {
        let bk = crate::parse_bank_key(bank)?;
        self.by_bank_stream.get(&(bk, stream_id)).map(|&i| (i, &self.tracks[i]))
    }

    pub fn get_by_container_hash(&self, container_hash: u32) -> Option<(usize, &NpcTrack)> {
        self.by_container_hash.get(&container_hash).map(|&i| (i, &self.tracks[i]))
    }

    pub fn get_by_context_hash(&self, context_hash: u32) -> Option<(usize, &NpcTrack)> {
        self.by_context_hash.get(&context_hash).map(|&i| (i, &self.tracks[i]))
    }

    pub fn get_by_voice_context(&self, voice_hash: u32, context_hash: u32) -> Option<(usize, &NpcTrack)> {
        self.by_voice_context
            .get(&(voice_hash, context_hash))
            .map(|&i| (i, &self.tracks[i]))
    }

    pub fn get_by_original_name(&self, original_name: &str) -> Option<(usize, &NpcTrack)> {
        self.by_name_joaat
            .get(&joaat(original_name))
            .map(|&i| (i, &self.tracks[i]))
    }

    pub fn get_by_audio_id(&self, audio_id: &str) -> Option<(usize, &NpcTrack)> {
        self.by_audio_id.get(audio_id).map(|&i| (i, &self.tracks[i]))
    }

    pub fn get_by_container_stream(&self, container_hash: u32, stream_id: u32) -> Option<(usize, &NpcTrack)> {
        self.by_container_stream
            .get(&(container_hash, stream_id))
            .or_else(|| self.by_container_stream.get(&(container_hash, stream_id & 0x1FFF_FFFF)))
            .map(|&i| (i, &self.tracks[i]))
    }

    pub fn get_by_voice_ctx_var(
        &self,
        voice_hash: u32,
        context_hash: u32,
        variation: u16,
    ) -> Option<(usize, &NpcTrack)> {
        self.by_voice_ctx_var
            .get(&(voice_hash, context_hash, variation))
            .map(|&i| (i, &self.tracks[i]))
    }

    /// Resolve the exact spoken NPC track from an `audActiveSpeech` / `audSpeechSound` memory
    /// window (`u32` words) plus known `context_hash` (`speech+0x94`).
    ///
    /// Priority order (100% 1-to-1 exact before falling back to context):
    /// 1. `(container_hash, stream_id)` -> 35,485 / 35,485 zero-collision exact line match
    /// 2. `(voice_hash, context_hash, exact_variation)` -> only when `exact_variation` is explicitly known
    /// 3. `(voice_hash, context_hash)` -> 19,104 speaker-specific match
    /// 4. `original_name` finalized JOAAT -> exact line match
    /// 5. Unique-only `context_hash` fallback
    pub fn resolve_exact_from_words(
        &self,
        words: &[u32],
        ctx_hash: u32,
        finalized_ctx: u32,
    ) -> Option<(&'static str, usize, &NpcTrack)> {
        self.resolve_exact_from_words_with_var(words, ctx_hash, finalized_ctx, None)
    }

    pub fn resolve_exact_from_words_with_var(
        &self,
        words: &[u32],
        ctx_hash: u32,
        finalized_ctx: u32,
        exact_variation: Option<u16>,
    ) -> Option<(&'static str, usize, &NpcTrack)> {
        let mut containers: [u32; 8] = [0; 8];
        let mut n_containers = 0usize;
        let mut streams: [u32; 8] = [0; 8];
        let mut n_streams = 0usize;
        let mut voices: [u32; 8] = [0; 8];
        let mut n_voices = 0usize;

        for &w in words {
            if w == 0 || w == 0xFFFF_FFFF || w <= 32 {
                continue;
            }
            if n_containers < containers.len()
                && self.by_container_hash.contains_key(&w)
                && !containers[..n_containers].contains(&w)
            {
                containers[n_containers] = w;
                n_containers += 1;
            }
            let s_cand = if self.by_stream_id.contains_key(&w) {
                Some(w)
            } else {
                let m = w & 0x1FFF_FFFF;
                (m != w && self.by_stream_id.contains_key(&m)).then_some(m)
            };
            if let Some(s) = s_cand {
                if n_streams < streams.len() && !streams[..n_streams].contains(&s) {
                    streams[n_streams] = s;
                    n_streams += 1;
                }
            }
            if n_voices < voices.len()
                && self.by_voice_hash.contains_key(&w)
                && !voices[..n_voices].contains(&w)
            {
                voices[n_voices] = w;
                n_voices += 1;
            }
        }

        // 1. Exact (container_hash, stream_id)
        for &c in &containers[..n_containers] {
            for &s in &streams[..n_streams] {
                if let Some((idx, tr)) = self.get_by_container_stream(c, s) {
                    return Some(("container+stream", idx, tr));
                }
            }
        }

        // 2. Exact (voice_hash, context_hash, exact_variation) — never guess from arbitrary small ints
        if ctx_hash != 0 {
            if let Some(var) = exact_variation {
                for &v in &voices[..n_voices] {
                    if let Some((idx, tr)) = self.get_by_voice_ctx_var(v, ctx_hash, var) {
                        return Some(("voice+ctx+var", idx, tr));
                    }
                }
            }
            // 3. Speaker-matched (voice_hash, context_hash)
            for &v in &voices[..n_voices] {
                if let Some((idx, tr)) = self.get_by_voice_context(v, ctx_hash) {
                    return Some(("voice+ctx", idx, tr));
                }
            }
        }

        // 4. Exact finalized original_name JOAAT
        if finalized_ctx != 0 {
            if let Some(&i) = self.by_name_joaat.get(&finalized_ctx) {
                return Some(("name", i, &self.tracks[i]));
            }
        }

        // 5. Unique-only context_hash fallback (never pick random 1-of-80 colliding generic lines)
        if ctx_hash != 0 {
            if let Some(Some(i)) = self.by_unique_context_hash.get(&ctx_hash) {
                return Some(("unique_ctx", *i, &self.tracks[*i]));
            }
        }

        None
    }

    /// Fast O(1) multi-key u32 match across context hash (`atPartialStringHash`), container, stream id, and name JOAAT.
    pub fn lookup_any_u32(&self, hash: u32) -> Option<(&'static str, usize, &NpcTrack)> {
        if let Some(&i) = self.by_context_hash.get(&hash) {
            return Some(("ctx", i, &self.tracks[i]));
        }
        if let Some(&i) = self.by_container_hash.get(&hash) {
            return Some(("container", i, &self.tracks[i]));
        }
        if let Some(&i) = self.by_stream_id.get(&hash) {
            return Some(("stream", i, &self.tracks[i]));
        }
        if let Some(&i) = self.by_name_joaat.get(&hash) {
            return Some(("name", i, &self.tracks[i]));
        }
        None
    }
}

fn parse_trailing_variation(original_name: &str) -> Option<u16> {
    let suffix = original_name.rsplit('_').next()?;
    if suffix.is_empty() || !suffix.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    suffix.parse::<u16>().ok()
}
