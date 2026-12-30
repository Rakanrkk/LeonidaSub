//! Ambient speech playback and overhead projection on the script thread.

use super::{
    is_readable, is_valid_user_ptr, natives, read_bytes, read_copy, read_ptr, Entity, FxHashMap,
    HudSnapshot, Instant, LeonidaConfig, LiveProbeEngine, OverheadCaption, Ped, SubtitleDatabase,
    VERIFIED_SKEL_HEAD_BONE_IDX,
};
use crate::host::RuntimeHost;
use crate::types::ScrVector3;
use leonida_core::{
    config::NpcOverheadConfig, joaat, partial_joaat, ChannelDisplayMode, SubtitleCue,
};
use leonida_db::{NpcIndex, PoliceTrack};
use std::mem::size_of;
use std::sync::Arc;
use std::time::Duration;

#[cfg(test)]
mod tests;

const DEFAULT_HEAD_Z_FALLBACK: f32 = 0.72;
const MAX_NEARBY_PEDS: usize = 256;
const MAX_NEARBY_ARRAY_HEADER_COUNT: usize = 4096;
const MAX_LOOKUP_CACHE_ENTRIES: usize = 512;
const MAX_LOS_CACHE_ENTRIES: usize = 256;
const MAX_HEAD_BONE_CACHE_ENTRIES: usize = 64;
const LOS_CACHE_TTL: Duration = Duration::from_millis(600);
const LOS_CACHE_REFRESH_LEAD: Duration = Duration::from_millis(120);
const MAX_LOS_CHECKS_PER_TICK: usize = 4;
const LOS_DISTANCE_MARGIN_M: f32 = 3.0;
const LOS_OCCLUSION_GRACE_MS: u64 = 650;
const RANGE_HYSTERESIS_M: f32 = 0.40;
const OUTSIDE_GRACE_MS: u64 = 150;
const TRANSIENT_MISS_GRACE_MS: u64 = 120;
const MAX_SKEL_DATAS: usize = 16;
const MAX_SKEL_TABLE_CAP: usize = 4096;
const INLINE_SKEL_TABLE_CAP: usize = 512;
const MAX_SKEL_BONES: u16 = 4096;
const MAX_RESOLVED_BONE_IDX: u32 = 1024;
const EMPTY_BONE_ID_SENTINEL: u32 = 0xFFFF_FFFF;
const HEAD_BONE_TAG_16BIT: u32 = 0x796E;

#[repr(C, align(16))]
#[derive(Clone, Copy, Default)]
struct AlignedVec4([f32; 4]);

#[derive(Clone, Copy)]
struct LosEntry {
    clear: bool,
    checked_at: Instant,
}

#[derive(Debug, Clone)]
enum Track {
    Npc(&'static str, usize),
    Officer(Arc<PoliceTrack>),
}

impl Track {
    fn same_recording(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Npc(_, a), Self::Npc(_, b)) => a == b,
            (Self::Officer(a), Self::Officer(b)) => a.id == b.id,
            _ => false,
        }
    }
}

#[derive(Default)]
struct LookupCache {
    entries: FxHashMap<Keys, Option<Track>>,
}

