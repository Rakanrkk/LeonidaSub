use super::audio::SpeechSound;
use super::{
    is_readable, natives, read_copy, read_ptr, Entity, HudSnapshot, LeonidaConfig, LiveProbeEngine,
    Ped, SubtitleDatabase,
};
use crate::host::RuntimeHost;
use leonida_core::{ChannelDisplayMode, PoliceCaptionTrigger, SubtitleCue};
use leonida_db::PoliceDispatchFsm;
use rustc_hash::FxHashMap;
use std::time::{Duration, Instant};

#[cfg(test)]
mod clock_tests;
mod receiver;
use receiver::{scanner_receiver, Reception};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Source {
    Phrase,
    Scanner,
    OneShot,
    SpeechPool,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct ClipId {
    active: usize,
    player: usize,
    stream: u32,
}

#[derive(Clone, Copy)]
enum Clock {
    Local,
    Waiting,
    Audio(u32),
    Ended,
}

impl Clock {
    fn audible(self) -> bool {
        matches!(self, Self::Audio(_) | Self::Local)
    }
}

struct Clip {
    id: ClipId,
    wave: u32,
    source: Source,
    handle: Option<u64>,
    duration_ms: Option<u32>,
    container: u32,
    voices: [u32; 2],
    clock: Clock,
}

impl Clip {
    fn sound(&self) -> Option<(u64, u32)> {
        if matches!(self.clock, Clock::Local) {
            return None;
        }
        Some((self.handle?, self.id.stream))
    }
}

#[derive(Default)]
pub(super) struct Playback {
    active: FxHashMap<ClipId, Playing>,
    selected: Option<ClipId>,
    last_status: Option<Status>,
}

impl Playback {
    pub(super) fn owns_speech(&self, active: usize, player: usize, handle: u64, wave: u32) -> bool {
        self.active.iter().any(|(id, playing)| {
            id.stream == wave & 0x1fff_ffff
                && ((id.active == active
                    && id.player == player
                    && playing.handle.is_none_or(|h| h == handle))
                    || (handle as u32 != 0 && playing.handle == Some(handle)))
        })
    }

    // A single live sound can migrate from a report to another scanner wrapper.
    fn rebind(&mut self, clips: &[Clip]) {
        for clip in clips {
            let Some((handle, stream)) = clip.sound() else {
                continue;
            };
            if self
                .active
                .get(&clip.id)
                .is_some_and(|p| p.handle == Some(handle))
            {
                continue;
            }
            let Some(old) = self.active.iter().find_map(|(&id, p)| {
                (id.stream == stream && p.handle == Some(handle)).then_some(id)
            }) else {
                continue;
            };
            if let Some(playing) = self.active.remove(&old) {
                self.active.insert(clip.id, playing);
                if self.selected == Some(old) {
                    self.selected = Some(clip.id);
                }
            }
        }
    }
}

#[derive(Default)]
struct Playing {
    handle: Option<u64>,
    finishing_pursuit: bool,
    muted_ambient: bool,
    elapsed_sec: Option<f32>,
    waiting_sec: Option<f32>,
    remaining_sec: f32,
    lookup: Lookup,
}

#[derive(Default)]
enum Lookup {
    #[default]
    Pending,
    Miss(Source, Option<u32>, u32, [u32; 2]),
    Loaded {
        annotation: Option<String>,
        cues: Vec<SubtitleCue>,
        duration_sec: f32,
    },
    Suppressed,
}

impl Playing {
    fn publish_caption(&self, fsm: &mut PoliceDispatchFsm) {
        let Lookup::Loaded { cues, .. } = &self.lookup else {
            return;
        };
        let Some(elapsed) = self.elapsed_sec else {
            return;
        };
        let cue = cues.iter().rev().find_map(|cue| {
            let remaining = (cue.end_sec - elapsed).min(self.remaining_sec);
            (cue.start_sec <= elapsed && remaining > 0.0).then_some((cue, remaining))
        });
        if let Some((cue, remaining)) = cue {
            fsm.set_caption(&cue.source, &cue.translated, remaining);
        } else {
            fsm.clear_caption();
        }
    }
}

#[derive(PartialEq)]
struct Status {
    wanted: u8,
    reports: usize,
    playing: usize,
    ready: bool,
    card: bool,
    banner: bool,
    caption: bool,
    mode: ChannelDisplayMode,
    reception: Reception,
    trigger: PoliceCaptionTrigger,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Receiver {
    Frontend,
    Positional,
    Silent,
    Unavailable,
}

impl Receiver {
    fn label(self) -> &'static str {
        match self {
            Self::Frontend => "fe",
            Self::Positional => "pos",
            Self::Silent => "none",
            Self::Unavailable => "unavailable",
        }
    }

    fn allows_ambient(self, trigger: PoliceCaptionTrigger) -> bool {
        match trigger {
            PoliceCaptionTrigger::Auto => matches!(self, Self::Frontend | Self::Positional),
            PoliceCaptionTrigger::WantedOnly => false,
            PoliceCaptionTrigger::Always => true,
        }
    }
}

fn pointer_list(host: &dyn RuntimeHost, header: usize) -> Option<(usize, usize)> {
    let array = read_ptr(host, header)?;
    let [count, capacity] = read_copy::<[u16; 2]>(host, header.checked_add(8)?)?;
    let bytes = count as usize * 8;
    (count > 0 && count <= capacity && is_readable(host, array, bytes))
        .then_some((array, count as usize))
}

fn valid_wave(wave: u32) -> bool {
    wave != 0 && wave != u32::MAX
}

#[repr(C)]
#[derive(Clone, Copy, Eq, PartialEq)]
struct OneShotList {
    capacity: u32,
    count: u32,
    data: usize,
}

impl OneShotList {
    fn snapshot(self, host: &dyn RuntimeHost) -> Option<Vec<[usize; 3]>> {
        let count = self.count as usize;
        let bytes = count.checked_mul(0x18)?;
        if self.count > self.capacity
            || count > super::audio::MAX_SOUNDS
            || !is_readable(host, self.data, bytes)
        {
            return None;
        }
        // The scanner can reallocate the table after region check or swap the last entry into a hole.
        let mut entries = vec![[0usize; 3]; count];
        let dst =
            unsafe { core::slice::from_raw_parts_mut(entries.as_mut_ptr().cast::<u8>(), bytes) };
        unsafe { host.read_bytes_raw(self.data, dst) }.then_some(entries)
    }
}

impl LiveProbeEngine {
    pub(super) fn reset_police(&mut self) {
        self.police_fsm.clear();
        self.police_fsm.set_wanted_level(0);
        self.last_wanted_level = 0;
        self.last_wanted_poll = Instant::now() - Duration::from_secs(1);
        self.evasion_score_active = false;
        self.police_playback = Playback::default();
    }

    fn scanner_player(&mut self, host: &dyn RuntimeHost, player: Ped, force: bool) -> (u8, usize) {
        let ped = self
            .anchors
            .fn_resolve_ped_handle
            .and_then(|address| unsafe {
                host.call_win64(address, &[(&player as *const Entity) as u64])
            })
            .map_or(0, |v| v as usize);
        let mut direct_zero = false;
        let mut wanted_obj_zero = false;
        if let Some(address) = self.anchors.fn_get_ped_wanted_level.filter(|_| ped != 0) {
            if let Some(raw) = unsafe { host.call_win64(address, &[ped as u64]) } {
                let level = raw as i32;
                if (1..=6).contains(&level) {
                    self.evasion_score_active = false;
                    return (level as u8, ped);
                }
                if level == 0 {
                    direct_zero = true;
                }
            }
        }
        if ped != 0 {
            if let (Some(obj_fn), Some(field_off)) = (
                self.anchors.fn_get_ped_wanted_object,
                self.anchors.wanted_level_offset,
            ) {
                if let Some(wanted_obj) = unsafe { host.call_win64(obj_fn, &[ped as u64]) }
                    .map(|v| v as usize)
                    .filter(|&ptr| ptr >= 0x1_0000)
                {
                    if let Some(addr) = wanted_obj.checked_add(field_off) {
                        if let Some(level) = read_copy::<u32>(host, addr) {
                            if (1..=6).contains(&level) {
                                self.evasion_score_active = false;
                                return (level as u8, ped);
                            }
                            if level == 0 {
                                self.evasion_score_active = false;
                                wanted_obj_zero = true;
                            }
                        }
                    }
                }
            }
        }
        if force || self.last_wanted_poll.elapsed() >= Duration::from_millis(250) {
            self.last_wanted_poll = Instant::now();
            if let Some(level) =
                natives::try_get_player_wanted_level(host, player).filter(|n| (0..=6).contains(n))
            {
                if level > 0 {
                    self.evasion_score_active = false;
                    return (level as u8, ped);
                }
                if natives::get_wanted_score(host, 0) > 0 {
                    self.evasion_score_active = true;
                    return (1, ped);
                }
                self.evasion_score_active = false;
                return (0, ped);
            }
            if natives::get_wanted_score(host, 0) > 0 {
                self.evasion_score_active = true;
                return (1, ped);
            }
            self.evasion_score_active = false;
        }
        if wanted_obj_zero || (direct_zero && !self.evasion_score_active) {
            return (0, ped);
        }
        (self.last_wanted_level as u8, ped)
    }

    fn dispatch_sound(
        &self,
        host: &dyn RuntimeHost,
        active: usize,
        player: usize,
        mut wave: u32,
    ) -> Option<(usize, SpeechSound, Clock)> {
        let prior = self
            .police_playback
            .active
            .iter()
            .find(|(id, p)| id.active == active && id.player == player && p.handle.is_some());
        let mut best = None;
        for (slot, sound) in self.speech_sounds(host, player) {
            let primary = slot == player + 0x1C8;
            let current = prior.is_some_and(|(_, p)| p.handle == Some(sound.handle));
            if !valid_wave(wave) && primary {
                wave = sound.wave;
            }
            let matched = valid_wave(sound.wave);
            if matched {
                if valid_wave(wave) && (sound.wave ^ wave) & 0x1fff_ffff != 0 {
                    continue;
                }
            } else if !primary
                || !valid_wave(wave)
                || (current && prior.is_some_and(|(id, _)| id.stream != wave & 0x1fff_ffff))
            {
                continue;
            }
            let clock = match sound.elapsed_ms {
                0 | u32::MAX => Clock::Waiting,
                ms if sound.duration_ms != 0 && ms >= sound.duration_ms => Clock::Ended,
                ms => Clock::Audio(ms),
            };
            // A queued sibling must not replace a playing handle on a missed sample.
            if !clock.audible()
                && !current
                && prior.is_some_and(|(id, p)| {
                    id.stream == wave & 0x1fff_ffff && p.elapsed_sec.is_some()
                })
            {
                continue;
            }
            let rank = (!clock.audible(), !matched, !current);
            if best.as_ref().is_none_or(|&(score, _)| rank < score) {
                best = Some((rank, (slot, sound, clock)));
            }
            if clock.audible() && matched && (current || prior.is_none()) {
                break;
            }
        }
        best.map(|(_, sound)| sound)
    }

    fn read_dispatch(&self, host: &dyn RuntimeHost, active: usize, source: Source) -> Option<Clip> {
        if !is_readable(host, active, 0x218) || read_copy::<u32>(host, active + 0x214)? != 5 {
            return None;
        }
        let player = read_ptr(host, active + 0x1C8)?;
        if !is_readable(host, player, 0xA3C) {
            return None;
        }
        let primary_handle = read_copy::<u64>(host, player + 0x1C8)?;
        let [voice0, voice1, player_wave] = read_copy::<[u32; 3]>(host, player + 0xA30)?;
        let sound = self.dispatch_sound(host, active, player, player_wave);
        let request_wave = sound.as_ref().map_or(0, |(_, s, _)| s.wave);
        let wave = if valid_wave(player_wave) {
            player_wave
        } else {
            request_wave
        };
        if !valid_wave(wave)
            || read_ptr(host, active + 0x1C8)? != player
            || read_copy::<u32>(host, active + 0x214)? != 5
            || read_copy::<u64>(host, player + 0x1C8)? != primary_handle
            || read_copy::<[u32; 3]>(host, player + 0xA30)? != [voice0, voice1, player_wave]
            || sound.as_ref().is_some_and(|(slot, s, _)| {
                *slot != player + 0x1C8 && read_copy::<u64>(host, *slot) != Some(s.handle)
            })
        {
            return None;
        }
        let duration_ms = sound
            .as_ref()
            .map(|(_, s, _)| s.duration_ms)
            .filter(|&d| d != 0 && d != u32::MAX);
        let container = sound.as_ref().map_or(0, |(_, s, _)| s.container);
        // A scanner phrase can enter state 5 while its sound is still queued.
        // Only builds without sound-pool anchors need the local playback estimate.
        let (handle, clock) = match sound {
            Some((_, s, clock)) => (Some(s.handle), clock),
            None if self.anchors.g_sound_pool_buckets_slot.is_none()
                || self.anchors.g_sound_slot_stride.is_none()
                || self.anchors.vt_speech_sound.is_none() =>
            {
                (Some(primary_handle), Clock::Local)
            }
            None => (None, Clock::Waiting),
        };
        Some(Clip {
            id: ClipId {
                active,
                player,
                stream: wave & 0x1fff_ffff,
            },
            wave,
            source,
            handle,
            duration_ms,
            container,
            voices: [voice0, voice1],
            clock,
        })
    }

    fn current_phrase(&self, host: &dyn RuntimeHost, report: usize) -> Option<usize> {
        let speech_type = self.anchors.vt_scanner_speech_phrase?;
        if !is_readable(host, report, 0x78) || read_copy::<u32>(host, report + 0x54)? != 5 {
            return None;
        }
        let sentence = read_ptr(host, report + 0x70)?;
        if !is_readable(host, sentence, 0x90) {
            return None;
        }
        let (phrases, count) = pointer_list(host, sentence + 0x78)?;
        let current = usize::try_from(read_copy::<i32>(host, sentence + 0x88)?).ok()?;
        if current >= count {
            return None;
        }
        let phrase = read_ptr(host, phrases + current * 8)?;
        // Task phrases store a different pointer type at the same offset.
        if !is_readable(host, phrase, 0x268)
            || read_ptr(host, phrase)? != speech_type
            || read_copy::<u32>(host, phrase + 0x54)? != 5
        {
            return None;
        }
        read_ptr(host, phrase + 0x260)
    }

    fn dispatch_clips(
        &self,
        host: &dyn RuntimeHost,
        wanted: u8,
        allow_pool_scan: bool,
    ) -> (usize, Vec<Clip>) {
        let mut clips = Vec::new();
        let mut reports = 0;
        if let Some(scanner) = self
            .anchors
            .g_police_scanner
            .filter(|&s| is_readable(host, s, 0x53B0))
        {
            if let Some((array, count)) = pointer_list(host, scanner + 0x5390) {
                reports = count;
                for i in 0..count {
                    if let Some(active) =
                        read_ptr(host, array + i * 8).and_then(|p| self.current_phrase(host, p))
                    {
                        self.add_clip(host, &mut clips, active, Source::Phrase);
                    }
                }
            }
            self.collect_one_shots(host, scanner, &mut clips);
            if let Some((array, count)) = pointer_list(host, scanner + 0x248 + 0x10) {
                for i in 0..count {
                    if let Some(active) = read_ptr(host, array + i * 8) {
                        self.add_clip(host, &mut clips, active, Source::Scanner);
                    }
                }
            }
        }
        if allow_pool_scan
            && (wanted > 0 || reports > 0)
            && !clips.iter().any(|clip| clip.clock.audible())
        {
            self.collect_pool_speech(host, &mut clips);
        }
        (reports, clips)
    }

    fn collect_one_shots(
        &self,
        host: &dyn RuntimeHost,
        scanner: usize,
        clips: &mut Vec<Clip>,
    ) -> Option<()> {
        let header = scanner + 0x53A0;
        let list = read_copy::<OneShotList>(host, header)?;
        let entries = list.snapshot(host)?;
        let before = clips.len();
        for &[active, ..] in &entries {
            self.add_clip(host, clips, active, Source::OneShot);
        }
        if read_copy(host, header) != Some(list)
            || list.snapshot(host).as_ref() != Some(&entries)
            || read_copy(host, header) != Some(list)
        {
            clips.truncate(before);
        }
        Some(())
    }

    fn add_clip(
        &self,
        host: &dyn RuntimeHost,
        clips: &mut Vec<Clip>,
        active: usize,
        source: Source,
    ) {
        if active != 0 && !clips.iter().any(|clip| clip.id.active == active) {
            if let Some(clip) = self.read_dispatch(host, active, source) {
                if clip
                    .sound()
                    .is_some_and(|sound| clips.iter().any(|prior| prior.sound() == Some(sound)))
                {
                    return;
                }
                clips.push(clip);
            }
        }
    }

    fn collect_pool_speech(&self, host: &dyn RuntimeHost, clips: &mut Vec<Clip>) -> Option<()> {
        let scanner_owner = self.anchors.g_police_scanner?.checked_add(0x248)?;
        let pool = read_ptr(host, self.anchors.g_active_speech_pool_slot?)?;
        if !is_readable(host, pool, 0x34) {
            return None;
        }
        let data = read_ptr(host, pool)?;
        let [stride, capacity, used] = read_copy::<[u32; 3]>(host, pool + 8)?;
        let flags = read_ptr(host, pool + 0x28)?;
        let mask = read_copy::<u32>(host, pool + 0x30)?;
        if stride != 0x2C0
            || used == 0
            || used > capacity
            || mask == 0
            || !is_readable(host, flags, capacity as usize * 4)
            || !is_readable(host, data, capacity as usize * stride as usize)
        {
            return None;
        }
        let mut remaining = used;
        for i in 0..capacity as usize {
            let flag = read_copy::<u32>(host, flags + i * 4)?;
            if flag & mask != mask {
                continue;
            }
            let active = data + i * stride as usize;
            if read_ptr(host, active + 0x1A8)? == scanner_owner {
                self.add_clip(host, clips, active, Source::SpeechPool);
            }
            remaining -= 1;
            if remaining == 0 {
                break;
            }
        }
        Some(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn poll_police_scanner(
        &mut self,
        host: &dyn RuntimeHost,
        player: Ped,
        db: Option<&SubtitleDatabase>,
        cfg: &LeonidaConfig,
        snapshot: &mut HudSnapshot,
        dt_sec: f32,
        force_dump: bool,
    ) -> String {
        let previous = self.last_wanted_level;
        let (wanted, player_ptr) = self.scanner_player(host, player, force_dump);
        self.last_wanted_level = wanted as i32;
        let locale = match db {
            Some(db) if !db.stats.active_language.is_empty() => {
                db.police_locale(&cfg.general.ui_language)
            }
            _ => {
                leonida_core::i18n::Locale::resolve(&cfg.general.language, &cfg.general.ui_language)
            }
        };
        self.police_fsm.set_locale(locale);
        self.police_fsm.set_config(cfg.police.clone());
        self.police_fsm.set_wanted_level(wanted);
        self.police_fsm.tick(dt_sec);
        let library = db.filter(|db| db.police.loaded);
        let enabled = cfg.police.display != ChannelDisplayMode::Off || force_dump;
        let polling = enabled || cfg.npc.display != ChannelDisplayMode::Off;
        let trigger = cfg.police.caption_trigger;
        let reception = if enabled {
            scanner_receiver(host, &self.anchors, player_ptr)
        } else {
            Reception::default()
        };
        let receiver = reception.receiver;
        let ambient = receiver.allows_ambient(trigger);
        let (reports, clips) = if polling {
            self.dispatch_clips(host, wanted, enabled)
        } else {
            (0, Vec::new())
        };
        self.police_playback.rebind(&clips);
        let Playback {
            active,
            selected,
            last_status,
        } = &mut self.police_playback;
        let clearing = previous > 0 && wanted == 0;
        // The caption can expire while the original sound still owns a live slot.
        active.retain(|id, playing| {
            playing.remaining_sec = (playing.remaining_sec - dt_sec).max(0.0);
            if clearing && playing.elapsed_sec.is_some() {
                playing.finishing_pursuit = *selected == Some(*id)
                    && clips
                        .iter()
                        .any(|c| c.id == *id && matches!(c.clock, Clock::Audio(_)));
                if !playing.finishing_pursuit {
                    playing.lookup = Lookup::Suppressed;
                }
            } else if wanted > 0 && playing.finishing_pursuit {
                playing.finishing_pursuit = false;
                playing.lookup = Lookup::Suppressed;
                self.police_fsm.clear_caption();
            }
            if !polling {
                return true;
            }
            if let Some(clip) = clips.iter().find(|clip| clip.id.active == id.active) {
                if clip.id == *id || clip.handle.is_some() || clip.id.player != id.player {
                    return clip.id == *id;
                }
            }
            playing.remaining_sec > 0.0
                || playing
                    .handle
                    .and_then(|handle| Self::resolve_speech_handle(host, &self.anchors, handle))
                    .is_some_and(|sound| {
                        !valid_wave(sound.wave) || sound.wave & 0x1fff_ffff == id.stream
                    })
        });

        if wanted == 0 && !ambient {
            self.police_fsm.clear_caption();
            *selected = None;
        }
        let mut matched = 0;
        let mut best = None;
        let mut playing_count = 0;
        for clip in &clips {
            let playing = active.entry(clip.id).or_default();
            if let Some(handle) = clip.handle {
                if playing.handle.is_some_and(|last| last != handle) {
                    *playing = Playing::default();
                }
                playing.handle = Some(handle);
            }
            if !enabled || matches!(playing.lookup, Lookup::Suppressed) {
                continue;
            }
            if wanted == 0 && !ambient && clip.clock.audible() {
                if force_dump || (cfg.general.probe_mode && !playing.muted_ambient) {
                    self.logger.line(&format!(
                        "[M3_AMBIENT] W=0 via={:?} wave={:08X} audible={}",
                        clip.source,
                        clip.wave,
                        receiver.label()
                    ));
                }
                playing.muted_ambient = true;
                if matches!(clip.clock, Clock::Local) {
                    playing.elapsed_sec = Some(playing.elapsed_sec.map_or(0.0, |t| t + dt_sec));
                }
                playing_count += 1;
                continue;
            }
            // A silent ambient call that predates this pursuit is not a new report.
            if wanted > 0 && playing.muted_ambient && !ambient {
                playing.lookup = Lookup::Suppressed;
                continue;
            }
            let resuming = playing.muted_ambient && ambient && clip.clock.audible();
            if resuming {
                playing.muted_ambient = false;
            }
            if clearing && !playing.finishing_pursuit {
                continue;
            }

            let trace = clip.source != Source::SpeechPool || cfg.general.probe_mode || force_dump;
            let wave = clip.wave;
            let last = playing.elapsed_sec;
            let elapsed = match clip.clock {
                Clock::Local => last.map_or(0.0, |position| position + dt_sec),
                Clock::Audio(ms) => ms as f32 / 1000.0,
                Clock::Waiting => {
                    if last.is_none() {
                        if trace && playing.waiting_sec.is_none() {
                            self.logger.line(&format!(
                                "[M3_WAIT] W={wanted} via={:?} wave={wave:08X} sound_ms={}",
                                clip.source,
                                clip.duration_ms.unwrap_or_default()
                            ));
                        }
                        *playing.waiting_sec.get_or_insert(0.0) += dt_sec;
                    }
                    continue;
                }
                Clock::Ended => {
                    playing.remaining_sec = 0.0;
                    continue;
                }
            };
            if trace && last.is_none() {
                let clock = if matches!(clip.clock, Clock::Audio(_)) {
                    "audio"
                } else {
                    "local"
                };
                self.logger.line(&format!(
                    "[M3_START] W={wanted} via={:?} wave={wave:08X} clock={clock} elapsed_ms={} wait_s={:.2} audible={}",
                    clip.source, (elapsed * 1000.0).round() as u32, playing.waiting_sec.unwrap_or_default(), receiver.label()
                ));
            }
            playing_count += 1;
            playing.elapsed_sec = Some(elapsed);
            let loaded = matches!(playing.lookup, Lookup::Loaded { .. });
            if !loaded {
                let Some(db) = library else { continue };
                if !force_dump
                    && matches!(playing.lookup, Lookup::Miss(source, ms, container, voices)
                        if source == clip.source && ms == clip.duration_ms && container == clip.container && voices == clip.voices)
                {
                    continue;
                }
                let track = match clip.source {
                    Source::Phrase => db.police.resolve_dispatch(wave, clip.duration_ms),
                    Source::Scanner | Source::OneShot | Source::SpeechPool => db
                        .police
                        .resolve_one_shot(
                            &db.npc,
                            clip.container,
                            clip.voices,
                            wave,
                            clip.duration_ms,
                        )
                        .filter(|track| clip.source != Source::SpeechPool || track.is_dispatch()),
                };
                let miss = Lookup::Miss(clip.source, clip.duration_ms, clip.container, clip.voices);
                let Some(mut track) = track else {
                    if force_dump
                        || cfg.general.probe_mode
                        || matches!(playing.lookup, Lookup::Pending)
                    {
                        self.logger.line(&format!(
                            "[M3_MISS] W={wanted} via={:?} wave={wave:08X} ms={:?}",
                            clip.source, clip.duration_ms
                        ));
                    }
                    playing.lookup = miss;
                    continue;
                };
                track
                    .cues
                    .retain(|c| !c.source.trim().is_empty() || !c.translated.trim().is_empty());
                if track.cues.is_empty() && track.ui_annotation.is_none() {
                    playing.lookup = miss;
                    continue;
                }
                let duration = clip.duration_ms.map_or_else(
                    || {
                        track
                            .cues
                            .iter()
                            .fold(track.duration_sec, |d, cue| d.max(cue.end_sec))
                    },
                    |ms| ms as f32 / 1000.0,
                );
                matched += 1;
                self.logger.line(&format!(
                    "[M3_HIT] W={wanted} via={:?} wave={wave:08X} id={} t={:.2}/{:.2} caption={} metadata={} sound_ms={}",
                    clip.source, track.id, elapsed, duration, !track.cues.is_empty(), track.ui_annotation.is_some(), clip.duration_ms.unwrap_or_default()
                ));
                playing.lookup = Lookup::Loaded {
                    annotation: track.ui_annotation,
                    cues: track.cues,
                    duration_sec: duration,
                };
            }

            let Lookup::Loaded {
                duration_sec,
                annotation,
                ..
            } = &mut playing.lookup
            else {
                continue;
            };
            if let Some(ms) = clip.duration_ms {
                *duration_sec = ms as f32 / 1000.0;
            }
            playing.remaining_sec = (*duration_sec - elapsed).max(0.0);
            if *duration_sec > 0.0 && playing.remaining_sec == 0.0 {
                continue;
            }
            if wanted > 0 {
                if let Some(report) = annotation.take() {
                    self.police_fsm.apply_annotation(&report, None, None, 0.0);
                }
            }
            let stopped = loaded && last == Some(elapsed) && !resuming;
            if stopped && *selected != Some(clip.id) {
                continue;
            }
            let rank = (stopped, clip.source, *selected != Some(clip.id));
            if best.as_ref().is_none_or(|&(priority, _)| rank < priority) {
                best = Some((rank, clip.id));
            }
        }

        if let Some((_, id)) = best {
            *selected = Some(id);
            if let Some(playing) = active.get(&id) {
                playing.publish_caption(&mut self.police_fsm);
            }
        } else if selected.is_some_and(|id| active.get(&id).is_none_or(|p| p.remaining_sec == 0.0))
        {
            *selected = None;
            self.police_fsm.clear_caption();
        }

        snapshot.police = self.police_fsm.snapshot();
        let hud = &snapshot.police;
        let status = Status {
            wanted,
            reports,
            playing: playing_count,
            ready: library.is_some(),
            card: hud.card_alpha > 0.0,
            banner: hud.major_event.visible,
            caption: hud.caption_visible,
            mode: cfg.police.display,
            reception,
            trigger,
        };
        if force_dump || matched > 0 || last_status.as_ref() != Some(&status) {
            self.logger.line(&format!(
                "[M3] W={wanted} reports={reports} playing={} db={} card={} banner={} caption={} mode={:?} audible={} fe={} pos={} reason={} trigger={trigger:?}",
                status.playing, status.ready, status.card, status.banner, status.caption, status.mode, receiver.label(),
                reception.fe, reception.pos, reception.reason
            ));
            if cfg.general.probe_mode || force_dump {
                self.logger.line(&reception.diagnostics());
            }
            *last_status = Some(status);
        }
        if force_dump {
            format!(
                "W:{wanted} Q:{reports} playing={} matched={}",
                playing_count,
                active
                    .values()
                    .filter(|v| matches!(v.lookup, Lookup::Loaded { .. }))
                    .count()
            )
        } else {
            String::new()
        }
    }
}
