use super::{
    is_readable, natives, read_copy, read_ptr, Entity, HudSnapshot, LeonidaConfig, LiveProbeEngine,
    Ped, SubtitleDatabase,
};
use leonida_core::{ChannelDisplayMode, SubtitleCue};
use leonida_db::PoliceDispatchFsm;
use rustc_hash::FxHashMap;
use std::ffi::c_void;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Source {
    Phrase,
    Scanner,
    Auxiliary,
    SpeechPool,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct ClipId {
    active: usize,
    player: usize,
    generation: u32,
    stream: u32,
}

struct Clip {
    id: ClipId,
    wave: u32,
    source: Source,
    duration_ms: Option<u32>,
    elapsed_ms: u32,
}

#[derive(Default)]
pub(super) struct Playback {
    active: FxHashMap<ClipId, Playing>,
    last_status: Option<Status>,
}

#[derive(Default)]
struct Playing {
    elapsed_sec: f32,
    lookup: Lookup,
}

#[derive(Default)]
enum Lookup {
    #[default]
    Pending,
    Miss(Source, Option<u32>),
    Loaded {
        annotation: Option<String>,
        cues: std::vec::IntoIter<SubtitleCue>,
    },
    Applied,
    Suppressed,
}

impl Playing {
    fn update(&mut self, fsm: &mut PoliceDispatchFsm, wanted: u8) {
        let Lookup::Loaded { annotation, cues } = &mut self.lookup else {
            return;
        };
        if wanted > 0 {
            if let Some(report) = annotation.take() {
                fsm.apply_annotation(&report, None, None, 0.0);
            }
        }
        while cues
            .as_slice()
            .first()
            .is_some_and(|c| c.start_sec <= self.elapsed_sec)
        {
            let cue = cues.next().unwrap();
            fsm.set_caption(&cue.source, &cue.translated, cue.end_sec - self.elapsed_sec);
        }
        if annotation.is_none() && cues.len() == 0 {
            self.lookup = Lookup::Applied;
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
                    return wanted(ped).clamp(0, 6) as u8;
                }
            }
        }
        if force || self.last_wanted_poll.elapsed() >= Duration::from_millis(250) {
            self.last_wanted_poll = Instant::now();
            natives::get_player_wanted_level(player).clamp(0, 6) as u8
        } else {
            self.last_wanted_level as u8
        }
    }

    fn read_dispatch(&self, active: usize, source: Source) -> Option<Clip> {
        if !is_readable(active, 0x218) || read_copy::<u32>(active + 0x214)? != 5 {
            return None;
        }
        let player = read_ptr(active + 0x1C8)?;
        if !is_readable(player, 0xA3C) {
            return None;
        }
        let generation = read_copy::<u32>(player + 0x1C8)?;
        let wave = read_copy::<u32>(player + 0xA38)?;
        let sound = self.speech_sound(player);
        let request_wave = sound.as_ref().map_or(0, |s| s.wave);
        if valid_wave(wave) && valid_wave(request_wave) && (wave ^ request_wave) & 0x1fff_ffff != 0
        {
            return None;
        }
        let wave = if valid_wave(wave) { wave } else { request_wave };
        if !valid_wave(wave)
            || read_ptr(active + 0x1C8)? != player
            || read_copy::<u32>(active + 0x214)? != 5
            || read_copy::<u32>(player + 0x1C8)? != generation
        {
            return None;
        }
        Some(Clip {
            id: ClipId {
                active,
                player,
                generation,
                stream: wave & 0x1fff_ffff,
            },
            wave,
            source,
            duration_ms: sound
                .as_ref()
                .map(|s| s.duration_ms)
                .filter(|&d| d != 0 && d != u32::MAX),
            elapsed_ms: sound.map_or(0, |s| s.elapsed_ms),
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

    fn dispatch_clips(&self, wanted: u8) -> (usize, Vec<Clip>) {
        let mut clips = Vec::new();
        let mut reports = 0;
        if let Some(scanner) = self
            .anchors
            .g_police_scanner
            .filter(|&s| is_readable(s, 0x55E0))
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
            for (offset, source) in [(0x248, Source::Scanner), (0x55C0, Source::Auxiliary)] {
                if let Some((array, count)) = pointer_list(scanner + offset + 0x10) {
                    for i in 0..count {
                        if let Some(active) = read_ptr(array + i * 8) {
                            self.add_clip(&mut clips, active, source);
                        }
                    }
                }
            }
        }
        if clips.is_empty() && (wanted > 0 || reports > 0) {
            self.collect_pool_speech(&mut clips);
        }
        (reports, clips)
    }

    fn add_clip(&self, clips: &mut Vec<Clip>, active: usize, source: Source) {
        if active != 0 && !clips.iter().any(|clip| clip.id.active == active) {
            if let Some(clip) = self.read_dispatch(active, source) {
                clips.push(clip);
            }
        }
    }

    fn collect_pool_speech(&self, clips: &mut Vec<Clip>) -> Option<()> {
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
            if let Some(scanner) = self.anchors.g_police_scanner {
                let owner = read_ptr(active + 0x1A8)?;
                if matches!(owner.checked_sub(scanner), Some(0x248 | 0x55C0)) {
                    self.add_clip(clips, active, Source::SpeechPool);
                }
            } else {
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
        let index = db.map(|db| &db.police).filter(|index| index.loaded);
        let polling = cfg.police.display != ChannelDisplayMode::Off || force_dump;
        let (reports, clips) = if polling {
            self.dispatch_clips(wanted)
        } else {
            (0, Vec::new())
        };
        let Playback {
            active,
            last_status,
        } = &mut self.police_playback;
        if polling {
            active.retain(|id, _| clips.iter().any(|clip| clip.id == *id));
        }
        let clearing = previous > 0 && wanted == 0;
        for playing in active.values_mut() {
            playing.elapsed_sec += dt_sec;
            if clearing {
                playing.lookup = Lookup::Suppressed;
            }
        }
        let mut matched = 0;
        for clip in clips.iter().rev() {
            let playing = active.entry(clip.id).or_default();
            let state = &mut playing.lookup;
            if clearing || matches!(state, Lookup::Applied | Lookup::Suppressed) {
                continue;
            }
            if clip.elapsed_ms != u32::MAX {
                playing.elapsed_sec = playing.elapsed_sec.max(clip.elapsed_ms as f32 / 1000.0);
            }
            if matches!(state, Lookup::Loaded { .. }) {
                playing.update(&mut self.police_fsm, wanted);
                continue;
            }
            let Some(index) = index else { continue };
            let wave = clip.wave;
            if !force_dump
                && matches!(state, Lookup::Miss(source, ms) if *source == clip.source && *ms == clip.duration_ms)
            {
                continue;
            }
            let Some(mut track) = index
                .resolve_dispatch(wave, clip.duration_ms)
                .filter(|track| {
                    matches!(clip.source, Source::Phrase | Source::Scanner) || track.is_dispatch()
                })
            else {
                let scanner_owned =
                    clip.source != Source::SpeechPool || self.anchors.g_police_scanner.is_some();
                if force_dump
                    || cfg.general.probe_mode
                    || (scanner_owned && matches!(state, Lookup::Pending))
                {
                    self.logger.line(&format!(
                        "[M3_MISS] W={wanted} via={:?} wave={wave:08X} ms={:?}",
                        clip.source, clip.duration_ms
                    ));
                }
                *state = Lookup::Miss(clip.source, clip.duration_ms);
                continue;
            };
            track
                .cues
                .retain(|c| !c.source.trim().is_empty() || !c.translated.trim().is_empty());
            if track.cues.is_empty() && track.ui_annotation.is_none() {
                *state = Lookup::Miss(clip.source, clip.duration_ms);
                continue;
            }
            let duration = clip
                .duration_ms
                .map_or(track.duration_sec, |ms| ms as f32 / 1000.0);
            let elapsed = playing.elapsed_sec;
            if let [single] = track.cues.as_mut_slice() {
                if single.start_sec <= 0.0 {
                    single.end_sec = if elapsed == 0.0 {
                        duration.max(1.5)
                    } else {
                        duration
                    };
                }
            }
            matched += 1;
            self.logger.line(&format!(
                "[M3_HIT] W={wanted} via={:?} wave={wave:08X} id={} t={:.2}/{:.2} caption={} metadata={} sound_ms={}",
                clip.source, track.id, elapsed, duration, !track.cues.is_empty(), track.ui_annotation.is_some(), clip.duration_ms.unwrap_or_default()
            ));
            *state = Lookup::Loaded {
                annotation: track.ui_annotation,
                cues: track.cues.into_iter(),
            };
            playing.update(&mut self.police_fsm, wanted);
        }

        snapshot.police = self.police_fsm.snapshot();
        let hud = &snapshot.police;
        let status = Status {
            wanted,
            reports,
            playing: clips.len(),
            ready: index.is_some(),
            card: hud.card_alpha > 0.0,
            banner: hud.major_event.visible,
            caption: hud.caption_visible,
            mode: cfg.police.display,
        };
        if force_dump || matched > 0 || last_status.as_ref() != Some(&status) {
            self.logger.line(&format!(
                "[M3] W={wanted} reports={reports} playing={} db={} card={} banner={} caption={} mode={:?}",
                status.playing, status.ready, status.card, status.banner, status.caption, status.mode
            ));
            *last_status = Some(status);
        }
        if force_dump {
            format!(
                "W:{wanted} Q:{reports} playing={} matched={}",
                clips.len(),
                active
                    .values()
                    .filter(|v| matches!(v.lookup, Lookup::Applied | Lookup::Loaded { .. }))
                    .count()
            )
        } else {
            String::new()
        }
    }
}