impl LookupCache {
    fn resolve(&mut self, keys: Keys, db: &SubtitleDatabase) -> Option<Track> {
        if let Some(cached) = self.entries.get(&keys) {
            return cached.clone();
        }
        let hit = db
            .npc
            .resolve_speech_exact(
                keys.container,
                keys.voice0,
                keys.voice1,
                keys.wave,
                keys.context,
                keys.take,
            )
            .map(|(kind, idx, _)| Track::Npc(kind, idx))
            .or_else(|| {
                let mut officer = db
                    .police
                    .resolve_officer(
                        &db.npc,
                        keys.container,
                        [keys.voice0, keys.voice1],
                        keys.wave,
                        keys.duration_ms,
                    )
                    .or_else(|| {
                        db.police.resolve_ped_fallback(
                            &db.npc,
                            keys.container,
                            [keys.voice0, keys.voice1],
                            keys.wave,
                            keys.duration_ms,
                        )
                    })?;
                officer.ui_annotation = None;
                Some(Track::Officer(Arc::new(officer)))
            });
        if self.entries.len() >= MAX_LOOKUP_CACHE_ENTRIES {
            self.entries.clear();
        }
        self.entries.insert(keys, hit.clone());
        hit
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum HeadBoneCacheKey {
    ModelInfo(usize),
    SkelChain(u64),
}

#[derive(Default, Clone)]
struct SpeakerStability {
    los_blocked_since: Option<Instant>,
    was_visible: bool,
    outside_since: Option<Instant>,
    miss_since: Option<Instant>,
    last_caption: Option<OverheadCaption>,
}

impl SpeakerStability {
    fn reset_speech_state(&mut self) {
        self.was_visible = false;
        self.outside_since = None;
        self.miss_since = None;
        self.last_caption = None;
    }

    fn note_los_blocked(&mut self, now: Instant) -> bool {
        let since = *self.los_blocked_since.get_or_insert(now);
        now.saturating_duration_since(since) <= Duration::from_millis(LOS_OCCLUSION_GRACE_MS)
    }

    fn clear_los_blocked(&mut self) {
        self.los_blocked_since = None;
    }

    fn evaluate_distance(&mut self, dist: f32, max_distance_m: f32, now: Instant) -> Option<bool> {
        if !dist.is_finite() {
            return None;
        }
        if dist <= max_distance_m {
            self.outside_since = None;
            return Some(false);
        }
        if self.was_visible && dist <= max_distance_m + RANGE_HYSTERESIS_M {
            let since = *self.outside_since.get_or_insert(now);
            if now.saturating_duration_since(since) <= Duration::from_millis(OUTSIDE_GRACE_MS) {
                return Some(true);
            }
        }
        self.was_visible = false;
        self.outside_since = None;
        None
    }

    fn record_visible(&mut self, caption: &OverheadCaption) {
        self.was_visible = true;
        self.miss_since = None;
        self.last_caption = Some(caption.clone());
    }

    fn clear_caption(&mut self) {
        self.miss_since = None;
        self.last_caption = None;
    }

    fn try_reuse_transient_miss(&mut self, now: Instant) -> Option<OverheadCaption> {
        let last = self.last_caption.as_ref()?;
        let since = *self.miss_since.get_or_insert(now);
        if now.saturating_duration_since(since) <= Duration::from_millis(TRANSIENT_MISS_GRACE_MS) {
            Some(last.clone())
        } else {
            None
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct LosCandidate {
    cped: usize,
    source: Source,
    ped: Ped,
    dist_sq: f32,
    tier: u8,
    was_cached_blocked: bool,
}

fn sort_los_candidates(candidates: &mut [LosCandidate]) {
    candidates.sort_unstable_by(|a, b| {
        a.tier
            .cmp(&b.tier)
            .then_with(|| a.dist_sq.total_cmp(&b.dist_sq))
    });
}

enum ProjectionOutcome {
    Visible(OverheadCaption),
    TransientMiss,
    Culled,
}

#[derive(Default)]
pub(super) struct NpcState {
    speakers: FxHashMap<usize, Speaker>,
    stability: FxHashMap<usize, SpeakerStability>,
    los_cache: FxHashMap<usize, LosEntry>,
    head_bone_by_model: FxHashMap<HeadBoneCacheKey, i32>,
    lookup_cache: LookupCache,
    last_player_pos: Option<ScrVector3>,
    last_speech_q_count: u32,
    logged: u32,
}

impl NpcState {
    pub(super) fn clear(&mut self) {
        self.speakers.clear();
        self.stability.clear();
        self.los_cache.clear();
        self.head_bone_by_model.clear();
        self.last_player_pos = None;
    }

    #[cfg(test)]
    fn cached_los(&self, cped: usize, now: Instant) -> Option<bool> {
        self.cached_los_status(cped, now).map(|(clear, _)| clear)
    }

    fn cached_los_status(&self, cped: usize, now: Instant) -> Option<(bool, bool)> {
        let entry = self.los_cache.get(&cped)?;
        let age = now.saturating_duration_since(entry.checked_at);
        if age < LOS_CACHE_TTL {
            let nearing_expiry = age >= LOS_CACHE_TTL.saturating_sub(LOS_CACHE_REFRESH_LEAD);
            Some((entry.clear, nearing_expiry))
        } else {
            None
        }
    }

    fn record_los(&mut self, cped: usize, clear: bool, now: Instant) {
        if self.los_cache.len() >= MAX_LOS_CACHE_ENTRIES {
            self.los_cache
                .retain(|_, e| now.saturating_duration_since(e.checked_at) < LOS_CACHE_TTL);
            if self.los_cache.len() >= MAX_LOS_CACHE_ENTRIES {
                self.los_cache.clear();
            }
        }
        self.los_cache.insert(
            cped,
            LosEntry {
                clear,
                checked_at: now,
            },
        );
    }

    fn remember(&mut self, cped: usize, source: Source) {
        let speaker = self.speakers.entry(cped).or_insert(Speaker {
            source,
            playback: None,
            seen: true,
        });
        let stability = self.stability.entry(cped).or_default();
        if speaker.source != source {
            speaker.source = source;
            speaker.playback = None;
            stability.reset_speech_state();
        }
        stability.clear_los_blocked();
        speaker.seen = true;
    }

    fn keep_tracked_seen(&mut self, cped: usize, source: Source) {
        let Some(speaker) = self.speakers.get_mut(&cped) else {
            return;
        };
        let stability = self.stability.entry(cped).or_default();
        if speaker.source != source {
            speaker.source = source;
            speaker.playback = None;
            stability.reset_speech_state();
        }
        speaker.seen = true;
    }

    fn note_los_blocked(&mut self, cped: usize, source: Source, now: Instant) {
        let Some(speaker) = self.speakers.get_mut(&cped) else {
            return;
        };
        if speaker.source != source {
            return;
        }
        let stability = self.stability.entry(cped).or_default();
        if stability.note_los_blocked(now) {
            speaker.seen = true;
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Source {
    audio_id: u32,
    speech: usize,
    ped: Option<Ped>,
}

struct Speaker {
    source: Source,
    playback: Option<Playback>,
    seen: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Instance {
    active: usize,
    player: usize,
    handle: u64,
    sound: Option<usize>,
}

impl Instance {
    fn matches(self, other: Self) -> bool {
        self.active == other.active
            && self.player == other.player
            && self.handle == other.handle
            && self.sound.zip(other.sound).is_none_or(|(a, b)| a == b)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
struct Keys {
    container: u32,
    voice0: u32,
    voice1: u32,
    wave: u32,
    context: u32,
    take: u32,
    duration_ms: Option<u32>,
}

#[derive(Clone, Copy, Debug)]
struct Speech {
    id: Instance,
    keys: Keys,
    elapsed_ms: Option<u32>,
}

struct Playback {
    id: Instance,
    keys: Keys,
    track: Option<Track>,
    elapsed_ms: Option<u32>,
    start: Instant,
}

impl Speaker {
    fn update(
        &mut self,
        speech: Speech,
        db: &SubtitleDatabase,
        lookup_cache: &mut LookupCache,
        now: Instant,
        mut on_lookup: impl FnMut(Option<&Track>),
    ) {
        let Speech {
            id,
            keys,
            elapsed_ms,
        } = speech;
        let old = self.playback.as_ref().filter(|p| p.id.matches(id));
        if old.is_none_or(|p| p.keys != keys) {
            let track = lookup_cache.resolve(keys, db);
            on_lookup(track.as_ref());
            let start = old
                .filter(|p| {
                    p.track
                        .as_ref()
                        .zip(track.as_ref())
                        .is_some_and(|(a, b)| a.same_recording(b))
                        || (p.track.is_none() && p.keys.wave == keys.wave && keys.wave != 0)
                        || (p.keys.wave == 0
                            && p.keys.context == keys.context
                            && p.keys.take == keys.take)
                })
                .map_or(now, |p| p.start);
            self.playback = Some(Playback {
                id,
                keys,
                track,
                elapsed_ms,
                start,
            });
        }
        if let Some(playback) = &mut self.playback {
            playback.id.sound = id.sound.or(playback.id.sound);
            playback.elapsed_ms = elapsed_ms;
            if let Some(ms) = elapsed_ms {
                playback.start = now
                    .checked_sub(Duration::from_millis(ms as u64))
                    .unwrap_or(now);
            }
        }
    }

    fn cue<'a>(&'a self, index: &'a NpcIndex, now: Instant) -> Option<&'a SubtitleCue> {
        let playing = self.playback.as_ref()?;
        match playing.track.as_ref()? {
            Track::Npc(_, i) => index.cue_at(
                index.tracks.get(*i)?,
                now.saturating_duration_since(playing.start).as_secs_f32(),
            ),
            Track::Officer(track) => {
                let ms = playing.elapsed_ms?;
                if ms == 0 || ms >= playing.keys.duration_ms? {
                    return None;
                }
                let elapsed = ms as f32 / 1000.0;
                track
                    .cues
                    .iter()
                    .rev()
                    .find(|cue| cue.start_sec <= elapsed && elapsed < cue.end_sec)
            }
        }
    }

    fn within_cue_duration(&self, index: &NpcIndex, now: Instant) -> bool {
        let Some(playing) = self.playback.as_ref() else {
            return false;
        };
        let elapsed = now.saturating_duration_since(playing.start).as_secs_f32();
        match playing.track.as_ref() {
            Some(Track::Npc(_, i)) => index
                .tracks
                .get(*i)
                .and_then(|track| index.cue_at(track, elapsed))
                .is_some(),
            Some(Track::Officer(track)) => {
                let within_total = playing
                    .keys
                    .duration_ms
                    .is_some_and(|ms| elapsed < ms as f32 / 1000.0);
                within_total
                    && track
                        .cues
                        .iter()
                        .any(|cue| cue.start_sec <= elapsed && elapsed < cue.end_sec)
            }
            None => false,
        }
    }
}

fn valid_wave(wave: u32) -> bool {
    wave != 0 && wave != u32::MAX
}

fn running(host: &dyn RuntimeHost, speech: usize) -> bool {
    read_copy::<u32>(host, speech + 0x58).is_some_and(|flags| flags & 6 == 2)
}

fn is_playing(host: &dyn RuntimeHost, active: usize) -> bool {
    read_copy::<u8>(host, active + 0x2AC).is_some_and(|bits| bits & 2 != 0)
        && read_copy::<u32>(host, active + 0x214) == Some(5)
}

fn distance_sq(a: ScrVector3, b: ScrVector3) -> f32 {
    (a.x - b.x).powi(2) + (a.y - b.y).powi(2) + (a.z - b.z).powi(2)
}

fn distance(a: ScrVector3, b: ScrVector3) -> f32 {
    distance_sq(a, b).sqrt()
}

impl LiveProbeEngine {
    fn resolve_ped(&self, host: &dyn RuntimeHost, ped: Ped) -> Option<usize> {
        let fn_addr = self.anchors.fn_resolve_ped_handle?;
        let cped = unsafe { host.call_win64(fn_addr, &[(&ped as *const Entity) as u64]) }? as usize;
        is_readable(host, cped, 0xa0).then_some(cped)
    }

    fn speech_source(
        &self,
        host: &dyn RuntimeHost,
        cped: usize,
        ped: Option<Ped>,
    ) -> Option<Source> {
        let audio_id = read_copy::<u32>(host, cped.checked_add(0x9c)?)?;
        let fn_addr = self.anchors.fn_get_speech_audio_entity?;
        let speech = unsafe { host.call_win64(fn_addr, &[audio_id as u64]) }? as usize;
        (is_readable(host, speech, 0x60) && running(host, speech)).then_some(Source {
            audio_id,
            speech,
            ped,
        })
    }

    fn read_speech(&self, host: &dyn RuntimeHost, active: usize) -> Option<Speech> {
        if !is_readable(host, active, 0x2b0) || !is_playing(host, active) {
            return None;
        }
        let player = read_ptr(host, active + 0x1c8)?;
        if !is_readable(host, player, 0xa44) {
            return None;
        }
        let primary_handle = read_copy::<u64>(host, player + 0x1c8)?;
        let fields = read_copy::<[u32; 5]>(host, player + 0xa30)?;
        let [voice0, voice1, wave, context, take] = fields;
        let mut saw_sound = false;
        let mut selected = None;
        let mut rank = None;
        for (slot, candidate) in self.speech_sounds(host, player) {
            saw_sound = true;
            if valid_wave(wave)
                && valid_wave(candidate.wave)
                && (candidate.wave ^ wave) & 0x1fff_ffff != 0
            {
                continue;
            }
            let key = if valid_wave(wave) {
                wave
            } else {
                candidate.wave
            };
            if self
                .police_playback
                .owns_speech(active, player, candidate.handle, key)
            {
                return None;
            }
            let playing = !matches!(candidate.elapsed_ms, 0 | u32::MAX)
                && (candidate.duration_ms == 0 || candidate.elapsed_ms < candidate.duration_ms);
            let score = (!playing, !valid_wave(candidate.wave));
            if rank.is_none_or(|best| score < best) {
                rank = Some(score);
                selected = Some((slot, candidate));
            }
        }
        if saw_sound && selected.is_none() {
            return None;
        }
        let sound = selected.as_ref().map(|(_, s)| s);
        let handle = sound.map_or(primary_handle, |s| s.handle);
        let request = sound.map_or(0, |s| s.wave);
        let wave = if valid_wave(wave) {
            wave
        } else if valid_wave(request) {
            request
        } else {
            0
        };
        if (wave == 0 && (!valid_wave(context) || take == 0))
            || !is_playing(host, active)
            || read_ptr(host, active + 0x1c8)? != player
            || read_copy::<u64>(host, player + 0x1c8)? != primary_handle
            || read_copy::<[u32; 5]>(host, player + 0xa30)? != fields
            || selected
                .as_ref()
                .is_some_and(|(slot, _)| read_copy::<u64>(host, *slot) != Some(handle))
            || (!saw_sound
                && self
                    .police_playback
                    .owns_speech(active, player, handle, wave))
        {
            return None;
        }
        Some(Speech {
            id: Instance {
                active,
                player,
                handle,
                sound: sound.map(|s| s.address),
            },
            keys: Keys {
                voice0,
                voice1,
                wave,
                context,
                take,
                container: sound.map_or(0, |s| s.container),
                duration_ms: sound
                    .map(|s| s.duration_ms)
                    .filter(|&ms| ms != 0 && ms != u32::MAX),
            },
            elapsed_ms: sound.map(|s| s.elapsed_ms).filter(|&ms| ms != u32::MAX),
        })
    }

    fn read_active_speech_info(&self, host: &dyn RuntimeHost, speech: usize) -> Option<Speech> {
        let count = read_copy::<u16>(host, speech + 0x18)? as usize;
        let array = read_ptr(host, speech + 0x10)?;
        if !is_readable(host, array, count * 8) {
            return None;
        }
        let mut best = None;
        for i in 0..count {
            let Some(candidate) =
                read_ptr(host, array + i * 8).and_then(|active| self.read_speech(host, active))
            else {
                continue;
            };
            if candidate.keys.wave != 0 && candidate.elapsed_ms.is_some_and(|ms| ms > 0) {
                return Some(candidate);
            }
            if candidate.keys.wave != 0 || best.is_none() {
                best = Some(candidate);
            }
        }
        best
    }

    fn nearby_peds(&self, host: &dyn RuntimeHost, player: Ped) -> Vec<Ped> {
        let mut result = [0_u64; 6];
        unsafe { natives::get_ped_nearby_peds(host, player, result.as_mut_ptr(), -1) };
        decode_nearby_peds(host, result[0] as usize, player)
    }

    fn discover_nearby(
        &mut self,
        host: &dyn RuntimeHost,
        player: Ped,
        player_pos: ScrVector3,
        cfg: &NpcOverheadConfig,
        now: Instant,
    ) {
        let peds = self.nearby_peds(host, player);
        self.perf_last_ped_hits = peds.len();
        if peds.is_empty() {
            return;
        }
        let max_dist_sq = (cfg.max_distance_m + LOS_DISTANCE_MARGIN_M).powi(2);
        let mut uncached = Vec::new();
        for ped in peds {
            let Some(cped) = self.resolve_ped(host, ped) else {
                continue;
            };
            let Some(source) = self.speech_source(host, cped, Some(ped)) else {
                continue;
            };
            if !cfg.require_line_of_sight {
                self.npc.remember(cped, source);
                continue;
            }
            let ped_pos = natives::get_entity_coords(host, ped, true);
            let dist_sq = match ped_pos {
                Some(pos) => {
                    let d2 = distance_sq(player_pos, pos);
                    if d2 > max_dist_sq {
                        continue;
                    }
                    d2
                }
                None => 0.0,
            };
            let is_tracked = self.npc.speakers.contains_key(&cped);
            match self.npc.cached_los_status(cped, now) {
                Some((true, false)) => {
                    self.npc.remember(cped, source);
                }
                Some((true, true)) => {
                    self.npc.remember(cped, source);
                    if is_tracked {
                        uncached.push(LosCandidate {
                            cped,
                            source,
                            ped,
                            dist_sq,
                            tier: 0,
                            was_cached_blocked: false,
                        });
                    }
                }
                Some((false, false)) => {
                    if is_tracked {
                        self.npc.note_los_blocked(cped, source, now);
                    }
                }
                Some((false, true)) => {
                    if is_tracked {
                        uncached.push(LosCandidate {
                            cped,
                            source,
                            ped,
                            dist_sq,
                            tier: 0,
                            was_cached_blocked: true,
                        });
                    }
                }
                None => {
                    let tier = if is_tracked {
                        0
                    } else {
                        let on_screen = ped_pos
                            .and_then(|pos| {
                                natives::get_screen_coord_from_world_coord(
                                    host,
                                    pos.x,
                                    pos.y,
                                    pos.z + DEFAULT_HEAD_Z_FALLBACK + cfg.head_z_offset_m,
                                )
                            })
                            .is_some_and(|(sx, sy)| in_viewport(sx, sy));
                        if on_screen {
                            1
                        } else {
                            2
                        }
                    };
                    uncached.push(LosCandidate {
                        cped,
                        source,
                        ped,
                        dist_sq,
                        tier,
                        was_cached_blocked: self
                            .npc
                            .stability
                            .get(&cped)
                            .is_some_and(|s| s.los_blocked_since.is_some()),
                    });
                }
            }
        }
        if uncached.is_empty() {
            return;
        }
        sort_los_candidates(&mut uncached);
        for (i, cand) in uncached.into_iter().enumerate() {
            if i < MAX_LOS_CHECKS_PER_TICK {
                let clear = natives::has_entity_clear_los_to_entity(host, player, cand.ped, 1);
                self.npc.record_los(cand.cped, clear, now);
                if clear {
                    self.npc.remember(cand.cped, cand.source);
                } else if self.npc.speakers.contains_key(&cand.cped) {
                    self.npc.note_los_blocked(cand.cped, cand.source, now);
                }
            } else if self.npc.speakers.contains_key(&cand.cped) {
                if cand.was_cached_blocked {
                    self.npc.note_los_blocked(cand.cped, cand.source, now);
                } else {
                    self.npc.keep_tracked_seen(cand.cped, cand.source);
                }
            }
        }
    }
}

fn decode_nearby_peds(host: &dyn RuntimeHost, array: usize, player: Ped) -> Vec<Ped> {
    if !is_valid_user_ptr(array) || (array & 7) != 0 {
        return Vec::new();
    }
    let count = read_copy::<u64>(host, array.saturating_add(0x10))
        .and_then(|count| usize::try_from(count).ok())
        .unwrap_or(0);
    if count == 0 || count > MAX_NEARBY_ARRAY_HEADER_COUNT {
        return Vec::new();
    }
    let count = count.min(MAX_NEARBY_PEDS);
    let array = array.saturating_add(0x28);
    let Some(bytes) = count.checked_mul(size_of::<Ped>()) else {
        return Vec::new();
    };
    if !is_readable(host, array, bytes) {
        return Vec::new();
    }
    (0..count)
        .filter_map(|i| read_copy::<Ped>(host, array + i * size_of::<Ped>()))
        .filter(|&ped| ped != player && ped.is_valid())
        .collect()
}

fn in_viewport(sx: f32, sy: f32) -> bool {
    sx.is_finite() && sy.is_finite() && (-0.05..=1.05).contains(&sx) && (-0.05..=1.05).contains(&sy)
}

fn fold_entity_id(cped: usize) -> u32 {
    let v = cped as u64;
    let folded = (v as u32) ^ ((v >> 32) as u32);
    if folded == 0 {
        1
    } else {
        folded
    }
}

fn probe_bone_table_slice(table: &[u8], cap: usize, bone_id: u32) -> Option<u32> {
    let mask = cap - 1;
    let start = (bone_id as usize) & mask;
    for step in 0..cap {
        let off = ((start + step) & mask) * 8;
        let key = u32::from_le_bytes(table[off..off + 4].try_into().ok()?);
        if key == EMPTY_BONE_ID_SENTINEL {
            return None;
        }
        if key == bone_id {
            return Some(u32::from_le_bytes(table[off + 4..off + 8].try_into().ok()?));
        }
    }
    None
}

fn probe_bone_table_remote(
    host: &dyn RuntimeHost,
    entries_ptr: usize,
    cap: usize,
    bone_id: u32,
) -> Option<u32> {
    let mask = cap - 1;
    let start = (bone_id as usize) & mask;
    for step in 0..cap {
        let addr = entries_ptr.checked_add(((start + step) & mask) * 8)?;
        let [key, idx] = read_copy::<[u32; 2]>(host, addr)?;
        if key == EMPTY_BONE_ID_SENTINEL {
            return None;
        }
        if key == bone_id {
            return Some(idx);
        }
    }
    None
}

fn lookup_skel_data_candidates(
    host: &dyn RuntimeHost,
    skel_data: usize,
    base_idx: u32,
    candidates: &[u32],
    inline_buf: &mut [u8; INLINE_SKEL_TABLE_CAP * 8],
) -> Option<(u16, Option<(usize, u32)>)> {
    if !is_valid_user_ptr(skel_data) {
        return None;
    }
    let num_bones = read_copy::<u16>(host, skel_data.checked_add(0x6C)?)?;
    if num_bones > MAX_SKEL_BONES {
        return None;
    }
    let table_cap = read_copy::<u32>(host, skel_data.checked_add(0x18)?)?;
    let table_count = read_copy::<u32>(host, skel_data.checked_add(0x1C)?)?;

    let to_global = |local_idx: u32| -> Option<u32> {
        (local_idx < u32::from(num_bones))
            .then(|| base_idx.checked_add(local_idx))
            .flatten()
            .filter(|&idx| idx < MAX_RESOLVED_BONE_IDX)
    };

    if table_count > 0 {
        let cap = table_cap as usize;
        if !table_cap.is_power_of_two() || cap > MAX_SKEL_TABLE_CAP || table_count > table_cap {
            return None;
        }
        let entries_ptr = read_ptr(host, skel_data.checked_add(0x20)?)?;
        if !is_valid_user_ptr(entries_ptr) {
            return None;
        }
        let hit = if cap <= INLINE_SKEL_TABLE_CAP {
            let bytes = cap * 8;
            if !read_bytes(host, entries_ptr, &mut inline_buf[..bytes]) {
                return None;
            }
            candidates.iter().enumerate().find_map(|(prio, &bone_id)| {
                let local_idx = probe_bone_table_slice(&inline_buf[..bytes], cap, bone_id)?;
                Some((prio, to_global(local_idx)?))
            })
        } else {
            candidates.iter().enumerate().find_map(|(prio, &bone_id)| {
                let local_idx = probe_bone_table_remote(host, entries_ptr, cap, bone_id)?;
                Some((prio, to_global(local_idx)?))
            })
        };
        return Some((num_bones, hit));
    }

    if num_bones == 1 {
        let bones_ptr = read_ptr(host, skel_data.checked_add(0x28)?)?;
        let hit = if is_valid_user_ptr(bones_ptr) {
            read_copy::<u32>(host, bones_ptr.checked_add(0x1C)?).and_then(|single_id| {
                let prio = candidates.iter().position(|&id| id == single_id)?;
                Some((prio, to_global(0)?))
            })
        } else {
            None
        };
        return Some((num_bones, hit));
    }

    let hit = candidates
        .iter()
        .enumerate()
        .find_map(|(prio, &bone_id)| Some((prio, to_global(bone_id)?)));
    Some((num_bones, hit))
}

fn lookup_skeleton_bone_candidates(
    host: &dyn RuntimeHost,
    skel: usize,
    candidates: &[u32],
) -> Option<u32> {
    if !is_valid_user_ptr(skel) || candidates.is_empty() {
        return None;
    }
    let num_datas = read_copy::<i32>(host, skel.checked_add(0x14)?)?;
    if !(1..=MAX_SKEL_DATAS as i32).contains(&num_datas) {
        return None;
    }

    let mut base_idx = 0u32;
    let mut best: Option<(usize, u32)> = None;
    let mut inline_buf = [0u8; INLINE_SKEL_TABLE_CAP * 8];

    for i in 0..num_datas as usize {
        let skel_data = read_ptr(host, skel.checked_add(0x18 + i * 8)?)?;
        let limit = best.map_or(candidates.len(), |(prio, _)| prio);
        let (num_bones, hit) = lookup_skel_data_candidates(
            host,
            skel_data,
            base_idx,
            &candidates[..limit],
            &mut inline_buf,
        )?;
        if let Some(found) = hit {
            best = Some(found);
            if found.0 == 0 {
                return Some(found.1);
            }
        }
        base_idx = base_idx.checked_add(u32::from(num_bones))?;
    }

    best.map(|(_, idx)| idx)
}

fn resolve_skeleton_head_bone_index(host: &dyn RuntimeHost, skel: usize) -> Option<u32> {
    let candidates = [
        joaat("SKEL_Head"),
        partial_joaat("SKEL_Head"),
        HEAD_BONE_TAG_16BIT,
        joaat("IK_Head"),
    ];
    lookup_skeleton_bone_candidates(host, skel, &candidates)
}

fn skel_chain_cache_key(host: &dyn RuntimeHost, skel: usize) -> Option<HeadBoneCacheKey> {
    if !is_valid_user_ptr(skel) {
        return None;
    }
    let num_datas = read_copy::<i32>(host, skel.checked_add(0x14)?)?;
    if !(1..=MAX_SKEL_DATAS as i32).contains(&num_datas) {
        return None;
    }
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    let mut mix = |bytes: &[u8]| {
        for &b in bytes {
            hash ^= u64::from(b);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    };
    mix(&(num_datas as u32).to_le_bytes());
    for i in 0..num_datas as usize {
        let skel_data = read_ptr(host, skel.checked_add(0x18 + i * 8)?)?;
        if !is_valid_user_ptr(skel_data) {
            return None;
        }
        mix(&(skel_data as u64).to_le_bytes());
    }
    Some(HeadBoneCacheKey::SkelChain(hash))
}

impl LiveProbeEngine {
    fn cache_head_bone(&mut self, key: Option<HeadBoneCacheKey>, idx: i32) {
        let Some(key) = key else {
            return;
        };
        if self.npc.head_bone_by_model.len() >= MAX_HEAD_BONE_CACHE_ENTRIES {
            self.npc.head_bone_by_model.clear();
        }
        self.npc.head_bone_by_model.insert(key, idx);
    }

    fn resolve_ped_head_bone_index(
        &mut self,
        host: &dyn RuntimeHost,
        cped: usize,
        skel: Option<usize>,
        ped: Option<Ped>,
    ) -> i32 {
        let fallback = self
            .head_bone_idx
            .unwrap_or(VERIFIED_SKEL_HEAD_BONE_IDX as i32);
        let cache_key = cped
            .checked_add(0x20)
            .and_then(|addr| read_ptr(host, addr))
            .filter(|&p| is_valid_user_ptr(p))
            .map(HeadBoneCacheKey::ModelInfo)
            .or_else(|| skel.and_then(|s| skel_chain_cache_key(host, s)));
        if let Some(key) = cache_key {
            if let Some(&cached) = self.npc.head_bone_by_model.get(&key) {
                return cached;
            }
        }
        if let Some(idx) = skel.and_then(|s| resolve_skeleton_head_bone_index(host, s)) {
            let idx = idx as i32;
            self.cache_head_bone(cache_key, idx);
            return idx;
        }
        let Some(ped) = ped else {
            return fallback;
        };
        for hash in [
            joaat("SKEL_Head"),
            partial_joaat("SKEL_Head"),
            joaat("IK_Head"),
        ] {
            let idx = natives::get_entity_bone_index_by_name(host, ped, hash);
            if idx >= 0 {
                self.cache_head_bone(cache_key, idx);
                return idx;
            }
        }
        fallback
    }

    #[cfg(test)]
    fn resolve_head_bone_for_ped(
        &mut self,
        host: &dyn RuntimeHost,
        cped: usize,
        ped: Option<Ped>,
    ) -> i32 {
        let skel = unsafe { self.get_cped_skeleton(host, cped) };
        self.resolve_ped_head_bone_index(host, cped, skel, ped)
    }

    pub(super) fn head_position(
        &mut self,
        host: &dyn RuntimeHost,
        cped: usize,
        ped: Option<Ped>,
    ) -> Option<ScrVector3> {
        if let Some(ped) = ped {
            if self.resolve_ped(host, ped) != Some(cped) {
                return None;
            }
        }
        let skel = unsafe { self.get_cped_skeleton(host, cped) };
        let bone = self.resolve_ped_head_bone_index(host, cped, skel, ped);
        if let Some([x, y, z]) =
            skel.and_then(|s| unsafe { self.get_skel_bone_world_pos(host, s, bone as u32) })
        {
            return Some(ScrVector3::new(x, y, z));
        }
        let ped = ped?;
        natives::get_world_position_of_entity_bone(host, ped, bone).or_else(|| {
            natives::get_entity_coords(host, ped, true).map(|mut p| {
                p.z += DEFAULT_HEAD_Z_FALLBACK;
                p
            })
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn project_speaker(
        &mut self,
        host: &dyn RuntimeHost,
        cped: usize,
        ped: Option<Ped>,
        cue: &SubtitleCue,
        cam: ScrVector3,
        cfg: &NpcOverheadConfig,
        stability: &mut SpeakerStability,
        now: Instant,
    ) -> ProjectionOutcome {
        if let Some(ped) = ped {
            if self.resolve_ped(host, ped) != Some(cped) {
                return ProjectionOutcome::Culled;
            }
        }
        let Some(mut head) = self.head_position(host, cped, ped) else {
            return ProjectionOutcome::TransientMiss;
        };
        head.z += cfg.head_z_offset_m;
        let dist = distance(head, cam);
        let Some(in_hysteresis) = stability.evaluate_distance(dist, cfg.max_distance_m, now) else {
            return ProjectionOutcome::Culled;
        };
        let Some((sx, sy)) =
            natives::get_screen_coord_from_world_coord(host, head.x, head.y, head.z)
        else {
            return ProjectionOutcome::Culled;
        };
        if !in_viewport(sx, sy) {
            return ProjectionOutcome::Culled;
        }
        let fade_start = cfg.fade_start_distance_m.clamp(0.0, cfg.max_distance_m);
        let alpha = if dist <= fade_start {
            1.0
        } else if in_hysteresis {
            let effective_max = cfg.max_distance_m + RANGE_HYSTERESIS_M;
            ((effective_max - dist) / (effective_max - fade_start).max(1e-3)).clamp(0.05, 1.0)
        } else {
            ((cfg.max_distance_m - dist) / (cfg.max_distance_m - fade_start)).clamp(0.0, 1.0)
        };
        if alpha <= 0.0 {
            return ProjectionOutcome::Culled;
        }
        ProjectionOutcome::Visible(OverheadCaption {
            entity_id: fold_entity_id(cped),
            screen_x: sx,
            screen_y: sy,
            distance_m: dist,
            distance_scale: (1.0 - (dist / cfg.max_distance_m) * 0.35).clamp(0.65, 1.0),
            alpha,
            source: cue.source.clone(),
            translated: cue.translated.clone(),
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn poll_ped_speech(
        &mut self,
        host: &dyn RuntimeHost,
        player: Ped,
        db: Option<&SubtitleDatabase>,
        cfg: &LeonidaConfig,
        snapshot: &mut HudSnapshot,
        slow_due: bool,
        force_dump: bool,
    ) -> String {
        let diagnostic = cfg.general.probe_mode || force_dump;
        if slow_due && diagnostic {
            self.inspect_speech_queue(host, db, force_dump);
        }
        let settings = &cfg.npc;
        let Some(db) = db.filter(|db| {
            (!db.npc.tracks.is_empty() || db.police.loaded)
                && settings.display != ChannelDisplayMode::Off
                && settings.max_simultaneous > 0
                && settings.max_distance_m.is_finite()
                && settings.max_distance_m > 0.0
        }) else {
            self.npc.clear();
            self.perf_last_ped_hits = 0;
            return String::new();
        };
        if !slow_due
            && !self
                .npc
                .speakers
                .values()
                .any(|speaker| speaker.playback.as_ref().is_some_and(|p| p.track.is_some()))
        {
            return String::new();
        }
        let Some(pos) = natives::get_entity_coords(host, player, true)
            .filter(|_| natives::is_live_world_cam_rendering(host))
        else {
            self.npc.clear();
            self.perf_last_ped_hits = 0;
            return String::new();
        };
        if self
            .npc
            .last_player_pos
            .is_some_and(|prev| distance(prev, pos) > 50.0)
        {
            self.npc.clear();
        }
        self.npc.last_player_pos = Some(pos);
        let now = Instant::now();
        if slow_due {
            self.perf_last_ped_hits = 0;
            for speaker in self.npc.speakers.values_mut() {
                speaker.seen = false;
            }
            self.discover_nearby(host, player, pos, settings, now);
            if force_dump {
                self.inspect_ped_speech(host, player, "player", &db.npc);
                if let Some(ped) = self.nearby_peds(host, player).into_iter().next() {
                    self.inspect_ped_speech(host, ped, "nearby", &db.npc);
                }
            }
        }

        let mut camera = None;
        let mut speakers = std::mem::take(&mut self.npc.speakers);
        let mut stability_map = std::mem::take(&mut self.npc.stability);
        let mut lookup_cache = std::mem::take(&mut self.npc.lookup_cache);
        speakers.retain(|&cped, speaker| {
            if !speaker.seen {
                return false;
            }
            if !slow_due {
                if speaker.playback.as_ref().is_none_or(|p| p.track.is_none()) {
                    return true;
                }
                if let Some(ped) = speaker.source.ped {
                    if self.resolve_ped(host, ped) != Some(cped) {
                        return false;
                    }
                }
                if read_copy::<u32>(host, cped + 0x9c) != Some(speaker.source.audio_id)
                    || self.speech_source(host, cped, speaker.source.ped) != Some(speaker.source)
                {
                    return false;
                }
            }
            let stability = stability_map.entry(cped).or_default();
            let Some(speech) = self.read_active_speech_info(host, speaker.source.speech) else {
                let ped_valid = speaker
                    .source
                    .ped
                    .is_none_or(|ped| self.resolve_ped(host, ped) == Some(cped));
                if ped_valid && speaker.within_cue_duration(&db.npc, now) {
                    if let Some(reused) = stability.try_reuse_transient_miss(now) {
                        snapshot.overhead_captions.push(reused);
                        return true;
                    }
                }
                return false;
            };
            speaker.update(speech, db, &mut lookup_cache, now, |hit| {
                self.log_match(speech, &db.npc, hit, diagnostic)
            });
            if let Some(cue) = speaker.cue(&db.npc, now) {
                let cam = *camera.get_or_insert_with(|| {
                    natives::get_final_rendered_cam_coord(host).unwrap_or(pos)
                });
                match self.project_speaker(
                    host,
                    cped,
                    speaker.source.ped,
                    cue,
                    cam,
                    settings,
                    stability,
                    now,
                ) {
                    ProjectionOutcome::Visible(caption) => {
                        stability.record_visible(&caption);
                        snapshot.overhead_captions.push(caption);
                    }
                    ProjectionOutcome::TransientMiss => {
                        if speaker.within_cue_duration(&db.npc, now) {
                            if let Some(mut reused) = stability.try_reuse_transient_miss(now) {
                                reused.source = cue.source.clone();
                                reused.translated = cue.translated.clone();
                                snapshot.overhead_captions.push(reused);
                            }
                        }
                    }
                    ProjectionOutcome::Culled => {
                        stability.clear_caption();
                    }
                }
            } else {
                stability.clear_caption();
            }
            true
        });
        stability_map.retain(|cped, _| speakers.contains_key(cped));
        self.npc.lookup_cache = lookup_cache;
        self.npc.stability = stability_map;
        self.npc.speakers = speakers;
        let captions = &mut snapshot.overhead_captions;
        captions.sort_unstable_by(|a, b| {
            a.distance_m
                .total_cmp(&b.distance_m)
                .then(a.entity_id.cmp(&b.entity_id))
        });
        captions.truncate(settings.max_simultaneous);
        if force_dump {
            format!("Speech:active({})", captions.len())
        } else {
            String::new()
        }
    }

    fn log_match(&mut self, speech: Speech, db: &NpcIndex, hit: Option<&Track>, diagnostic: bool) {
        if !diagnostic && self.npc.logged >= 15 {
            return;
        }
        self.npc.logged = self.npc.logged.saturating_add(1);
        let Keys {
            voice0,
            voice1,
            wave,
            context,
            take,
            container,
            duration_ms,
        } = speech.keys;
        let v = if valid_wave(voice1) { voice1 } else { voice0 };
        let clock = speech
            .elapsed_ms
            .map_or_else(|| "local".into(), |ms| format!("{ms}ms"));
        let fields = format!("v=0x{v:08X} ctx=0x{context:08X} var={take} wave=0x{wave:08X} ch=0x{container:08X} t={clock}");
        match hit {
            Some(Track::Npc(kind, i)) => {
                let track = &db.tracks[*i];
                self.logger.line(&format!(
                    "[M2_NPC_EXACT] kind={kind} {fields} -> {} ({})",
                    track.audio_id, track.original_name
                ));
            }
            Some(Track::Officer(track)) => self.logger.line(&format!(
                "[M2_NPC_OFFICER] {fields} sound_ms={} -> {}",
                duration_ms.unwrap_or_default(),
                track.id
            )),
            None => self.logger.line(&format!(
                "[M2_NPC_MISS] {fields} sound_ms={}",
                duration_ms.unwrap_or_default()
            )),
        }
    }

    fn inspect_speech_queue(
        &mut self,
        host: &dyn RuntimeHost,
        db: Option<&SubtitleDatabase>,
        force_dump: bool,
    ) {
        let Some(q) = self.anchors.g_speech_event_queue else {
            return;
        };
        let Some([capacity, count]) = read_copy::<[u32; 2]>(host, q) else {
            return;
        };
        if count == 0 || count > capacity || (count == self.npc.last_speech_q_count && !force_dump)
        {
            return;
        }
        self.npc.last_speech_q_count = count;
        let i = (count - 1) as usize;
        let entry = q + 0x10 + i * 0x1e0;
        let mut data = [0; 0x1e0];
        if read_bytes(host, entry, &mut data) {
            self.logger
                .line(&format!("[SPEECH_Q] cap={capacity} count={count} idx={i}"));
            self.logger
                .hex_dump(&format!("g_SpeechEventQueue[{i}]"), entry, &data);
            if let Some(db) = db {
                self.scan_u32s_against_npc(&db.npc, "speechQ", &data);
            }
        }
    }

    fn inspect_ped_speech(
        &mut self,
        host: &dyn RuntimeHost,
        ped: Ped,
        tag: &str,
        index: &NpcIndex,
    ) {
        let Some(cped) = self.resolve_ped(host, ped) else {
            return;
        };
        let Some(source) = self.speech_source(host, cped, Some(ped)) else {
            return;
        };
        if !is_readable(host, source.speech, 0x1b0) {
            return;
        }
        let hash = read_copy::<u32>(host, source.speech + 0x94).unwrap_or(0);
        let last = natives::get_last_played_speech_for_ped(host, ped);
        self.logger.line(&format!(
            "[SPEECH] {tag} +0x94=0x{hash:08X} fin=0x{last:08X}"
        ));
        if let Some(ctrl) = read_ptr(host, source.speech + 0x1a0) {
            let mut data = [0; 0x100];
            if read_bytes(host, ctrl, &mut data) {
                self.logger
                    .hex_dump(&format!("speech+0x1A0({tag})"), ctrl, &data);
                self.scan_u32s_against_npc(index, "speech+1A0", &data);
            }
        }
    }

    fn scan_u32s_against_npc(&mut self, index: &NpcIndex, label: &str, buf: &[u8]) {
        for (i, &word) in buf.as_chunks::<4>().0.iter().enumerate() {
            let val = u32::from_le_bytes(word);
            if valid_wave(val) {
                if let Some((kind, _, tr)) = index.lookup_any_u32(val) {
                    self.logger.line(&format!(
                        "[M2_NPC_CANDIDATE] {label}+0x{:03X}:{kind}=0x{val:08X} -> {} ({})",
                        i * 4,
                        tr.audio_id,
                        tr.original_name
                    ));
                }
            }
        }
    }

    unsafe fn get_cped_skeleton(&self, host: &dyn RuntimeHost, cped: usize) -> Option<usize> {
        if !is_valid_user_ptr(cped) || !is_readable(host, cped, 0x10) {
            return None;
        }
        let image_end = self
            .anchors
            .game_base
            .saturating_add(self.anchors.image_size);
        let vtable = read_ptr(host, cped)?;
        let slot = vtable.checked_add(0xA8)?;
        if vtable < self.anchors.game_base
            || !slot.checked_add(8).is_some_and(|e| e <= image_end)
            || !is_readable(host, slot, 8)
        {
            return None;
        }
        let get_skel_addr = read_ptr(host, slot)?;
        if get_skel_addr < self.anchors.game_base || get_skel_addr >= image_end {
            return None;
        }
        let skel = host.call_win64(get_skel_addr, &[cped as u64])? as usize;
        is_valid_user_ptr(skel).then_some(skel)
    }

    unsafe fn get_skel_bone_world_pos(
        &self,
        host: &dyn RuntimeHost,
        skel: usize,
        bone_idx: u32,
    ) -> Option<[f32; 3]> {
        let fn_bone_addr = self.anchors.fn_get_bone_world_pos?;
        if !is_valid_user_ptr(skel) || !is_readable(host, skel + 0x1D4, 4) {
            return None;
        }
        let bone_count = read_copy::<u32>(host, skel + 0x1D4).unwrap_or(0);
        if bone_idx >= bone_count {
            return None;
        }
        let mut out = AlignedVec4::default();
        host.call_win64(
            fn_bone_addr,
            &[
                skel as u64,
                (&mut out as *mut AlignedVec4) as u64,
                bone_idx as u64,
            ],
        )?;
        let [x, y, z, _] = out.0;
        if x.is_finite() && y.is_finite() && z.is_finite() && (x != 0.0 || y != 0.0 || z != 0.0) {
            Some([x, y, z])
        } else {
            None
        }
    }
}

#[cfg(test)]
mod stability_tests {
    use super::*;

    fn dummy_source(id: u32) -> Source {
        Source {
            audio_id: id,
            speech: 0x1000 + id as usize,
            ped: None,
        }
    }

    fn dummy_caption(entity_id: u32) -> OverheadCaption {
        OverheadCaption {
            entity_id,
            screen_x: 0.5,
            screen_y: 0.4,
            distance_m: 6.0,
            distance_scale: 0.9,
            alpha: 1.0,
            source: "Hello".into(),
            translated: "你好".into(),
        }
    }

    #[test]
    fn los_occlusion_grace_holds_650ms_and_clears_on_recovery() {
        let mut state = NpcState::default();
        let cped = 0x2000;
        let src = dummy_source(1);
        let t0 = Instant::now();
        state.remember(cped, src);

        // Fail LOS at t0 -> stays seen within 650 ms.
        state.speakers.get_mut(&cped).unwrap().seen = false;
        state.note_los_blocked(cped, src, t0);
        assert!(state.speakers[&cped].seen);

        state.speakers.get_mut(&cped).unwrap().seen = false;
        state.note_los_blocked(cped, src, t0 + Duration::from_millis(650));
        assert!(state.speakers[&cped].seen);

        // Recovery clears los_blocked_since so a later occlusion gets a full 650 ms window again.
        state.remember(cped, src);
        assert!(state.stability[&cped].los_blocked_since.is_none());

        let t1 = t0 + Duration::from_millis(800);
        state.speakers.get_mut(&cped).unwrap().seen = false;
        state.note_los_blocked(cped, src, t1);
        assert!(state.speakers[&cped].seen);

        // Past 650 ms -> no longer marked seen.
        state.speakers.get_mut(&cped).unwrap().seen = false;
        state.note_los_blocked(cped, src, t1 + Duration::from_millis(651));
        assert!(!state.speakers[&cped].seen);
    }

    #[test]
    fn distance_boundary_hysteresis_holds_outer_band_for_150ms() {
        let mut stability = SpeakerStability::default();
        let t0 = Instant::now();
        let max_d = 18.0;

        // Before becoming visible, 18.2 m is rejected.
        assert_eq!(stability.evaluate_distance(18.2, max_d, t0), None);

        // Once visible inside max_d, hovering at 18.35 m (within +0.40 m) is allowed for 150 ms.
        assert_eq!(stability.evaluate_distance(17.9, max_d, t0), Some(false));
        stability.record_visible(&dummy_caption(1));

        let t1 = t0 + Duration::from_millis(33);
        assert_eq!(stability.evaluate_distance(18.35, max_d, t1), Some(true));
        assert_eq!(
            stability.evaluate_distance(18.35, max_d, t1 + Duration::from_millis(150)),
            Some(true)
        );
        // Past 150 ms -> dropped and must re-enter <= max_d.
        assert_eq!(
            stability.evaluate_distance(18.35, max_d, t1 + Duration::from_millis(151)),
            None
        );
        assert_eq!(
            stability.evaluate_distance(18.10, max_d, t1 + Duration::from_millis(170)),
            None
        );

        // Beyond +0.40 m band drops immediately.
        assert_eq!(stability.evaluate_distance(17.5, max_d, t1), Some(false));
        stability.record_visible(&dummy_caption(1));
        assert_eq!(stability.evaluate_distance(18.45, max_d, t1), None);
    }

    #[test]
    fn transient_miss_grace_reuses_last_caption_for_120ms_only() {
        let mut stability = SpeakerStability::default();
        let t0 = Instant::now();

        // Nothing to reuse before a valid caption exists.
        assert!(stability.try_reuse_transient_miss(t0).is_none());

        stability.record_visible(&dummy_caption(42));
        let t1 = t0 + Duration::from_millis(33);
        assert_eq!(
            stability.try_reuse_transient_miss(t1).map(|c| c.entity_id),
            Some(42)
        );
        assert_eq!(
            stability
                .try_reuse_transient_miss(t1 + Duration::from_millis(120))
                .map(|c| c.entity_id),
            Some(42)
        );
        assert!(stability
            .try_reuse_transient_miss(t1 + Duration::from_millis(121))
            .is_none());
    }

    #[test]
    fn los_candidate_priority_prefers_tracked_then_on_screen_then_off_screen() {
        let mut candidates = vec![
            LosCandidate {
                cped: 1,
                source: dummy_source(1),
                ped: Ped { a: 1, b: 0 },
                dist_sq: 4.0, // Very close, but off-screen (behind camera)
                tier: 2,
                was_cached_blocked: false,
            },
            LosCandidate {
                cped: 2,
                source: dummy_source(2),
                ped: Ped { a: 2, b: 0 },
                dist_sq: 100.0, // Farther, but on-screen
                tier: 1,
                was_cached_blocked: false,
            },
            LosCandidate {
                cped: 3,
                source: dummy_source(3),
                ped: Ped { a: 3, b: 0 },
                dist_sq: 225.0, // Already tracked, cache expired
                tier: 0,
                was_cached_blocked: false,
            },
            LosCandidate {
                cped: 4,
                source: dummy_source(4),
                ped: Ped { a: 4, b: 0 },
                dist_sq: 25.0, // Closer on-screen
                tier: 1,
                was_cached_blocked: false,
            },
        ];

        sort_los_candidates(&mut candidates);
        let order: Vec<usize> = candidates.iter().map(|c| c.cped).collect();
        assert_eq!(order, vec![3, 4, 2, 1]);
    }

    #[test]
    fn off_screen_projection_returns_culled() {
        use crate::anchors::ResolvedAnchors;
        use crate::host::mock::LocalTestHost;
        use std::path::PathBuf;

        struct OffScreenHost {
            inner: LocalTestHost,
            cped: usize,
            ped_pos: [f32; 3],
        }

        impl RuntimeHost for OffScreenHost {
            fn game_base(&self) -> usize {
                self.inner.game_base()
            }
            fn game_version(&self) -> u32 {
                self.inner.game_version()
            }
            fn query_readable_region(&self, addr: usize) -> Option<(usize, usize)> {
                self.inner.query_readable_region(addr)
            }
            unsafe fn read_bytes_raw(&self, addr: usize, dst: &mut [u8]) -> bool {
                self.inner.read_bytes_raw(addr, dst)
            }
            unsafe fn invoke_native(&self, hash: u64, args: &[u64], results: &mut [u64]) -> usize {
                match hash {
                    natives::HASH_GET_WORLD_POSITION_OF_ENTITY_BONE
                    | natives::HASH_GET_ENTITY_COORDS
                        if results.len() >= 2 =>
                    {
                        results[0] = (self.ped_pos[0].to_bits() as u64)
                            | ((self.ped_pos[1].to_bits() as u64) << 32);
                        results[1] = self.ped_pos[2].to_bits() as u64;
                        2
                    }
                    natives::HASH_GET_SCREEN_COORD_FROM_WORLD_COORD if !results.is_empty() => {
                        results[0] = 0; // Off-screen / behind camera -> None
                        1
                    }
                    _ => self.inner.invoke_native(hash, args, results),
                }
            }
            unsafe fn call_win64(&self, func_va: usize, _args: &[u64]) -> Option<u64> {
                if func_va == 0x1000 {
                    Some(self.cped as u64)
                } else {
                    None
                }
            }
        }

        let cped_buf = [0u8; 0xA0];
        let cped = cped_buf.as_ptr() as usize;
        let host = OffScreenHost {
            inner: LocalTestHost::default(),
            cped,
            ped_pos: [1.0, 2.0, 1.5],
        };
        let mut engine = LiveProbeEngine::new(
            ResolvedAnchors {
                fn_resolve_ped_handle: Some(0x1000),
                ..Default::default()
            },
            PathBuf::new(),
        );
        let cue = SubtitleCue {
            start_sec: 0.0,
            end_sec: 2.0,
            source: "Hello".into(),
            translated: "你好".into(),
            speaker: None,
        };
        let cfg = NpcOverheadConfig::default();
        let mut stability = SpeakerStability::default();
        stability.record_visible(&dummy_caption(fold_entity_id(cped)));
        let outcome = engine.project_speaker(
            &host,
            cped,
            Some(Ped { a: 1, b: 2 }),
            &cue,
            ScrVector3::new(0.0, 0.0, 1.0),
            &cfg,
            &mut stability,
            Instant::now(),
        );
        assert!(matches!(outcome, ProjectionOutcome::Culled));
    }

    #[test]
    fn expired_los_cache_preserves_blocked_state_under_throttling() {
        use crate::anchors::ResolvedAnchors;
        use crate::host::mock::LocalTestHost;
        use std::path::PathBuf;

        struct ThrottledLosHost {
            inner: LocalTestHost,
            peds: Vec<Ped>,
            cpeds: Vec<usize>,
            speech: usize,
            array: usize,
        }

        impl RuntimeHost for ThrottledLosHost {
            fn game_base(&self) -> usize {
                self.inner.game_base()
            }
            fn game_version(&self) -> u32 {
                self.inner.game_version()
            }
            fn query_readable_region(&self, addr: usize) -> Option<(usize, usize)> {
                self.inner.query_readable_region(addr)
            }
            unsafe fn read_bytes_raw(&self, addr: usize, dst: &mut [u8]) -> bool {
                self.inner.read_bytes_raw(addr, dst)
            }
            unsafe fn invoke_native(&self, hash: u64, args: &[u64], results: &mut [u64]) -> usize {
                match hash {
                    natives::HASH_GET_PED_NEARBY_PEDS if args.len() >= 3 && !results.is_empty() => {
                        let out_ptr = args[2] as *mut u64;
                        *out_ptr = self.array as u64;
                        results[0] = self.peds.len() as u64;
                        1
                    }
                    natives::HASH_GET_ENTITY_COORDS if args.len() >= 2 && results.len() >= 2 => {
                        let idx = self
                            .peds
                            .iter()
                            .position(|p| p.a == args[0] && p.b == args[1])
                            .unwrap_or(0);
                        let x = (idx + 1) as f32;
                        results[0] = (x.to_bits() as u64) | ((0.0f32.to_bits() as u64) << 32);
                        results[1] = 0.0f32.to_bits() as u64;
                        2
                    }
                    natives::HASH_HAS_ENTITY_CLEAR_LOS_TO_ENTITY if !results.is_empty() => {
                        results[0] = 0; // Blocked
                        1
                    }
                    _ => self.inner.invoke_native(hash, args, results),
                }
            }
            unsafe fn call_win64(&self, func_va: usize, args: &[u64]) -> Option<u64> {
                match func_va {
                    0x1000 => {
                        let ped = unsafe { *(args[0] as *const Ped) };
                        let idx = self.peds.iter().position(|&p| p == ped)?;
                        Some(self.cpeds[idx] as u64)
                    }
                    0x2000 => Some(self.speech as u64),
                    _ => None,
                }
            }
        }

        let player = Ped { a: 99, b: 99 };
        let n = MAX_LOS_CHECKS_PER_TICK + 1;
        let peds: Vec<Ped> = (0..n)
            .map(|i| Ped {
                a: (i + 1) as u64,
                b: 0,
            })
            .collect();
        let mut cped_bufs: Vec<[u8; 0xA0]> = (0..n)
            .map(|i| {
                let mut buf = [0u8; 0xA0];
                buf[0x9c..0xa0].copy_from_slice(&((i + 1) as u32).to_le_bytes());
                buf
            })
            .collect();
        let cpeds: Vec<usize> = cped_bufs.iter().map(|b| b.as_ptr() as usize).collect();
        let mut speech_buf = [0u8; 0x60];
        speech_buf[0x58] = 2; // running() == true
        let mut array = vec![0u8; 0x28 + n * size_of::<Ped>()];
        array[0x10..0x18].copy_from_slice(&(n as u64).to_le_bytes());
        for (i, ped) in peds.iter().enumerate() {
            let start = 0x28 + i * size_of::<Ped>();
            array[start..start + 8].copy_from_slice(&ped.a.to_le_bytes());
            array[start + 8..start + 16].copy_from_slice(&ped.b.to_le_bytes());
        }

        let host = ThrottledLosHost {
            inner: LocalTestHost::default(),
            peds: peds.clone(),
            cpeds: cpeds.clone(),
            speech: speech_buf.as_ptr() as usize,
            array: array.as_ptr() as usize,
        };
        let mut engine = LiveProbeEngine::new(
            ResolvedAnchors {
                fn_resolve_ped_handle: Some(0x1000),
                fn_get_speech_audio_entity: Some(0x2000),
                ..Default::default()
            },
            PathBuf::new(),
        );
        let cfg = NpcOverheadConfig {
            require_line_of_sight: true,
            ..Default::default()
        };
        let t0 = Instant::now();
        // Track all n speakers; mark the farthest one (last, pushed past MAX_LOS_CHECKS_PER_TICK)
        // as already occluded well before LOS_CACHE_TTL expires.
        let blocked_cped = cpeds[n - 1];
        for i in 0..n {
            engine.npc.remember(
                cpeds[i],
                Source {
                    audio_id: (i + 1) as u32,
                    speech: host.speech,
                    ped: Some(peds[i]),
                },
            );
        }
        // Mark the farthest speaker as blocked at t0, and expire its LOS cache.
        engine
            .npc
            .stability
            .get_mut(&blocked_cped)
            .unwrap()
            .los_blocked_since = Some(t0);
        engine.npc.record_los(blocked_cped, false, t0);
        let t_expired = t0 + LOS_CACHE_TTL + Duration::from_millis(60);
        assert!(engine
            .npc
            .cached_los_status(blocked_cped, t_expired)
            .is_none());

        for sp in engine.npc.speakers.values_mut() {
            sp.seen = false;
        }
        engine.discover_nearby(
            &host,
            player,
            ScrVector3::new(0.0, 0.0, 0.0),
            &cfg,
            t_expired,
        );
        // Because cache expired while throttled, the blocked speaker must NOT have been
        // kept seen past LOS_OCCLUSION_GRACE_MS (650 ms < 660 ms).
        assert!(!engine.npc.speakers[&blocked_cped].seen);
        std::hint::black_box(&mut cped_bufs);
    }

    #[test]
    fn officer_within_cue_duration_requires_duration_ms() {
        let idx = NpcIndex::default();
        let now = Instant::now();
        let track = Arc::new(PoliceTrack {
            n: 1,
            title: String::new(),
            id: "officer_test".into(),
            duration_sec: 2.0,
            cues: vec![SubtitleCue {
                start_sec: 0.0,
                end_sec: 2.0,
                source: "Officer".into(),
                translated: String::new(),
                speaker: None,
            }],
            ui_annotation: None,
        });
        let sp = Speaker {
            source: dummy_source(1),
            playback: Some(Playback {
                id: Instance {
                    active: 1,
                    player: 2,
                    handle: 3,
                    sound: None,
                },
                keys: Keys {
                    duration_ms: None,
                    ..Default::default()
                },
                track: Some(Track::Officer(track)),
                elapsed_ms: Some(500),
                start: now - Duration::from_millis(500),
            }),
            seen: true,
        };
        assert!(!sp.within_cue_duration(&idx, now));
    }
}
