use super::audio::SpeechSound;
use super::{
    is_readable, natives, read_copy, read_ptr, Entity, HudSnapshot, LeonidaConfig, LiveProbeEngine,
    Ped, SubtitleDatabase,
};
use leonida_core::{ChannelDisplayMode, PoliceCaptionTrigger, SubtitleCue};
use leonida_db::PoliceDispatchFsm;
use rustc_hash::FxHashMap;
use std::ffi::c_void;
use std::time::{Duration, Instant};
use windows::Win32::System::{Diagnostics::Debug::ReadProcessMemory, Threading::GetCurrentProcess};

#[cfg(test)]
mod clock_tests;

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
    receiver: Receiver,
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

// Mixer storage can disappear during audio teardown, even after a successful VirtualQuery.
fn mixer_words<const N: usize>(address: usize) -> Option<[u32; N]> {
    let mut words = [0u32; N];
    let bytes = size_of_val(&words);
    let mut copied = 0;
    unsafe {
        ReadProcessMemory(
            GetCurrentProcess(),
            address as *const c_void,
            words.as_mut_ptr().cast(),
            bytes,
            Some(&mut copied),
        )
    }
    .ok()?;
    (copied == bytes).then_some(words)
}

fn scanner_receiver(anchors: &crate::anchors::ResolvedAnchors) -> Option<Receiver> {
    let slot = anchors.g_radio_clock_mgr_slot?;
    let manager = read_ptr(slot)?;
    let fe = read_copy::<u16>(anchors.g_scanner_fe?)? as usize;
    let pos = read_copy::<u16>(anchors.g_scanner_pos?)? as usize;
    if manager == 0 || fe == pos || fe.max(pos) > i8::MAX as usize {
        return None;
    }
    let [count, lo, hi] = mixer_words(manager.checked_add(0x14)?)?;
    let table = lo as usize | ((hi as usize) << 32);
    if table == 0 || fe.max(pos) >= count as usize {
        return None;
    }
    let bound = |index: usize| {
        let record = table.checked_add(index * 0x820 + 0x7d4)?;
        let [id, _, _, refs] = mixer_words(record)?;
        (id as usize == index && refs as usize <= super::audio::MAX_SOUNDS).then_some(refs > 0)
    };
    let (frontend, positional) = (bound(fe)?, bound(pos)?);
    if read_ptr(slot)? != manager {
        return None;
    }
    Some(if frontend {
        Receiver::Frontend
    } else if positional {
        Receiver::Positional
    } else {
        Receiver::Silent
    })
}

fn pointer_list(header: usize) -> Option<(usize, usize)> {
    let array = read_ptr(header)?;
    let [count, capacity] = read_copy::<[u16; 2]>(header.checked_add(8)?)?;
    let bytes = count as usize * 8;
    (count > 0 && count <= capacity && is_readable(array, bytes)).then_some((array, count as usize))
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
    fn snapshot(self) -> Option<Vec<[usize; 3]>> {
        let count = self.count as usize;
        let bytes = count.checked_mul(0x18)?;
        if self.count > self.capacity
            || count > super::audio::MAX_SOUNDS
            || !is_readable(self.data, bytes)
        {
            return None;
        }
        // The scanner can reallocate the table after VirtualQuery or swap the last entry into a hole.
        let mut entries = vec![[0usize; 3]; count];
        let mut copied = 0;
        unsafe {
            ReadProcessMemory(
                GetCurrentProcess(),
                self.data as *const c_void,
                entries.as_mut_ptr().cast(),
                bytes,
                Some(&mut copied),
            )
        }
        .ok()?;
        (copied == bytes).then_some(entries)
    }
}

impl LiveProbeEngine {
    pub(super) fn reset_police(&mut self) {
        self.police_fsm.clear();
        self.police_fsm.set_wanted_level(0);
        self.last_wanted_level = 0;
        self.last_wanted_poll = Instant::now() - Duration::from_secs(1);
        self.police_playback = Playback::default();
    }

