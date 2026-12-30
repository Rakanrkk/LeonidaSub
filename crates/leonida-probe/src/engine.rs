//! Script-thread polling for radio, ambient speech and police dispatch.

mod audio;
mod npc;
mod police;

use crate::anchors::ResolvedAnchors;
use crate::host::RuntimeHost;
use crate::memory::{
    begin_frame, is_readable, is_valid_user_ptr, read_bytes, read_copy, read_ptr,
    take_virtual_query_stats,
};
use crate::natives;
use crate::types::{Entity, Ped};
use leonida_core::config::LeonidaConfig;
use leonida_core::snapshot::{
    ClothingSnapshot, DeploymentItem, HudSnapshot, LyricsLine, LyricsPanelState, MajorEventBanner,
    NativeSubtitleSize, OverheadCaption, PoliceHudState, PoliceSuspectCard, PoliceVisualState,
    RadioCaptionState,
};
use leonida_core::{joaat, partial_joaat};
use leonida_db::{PoliceDispatchFsm, SubtitleDatabase};
use rustc_hash::{FxHashMap, FxHasher};
use std::fs::{File, OpenOptions};
use std::hash::{Hash, Hasher};
use std::io::Write;
use std::path::PathBuf;
use std::time::{Duration, Instant};

#[cfg(test)]
mod degradation_tests;
#[cfg(test)]
mod police_tests;
#[cfg(test)]
mod radio_tests;

const VERIFIED_SKEL_HEAD_BONE_IDX: u32 = 218;
// Some full-length radio shows run just over two hours.
const MAX_RADIO_SECONDS: f64 = 3.0 * 60.0 * 60.0;
const RADIO_CLOCK_STALL_POLLS: u32 = 6;
const SUBTITLE_BUCKETS: usize = 5;
const MAX_SUBTITLES_PER_BUCKET: usize = 64;
const MAX_SUBTITLE_SWISS_GROUPS: usize = 256;
const SUBTITLE_SWISS_GROUP_BYTES: usize = 0x710;
const SUBTITLE_SWISS_ENTRY_STRIDE: usize = 0x70;
const SUBTITLE_CHARS_PER_LINE: usize = 55;

pub struct ProbeLogger {
    start: Instant,
    file: Option<File>,
}

