use anyhow::Result;
use leonida_core::{joaat, SubtitleCue};
use rusqlite::{Connection, OpenFlags};
use rustc_hash::FxHashMap;
use serde_json::Value;
use std::hash::Hash;
use std::path::Path;

const STREAM_MASK: u32 = 0x1fff_ffff;
const COLLISION: usize = usize::MAX;

fn valid_hash(value: u32) -> bool {
    value != 0 && value != u32::MAX
}

fn unique_match<'a>(
    mut hits: impl Iterator<Item = (&'static str, usize, &'a NpcTrack)>,
) -> Option<(&'static str, usize, &'a NpcTrack)> {
    let first = hits.next()?;
    hits.all(|candidate| candidate.1 == first.1)
        .then_some(first)
}

fn index_unique<K: Eq + Hash>(index: &mut FxHashMap<K, usize>, key: K, id: usize) {
    let current = index.entry(key).or_insert(id);
    if *current != id {
        *current = COLLISION;
    }
}

fn index_bank(index: &mut FxHashMap<u32, Option<u64>>, hash: u32, bank: Option<u64>) {
    if valid_hash(hash) && bank.is_some() {
        let slot = index.entry(hash).or_insert(bank);
        if *slot != bank {
            *slot = None;
        }
    }
}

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
    pub by_voice_stream: FxHashMap<(u32, u32), usize>,
    pub by_voice_context: FxHashMap<(u32, u32), usize>,
    pub by_voice_ctx_var: FxHashMap<(u32, u32, u16), usize>,
    pub by_name_joaat: FxHashMap<u32, usize>,
    pub by_unique_name_joaat: FxHashMap<u32, Option<usize>>,
    pub by_audio_id: FxHashMap<String, usize>,
    pub bank_by_container: FxHashMap<u32, Option<u64>>,
    pub bank_by_voice: FxHashMap<u32, Option<u64>>,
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
                    let bank = v["bank"].as_str().and_then(crate::parse_bank_key);
                    let parsed_sid = v["stream_id"].as_str().and_then(crate::parse_hex_u32);
                    if let Some(sid) = parsed_sid {
                        index.by_stream_id.entry(sid & STREAM_MASK).or_insert(idx);
                        if let Some(bk) = bank {
                            index.by_bank_stream.entry((bk, sid)).or_insert(idx);
                        }
                    }
                    if let Some(ch) = v
                        .get("container_hash")
                        .and_then(|x| x.as_str())
                        .and_then(crate::parse_hex_u32)
                    {
                        index.by_container_hash.entry(ch).or_insert(idx);
                        index_bank(&mut index.bank_by_container, ch, bank);
                        if let Some(sid) = parsed_sid {
                            index_unique(
                                &mut index.by_container_stream,
                                (ch, sid & STREAM_MASK),
                                idx,
                            );
                        }
                    }
                    if let Some(orig) = v
                        .get("original_name")
                        .and_then(|x| x.as_str())
                        .filter(|x| !x.is_empty())
                    {
                        original_name = orig.to_string();
                        let nj = joaat(orig);
                        index.by_name_joaat.entry(nj).or_insert(idx);
                        index
                            .by_unique_name_joaat
                            .entry(nj)
                            .and_modify(|slot| *slot = None)
                            .or_insert(Some(idx));
                    }
                    let variation = match v["take"].as_u64() {
                        Some(take) => u16::try_from(take).ok(),
                        None => parse_trailing_variation(&original_name),
                    }
                    .filter(|&take| take != 0);
                    let ctx_hash = v
                        .get("context_hash")
                        .and_then(|x| x.as_str())
                        .and_then(crate::parse_hex_u32);
                    if let Some(ctx) = ctx_hash {
                        index.by_context_hash.entry(ctx).or_insert(idx);
                        index
                            .by_unique_context_hash
                            .entry(ctx)
                            .and_modify(|slot| *slot = None)
                            .or_insert(Some(idx));
                    }
                    if let Some(vhs) = v.get("voice_hashes").and_then(|x| x.as_array()) {
                        for vh in vhs {
                            if let Some(vh_u32) = vh.as_str().and_then(crate::parse_hex_u32) {
                                index.by_voice_hash.entry(vh_u32).or_insert(idx);
                                index_bank(&mut index.bank_by_voice, vh_u32, bank);
                                if let Some(sid) = parsed_sid {
                                    index_unique(
                                        &mut index.by_voice_stream,
                                        (vh_u32, sid & STREAM_MASK),
                                        idx,
                                    );
                                }
                                if let Some(ctx) = ctx_hash {
                                    index_unique(&mut index.by_voice_context, (vh_u32, ctx), idx);
                                    if let Some(var) = variation {
                                        index_unique(
                                            &mut index.by_voice_ctx_var,
                                            (vh_u32, ctx, var),
                                            idx,
                                        );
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

        index.by_container_stream.retain(|_, i| *i != COLLISION);
        index.by_voice_stream.retain(|_, i| *i != COLLISION);
        index.by_voice_context.retain(|_, i| *i != COLLISION);
        index.by_voice_ctx_var.retain(|_, i| *i != COLLISION);
        Ok(index)
    }

    /// An unknown speaker has no bank hint. Ambiguous or conflicting hints veto a fallback.
    pub(crate) fn speech_bank(&self, container: u32, voices: [u32; 2]) -> Result<Option<u64>, ()> {
        let mut bank = None;
        for hint in [
            self.bank_by_container.get(&container),
            self.bank_by_voice.get(&voices[0]),
            self.bank_by_voice.get(&voices[1]),
        ]
        .into_iter()
        .flatten()
        {
            let candidate = hint.ok_or(())?;
            if bank
                .replace(candidate)
                .is_some_and(|prev| prev != candidate)
            {
                return Err(());
            }
        }
        Ok(bank)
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
        if pos > 0 && elapsed_sec < cues[pos - 1].end_sec {
            Some(&cues[pos - 1])
        } else {
            None
        }
    }

    pub fn get_by_bank_stream(&self, bank: &str, stream_id: u32) -> Option<(usize, &NpcTrack)> {
        let bk = crate::parse_bank_key(bank)?;
        self.by_bank_stream
            .get(&(bk, stream_id))
            .map(|&i| (i, &self.tracks[i]))
    }

    pub fn get_by_container_hash(&self, container_hash: u32) -> Option<(usize, &NpcTrack)> {
        self.by_container_hash
            .get(&container_hash)
            .map(|&i| (i, &self.tracks[i]))
    }

    pub fn get_by_context_hash(&self, context_hash: u32) -> Option<(usize, &NpcTrack)> {
        self.by_context_hash
            .get(&context_hash)
            .map(|&i| (i, &self.tracks[i]))
    }

    pub fn get_by_voice_context(
        &self,
        voice_hash: u32,
        context_hash: u32,
    ) -> Option<(usize, &NpcTrack)> {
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
        self.by_audio_id
            .get(audio_id)
            .map(|&i| (i, &self.tracks[i]))
    }

    pub fn get_by_container_stream(
        &self,
        container_hash: u32,
        stream_id: u32,
    ) -> Option<(usize, &NpcTrack)> {
        self.by_container_stream
            .get(&(container_hash, stream_id & STREAM_MASK))
            .map(|&i| (i, &self.tracks[i]))
    }

    pub fn get_by_voice_stream(
        &self,
        voice_hash: u32,
        stream_id: u32,
    ) -> Option<(usize, &NpcTrack)> {
        self.by_voice_stream
            .get(&(voice_hash, stream_id & STREAM_MASK))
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

    /// A live wave takes precedence. Context and take can be stale during a line change.
    pub fn resolve_speech_exact(
        &self,
        container_hash: u32,
        voice0: u32,
        voice1: u32,
        wave_hash: u32,
        ctx_hash: u32,
        variation: u32,
    ) -> Option<(&'static str, usize, &NpcTrack)> {
        let voices = [voice0, voice1].into_iter().filter(|v| valid_hash(*v));
        if valid_hash(wave_hash) {
            let container = valid_hash(container_hash)
                .then(|| self.get_by_container_stream(container_hash, wave_hash))
                .flatten()
                .map(|(i, t)| ("container+stream", i, t));
            let speakers = voices.filter_map(|v| {
                let (i, t) = self.get_by_voice_stream(v, wave_hash)?;
                Some(("voice+stream", i, t))
            });
            let mut hits = container.into_iter().chain(speakers).peekable();
            if hits.peek().is_some() {
                return unique_match(hits);
            }
            let i = (*self.by_unique_name_joaat.get(&wave_hash)?)?;
            return Some(("unique_wave", i, &self.tracks[i]));
        }

        if !valid_hash(ctx_hash) || variation == 0 {
            return None;
        }
        let take = u16::try_from(variation).ok()?;
        unique_match(voices.filter_map(|v| {
            let (i, t) = self.get_by_voice_ctx_var(v, ctx_hash, take)?;
            Some(("voice+ctx+var", i, t))
        }))
    }

    /// Diagnostic lookup with a known context and a window of candidate identifiers.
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
        let valid = || words.iter().copied().filter(|&w| valid_hash(w) && w > 32);
        let voices = || valid().filter(|v| self.by_voice_hash.contains_key(v));
        let containers = valid().filter(|c| self.by_container_hash.contains_key(c));
        let streams: Vec<_> = valid()
            .map(|v| v & STREAM_MASK)
            .filter(|s| self.by_stream_id.contains_key(s))
            .collect();
        let mut hits = containers
            .flat_map(|c| {
                streams.iter().filter_map(move |&s| {
                    let (i, t) = self.get_by_container_stream(c, s)?;
                    Some(("container+stream", i, t))
                })
            })
            .chain(voices().flat_map(|v| {
                streams.iter().filter_map(move |&s| {
                    let (i, t) = self.get_by_voice_stream(v, s)?;
                    Some(("voice+stream", i, t))
                })
            }))
            .peekable();
        if hits.peek().is_some() {
            return unique_match(hits);
        }

        if valid_hash(ctx_hash) {
            if let Some(take) = exact_variation {
                return unique_match(voices().filter_map(|v| {
                    let (i, t) = self.get_by_voice_ctx_var(v, ctx_hash, take)?;
                    Some(("voice+ctx+var", i, t))
                }));
            }
            let mut speakers = voices()
                .filter_map(|v| {
                    let (i, t) = self.get_by_voice_context(v, ctx_hash)?;
                    Some(("voice+ctx", i, t))
                })
                .peekable();
            if speakers.peek().is_some() {
                return unique_match(speakers);
            }
        }
        let by_name = self
            .by_unique_name_joaat
            .get(&finalized_ctx)
            .copied()
            .flatten()
            .map(|i| ("name", i, &self.tracks[i]));
        let by_context = self
            .by_unique_context_hash
            .get(&ctx_hash)
            .copied()
            .flatten()
            .map(|i| ("unique_ctx", i, &self.tracks[i]));
        unique_match(by_name.into_iter().chain(by_context))
    }

    /// Diagnostic candidate, never an authority for selecting a live subtitle.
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
    let (_, suffix) = original_name.rsplit_once('_')?;
    if suffix.is_empty() || !suffix.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    suffix.parse::<u16>().ok()
}