    fn wanted_level(&mut self, player: Ped, force: bool) -> u8 {
        if let (Some(resolve), Some(wanted)) = (
            self.anchors.fn_resolve_ped_handle,
            self.anchors.fn_get_ped_wanted_level,
        ) {
            unsafe {
                let resolve: extern "C" fn(*const Entity) -> *mut c_void =
                    std::mem::transmute(resolve);
                let wanted: unsafe extern "C" fn(*mut c_void) -> i32 = std::mem::transmute(wanted);
                let ped = resolve(&player);
                if !ped.is_null() {
                    let level = wanted(ped);
                    if (0..=6).contains(&level) {
                        return level as u8;
                    }
                }
            }
        }
        if force || self.last_wanted_poll.elapsed() >= Duration::from_millis(250) {
            self.last_wanted_poll = Instant::now();
            if let Some(level) =
                natives::try_get_player_wanted_level(player).filter(|n| (0..=6).contains(n))
            {
                return level as u8;
            }
        }
        self.last_wanted_level as u8
    }

    fn dispatch_sound(
        &self,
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
        for (slot, sound) in self.speech_sounds(player) {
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

    fn read_dispatch(&self, active: usize, source: Source) -> Option<Clip> {
        if !is_readable(active, 0x218) || read_copy::<u32>(active + 0x214)? != 5 {
            return None;
        }
        let player = read_ptr(active + 0x1C8)?;
        if !is_readable(player, 0xA3C) {
            return None;
        }
        let primary_handle = read_copy::<u64>(player + 0x1C8)?;
        let [voice0, voice1, player_wave] = read_copy::<[u32; 3]>(player + 0xA30)?;
        let sound = self.dispatch_sound(active, player, player_wave);
        let request_wave = sound.as_ref().map_or(0, |(_, s, _)| s.wave);
        let wave = if valid_wave(player_wave) {
            player_wave
        } else {
            request_wave
        };
        if !valid_wave(wave)
            || read_ptr(active + 0x1C8)? != player
            || read_copy::<u32>(active + 0x214)? != 5
            || read_copy::<u64>(player + 0x1C8)? != primary_handle
            || read_copy::<[u32; 3]>(player + 0xA30)? != [voice0, voice1, player_wave]
            || sound.as_ref().is_some_and(|(slot, s, _)| {
                *slot != player + 0x1C8 && read_copy::<u64>(*slot) != Some(s.handle)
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

    fn current_phrase(&self, report: usize) -> Option<usize> {
        let speech_type = self.anchors.vt_scanner_speech_phrase?;
        if !is_readable(report, 0x78) || read_copy::<u32>(report + 0x54)? != 5 {
            return None;
        }
        let sentence = read_ptr(report + 0x70)?;
        if !is_readable(sentence, 0x90) {
            return None;
        }
        let (phrases, count) = pointer_list(sentence + 0x78)?;
        let current = usize::try_from(read_copy::<i32>(sentence + 0x88)?).ok()?;
        if current >= count {
            return None;
        }
        let phrase = read_ptr(phrases + current * 8)?;
        // Task phrases store a different pointer type at the same offset.
        if !is_readable(phrase, 0x268)
            || read_ptr(phrase)? != speech_type
            || read_copy::<u32>(phrase + 0x54)? != 5
        {
            return None;
        }
        read_ptr(phrase + 0x260)
    }

    fn dispatch_clips(&self, wanted: u8, allow_pool_scan: bool) -> (usize, Vec<Clip>) {
        let mut clips = Vec::new();
        let mut reports = 0;
        if let Some(scanner) = self
            .anchors
            .g_police_scanner
            .filter(|&s| is_readable(s, 0x53B0))
        {
            if let Some((array, count)) = pointer_list(scanner + 0x5390) {
                reports = count;
                for i in 0..count {
                    if let Some(active) =
                        read_ptr(array + i * 8).and_then(|p| self.current_phrase(p))
                    {
                        self.add_clip(&mut clips, active, Source::Phrase);
                    }
                }
            }
            self.collect_one_shots(scanner, &mut clips);
            if let Some((array, count)) = pointer_list(scanner + 0x248 + 0x10) {
                for i in 0..count {
                    if let Some(active) = read_ptr(array + i * 8) {
                        self.add_clip(&mut clips, active, Source::Scanner);
                    }
                }
            }
        }
        if allow_pool_scan
            && (wanted > 0 || reports > 0)
            && !clips.iter().any(|clip| clip.clock.audible())
        {
            self.collect_pool_speech(&mut clips);
        }
        (reports, clips)
    }

    fn collect_one_shots(&self, scanner: usize, clips: &mut Vec<Clip>) -> Option<()> {
        let header = scanner + 0x53A0;
        let list = read_copy::<OneShotList>(header)?;
        let entries = list.snapshot()?;
        let before = clips.len();
        for &[active, ..] in &entries {
            self.add_clip(clips, active, Source::OneShot);
        }
        if read_copy(header) != Some(list)
            || list.snapshot().as_ref() != Some(&entries)
            || read_copy(header) != Some(list)
        {
            clips.truncate(before);
        }
        Some(())
    }

    fn add_clip(&self, clips: &mut Vec<Clip>, active: usize, source: Source) {
        if active != 0 && !clips.iter().any(|clip| clip.id.active == active) {
            if let Some(clip) = self.read_dispatch(active, source) {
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

    fn collect_pool_speech(&self, clips: &mut Vec<Clip>) -> Option<()> {
        let scanner_owner = self.anchors.g_police_scanner?.checked_add(0x248)?;
        let pool = read_ptr(self.anchors.g_active_speech_pool_slot?)?;
        if !is_readable(pool, 0x34) {
            return None;
        }
        let data = read_ptr(pool)?;
        let [stride, capacity, used] = read_copy::<[u32; 3]>(pool + 8)?;
        let flags = read_ptr(pool + 0x28)?;
        let mask = read_copy::<u32>(pool + 0x30)?;
        if stride != 0x2C0
            || used == 0
            || used > capacity
            || mask == 0
            || !is_readable(flags, capacity as usize * 4)
            || !is_readable(data, capacity as usize * stride as usize)
        {
            return None;
        }
        let mut remaining = used;
        for i in 0..capacity as usize {
            let flag = read_copy::<u32>(flags + i * 4)?;
            if flag & mask != mask {
                continue;
            }
            let active = data + i * stride as usize;
            if read_ptr(active + 0x1A8)? == scanner_owner {
                self.add_clip(clips, active, Source::SpeechPool);
            }
            remaining -= 1;
            if remaining == 0 {
                break;
            }
        }
        Some(())
    }

    pub(super) fn poll_police_scanner(
        &mut self,
        player: Ped,
        db: Option<&SubtitleDatabase>,
        cfg: &LeonidaConfig,
        snapshot: &mut HudSnapshot,
        dt_sec: f32,
        force_dump: bool,
    ) -> String {
        let previous = self.last_wanted_level;
        let wanted = self.wanted_level(player, force_dump);
        self.last_wanted_level = wanted as i32;
        self.police_fsm.set_config(cfg.police.clone());
        self.police_fsm.set_wanted_level(wanted);
        self.police_fsm.tick(dt_sec);
        let library = db.filter(|db| db.police.loaded);
        let enabled = cfg.police.display != ChannelDisplayMode::Off || force_dump;
        let polling = enabled || cfg.npc.display != ChannelDisplayMode::Off;
        let trigger = cfg.police.caption_trigger;
        let receiver = if enabled {
            scanner_receiver(&self.anchors).unwrap_or(Receiver::Unavailable)
        } else {
            Receiver::Unavailable
        };
        let ambient = receiver.allows_ambient(trigger);
        let (reports, clips) = if polling {
            self.dispatch_clips(wanted, enabled)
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
                    .and_then(|handle| Self::resolve_speech_handle(&self.anchors, handle))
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
            receiver,
            trigger,
        };
        if force_dump || matched > 0 || last_status.as_ref() != Some(&status) {
            self.logger.line(&format!(
                "[M3] W={wanted} reports={reports} playing={} db={} card={} banner={} caption={} mode={:?} audible={} trigger={trigger:?}",
                status.playing, status.ready, status.card, status.banner, status.caption, status.mode, receiver.label()
            ));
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