impl ProbeLogger {
    pub fn open(path: PathBuf) -> Self {
        let file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&path)
            .ok();
        Self {
            start: Instant::now(),
            file,
        }
    }

    pub fn line(&mut self, msg: &str) {
        let elapsed = self.start.elapsed().as_secs_f64();
        if let Some(ref mut f) = self.file {
            let _ = writeln!(f, "[{elapsed:8.3}s] {msg}");
            let _ = f.flush();
        }
    }

    pub fn hex_dump(&mut self, label: &str, base_va: usize, data: &[u8]) {
        self.line(&format!(
            "--- HEX DUMP {label} @ 0x{base_va:016X} ({} B) ---",
            data.len()
        ));
        for (row, chunk) in data.chunks(16).enumerate() {
            let off = row * 16;
            let mut hex_part = String::with_capacity(48);
            let mut u32_part = String::with_capacity(48);
            for (i, b) in chunk.iter().enumerate() {
                if i > 0 {
                    hex_part.push(' ');
                }
                hex_part.push_str(&format!("{b:02X}"));
            }
            for &word in chunk.as_chunks::<4>().0 {
                let v = u32::from_le_bytes(word);
                u32_part.push_str(&format!(" {v:08X}"));
            }
            if let Some(ref mut f) = self.file {
                let _ = writeln!(f, "  +0x{off:03X}: {hex_part:<47} |{u32_part}");
            }
        }
        if let Some(ref mut f) = self.file {
            let _ = f.flush();
        }
    }

    fn inspect_radio_subobject(
        &mut self,
        host: &dyn RuntimeHost,
        db: &SubtitleDatabase,
        ptr: usize,
    ) {
        let mut buf = [0; 0x40];
        if !is_valid_user_ptr(ptr) || !read_bytes(host, ptr, &mut buf) {
            return;
        }
        self.hex_dump("slot.p2F8", ptr, &buf);
        for (i, &word) in buf.as_chunks::<4>().0.iter().enumerate() {
            let val = u32::from_le_bytes(word);
            if val == 0 || val == u32::MAX {
                continue;
            }
            let off = i * 4;
            if let Some((kind, _, tr)) = db.music.lookup_any_u32(val) {
                self.line(&format!(
                    "[RADIO_CANDIDATE] music slot.p2F8+0x{off:02X}:{kind}=0x{val:08X} -> \"{}\" ({})",
                    tr.title, tr.artists
                ));
            } else if let Some((kind, _, tr)) = db.radio.lookup_any_u32(val) {
                self.line(&format!(
                    "[RADIO_CANDIDATE] radio slot.p2F8+0x{off:02X}:{kind}=0x{val:08X} -> \"{}\"",
                    tr.title
                ));
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct RadioTrackKey {
    station_idx: i32,
    station: usize,
    station_hash: u32,
    tracklist: usize,
    slot: usize,
    slot_meta: usize,
    duration_ms: u32,
    stream: usize,
    entry_hash: u32,
    stream_id: u32,
}

pub struct LiveProbeEngine {
    pub anchors: ResolvedAnchors,
    pub logger: ProbeLogger,
    preview_active: bool,
    last_slow_poll: Option<Instant>,
    last_game_timer_ms: Option<u32>,

    // Head bone discovery & DB readiness latch
    head_bone_probed: bool,
    head_bone_idx: Option<i32>,
    db_was_ready: bool,

    // M1 Radio / Lyrics state
    last_radio_track: Option<RadioTrackKey>,
    resolved_station_name: Option<String>,
    station_name_cache: FxHashMap<u32, String>,
    active_music: Option<(usize, String)>,
    active_radio: Option<(usize, String)>,
    radio_clock_last_pos: Option<f64>,
    radio_clock_stalled_polls: u32,

    npc: npc::NpcState,

    // M3 Police Scanner state
    police_fsm: PoliceDispatchFsm,
    last_wanted_level: i32,
    last_wanted_poll: Instant,
    evasion_score_active: bool,
    police_playback: police::Playback,
    // Per-phase microsecond profiler (logs once every 3s)
    perf_window_start: Instant,
    perf_ticks: u32,
    perf_max_total_us: u64,
    perf_sum_total_us: u64,
    perf_sum_radio_us: u64,
    perf_sum_ped_us: u64,
    perf_sum_police_us: u64,
    perf_max_radio_us: u64,
    perf_max_ped_us: u64,
    perf_max_police_us: u64,
    perf_last_ped_hits: usize,
    perf_initial_windows: u8,
}

impl LiveProbeEngine {
    pub fn new(anchors: ResolvedAnchors, log_path: PathBuf) -> Self {
        let mut logger = ProbeLogger::open(log_path);
        logger.line("=== LeonidaSub M1/M2/M3 Runtime & Targeted Sub-Object Verifier ===");
        for line in anchors.summary_lines() {
            logger.line(&line);
        }
        for line in anchors.channel_health().summary_lines() {
            logger.line(&line);
        }
        Self::with_logger(anchors, logger)
    }

    pub fn reset_for_database(&mut self) {
        let head_bone_probed = self.head_bone_probed;
        let head_bone_idx = self.head_bone_idx;
        let perf_initial_windows = self.perf_initial_windows;
        let logger = ProbeLogger {
            start: self.logger.start,
            file: self.logger.file.take(),
        };
        *self = Self::with_logger(std::mem::take(&mut self.anchors), logger);
        self.head_bone_probed = head_bone_probed;
        self.head_bone_idx = head_bone_idx;
        self.perf_initial_windows = perf_initial_windows;
    }

    fn with_logger(anchors: ResolvedAnchors, logger: ProbeLogger) -> Self {
        let mut station_name_cache = FxHashMap::default();
        station_name_cache.insert(0x5869_FB39, "V-Rock".to_string());
        station_name_cache.insert(0xE3D4_F136, "Circoloco Records Radio".to_string());
        station_name_cache.insert(0x2D31_AB60, "Radio On-U".to_string());

        Self {
            anchors,
            logger,
            preview_active: false,
            last_slow_poll: None,
            last_game_timer_ms: None,
            head_bone_probed: false,
            head_bone_idx: None,
            db_was_ready: false,
            last_radio_track: None,
            resolved_station_name: None,
            station_name_cache,
            active_music: None,
            active_radio: None,
            radio_clock_last_pos: None,
            radio_clock_stalled_polls: 0,
            npc: npc::NpcState::default(),
            police_fsm: PoliceDispatchFsm::default(),
            last_wanted_level: 0,
            last_wanted_poll: Instant::now() - std::time::Duration::from_secs(1),
            evasion_score_active: false,
            police_playback: police::Playback::default(),
            perf_window_start: Instant::now(),
            perf_ticks: 0,
            perf_max_total_us: 0,
            perf_sum_total_us: 0,
            perf_sum_radio_us: 0,
            perf_sum_ped_us: 0,
            perf_sum_police_us: 0,
            perf_max_radio_us: 0,
            perf_max_ped_us: 0,
            perf_max_police_us: 0,
            perf_last_ped_hits: 0,
            perf_initial_windows: 5,
        }
    }

    pub fn tick(
        &mut self,
        host: &dyn RuntimeHost,
        db: Option<&SubtitleDatabase>,
        cfg: &LeonidaConfig,
        snapshot: &mut HudSnapshot,
        force_dump: bool,
        smoke_preview: bool,
    ) {
        let now = Instant::now();
        begin_frame();
        let was_preview = std::mem::replace(&mut self.preview_active, smoke_preview);
        if smoke_preview {
            self.last_game_timer_ms = None;
            let preview_locale = leonida_core::i18n::Locale::resolve(
                &cfg.general.ui_language,
                &cfg.general.language,
            );
            if !was_preview || snapshot.native_subtitle_size != cfg.npc.native_subtitle_size {
                snapshot.revision = snapshot.revision.wrapping_add(1);
                self.npc.clear();
                fill_smoke_preview_snapshot_for_locale(
                    snapshot,
                    cfg.npc.native_subtitle_size,
                    preview_locale,
                );
            }
            return;
        }
        snapshot.native_subtitle_size = cfg.npc.native_subtitle_size;

        let prev_hash = hud_revision_hash(snapshot);

        let slow_elapsed = poll_elapsed(&mut self.last_slow_poll, now, force_dump || was_preview);
        let slow_due = slow_elapsed.is_some();

        snapshot.overhead_captions.clear();
        if slow_due {
            snapshot.lyrics = LyricsPanelState::default();
            snapshot.radio_caption = RadioCaptionState::default();
        }

        let player = natives::player_ped_id(host).unwrap_or(Entity::NONE);
        if !player.is_valid() {
            self.last_slow_poll = None;
            self.last_game_timer_ms = None;
            self.last_radio_track = None;
            self.active_music = None;
            self.active_radio = None;
            self.radio_clock_last_pos = None;
            self.radio_clock_stalled_polls = 0;
            self.npc.clear();
            self.reset_police();
            snapshot.native_dialogue_active = false;
            snapshot.native_dialogue_lines = 0;
            snapshot.lyrics = LyricsPanelState::default();
            snapshot.radio_caption = RadioCaptionState::default();
            snapshot.police = PoliceHudState::default();
            snapshot.probe_status = None;
            if hud_revision_hash(snapshot) != prev_hash {
                snapshot.revision = snapshot.revision.wrapping_add(1);
            }
            return;
        }

        if slow_due {
            let (active, lines) = self.read_native_dialogue_state(host);
            snapshot.native_dialogue_active = active;
            snapshot.native_dialogue_lines = lines;
        }

        let health = self.anchors.channel_health();

        // 1. One-time real GTA VI head bone discovery
        if !health.pedestrians.is_disabled()
            && (force_dump
                || (!self.head_bone_probed
                    && cfg.npc.display != leonida_core::ChannelDisplayMode::Off))
        {
            self.probe_head_bone_once(host, player);
        }

        // 2. M1 Car Radio + Lyrics (12.5 Hz slow discovery & clock sync)
        let t_radio = Instant::now();
        let radio_summary = if health.radio_lyrics.is_disabled() {
            if force_dump {
                "Radio:disabled".to_string()
            } else {
                String::new()
            }
        } else if slow_due {
            self.poll_radio(host, db, cfg, snapshot, force_dump)
        } else {
            String::new()
        };
        let radio_us = t_radio.elapsed().as_micros() as u64;

        // Reserve scanner-owned sounds before projecting nearby speakers.
        let t_pol = Instant::now();
        let police_summary = if health.police.is_disabled() {
            if force_dump {
                "Police:disabled".to_string()
            } else {
                String::new()
            }
        } else if let Some(wall_dt_sec) = slow_elapsed {
            let police_dt_sec = gameplay_dt_sec(
                natives::get_game_timer(host),
                &mut self.last_game_timer_ms,
                wall_dt_sec,
            );
            self.poll_police_scanner(host, player, db, cfg, snapshot, police_dt_sec, force_dump)
        } else {
            String::new()
        };
        let pol_us = t_pol.elapsed().as_micros() as u64;

        let t_ped = Instant::now();
        let speech_summary = if health.pedestrians.is_disabled() {
            if force_dump {
                "Speech:disabled".to_string()
            } else {
                String::new()
            }
        } else {
            self.poll_ped_speech(host, player, db, cfg, snapshot, slow_due, force_dump)
        };
        let ped_us = t_ped.elapsed().as_micros() as u64;

        let total_us = now.elapsed().as_micros() as u64;
        self.perf_ticks += 1;
        self.perf_sum_total_us += total_us;
        self.perf_sum_radio_us += radio_us;
        self.perf_sum_ped_us += ped_us;
        self.perf_sum_police_us += pol_us;
        if radio_us > self.perf_max_radio_us {
            self.perf_max_radio_us = radio_us;
        }
        if ped_us > self.perf_max_ped_us {
            self.perf_max_ped_us = ped_us;
        }
        if pol_us > self.perf_max_police_us {
            self.perf_max_police_us = pol_us;
        }
        if total_us > self.perf_max_total_us {
            self.perf_max_total_us = total_us;
        }
        if self.perf_window_start.elapsed().as_secs() >= 3 && self.perf_ticks > 0 {
            let (vq_calls, vq_total_us, vq_max_us) = take_virtual_query_stats();
            let force_window = self.perf_initial_windows > 0;
            if force_window {
                self.perf_initial_windows -= 1;
            }
            if cfg.general.probe_mode
                || force_window
                || self.perf_max_total_us >= 500
                || vq_calls > 100
            {
                let n = self.perf_ticks as u64;
                self.logger.line(&format!(
                    "[PERF] ticks={n} avg_total={}us max_total={}us (radio={}us/max={}us ped={}us/max={}us[hits={}] police={}us/max={}us) vq={vq_calls}({vq_total_us}us/max={vq_max_us}us)",
                    self.perf_sum_total_us / n,
                    self.perf_max_total_us,
                    self.perf_sum_radio_us / n,
                    self.perf_max_radio_us,
                    self.perf_sum_ped_us / n,
                    self.perf_max_ped_us,
                    self.perf_last_ped_hits,
                    self.perf_sum_police_us / n,
                    self.perf_max_police_us,
                ));
            }
            self.perf_window_start = Instant::now();
            self.perf_ticks = 0;
            self.perf_max_total_us = 0;
            self.perf_sum_total_us = 0;
            self.perf_sum_radio_us = 0;
            self.perf_sum_ped_us = 0;
            self.perf_sum_police_us = 0;
            self.perf_max_radio_us = 0;
            self.perf_max_ped_us = 0;
            self.perf_max_police_us = 0;
        }

        // Never draw continuous changing clock text on screen (breaks 4x MFG DWM Flip Metering);
        // probe telemetry is always written silently to `LeonidaSub.probe.log`.
        snapshot.probe_status = if force_dump {
            Some(format!(
                "LeonidaSub Dump OK | {radio_summary} | {speech_summary} | {police_summary}"
            ))
        } else {
            None
        };

        if hud_revision_hash(snapshot) != prev_hash || force_dump {
            snapshot.revision = snapshot.revision.wrapping_add(1);
        }
    }

    pub(crate) fn read_native_dialogue_state(&self, host: &dyn RuntimeHost) -> (bool, u8) {
        let Some(slot) = self.anchors.g_subtitle_manager_slot else {
            return (false, 0);
        };
        let Some(mgr) = read_ptr(host, slot).filter(|&p| is_valid_user_ptr(p)) else {
            return (false, 0);
        };
        let Some(suppressed) = mgr
            .checked_add(0x9E0)
            .and_then(|addr| read_copy::<u8>(host, addr))
        else {
            return (false, 0);
        };
        if suppressed == 1 {
            return (false, 0);
        }

        let mut bucket_bytes = [0u8; SUBTITLE_BUCKETS * 16];
        let Some(buckets_addr) = mgr.checked_add(0x08) else {
            return (false, 0);
        };
        if !read_bytes(host, buckets_addr, &mut bucket_bytes) {
            return (false, 0);
        }

        let mut on_screen_count = 0usize;
        let mut on_screen_ids = Vec::new();
        let mut id_buf = [0u8; MAX_SUBTITLES_PER_BUCKET * 4];
        for chunk in bucket_bytes.as_chunks::<16>().0 {
            let cap = u32::from_le_bytes(chunk[0..4].try_into().unwrap()) as usize;
            let count = u32::from_le_bytes(chunk[4..8].try_into().unwrap()) as usize;
            let ptr = usize::from_le_bytes(chunk[8..16].try_into().unwrap());
            if count > MAX_SUBTITLES_PER_BUCKET || (count > 0 && count > cap) {
                return (false, 0);
            }
            if count == 0 {
                continue;
            }
            on_screen_count += count;
            if is_valid_user_ptr(ptr) {
                let bytes = count * 4;
                if read_bytes(host, ptr, &mut id_buf[..bytes]) {
                    for word in id_buf[..bytes].as_chunks::<4>().0 {
                        on_screen_ids.push(u32::from_le_bytes(*word));
                    }
                }
            }
        }
        if on_screen_count == 0 {
            return (false, 0);
        }

        let fallback = on_screen_count.min(4) as u8;
        if on_screen_ids.is_empty() {
            return (true, fallback);
        }
        let Some(lines) = read_subtitle_table_lines(host, mgr, &on_screen_ids) else {
            return (true, fallback);
        };
        (true, lines.clamp(1, 4))
    }

    fn probe_head_bone_once(&mut self, host: &dyn RuntimeHost, player: Ped) {
        let Some(ent) = natives::get_entity_coords(host, player, true) else {
            return;
        };
        let candidates: &[(&str, u32)] = &[
            ("joaat(SKEL_Head)", joaat("SKEL_Head")),
            ("partial(SKEL_Head)", partial_joaat("SKEL_Head")),
            ("joaat(IK_Head)", joaat("IK_Head")),
        ];
        for &(label, hash) in candidates {
            let idx = natives::get_entity_bone_index_by_name(host, player, hash);
            if idx >= 0 {
                if let Some(pos) = natives::get_world_position_of_entity_bone(host, player, idx) {
                    let dz = pos.z - ent.z;
                    self.logger.line(&format!(
                        "[BONE] {label} (0x{hash:08X}) -> idx={idx} dz={dz:+.3}m"
                    ));
                    if self.head_bone_idx.is_none() && dz > 0.30 && dz < 1.25 {
                        self.head_bone_idx = Some(idx);
                    }
                }
            }
        }
        if self.head_bone_idx.is_none() {
            self.head_bone_idx = Some(VERIFIED_SKEL_HEAD_BONE_IDX as i32);
        }
        self.head_bone_probed = true;
    }

    fn resolve_official_station_name(
        host: &dyn RuntimeHost,
        cache: &FxHashMap<u32, String>,
        st_native_hash: u32,
        db: &SubtitleDatabase,
        tracklist_ptr: usize,
    ) -> Option<String> {
        if let Some(name) = cache.get(&st_native_hash) {
            return Some(name.clone());
        }
        if is_valid_user_ptr(tracklist_ptr) && is_readable(host, tracklist_ptr, 0x200) {
            let mut buf = [0u8; 0x200];
            if read_bytes(host, tracklist_ptr, &mut buf) {
                for entry in buf.as_chunks::<0x20>().0 {
                    let bank_hash =
                        u32::from_le_bytes([entry[0x14], entry[0x15], entry[0x16], entry[0x17]]);
                    // Ignore cross-station transition context hashes (to_news / to_ads)
                    if bank_hash != 0
                        && bank_hash != 0xFFFF_FFFF
                        && bank_hash != 0x0660_0681
                        && bank_hash != 0xE78E_777C
                    {
                        if let Some(name) = db.radio.resolve_station_name_by_bank_hash(bank_hash) {
                            return Some(name.to_string());
                        }
                    }
                }
            }
        }
        None
    }

    /// Lock-free pure-memory mirror of `audRadioTrackSlot::GetPlayTime (vtable[17], 0x51D3B90)`:
    /// `max((*clock_table[clock_id] - slot+0x80) + slot+0x88, 0.0)` with zero game calls or locks.
    fn read_slot_play_time_sec(&self, host: &dyn RuntimeHost, sp: usize) -> Option<f64> {
        let start_time = read_copy::<f64>(host, sp + 0x80)?;
        if !start_time.is_finite() || start_time < 0.0 {
            return None;
        }
        let clock_mgr_base = read_ptr(host, self.anchors.g_radio_clock_mgr_slot?)?;
        if !is_valid_user_ptr(clock_mgr_base) {
            return None;
        }
        let clock_ref = read_ptr(host, sp + 0x78)?;
        if !is_valid_user_ptr(clock_ref) {
            return None;
        }
        let clock_id = read_copy::<u16>(host, clock_ref + 0x08)?;
        if clock_id == 0xFFFF || clock_id > 0xCC {
            return None;
        }
        let entry = clock_mgr_base + 0x1660 + (clock_id as usize) * 0x468;
        if read_copy::<u8>(host, entry + 0x3490)? == 0 {
            return None;
        }
        let now_sec = read_copy::<f64>(host, entry + 0x3030)?;
        if !now_sec.is_finite() {
            return None;
        }
        let offset_sec = read_copy::<f64>(host, sp + 0x88).unwrap_or(0.0);
        let off = if offset_sec.is_finite() {
            offset_sec
        } else {
            0.0
        };
        let play_t = (now_sec - start_time) + off;
        if play_t < -0.05 {
            return None;
        }
        Some(play_t.max(0.0))
    }

    fn poll_radio(
        &mut self,
        host: &dyn RuntimeHost,
        db: Option<&SubtitleDatabase>,
        cfg: &LeonidaConfig,
        snapshot: &mut HudSnapshot,
        force_dump: bool,
    ) -> String {
        // 100% lock-free passive read via `g_RadioManager` + lock-free `GetPlayerRadioEntity (0x4FD4560)`.
        // Avoids `GET_PLAYER_RADIO_STATION_INDEX` / `GET_RADIO_STATION_NAME` / `IS_RADIO_RETUNING` /
        // `GET_MUSIC_PLAYTIME`, which acquire `g_AudioScriptLock` and stall the script thread 11–22 ms/tick!
        let mut st_idx: i32 = 255;
        let mut st_native_hash: u32 = 0;
        let mut radio_audible = false;
        let mut station_ptr: usize = 0;
        let mut slot_clock = None;
        let mut slot_duration: f64 = 0.0;
        let mut active_slot_ptr: usize = 0;
        let mut active_slot_state: u32 = 0;
        let mut active_slot_track_meta: usize = 0;
        let mut active_slot_stream: usize = 0;
        let mut track_meta_ptr: usize = 0;

        if let Some(mgr_slot) = self.anchors.g_radio_manager_slot {
            if let Some(mgr) = read_ptr(host, mgr_slot) {
                if is_valid_user_ptr(mgr) {
                    // Resolve player's audRadioAudioEntity* lock-free via 0x4FD4560 (fallback: mgr+0x0F90)
                    let ent = if let Some(fn_ent_addr) = self.anchors.fn_get_player_radio_entity {
                        unsafe { host.call_win64(fn_ent_addr, &[mgr as u64]) }.unwrap_or(0) as usize
                    } else {
                        read_ptr(host, mgr + 0x0F90).unwrap_or(0)
                    };

                    if is_valid_user_ptr(ent) && is_readable(host, ent, 0x3E0) {
                        // Lock-free engine-on / radio-on gate verified from 0x4FD4560 + 0x4C064C0:
                        // +0x3D7 == 0 when radio is off or vehicle engine hasn't powered the radio;
                        // +0x38C == 0 (OFF) or 3 (retuning).
                        let powered_on = read_copy::<u8>(host, ent + 0x3D7).unwrap_or(0) != 0;
                        let radio_state = read_copy::<u32>(host, ent + 0x38C).unwrap_or(0);
                        let retuning = radio_state == 3;
                        if powered_on && radio_state != 0 && !retuning {
                            let st = read_ptr(host, ent + 0x01C0).unwrap_or(0);
                            if is_valid_user_ptr(st) {
                                station_ptr = st;
                                radio_audible = true;
                            }
                        }
                    }

                    if station_ptr != 0 && is_readable(host, station_ptr, 0x3B0) {
                        // Resolve station index from mgr+0x40 array (lock-free linear scan, <= 256 ptrs)
                        let station_count =
                            read_copy::<u32>(host, mgr + 0x840).unwrap_or(0).min(256) as usize;
                        if station_count > 0 {
                            let mut raw = [0u8; 256 * std::mem::size_of::<usize>()];
                            let bytes = station_count * std::mem::size_of::<usize>();
                            if read_bytes(host, mgr + 0x40, &mut raw[..bytes]) {
                                if let Some(pos) = raw[..bytes]
                                    .as_chunks::<{ std::mem::size_of::<usize>() }>()
                                    .0
                                    .iter()
                                    .position(|chunk| usize::from_le_bytes(*chunk) == station_ptr)
                                {
                                    st_idx = pos as i32;
                                }
                            }
                        }

                        if let Some(meta) = read_ptr(host, station_ptr + 0x360) {
                            if is_valid_user_ptr(meta) {
                                st_native_hash = read_copy::<u32>(host, meta + 0x08).unwrap_or(0);
                            }
                        }
                        track_meta_ptr = read_ptr(host, station_ptr + 0x370).unwrap_or(0);
                        let play_a = read_copy::<f64>(host, station_ptr + 0x390).unwrap_or(0.0);
                        let play_b = read_copy::<f64>(host, station_ptr + 0x398).unwrap_or(0.0);
                        let mut best_score: i32 = -1;
                        let mut slot_diag: [(usize, u32, f64, f64, f64, usize); 4] =
                            [(0, 0, -1.0, 0.0, 0.0, 0); 4];
                        for (i, diagnostic) in slot_diag.iter_mut().enumerate() {
                            let sp = read_ptr(host, station_ptr + 0x020 + i * 8).unwrap_or(0);
                            if is_valid_user_ptr(sp) && is_readable(host, sp, 0x360) {
                                let st_state = read_copy::<u32>(host, sp + 0x94).unwrap_or(0);
                                let t80 = read_copy::<f64>(host, sp + 0x80).unwrap_or(0.0);
                                let dur_stream = read_copy::<f64>(host, sp + 0x350).unwrap_or(0.0);
                                let stream318 = read_ptr(host, sp + 0x318).unwrap_or(0);
                                // +0x88 already contributes to the play time as a tune-in
                                // offset. It cannot tell us when the program ends.
                                let dur = if dur_stream > 1.0 && dur_stream < MAX_RADIO_SECONDS {
                                    dur_stream
                                } else {
                                    0.0
                                };
                                let play_t = self.read_slot_play_time_sec(host, sp);
                                *diagnostic =
                                    (sp, st_state, play_t.unwrap_or(-1.0), dur, t80, stream318);

                                // Exact active-slot identification: station+0x398 (play_b) equals the
                                // active ring slot's +0x80 start timestamp while slot+0x94 == 2 (Playing).
                                let matches_play_b =
                                    play_b > 0.0 && t80 > 0.0 && (t80 - play_b).abs() < 0.05;
                                let in_bounds = play_t
                                    .is_some_and(|pt| dur > 1.0 && pt >= 0.0 && pt <= dur + 1.0);
                                let mut score: i32 = 0;
                                if matches_play_b && st_state == 2 {
                                    score += 1000;
                                } else if matches_play_b {
                                    score += 400;
                                }
                                if st_state == 2 && in_bounds {
                                    score += 200;
                                } else if st_state == 2 {
                                    score += 50;
                                }
                                if is_valid_user_ptr(stream318) && in_bounds {
                                    score += 100;
                                }
                                if dur > 1.0 {
                                    score += 10;
                                }
                                if score > best_score {
                                    best_score = score;
                                    active_slot_ptr = sp;
                                    active_slot_state = st_state;
                                    slot_clock =
                                        play_t.filter(|t| (0.0..MAX_RADIO_SECONDS).contains(t));
                                    slot_duration = dur;
                                    active_slot_track_meta =
                                        read_ptr(host, sp + 0x2F0).unwrap_or(0);
                                    active_slot_stream = stream318;
                                }
                            }
                        }
                        if (cfg.general.probe_mode || force_dump)
                            && (force_dump
                                || self.last_radio_track.is_none_or(|last| {
                                    st_idx != last.station_idx
                                        || station_ptr != last.station
                                        || active_slot_ptr != last.slot
                                }))
                            && db.is_some()
                        {
                            let mut s =
                                format!("[RADIO_SLOTS] play_a={play_a:.2} play_b={play_b:.2}");
                            for (i, (sp, st, pt, dur, t80, s318)) in slot_diag.iter().enumerate() {
                                s.push_str(&format!(
                                    " | [{i}]sp=0x{sp:X} st={st} pt={pt:.2}/{dur:.3} t80={t80:.2} s318=0x{s318:X}"
                                ));
                            }
                            self.logger.line(&s);
                        }
                    }
                }
            }
        }

        let fallback_label = if station_ptr == 0 || st_idx < 0 || st_idx == 255 {
            "OFF".to_string()
        } else {
            format!("ST#{st_idx} (0x{st_native_hash:08X})")
        };

        let slot_play_pos = slot_clock.unwrap_or_default();
        // Ring slots and wave players can survive a track change. Sample both IDs
        // on every radio poll, even after a match based on duration.
        let pointer_at = |base: usize, offset: usize| {
            if !is_valid_user_ptr(base) {
                return None;
            }
            read_ptr(host, base.checked_add(offset)?).filter(|&p| is_valid_user_ptr(p))
        };
        let entry = pointer_at(active_slot_ptr, 0x2F8);
        let entry_hash = entry
            .and_then(|p| read_copy::<u32>(host, p.checked_add(8)?))
            .unwrap_or(0);
        // Entry hashes and stream IDs are different namespaces. Keep an exact
        // music recording authoritative even if a local map claims its key.
        let program = db.and_then(|db| {
            db.radio
                .recording(entry_hash)
                .filter(|_| !db.music.by_game_recording_hash.contains_key(&entry_hash))
        });
        let raw_dur_ms = (slot_duration * 1000.0).round() as u32;
        let has_slot_duration = raw_dur_ms > 0;
        if slot_duration == 0.0 {
            if let Some((_, ms, _)) = program {
                slot_duration = f64::from(ms) / 1000.0;
            }
        }
        let cur_dur_ms = raw_dur_ms;
        let stream_id_raw = pointer_at(active_slot_stream, 0x48)
            .and_then(|p| pointer_at(p, 0xC0))
            .and_then(|p| read_copy::<u32>(host, p.checked_add(4)?))
            .unwrap_or(0);
        let key = RadioTrackKey {
            station_idx: st_idx,
            station: station_ptr,
            station_hash: st_native_hash,
            tracklist: track_meta_ptr,
            slot: active_slot_ptr,
            slot_meta: active_slot_track_meta,
            duration_ms: raw_dur_ms,
            stream: active_slot_stream,
            entry_hash,
            stream_id: stream_id_raw,
        };
        let changed = self.last_radio_track != Some(key) || self.db_was_ready != db.is_some();
        if changed {
            self.last_radio_track = Some(key);
            self.db_was_ready = db.is_some();
            self.active_music = None;
            self.active_radio = None;
            self.radio_clock_last_pos = None;
            self.radio_clock_stalled_polls = 0;
            self.resolved_station_name = db.and_then(|d| {
                Self::resolve_official_station_name(
                    host,
                    &self.station_name_cache,
                    st_native_hash,
                    d,
                    track_meta_ptr,
                )
            });

            if station_ptr != 0 {
                let st_disp = self
                    .resolved_station_name
                    .clone()
                    .unwrap_or_else(|| fallback_label.clone());
                // Reused slots may briefly report a new entry with the old
                // stream or duration. Wait rather than displaying the old cue.
                if let Some((idx, ms, tr)) = program {
                    if has_slot_duration && raw_dur_ms.abs_diff(ms) <= 100 && !tr.cues.is_empty() {
                        if tr.is_station_specific && st_native_hash != 0 {
                            self.station_name_cache
                                .insert(st_native_hash, tr.station_name.clone());
                            self.resolved_station_name = Some(tr.station_name.clone());
                        }
                        self.logger.line(&format!(
                            "[M1_PROGRAM_HIT] entry={entry_hash:08X} pos={slot_play_pos:.2}s duration_ms={ms}"
                        ));
                        self.active_radio = Some((idx, format!("recording={entry_hash:08X}")));
                    } else {
                        self.logger.line(&format!(
                            "[M1_PROGRAM_WAIT] entry={entry_hash:08X} slot_ms={cur_dur_ms} expected_ms={ms} cues={}",
                            tr.cues.len()
                        ));
                    }
                } else if let Some(db) = db {
                    let masked = if stream_id_raw != u32::MAX && stream_id_raw > 0x1FFF_FFFF {
                        stream_id_raw & 0x1FFF_FFFF
                    } else {
                        0
                    };
                    for (hash, field) in [
                        (entry_hash, "p2F8+0x08"),
                        (stream_id_raw, "stream.pC0+0x04"),
                        (masked, "stream.pC0+0x04"),
                    ] {
                        if hash == 0 || hash == u32::MAX {
                            continue;
                        }
                        if let Some((kind, idx, tr)) = db.music.lookup_any_u32(hash) {
                            if slot_duration <= 1.0
                                || (slot_duration as f32 - tr.duration_sec).abs() <= 6.0
                            {
                                let src = format!("{field}:{kind}=0x{hash:08X}");
                                self.logger.line(&format!(
                                    "[M1_MUSIC_HIT] st=\"{st_disp}\" pos={slot_play_pos:.2}s/{slot_duration:.3}s {src} -> \"{}\" ({})",
                                    tr.title, tr.artists
                                ));
                                self.active_music = Some((idx, src));
                                break;
                            }
                        }
                        if let Some((kind, idx, tr)) = db.radio.lookup_any_u32(hash) {
                            let src = format!("{field}:{kind}=0x{hash:08X}");
                            if tr.is_station_specific && st_native_hash != 0 {
                                self.station_name_cache
                                    .entry(st_native_hash)
                                    .or_insert_with(|| tr.station_name.clone());
                                self.resolved_station_name = Some(tr.station_name.clone());
                            }
                            self.logger.line(&format!(
                                "[M1_RADIO_HIT] st=\"{st_disp}\" pos={slot_play_pos:.2}s/{slot_duration:.3}s {src} -> \"{}\"",
                                tr.title
                            ));
                            self.active_radio = Some((idx, src));
                            break;
                        }
                    }
                    if self.active_music.is_none()
                        && self.active_radio.is_none()
                        && slot_duration > 10.0
                        && slot_duration < 3600.0
                    {
                        let dur_ms = cur_dur_ms;
                        if let Some((idx, tr)) = db.music.get_by_unique_duration_ms(dur_ms) {
                            let src = format!("slot+0x350:dur_ms={dur_ms}");
                            self.logger.line(&format!(
                                "[M1_MUSIC_DUR_HIT] st=\"{st_disp}\" pos={slot_play_pos:.2}s/{slot_duration:.3}s {src} -> \"{}\" ({})",
                                tr.title, tr.artists
                            ));
                            self.active_music = Some((idx, src));
                        } else if let Some((idx, tr)) =
                            db.radio.get_by_unique_duration_sec(slot_duration as f32)
                        {
                            let src = format!("slot+0x350:radio_dur={slot_duration:.2}s");
                            if tr.is_station_specific && st_native_hash != 0 {
                                self.station_name_cache
                                    .entry(st_native_hash)
                                    .or_insert_with(|| tr.station_name.clone());
                                self.resolved_station_name = Some(tr.station_name.clone());
                            }
                            self.logger.line(&format!(
                                "[M1_RADIO_DUR_HIT] st=\"{st_disp}\" pos={slot_play_pos:.2}s/{slot_duration:.3}s {src} -> \"{}\"",
                                tr.title
                            ));
                            self.active_radio = Some((idx, src));
                        }
                    }
                }
            }
        }

        let st_log_label = self
            .resolved_station_name
            .as_deref()
            .unwrap_or(&fallback_label);
        if let Some(db) = db.filter(|_| station_ptr != 0 && (changed || force_dump)) {
            if cfg.general.probe_mode || force_dump {
                let p2f8 = entry.unwrap_or(0);
                self.logger.line(&format!(
                    "[RADIO] idx={st_idx} name=\"{st_log_label}\" hash=0x{st_native_hash:08X} st=0x{station_ptr:X} activeSlot=0x{active_slot_ptr:X} pos={slot_play_pos:.2}s/{slot_duration:.3}s p2F8=0x{p2f8:X}(h=0x{entry_hash:08X}) stream318=0x{active_slot_stream:X}(sid=0x{stream_id_raw:08X})"
                ));
                if let Some(ptr) = entry {
                    self.logger.inspect_radio_subobject(host, db, ptr);
                }
            } else if program.is_none()
                && self.active_music.is_none()
                && self.active_radio.is_none()
            {
                self.logger.line(&format!(
                    "[RADIO] idx={st_idx} name=\"{st_log_label}\" hash=0x{st_native_hash:08X} pos={slot_play_pos:.2}s/{slot_duration:.3}s p2F8_h=0x{entry_hash:08X} sid=0x{stream_id_raw:08X} (unmatched)"
                ));
            }
        }
        let ui_station_name = self.resolved_station_name.as_deref().unwrap_or("");

        let pos_sec = if slot_duration > 1.0 {
            slot_play_pos.min(slot_duration) as f32
        } else {
            slot_play_pos as f32
        };

        if !radio_audible || active_slot_state != 2 || slot_clock.is_none() {
            self.radio_clock_last_pos = None;
            self.radio_clock_stalled_polls = 0;
        } else if let Some(pos) = slot_clock {
            if self
                .radio_clock_last_pos
                .is_some_and(|prev| (pos - prev).abs() < 1e-4)
            {
                self.radio_clock_stalled_polls = self.radio_clock_stalled_polls.saturating_add(1);
            } else {
                self.radio_clock_last_pos = Some(pos);
                self.radio_clock_stalled_polls = 0;
            }
        }
        let clock_stalled = self.radio_clock_stalled_polls >= RADIO_CLOCK_STALL_POLLS;

        // Do not hold the last subtitle at a clamped time after a mapped
        // broadcast ends. Other sources retain the existing one-second grace.
        let slot_playing = active_slot_state == 2
            && slot_clock.is_some()
            && !clock_stalled
            && (program.is_none() || slot_play_pos < slot_duration)
            && (slot_duration <= 1.0 || slot_play_pos <= slot_duration + 1.0);

        if !natives::is_live_world_cam_rendering(host) {
            snapshot.lyrics.visible = false;
            snapshot.radio_caption.visible = false;
            return format!("Radio:{st_log_label} (cutscene)");
        }

        if radio_audible && slot_playing && st_idx >= 0 && st_idx != 255 {
            if let (Some(db), Some((track_idx, ref src))) = (db, &self.active_music) {
                snapshot.lyrics = db.music.build_lyrics_panel(
                    *track_idx,
                    ui_station_name,
                    pos_sec,
                    cfg.music.max_visible_lines,
                );
                return format!("Radio:{st_log_label} t={pos_sec:.1}s MUSIC[{src}]");
            }
            if let (Some(db), Some((track_idx, ref src))) = (db, &self.active_radio) {
                if let Some(cue) = db.radio.lookup_cue_at(*track_idx, pos_sec) {
                    let tr = &db.radio.tracks[*track_idx];
                    snapshot.radio_caption = RadioCaptionState {
                        visible: true,
                        station_name: ui_station_name.to_string(),
                        program_name: tr.program_name.clone(),
                        speaker: cue.speaker.clone(),
                        source: cue.source.clone(),
                        translated: cue.translated.clone(),
                        alpha: 1.0,
                    };
                }
                return format!("Radio:{st_log_label} t={pos_sec:.1}s PROG[{src}]");
            }
        }

        format!("Radio:{st_log_label} t={pos_sec:.1}s")
    }
}

fn poll_elapsed(last: &mut Option<Instant>, now: Instant, force: bool) -> Option<f32> {
    let elapsed = now.saturating_duration_since(last.unwrap_or(now));
    if !force && last.is_some() && elapsed < Duration::from_millis(75) {
        return None;
    }
    *last = Some(now);
    Some(elapsed.as_secs_f32())
}

fn gameplay_dt_sec(
    game_timer_ms: Option<u32>,
    last_game_timer_ms: &mut Option<u32>,
    wall_dt_sec: f32,
) -> f32 {
    let clamped_wall = wall_dt_sec.clamp(0.0, 0.5);
    match game_timer_ms {
        Some(cur) if cur == 0 && last_game_timer_ms.is_none_or(|p| p == 0) => {
            *last_game_timer_ms = None;
            clamped_wall
        }
        Some(cur) => {
            let dt = match *last_game_timer_ms {
                Some(prev) => {
                    let delta_ms = cur.wrapping_sub(prev);
                    if delta_ms == 0 {
                        0.0
                    } else if delta_ms > 10_000 {
                        clamped_wall
                    } else {
                        (delta_ms as f32 / 1000.0).min(2.0)
                    }
                }
                None => clamped_wall,
            };
            *last_game_timer_ms = Some(cur);
            dt
        }
        None => {
            *last_game_timer_ms = None;
            clamped_wall
        }
    }
}

fn hud_revision_hash(s: &HudSnapshot) -> u64 {
    let mut h = FxHasher::default();
    core::mem::discriminant(&s.native_subtitle_size).hash(&mut h);
    if let NativeSubtitleSize::Custom(v) = s.native_subtitle_size {
        v.hash(&mut h);
    }
    s.native_dialogue_active.hash(&mut h);
    s.native_dialogue_lines.hash(&mut h);
    s.lyrics.visible.hash(&mut h);
    s.lyrics.active_index.hash(&mut h);
    s.lyrics.track_title.hash(&mut h);
    s.lyrics.station_name.hash(&mut h);
    s.lyrics.lines.len().hash(&mut h);
    s.radio_caption.visible.hash(&mut h);
    s.radio_caption.station_name.hash(&mut h);
    s.radio_caption.program_name.hash(&mut h);
    s.radio_caption.speaker.hash(&mut h);
    s.radio_caption.source.hash(&mut h);
    s.radio_caption.translated.hash(&mut h);
    let p = &s.police;
    p.visible.hash(&mut h);
    p.wanted_level.hash(&mut h);
    core::mem::discriminant(&p.visual_state).hash(&mut h);
    p.visual_headline.hash(&mut h);
    p.mobility_text.hash(&mut h);
    p.location_text.hash(&mut h);
    p.tracker_text.hash(&mut h);
    p.threat_tags.hash(&mut h);
    p.suspects_count_label.hash(&mut h);
    p.suspects.len().hash(&mut h);
    p.deployments.len().hash(&mut h);
    for dep in &p.deployments {
        dep.unit_label.hash(&mut h);
        dep.stage_label.hash(&mut h);
        dep.direction.hash(&mut h);
        dep.is_urgent.hash(&mut h);
    }
    p.major_event.visible.hash(&mut h);
    p.major_event.title.hash(&mut h);
    p.major_event.detail.hash(&mut h);
    p.caption_visible.hash(&mut h);
    p.caption_source.hash(&mut h);
    p.caption_translated.hash(&mut h);
    ((p.card_alpha * 100.0).round() as u16).hash(&mut h);
    ((p.caption_alpha * 100.0).round() as u16).hash(&mut h);
    s.probe_status.hash(&mut h);
    h.finish()
}

fn read_subtitle_table_lines(
    host: &dyn RuntimeHost,
    mgr: usize,
    on_screen_ids: &[u32],
) -> Option<u8> {
    let num_groups = read_copy::<u32>(host, mgr.checked_add(0x58)?)? as usize;
    if num_groups == 0 || num_groups > MAX_SUBTITLE_SWISS_GROUPS {
        return None;
    }
    let groups_ptr = read_ptr(host, mgr.checked_add(0x60)?)?;
    if !is_valid_user_ptr(groups_ptr) {
        return None;
    }

    let mut total_lines = 0usize;
    let mut matched = 0usize;
    let mut ctrl = [0u8; 16];
    let mut sso = [0u8; 16];
    let mut heap_buf = [0u8; 512];

    for g in 0..num_groups {
        let group = groups_ptr.checked_add(g * SUBTITLE_SWISS_GROUP_BYTES)?;
        if !read_bytes(host, group, &mut ctrl) {
            return None;
        }
        for (k, &tag) in ctrl.iter().enumerate() {
            if (tag & 0x80) != 0 {
                continue;
            }
            let entry = group + 0x10 + k * SUBTITLE_SWISS_ENTRY_STRIDE;
            let Some(id) = read_copy::<u32>(host, entry) else {
                continue;
            };
            if !on_screen_ids.contains(&id) {
                continue;
            }
            if !read_bytes(host, entry + 0x20, &mut sso) {
                continue;
            }
            matched += 1;
            total_lines += estimate_sso_subtitle_lines(host, &sso, &mut heap_buf);
            if total_lines >= 4 || matched >= on_screen_ids.len() {
                return Some(total_lines.clamp(1, 4) as u8);
            }
        }
    }
    (matched > 0).then_some(total_lines.clamp(1, 4) as u8)
}

fn estimate_sso_subtitle_lines(
    host: &dyn RuntimeHost,
    sso: &[u8; 16],
    heap_buf: &mut [u8],
) -> usize {
    if (sso[0x0F] as i8) < 0 {
        let inline_len = ((sso[0x0F] & 0x7F) as usize).min(14);
        let len = sso[..inline_len]
            .iter()
            .position(|&b| b == 0)
            .unwrap_or(inline_len);
        return estimate_text_lines(&sso[..len]);
    }
    let ptr = usize::from_le_bytes(sso[0..8].try_into().unwrap());
    let len = u16::from_le_bytes(sso[8..10].try_into().unwrap()) as usize;
    if len == 0 {
        return 1;
    }
    let capped = len.min(heap_buf.len());
    if is_valid_user_ptr(ptr) && read_bytes(host, ptr, &mut heap_buf[..capped]) {
        estimate_text_lines(&heap_buf[..capped])
    } else {
        len.div_ceil(SUBTITLE_CHARS_PER_LINE).max(1)
    }
}

fn estimate_text_lines(bytes: &[u8]) -> usize {
    let text = String::from_utf8_lossy(bytes);
    let mut lines = 0usize;
    let normalized = text.replace("~N~", "\n").replace("~n~", "\n");
    for seg in normalized.split('\n') {
        let chars = seg.chars().count();
        lines += chars.div_ceil(SUBTITLE_CHARS_PER_LINE).max(1);
    }
    lines.max(1)
}

pub fn fill_smoke_preview_snapshot(snapshot: &mut HudSnapshot, native_size: NativeSubtitleSize) {
    fill_smoke_preview_snapshot_for_locale(
        snapshot,
        native_size,
        leonida_core::i18n::Locale::ZhHans,
    );
}

pub fn fill_smoke_preview_snapshot_for_locale(
    snapshot: &mut HudSnapshot,
    native_size: NativeSubtitleSize,
    locale: leonida_core::i18n::Locale,
) {
    use leonida_core::i18n::Locale;

    snapshot.native_subtitle_size = native_size;
    let source_only = matches!(locale, Locale::En);

    let (
        radio_tr,
        lyrics_tr_0,
        lyrics_tr_1,
        lyrics_tr_2,
        overhead_tr,
        visual_headline,
        mobility_text,
        location_text,
        threat_tag,
        suspects_count_label,
        suspect_label,
        suspect_appearance,
        clothing_top,
        clothing_bottom,
        unit_label,
        stage_label,
        direction,
        major_title,
        major_detail,
        police_caption_tr,
    ) = match locale {
        Locale::ZhHans => (
            "今晚天晴，绕点远路回家吧。",
            "车灯在海湾上连成一线",
            "最后一座桥染上了金色",
            "城市渐渐退向身后",
            "嘿，在罪恶海滩开车长点眼睛！",
            "确认目击",
            "向北步行",
            "罪恶海滩 · 海洋大道",
            "持械",
            "1 名嫌疑人",
            "嫌疑人",
            "男性 · 中等身材",
            "深色短袖",
            "蓝色牛仔裤",
            "巡逻车",
            "正在接近",
            "北侧",
            "请求增援",
            "海洋大道北段",
            "发现嫌疑人，正沿海洋大道北行。",
        ),
        Locale::ZhHant => (
            "今晚天晴，繞點遠路回家吧。",
            "車燈在海灣上連成一線",
            "最後一座橋染上了金色",
            "城市漸漸退向身後",
            "嘿，在罪惡海灘開車長點眼睛！",
            "確認目擊",
            "向北步行",
            "罪惡海灘 · 海洋大道",
            "持械",
            "1 名嫌疑人",
            "嫌疑人",
            "男性 · 中等身材",
            "深色短袖",
            "藍色牛仔褲",
            "巡邏車",
            "正在接近",
            "北側",
            "請求增援",
            "海洋大道北段",
            "發現嫌疑人，正沿海洋大道北行。",
        ),
        _ => (
            if source_only {
                ""
            } else {
                "Clear skies tonight. Take the long way home."
            },
            if source_only {
                ""
            } else {
                "Headlights stretch across the bay"
            },
            if source_only {
                ""
            } else {
                "The last bridge turns to gold"
            },
            if source_only {
                ""
            } else {
                "And the city slips away"
            },
            if source_only {
                ""
            } else {
                "Hey, watch where you're driving in Vice Beach!"
            },
            "Visual Confirmed",
            "On foot northbound",
            "Vice Beach · Ocean Drive",
            "Armed",
            "1 Suspect",
            "Suspect",
            "Male · Medium build",
            "Dark T-shirt",
            "Blue jeans",
            "Patrol unit",
            "Approaching",
            "North",
            "Backup Requested",
            "North Ocean Drive",
            if source_only {
                ""
            } else {
                "Suspect spotted heading north on Ocean Drive."
            },
        ),
    };

    snapshot.radio_caption = RadioCaptionState {
        visible: true,
        station_name: "Coast FM".into(),
        program_name: "Night Drive".into(),
        speaker: Some("DJ".into()),
        source: "Clear skies tonight. Take the long way home.".into(),
        translated: radio_tr.into(),
        alpha: 1.0,
    };
    snapshot.lyrics = LyricsPanelState {
        visible: true,
        station_name: "Coast FM".to_string(),
        track_title: "Causeway".to_string(),
        artist: "Night Ferry".to_string(),
        position_sec: 42.0,
        duration_sec: 183.0,
        active_index: Some(1),
        alpha: 1.0,
        lines: vec![
            LyricsLine {
                index: 0,
                start_sec: 35.0,
                end_sec: 40.0,
                source: "Headlights stretch across the bay".to_string(),
                translated: lyrics_tr_0.to_string(),
                is_active: false,
                progress: 1.0,
            },
            LyricsLine {
                index: 1,
                start_sec: 40.0,
                end_sec: 46.0,
                source: "The last bridge turns to gold".to_string(),
                translated: lyrics_tr_1.to_string(),
                is_active: true,
                progress: 0.45,
            },
            LyricsLine {
                index: 2,
                start_sec: 46.0,
                end_sec: 52.0,
                source: "And the city slips away".to_string(),
                translated: lyrics_tr_2.to_string(),
                is_active: false,
                progress: 0.0,
            },
        ],
    };
    snapshot.overhead_captions = vec![OverheadCaption {
        entity_id: 1,
        screen_x: 0.50,
        screen_y: 0.34,
        distance_m: 6.5,
        distance_scale: 0.94,
        alpha: 1.0,
        source: "Hey, watch where you're driving in Vice Beach!".to_string(),
        translated: overhead_tr.to_string(),
    }];
    snapshot.police = PoliceHudState {
        visible: true,
        wanted_level: 2,
        visual_state: PoliceVisualState::VisualConfirmed,
        visual_headline: visual_headline.to_string(),
        visual_age_sec: 2.0,
        report_age_sec: 2.0,
        mobility_age_sec: 2.0,
        tracker_age_sec: 0.0,
        mobility_text: Some(mobility_text.to_string()),
        location_text: Some(location_text.to_string()),
        location_age_sec: 2.0,
        tracker_text: None,
        threat_tags: vec![threat_tag.to_string()],
        suspects_count_label: Some(suspects_count_label.to_string()),
        suspects: vec![PoliceSuspectCard {
            label: suspect_label.to_string(),
            appearance: suspect_appearance.to_string(),
            clothing: ClothingSnapshot {
                top: Some(clothing_top.to_string()),
                top_color_hex: Some(0x2B3A4A),
                bottom: Some(clothing_bottom.to_string()),
                bottom_color_hex: Some(0x3B6EA5),
                ..Default::default()
            },
        }],
        deployments: vec![DeploymentItem {
            unit_label: unit_label.to_string(),
            stage_label: stage_label.to_string(),
            direction: Some(direction.to_string()),
            age_sec: 3.0,
            remaining_sec: 17.0,
            is_urgent: false,
        }],
        major_event: MajorEventBanner {
            visible: true,
            title: major_title.to_string(),
            detail: major_detail.to_string(),
            alpha: 1.0,
        },
        caption_source: "Suspect spotted heading north on Ocean Drive.".to_string(),
        caption_translated: police_caption_tr.to_string(),
        caption_visible: true,
        card_alpha: 1.0,
        caption_alpha: 1.0,
    };
    snapshot.probe_status = None;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_populates_each_channel_without_live_text() {
        let mut snap = HudSnapshot::default();
        snap.radio_caption.translated = "live".into();
        fill_smoke_preview_snapshot(&mut snap, NativeSubtitleSize::Medium);
        assert!(snap.radio_caption.visible);
        assert_ne!(snap.radio_caption.translated, "live");
        assert!(!snap.radio_caption.source.trim().is_empty());
        assert!(snap.lyrics.visible && !snap.lyrics.lines.is_empty());
        assert!(!snap.overhead_captions.is_empty());
        assert!(snap.police.visible && snap.police.caption_visible);
    }

    fn has_cjk(text: &str) -> bool {
        text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
    }

    fn snapshot_has_cjk(snap: &HudSnapshot) -> bool {
        has_cjk(&snap.radio_caption.translated)
            || snap.lyrics.lines.iter().any(|l| has_cjk(&l.translated))
            || snap
                .overhead_captions
                .iter()
                .any(|c| has_cjk(&c.translated))
            || has_cjk(&snap.police.visual_headline)
            || snap.police.mobility_text.as_deref().is_some_and(has_cjk)
            || snap.police.location_text.as_deref().is_some_and(has_cjk)
            || snap.police.threat_tags.iter().any(|t| has_cjk(t))
            || snap
                .police
                .suspects_count_label
                .as_deref()
                .is_some_and(has_cjk)
            || snap.police.suspects.iter().any(|s| {
                has_cjk(&s.label)
                    || has_cjk(&s.appearance)
                    || s.clothing.top.as_deref().is_some_and(has_cjk)
                    || s.clothing.bottom.as_deref().is_some_and(has_cjk)
            })
            || snap.police.deployments.iter().any(|d| {
                has_cjk(&d.unit_label)
                    || has_cjk(&d.stage_label)
                    || d.direction.as_deref().is_some_and(has_cjk)
            })
            || has_cjk(&snap.police.major_event.title)
            || has_cjk(&snap.police.major_event.detail)
            || has_cjk(&snap.police.caption_translated)
    }

    #[test]
    fn preview_localizes_chinese_and_eliminates_cjk_for_non_chinese_locales() {
        use leonida_core::i18n::Locale;

        let mut zh_hans = HudSnapshot::default();
        fill_smoke_preview_snapshot_for_locale(
            &mut zh_hans,
            NativeSubtitleSize::Medium,
            Locale::ZhHans,
        );
        assert!(snapshot_has_cjk(&zh_hans));
        assert_eq!(zh_hans.police.visual_headline, "确认目击");

        let mut zh_hant = HudSnapshot::default();
        fill_smoke_preview_snapshot_for_locale(
            &mut zh_hant,
            NativeSubtitleSize::Medium,
            Locale::ZhHant,
        );
        assert!(snapshot_has_cjk(&zh_hant));
        assert_eq!(zh_hant.police.visual_headline, "確認目擊");

        for locale in [Locale::En, Locale::De, Locale::Ru] {
            let mut snap = HudSnapshot::default();
            fill_smoke_preview_snapshot_for_locale(&mut snap, NativeSubtitleSize::Medium, locale);
            assert!(
                !snapshot_has_cjk(&snap),
                "unexpected CJK leaked in preview for locale {locale:?}"
            );
            if locale == Locale::En {
                assert!(snap.radio_caption.translated.is_empty());
                assert!(snap.police.caption_translated.is_empty());
                assert!(snap
                    .overhead_captions
                    .iter()
                    .all(|c| c.translated.is_empty()));
                assert!(snap.lyrics.lines.iter().all(|l| l.translated.is_empty()));
            }
        }
    }

    #[test]
    fn poll_counts_hidden_time_and_refreshes_even_after_a_short_preview() {
        let start = Instant::now();
        let mut last = None;
        assert_eq!(poll_elapsed(&mut last, start, false), Some(0.0));
        assert_eq!(
            poll_elapsed(&mut last, start + Duration::from_millis(60), false),
            None
        );
        assert_eq!(
            poll_elapsed(&mut last, start + Duration::from_millis(70), true),
            Some(0.07)
        );
        assert_eq!(
            poll_elapsed(&mut last, start + Duration::from_millis(145), false),
            Some(0.075)
        );
        assert_eq!(
            poll_elapsed(&mut last, start + Duration::from_millis(60_145), false),
            Some(60.0)
        );
    }

    #[test]
    fn gameplay_dt_tracks_game_timer_progression_and_wraparound() {
        let mut last = None;
        // First sample seeds the timer and uses clamped wall dt.
        assert!((gameplay_dt_sec(Some(1_000), &mut last, 0.08) - 0.08).abs() < 1e-6);
        assert_eq!(last, Some(1_000));

        // Normal progression follows GET_GAME_TIMER delta.
        assert!((gameplay_dt_sec(Some(1_080), &mut last, 0.08) - 0.08).abs() < 1e-6);
        assert_eq!(last, Some(1_080));

        // Multi-second valid delta (<= 10_000 ms) is capped at 2.0s.
        assert!((gameplay_dt_sec(Some(4_580), &mut last, 3.5) - 2.0).abs() < 1e-6);
        assert_eq!(last, Some(4_580));

        // u32::MAX wraparound computes wrap-safe delta.
        last = Some(u32::MAX - 50);
        assert!((gameplay_dt_sec(Some(29), &mut last, 0.08) - 0.08).abs() < 1e-6);
        assert_eq!(last, Some(29));

        // Implausible jump (> 10_000 ms) falls back to clamped wall dt.
        assert!((gameplay_dt_sec(Some(20_029), &mut last, 5.0) - 0.5).abs() < 1e-6);
        assert_eq!(last, Some(20_029));
    }

    #[test]
    fn gameplay_dt_freezes_on_true_pause_and_resumes_cleanly() {
        let mut last = None;
        assert!((gameplay_dt_sec(Some(50_000), &mut last, 0.08) - 0.08).abs() < 1e-6);

        // True ESC/menu pause: 20s wall gap while GET_GAME_TIMER stays frozen -> 0.0s.
        assert_eq!(gameplay_dt_sec(Some(50_000), &mut last, 20.0), 0.0);
        assert_eq!(last, Some(50_000));

        // Resuming after pause advances by the exact post-resume gameplay delta.
        assert!((gameplay_dt_sec(Some(50_080), &mut last, 0.08) - 0.08).abs() < 1e-6);
        assert_eq!(last, Some(50_080));
    }

    #[test]
    fn gameplay_dt_clamps_wall_dt_when_native_unavailable() {
        let mut last = Some(12_345);
        assert!((gameplay_dt_sec(None, &mut last, 20.0) - 0.5).abs() < 1e-6);
        assert_eq!(last, None);
        assert!((gameplay_dt_sec(None, &mut last, 0.08) - 0.08).abs() < 1e-6);
        assert_eq!(last, None);
    }

    #[test]
    fn gameplay_dt_ignores_repeated_zero_timer_but_preserves_wraparound() {
        let mut last = None;
        assert!((gameplay_dt_sec(Some(0), &mut last, 0.08) - 0.08).abs() < 1e-6);
        assert_eq!(last, None);
        assert!((gameplay_dt_sec(Some(0), &mut last, 2.0) - 0.5).abs() < 1e-6);
        assert_eq!(last, None);

        // Wrapping from u32::MAX to 0 is a valid 1 ms advance, not an uninitialized stub.
        last = Some(u32::MAX);
        assert!((gameplay_dt_sec(Some(0), &mut last, 0.08) - 0.001).abs() < 1e-6);
        assert_eq!(last, Some(0));

        // Repeated 0 after wraparound falls back to clamped wall dt and clears state.
        assert!((gameplay_dt_sec(Some(0), &mut last, 0.08) - 0.08).abs() < 1e-6);
        assert_eq!(last, None);
    }

    #[test]
    fn native_dialogue_probe_reads_buckets_and_swisstable_lines() {
        use crate::host::mock::LocalTestHost;

        let host = LocalTestHost::default();
        let mut mgr = vec![0u8; 0x9F0];
        let mut ids = [0x1122_3344u32, 0x5566_7788];
        let mut group = vec![0u8; SUBTITLE_SWISS_GROUP_BYTES];
        // Initialize all 16 control bytes to 0x80 (empty).
        group[..16].fill(0x80);

        let slot_val = mgr.as_ptr() as usize;
        let anchors = ResolvedAnchors {
            g_subtitle_manager_slot: Some(&slot_val as *const usize as usize),
            ..Default::default()
        };
        let engine = LiveProbeEngine::new(anchors, PathBuf::new());

        // Empty buckets -> inactive.
        assert_eq!(engine.read_native_dialogue_state(&host), (false, 0));

        // Populate bucket 0 with 1 on-screen ID and inline SSO text.
        mgr[0x08..0x0C].copy_from_slice(&4u32.to_le_bytes());
        mgr[0x0C..0x10].copy_from_slice(&1u32.to_le_bytes());
        mgr[0x10..0x18].copy_from_slice(&(ids.as_ptr() as usize).to_le_bytes());
        mgr[0x58..0x5C].copy_from_slice(&1u32.to_le_bytes());
        mgr[0x60..0x68].copy_from_slice(&(group.as_ptr() as usize).to_le_bytes());

        // Slot 0 occupied (ctrl = 0x05), entry at +0x10, id at +0x00, inline SSO at +0x20..+0x30.
        group[0] = 0x05;
        let e0 = 0x10;
        group[e0..e0 + 4].copy_from_slice(&ids[0].to_le_bytes());
        group[e0 + 0x20..e0 + 0x25].copy_from_slice(b"Hello");
        group[e0 + 0x2F] = 0x85; // negative i8 => inline SSO
        assert_eq!(engine.read_native_dialogue_state(&host), (true, 1));

        // Suppressed flag at +0x9E0 == 1 -> inactive.
        mgr[0x9E0] = 1;
        assert_eq!(engine.read_native_dialogue_state(&host), (false, 0));
        mgr[0x9E0] = 0;

        // Second ID with heap SSO containing explicit ~n~ line break -> total 1 + 2 = 3 lines.
        let heap_text = b"Line one~n~Line two";
        mgr[0x0C..0x10].copy_from_slice(&2u32.to_le_bytes());
        group[1] = 0x12;
        let e1 = 0x10 + SUBTITLE_SWISS_ENTRY_STRIDE;
        group[e1..e1 + 4].copy_from_slice(&ids[1].to_le_bytes());
        group[e1 + 0x20..e1 + 0x28].copy_from_slice(&(heap_text.as_ptr() as usize).to_le_bytes());
        group[e1 + 0x28..e1 + 0x2A].copy_from_slice(&(heap_text.len() as u16).to_le_bytes());
        group[e1 + 0x2F] = 0x00; // non-negative i8 => heap SSO
        assert_eq!(engine.read_native_dialogue_state(&host), (true, 3));

        // Unreadable SwissTable falls back to on_screen_count.min(4).
        mgr[0x60..0x68].copy_from_slice(&0usize.to_le_bytes());
        assert_eq!(engine.read_native_dialogue_state(&host), (true, 2));

        // Dirty bucket count (> 64) bails cleanly.
        mgr[0x0C..0x10].copy_from_slice(&99u32.to_le_bytes());
        assert_eq!(engine.read_native_dialogue_state(&host), (false, 0));
        std::hint::black_box(&mut ids);
    }

    #[test]
    fn inline_sso_ignores_trailing_dirty_bytes_beyond_length_field() {
        use crate::host::mock::LocalTestHost;

        let host = LocalTestHost::default();
        let mut heap_buf = [0u8; 64];

        // sso[0x0F] = 0x80 | 5 => inline length is 5; trailing bytes hold dirty ~n~ markers.
        let mut sso = [0u8; 16];
        sso[0..5].copy_from_slice(b"Hello");
        sso[5..15].copy_from_slice(b"X~n~Y~n~ZZ");
        sso[0x0F] = 0x80 | 5;
        assert_eq!(estimate_sso_subtitle_lines(&host, &sso, &mut heap_buf), 1);

        // Inline length 9 containing two ~n~ breaks, followed by dirty ~n~ breaks beyond index 9.
        let mut sso_multi = [0u8; 16];
        sso_multi[0..9].copy_from_slice(b"A~n~B~n~C");
        sso_multi[9..15].copy_from_slice(b"~n~D~n");
        sso_multi[0x0F] = 0x80 | 9;
        assert_eq!(
            estimate_sso_subtitle_lines(&host, &sso_multi, &mut heap_buf),
            3
        );

        // Early NUL inside the declared inline length truncates before any later ~n~.
        let mut sso_nul = [0u8; 16];
        sso_nul[0..9].copy_from_slice(b"Hi\0~n~B~n");
        sso_nul[0x0F] = 0x80 | 9;
        assert_eq!(
            estimate_sso_subtitle_lines(&host, &sso_nul, &mut heap_buf),
            1
        );

        // Oversized inline length bits are clamped safely to 14 bytes.
        let mut sso_clamped = [b'a'; 16];
        sso_clamped[0x0F] = 0xFF;
        assert_eq!(
            estimate_sso_subtitle_lines(&host, &sso_clamped, &mut heap_buf),
            1
        );
    }

    #[test]
    fn hud_revision_hash_detects_radio_source_police_and_native_dialogue_changes() {
        let mut snap = HudSnapshot::default();
        let base = hud_revision_hash(&snap);

        snap.radio_caption.source = "Breaking news".into();
        let h1 = hud_revision_hash(&snap);
        assert_ne!(h1, base);

        snap.police.location_text = Some("Vice Beach".into());
        let h2 = hud_revision_hash(&snap);
        assert_ne!(h2, h1);

        snap.native_dialogue_active = true;
        snap.native_dialogue_lines = 2;
        let h3 = hud_revision_hash(&snap);
        assert_ne!(h3, h2);
    }
}
