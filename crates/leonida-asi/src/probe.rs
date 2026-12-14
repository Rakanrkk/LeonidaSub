//! Script-thread polling for radio, ambient speech and police dispatch.

mod audio;
mod npc;
mod police;

use crate::anchors::ResolvedAnchors;
use leonida_core::config::LeonidaConfig;
use leonida_core::snapshot::{
    ClothingSnapshot, DeploymentItem, HudSnapshot, LyricsLine, LyricsPanelState, MajorEventBanner,
    NativeSubtitleSize, OverheadCaption, PoliceHudState, PoliceSuspectCard, PoliceVisualState,
    RadioCaptionState,
};
use leonida_core::{joaat, partial_joaat};
use leonida_db::{PoliceDispatchFsm, SubtitleDatabase};
use leonida_vicehook::memory::{
    is_readable, read_bytes, read_copy, read_ptr, take_virtual_query_count,
};
use leonida_vicehook::natives;
use leonida_vicehook::types::{Entity, Ped};
use rustc_hash::FxHashMap;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::time::{Duration, Instant};

#[cfg(test)]
mod police_tests;

const VERIFIED_SKEL_HEAD_BONE_IDX: u32 = 218;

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
}

pub struct LiveProbeEngine {
    pub anchors: ResolvedAnchors,
    pub logger: ProbeLogger,
    preview_active: bool,
    last_slow_poll: Option<Instant>,

    // Head bone discovery & DB readiness latch
    head_bone_probed: bool,
    head_bone_idx: Option<i32>,
    db_was_ready: bool,

    // M1 Radio / Lyrics state
    last_station_idx: i32,
    last_station_ptr: usize,
    last_track_meta_ptr: usize,
    last_slot_track_meta: usize,
    last_slot0_ptr: usize,
    last_slot_dur_ms: u32,
    last_slot_stream_ptr: usize,
    resolved_station_name: Option<String>,
    station_name_cache: FxHashMap<u32, String>,
    active_music: Option<(usize, String)>,
    active_radio: Option<(usize, String)>,

    npc: npc::NpcState,

    // M3 Police Scanner state
    police_fsm: PoliceDispatchFsm,
    last_wanted_level: i32,
    last_wanted_poll: Instant,
    police_playback: police::Playback,
    // Per-phase microsecond profiler (logs once every 3s)
    perf_window_start: Instant,
    perf_ticks: u32,
    perf_max_total_us: u64,
    perf_sum_total_us: u64,
    perf_sum_radio_us: u64,
    perf_sum_ped_us: u64,
    perf_sum_police_us: u64,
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
        Self::with_logger(anchors, logger)
    }

    pub fn reset_for_database(&mut self) {
        let logger = ProbeLogger {
            start: self.logger.start,
            file: self.logger.file.take(),
        };
        *self = Self::with_logger(std::mem::take(&mut self.anchors), logger);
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
            head_bone_probed: false,
            head_bone_idx: None,
            db_was_ready: false,
            last_station_idx: -2,
            last_station_ptr: 0,
            last_track_meta_ptr: 0,
            last_slot_track_meta: 0,
            last_slot0_ptr: 0,
            last_slot_dur_ms: 0,
            last_slot_stream_ptr: 0,
            resolved_station_name: None,
            station_name_cache,
            active_music: None,
            active_radio: None,
            npc: npc::NpcState::default(),
            police_fsm: PoliceDispatchFsm::default(),
            last_wanted_level: 0,
            last_wanted_poll: Instant::now() - std::time::Duration::from_secs(1),
            police_playback: police::Playback::default(),
            perf_window_start: Instant::now(),
            perf_ticks: 0,
            perf_max_total_us: 0,
            perf_sum_total_us: 0,
            perf_sum_radio_us: 0,
            perf_sum_ped_us: 0,
            perf_sum_police_us: 0,
            perf_last_ped_hits: 0,
            perf_initial_windows: 5,
        }
    }

    pub fn tick(
        &mut self,
        db: Option<&SubtitleDatabase>,
        cfg: &LeonidaConfig,
        snapshot: &mut HudSnapshot,
        force_dump: bool,
        smoke_preview: bool,
    ) {
        let now = Instant::now();
        let was_preview = std::mem::replace(&mut self.preview_active, smoke_preview);
        if smoke_preview {
            if !was_preview || snapshot.native_subtitle_size != cfg.npc.native_subtitle_size {
                snapshot.revision = snapshot.revision.wrapping_add(1);
                self.npc.clear();
                fill_smoke_preview_snapshot(snapshot, cfg.npc.native_subtitle_size);
            }
            return;
        }
        snapshot.native_subtitle_size = cfg.npc.native_subtitle_size;

        let prev_probe = snapshot.probe_status.clone();
        let prev_lyrics_vis = snapshot.lyrics.visible;
        let prev_lyrics_idx = snapshot.lyrics.active_index;
        let prev_lyrics_title = snapshot.lyrics.track_title.clone();
        let prev_radio_text = snapshot.radio_caption.translated.clone();
        let prev_police_vis = snapshot.police.visible;

        let slow_elapsed = poll_elapsed(&mut self.last_slow_poll, now, force_dump || was_preview);
        let slow_due = slow_elapsed.is_some();

        snapshot.overhead_captions.clear();
        if slow_due {
            snapshot.lyrics = LyricsPanelState::default();
            snapshot.radio_caption = RadioCaptionState::default();
        }

        let player = natives::player_ped_id().unwrap_or(Entity::NONE);
        if !player.is_valid() {
            self.last_slow_poll = None;
            self.last_station_idx = -2;
            self.active_music = None;
            self.active_radio = None;
            self.npc.clear();
            self.reset_police();
            snapshot.lyrics = LyricsPanelState::default();
            snapshot.radio_caption = RadioCaptionState::default();
            snapshot.police = PoliceHudState::default();
            snapshot.probe_status = None;
            if snapshot.probe_status != prev_probe
                || prev_police_vis
                || prev_lyrics_vis
                || !prev_radio_text.is_empty()
            {
                snapshot.revision = snapshot.revision.wrapping_add(1);
            }
            return;
        }

        // Re-trigger station/track resolution immediately when the background DB loader finishes
        if db.is_some() && !self.db_was_ready {
            self.db_was_ready = true;
            self.last_station_idx = -2;
            self.last_station_ptr = 0;
            self.last_slot0_ptr = 0;
            self.last_slot_dur_ms = 0;
        }

        // 1. One-time real GTA VI head bone discovery
        if force_dump
            || (!self.head_bone_probed && cfg.npc.display != leonida_core::ChannelDisplayMode::Off)
        {
            self.probe_head_bone_once(player);
        }

        // 2. M1 Car Radio + Lyrics (12.5 Hz slow discovery & clock sync)
        let t_radio = Instant::now();
        let radio_summary = if slow_due {
            self.poll_radio(db, cfg, snapshot, force_dump)
        } else {
            String::new()
        };
        let radio_us = t_radio.elapsed().as_micros() as u64;

        // 3. M2 Multi-Ped Speech: 12.5 Hz spatial speaker discovery + 40 Hz every-frame 3D bone projection
        let t_ped = Instant::now();
        let speech_summary = self.poll_ped_speech(player, db, cfg, snapshot, slow_due, force_dump);
        let ped_us = t_ped.elapsed().as_micros() as u64;

        // 4. M3 Police Scanner + PoliceDispatchFsm (12.5 Hz)
        let t_pol = Instant::now();
        let police_summary = if let Some(slow_dt_sec) = slow_elapsed {
            self.poll_police_scanner(player, db, cfg, snapshot, slow_dt_sec, force_dump)
        } else {
            String::new()
        };
        let pol_us = t_pol.elapsed().as_micros() as u64;

        let total_us = now.elapsed().as_micros() as u64;
        self.perf_ticks += 1;
        self.perf_sum_total_us += total_us;
        self.perf_sum_radio_us += radio_us;
        self.perf_sum_ped_us += ped_us;
        self.perf_sum_police_us += pol_us;
        if total_us > self.perf_max_total_us {
            self.perf_max_total_us = total_us;
        }
        if self.perf_window_start.elapsed().as_secs() >= 3 && self.perf_ticks > 0 {
            let vq_calls = take_virtual_query_count();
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
                    "[PERF] ticks={n} avg_total={}us max_total={}us (radio={}us ped={}us[hits={}] police={}us) vq={vq_calls}",
                    self.perf_sum_total_us / n,
                    self.perf_max_total_us,
                    self.perf_sum_radio_us / n,
                    self.perf_sum_ped_us / n,
                    self.perf_last_ped_hits,
                    self.perf_sum_police_us / n,
                ));
            }
            self.perf_window_start = Instant::now();
            self.perf_ticks = 0;
            self.perf_max_total_us = 0;
            self.perf_sum_total_us = 0;
            self.perf_sum_radio_us = 0;
            self.perf_sum_ped_us = 0;
            self.perf_sum_police_us = 0;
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

        // Only bump snapshot.revision when main 4K HUD state actually changed;
        // overhead captions animate independently on hardware 144 Hz DComp visuals.
        let changed = snapshot.lyrics.visible != prev_lyrics_vis
            || snapshot.lyrics.active_index != prev_lyrics_idx
            || snapshot.lyrics.track_title != prev_lyrics_title
            || snapshot.radio_caption.translated != prev_radio_text
            || snapshot.police.visible != prev_police_vis
            || snapshot.probe_status != prev_probe
            || force_dump;
        if changed {
            snapshot.revision = snapshot.revision.wrapping_add(1);
        }
    }

    fn probe_head_bone_once(&mut self, player: Ped) {
        let Some(ent) = natives::get_entity_coords(player, true) else {
            return;
        };
        let candidates: &[(&str, u32)] = &[
            ("joaat(SKEL_Head)", joaat("SKEL_Head")),
            ("partial(SKEL_Head)", partial_joaat("SKEL_Head")),
            ("joaat(IK_Head)", joaat("IK_Head")),
        ];
        for &(label, hash) in candidates {
            let idx = natives::get_entity_bone_index_by_name(player, hash);
            if idx >= 0 {
                if let Some(pos) = natives::get_world_position_of_entity_bone(player, idx) {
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
        cache: &FxHashMap<u32, String>,
        st_native_hash: u32,
        db: &SubtitleDatabase,
        tracklist_ptr: usize,
    ) -> Option<String> {
        if let Some(name) = cache.get(&st_native_hash) {
            return Some(name.clone());
        }
        if tracklist_ptr > 0x1_0000_0000 && is_readable(tracklist_ptr, 0x200) {
            let mut buf = [0u8; 0x200];
            if read_bytes(tracklist_ptr, &mut buf) {
                for entry in buf.as_chunks::<0x20>().0 {
                    let bank_hash = u32::from_le_bytes(entry[0x14..0x18].try_into().unwrap());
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
    fn read_slot_play_time_sec(&self, sp: usize) -> Option<f64> {
        let start_time = read_copy::<f64>(sp + 0x80)?;
        if !start_time.is_finite() || start_time < 0.0 {
            return None;
        }
        let clock_mgr_base = read_ptr(self.anchors.g_radio_clock_mgr_slot?)?;
        if clock_mgr_base < 0x1_0000_0000 {
            return None;
        }
        let clock_ref = read_ptr(sp + 0x78)?;
        if clock_ref < 0x1_0000_0000 {
            return None;
        }
        let clock_id = read_copy::<u16>(clock_ref + 0x08)?;
        if clock_id == 0xFFFF || clock_id > 0xCC {
            return None;
        }
        let entry = clock_mgr_base + 0x1660 + (clock_id as usize) * 0x468;
        if read_copy::<u8>(entry + 0x3490)? == 0 {
            return None;
        }
        let now_sec = read_copy::<f64>(entry + 0x3030)?;
        if !now_sec.is_finite() {
            return None;
        }
        let offset_sec = read_copy::<f64>(sp + 0x88).unwrap_or(0.0);
        let off = if offset_sec.is_finite() {
            offset_sec
        } else {
            0.0
        };
        Some(((now_sec - start_time) + off).max(0.0))
    }

    fn poll_radio(
        &mut self,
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
        let mut slot_play_pos: f64 = 0.0;
        let mut slot_duration: f64 = 0.0;
        let mut active_slot_ptr: usize = 0;
        let mut active_slot_state: u32 = 0;
        let mut active_slot_track_meta: usize = 0;
        let mut active_slot_stream: usize = 0;
        let mut track_meta_ptr: usize = 0;
        let mut slot_ptrs = [0usize; 4];

        if let Some(mgr_slot) = self.anchors.g_radio_manager_slot {
            if let Some(mgr) = read_ptr(mgr_slot) {
                if mgr > 0x1_0000_0000 {
                    // Resolve player's audRadioAudioEntity* lock-free via 0x4FD4560 (fallback: mgr+0x0F90)
                    let ent = if let Some(fn_ent_addr) = self.anchors.fn_get_player_radio_entity {
                        unsafe {
                            let f: unsafe extern "C" fn(
                                *mut core::ffi::c_void,
                            )
                                -> *mut core::ffi::c_void = core::mem::transmute(fn_ent_addr);
                            f(mgr as *mut core::ffi::c_void) as usize
                        }
                    } else {
                        read_ptr(mgr + 0x0F90).unwrap_or(0)
                    };

                    if ent > 0x1_0000_0000 && is_readable(ent, 0x3E0) {
                        // Lock-free engine-on / radio-on gate verified from 0x4FD4560 + 0x4C064C0:
                        // +0x3D7 == 0 when radio is off or vehicle engine hasn't powered the radio;
                        // +0x38C == 0 (OFF) or 3 (retuning).
                        let powered_on = read_copy::<u8>(ent + 0x3D7).unwrap_or(0) != 0;
                        let radio_state = read_copy::<u32>(ent + 0x38C).unwrap_or(0);
                        let retuning = radio_state == 3;
                        if powered_on && radio_state != 0 && !retuning {
                            let st = read_ptr(ent + 0x01C0).unwrap_or(0);
                            if st > 0x1_0000_0000 {
                                station_ptr = st;
                                radio_audible = true;
                            }
                        }
                    }

                    if station_ptr != 0 && is_readable(station_ptr, 0x3B0) {
                        // Resolve station index from mgr+0x40 array (lock-free linear scan, <= 256 ptrs)
                        let station_count =
                            read_copy::<u32>(mgr + 0x840).unwrap_or(0).min(256) as usize;
                        if station_count > 0 && is_readable(mgr + 0x40, station_count * 8) {
                            let arr = unsafe {
                                core::slice::from_raw_parts(
                                    (mgr + 0x40) as *const usize,
                                    station_count,
                                )
                            };
                            if let Some(pos) = arr.iter().position(|&p| p == station_ptr) {
                                st_idx = pos as i32;
                            }
                        }

                        if let Some(meta) = read_ptr(station_ptr + 0x360) {
                            if meta > 0x1_0000_0000 {
                                st_native_hash = read_copy::<u32>(meta + 0x08).unwrap_or(0);
                            }
                        }
                        track_meta_ptr = read_ptr(station_ptr + 0x370).unwrap_or(0);
                        let play_a = read_copy::<f64>(station_ptr + 0x390).unwrap_or(0.0);
                        let play_b = read_copy::<f64>(station_ptr + 0x398).unwrap_or(0.0);
                        let mut best_score: i32 = -1;
                        let mut slot_diag: [(usize, u32, f64, f64, f64, usize); 4] =
                            [(0, 0, -1.0, 0.0, 0.0, 0); 4];
                        for (i, slot) in slot_ptrs.iter_mut().enumerate() {
                            let sp = read_ptr(station_ptr + 0x020 + i * 8).unwrap_or(0);
                            *slot = sp;
                            if sp > 0x1_0000_0000 && is_readable(sp, 0x360) {
                                let st_state = read_copy::<u32>(sp + 0x94).unwrap_or(0);
                                let t80 = read_copy::<f64>(sp + 0x80).unwrap_or(0.0);
                                let dur_stream = read_copy::<f64>(sp + 0x350).unwrap_or(0.0);
                                let dur_legacy = read_copy::<f64>(sp + 0x88).unwrap_or(0.0);
                                let stream318 = read_ptr(sp + 0x318).unwrap_or(0);
                                let dur = if dur_stream > 1.0 && dur_stream < 7200.0 {
                                    dur_stream
                                } else {
                                    dur_legacy
                                };
                                let play_t = self.read_slot_play_time_sec(sp);
                                slot_diag[i] =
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
                                if stream318 > 0x1_0000_0000 && in_bounds {
                                    score += 100;
                                }
                                if dur > 1.0 && dur < 7200.0 {
                                    score += 10;
                                }
                                if score > best_score {
                                    best_score = score;
                                    active_slot_ptr = sp;
                                    active_slot_state = st_state;
                                    slot_play_pos = play_t.unwrap_or(0.0);
                                    slot_duration = dur;
                                    active_slot_track_meta = read_ptr(sp + 0x2F0).unwrap_or(0);
                                    active_slot_stream = stream318;
                                }
                            }
                        }
                        if (cfg.general.probe_mode || force_dump)
                            && (st_idx != self.last_station_idx
                                || station_ptr != self.last_station_ptr
                                || active_slot_ptr != self.last_slot0_ptr
                                || force_dump)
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

        let cur_dur_ms = if slot_duration > 1.0 && slot_duration < 7200.0 {
            (slot_duration * 1000.0).round() as u32
        } else {
            0
        };
        let stream_became_ready = self.active_music.is_none()
            && self.active_radio.is_none()
            && active_slot_stream > 0x1_0000_0000
            && active_slot_stream != self.last_slot_stream_ptr;
        let changed = st_idx != self.last_station_idx
            || station_ptr != self.last_station_ptr
            || track_meta_ptr != self.last_track_meta_ptr
            || active_slot_track_meta != self.last_slot_track_meta
            || active_slot_ptr != self.last_slot0_ptr
            || cur_dur_ms != self.last_slot_dur_ms
            || stream_became_ready;

        if changed || (force_dump && station_ptr != 0) {
            self.last_station_idx = st_idx;
            self.last_station_ptr = station_ptr;
            self.last_track_meta_ptr = track_meta_ptr;
            self.last_slot_track_meta = active_slot_track_meta;
            self.last_slot0_ptr = active_slot_ptr;
            self.last_slot_dur_ms = cur_dur_ms;
            self.last_slot_stream_ptr = active_slot_stream;
            self.active_music = None;
            self.active_radio = None;
            self.resolved_station_name = db.and_then(|d| {
                Self::resolve_official_station_name(
                    &self.station_name_cache,
                    st_native_hash,
                    d,
                    track_meta_ptr,
                )
            });

            if station_ptr != 0 {
                let dump_hex = cfg.general.probe_mode || force_dump;
                let st_disp = self
                    .resolved_station_name
                    .clone()
                    .unwrap_or_else(|| fallback_label.clone());
                let p2f8 = if active_slot_ptr != 0 {
                    read_ptr(active_slot_ptr + 0x2F8).unwrap_or(0)
                } else {
                    0
                };
                let entry_hash = if p2f8 > 0x1_0000_0000 {
                    read_copy::<u32>(p2f8 + 0x08).unwrap_or(0)
                } else {
                    0
                };
                // Active stream ID from audStreamingWavePlayer (stream318 -> +0x48 -> +0xC0 -> +0x04)
                let stream_id_raw = if active_slot_stream > 0x1_0000_0000 {
                    read_ptr(active_slot_stream + 0x48)
                        .filter(|&p| p > 0x1_0000_0000)
                        .and_then(|p48| read_ptr(p48 + 0xC0))
                        .filter(|&p| p > 0x1_0000_0000)
                        .and_then(|pc0| read_copy::<u32>(pc0 + 0x04))
                        .unwrap_or(0)
                } else {
                    0
                };

                if let Some(db) = db {
                    // 1. Primary deterministic O(1) lookup: *(u32*)(*(usize*)(active_slot + 0x2F8) + 0x08)
                    if entry_hash != 0 && entry_hash != 0xFFFF_FFFF {
                        if let Some((kind, idx, tr)) = db.music.lookup_any_u32(entry_hash) {
                            let dur_ok = slot_duration <= 1.0
                                || (slot_duration as f32 - tr.duration_sec).abs() <= 6.0;
                            if dur_ok {
                                let src = format!("p2F8+0x08:{kind}=0x{entry_hash:08X}");
                                self.logger.line(&format!(
                                    "[M1_MUSIC_HIT] st=\"{st_disp}\" pos={slot_play_pos:.2}s/{slot_duration:.3}s {src} -> \"{}\" ({})",
                                    tr.title, tr.artists
                                ));
                                self.active_music = Some((idx, src));
                            }
                        }
                        if self.active_music.is_none() {
                            if let Some((kind, idx, tr)) = db.radio.lookup_any_u32(entry_hash) {
                                let src = format!("p2F8+0x08:{kind}=0x{entry_hash:08X}");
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
                            }
                        }
                    }
                    // 2. Streaming Wave/Stream ID O(1) lookup: stream318 -> +0x48 -> +0xC0 -> +0x04 (32-bit & 29-bit)
                    if self.active_music.is_none()
                        && self.active_radio.is_none()
                        && stream_id_raw != 0
                        && stream_id_raw != 0xFFFF_FFFF
                    {
                        for cand in [stream_id_raw, stream_id_raw & 0x1FFF_FFFF] {
                            if cand == 0 {
                                continue;
                            }
                            if let Some((kind, idx, tr)) = db.music.lookup_any_u32(cand) {
                                let dur_ok = slot_duration <= 1.0
                                    || (slot_duration as f32 - tr.duration_sec).abs() <= 6.0;
                                if dur_ok {
                                    let src = format!("stream.pC0+0x04:{kind}=0x{cand:08X}");
                                    self.logger.line(&format!(
                                        "[M1_MUSIC_HIT] st=\"{st_disp}\" pos={slot_play_pos:.2}s/{slot_duration:.3}s {src} -> \"{}\" ({})",
                                        tr.title, tr.artists
                                    ));
                                    self.active_music = Some((idx, src));
                                    break;
                                }
                            }
                            if let Some((kind, idx, tr)) = db.radio.lookup_any_u32(cand) {
                                let src = format!("stream.pC0+0x04:{kind}=0x{cand:08X}");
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
                    }
                    // 3. Unique duration fallback (794/798 music tracks exact-ms; unique >=25s radio shows/news/ads)
                    if self.active_music.is_none()
                        && self.active_radio.is_none()
                        && slot_duration > 10.0
                        && slot_duration < 3600.0
                    {
                        let dur_ms = (slot_duration * 1000.0).round() as u32;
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
                    // Optional detailed diagnostics only when user enables probe_mode or presses Pause
                    if dump_hex {
                        self.logger.line(&format!(
                            "[RADIO] idx={st_idx} name=\"{st_disp}\" hash=0x{st_native_hash:08X} st=0x{station_ptr:X} activeSlot=0x{active_slot_ptr:X} pos={slot_play_pos:.2}s/{slot_duration:.3}s p2F8=0x{p2f8:X}(h=0x{entry_hash:08X}) stream318=0x{active_slot_stream:X}(sid=0x{stream_id_raw:08X})"
                        ));
                        if p2f8 > 0x1_0000_0000 {
                            self.inspect_radio_subobject(db, "slot.p2F8", p2f8, 0x40, true);
                        }
                    } else if self.active_music.is_none() && self.active_radio.is_none() {
                        self.logger.line(&format!(
                            "[RADIO] idx={st_idx} name=\"{st_disp}\" hash=0x{st_native_hash:08X} pos={slot_play_pos:.2}s/{slot_duration:.3}s p2F8_h=0x{entry_hash:08X} sid=0x{stream_id_raw:08X} (unmatched)"
                        ));
                    }
                }
            }
        }

        let st_log_label = self.resolved_station_name.clone().unwrap_or(fallback_label);
        let ui_station_name = self.resolved_station_name.as_deref().unwrap_or("");

        let pos_sec = if (0.0..7200.0).contains(&slot_play_pos) {
            if slot_duration > 1.0 {
                (slot_play_pos as f32).clamp(0.0, slot_duration as f32)
            } else {
                slot_play_pos as f32
            }
        } else {
            0.0
        };

        let slot_playing = active_slot_state == 2
            && (slot_duration <= 1.0
                || (slot_play_pos >= 0.0 && slot_play_pos <= slot_duration + 1.0));

        if !natives::is_gameplay_cam_rendering() {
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

    fn inspect_radio_subobject(
        &mut self,
        db: &SubtitleDatabase,
        label: &str,
        ptr: usize,
        size: usize,
        dump_hex: bool,
    ) {
        if ptr < 0x1_0000_0000 || !is_readable(ptr, size) {
            return;
        }
        let mut buf = vec![0u8; size];
        if !read_bytes(ptr, &mut buf) {
            return;
        }
        if dump_hex {
            self.logger.hex_dump(label, ptr, &buf);
        }
        for off in (0..buf.len().saturating_sub(3)).step_by(4) {
            let val = u32::from_le_bytes(buf[off..off + 4].try_into().unwrap());
            if val == 0 || val == 0xFFFF_FFFF {
                continue;
            }
            if let Some((kind, idx, tr)) = db.music.lookup_any_u32(val) {
                let src = format!("{label}+0x{off:02X}:{kind}=0x{val:08X}");
                self.logger.line(&format!(
                    "[M1_MUSIC_HIT!!] {src} -> \"{}\" ({})",
                    tr.title, tr.artists
                ));
                if self.active_music.is_none() {
                    self.active_music = Some((idx, src));
                }
            } else if let Some((kind, idx, tr)) = db.radio.lookup_any_u32(val) {
                let src = format!("{label}+0x{off:02X}:{kind}=0x{val:08X}");
                self.logger
                    .line(&format!("[M1_RADIO_HIT!!] {src} -> \"{}\"", tr.title));
                if self.active_radio.is_none() {
                    self.active_radio = Some((idx, src));
                }
            }
        }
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

fn fill_smoke_preview_snapshot(snapshot: &mut HudSnapshot, native_size: NativeSubtitleSize) {
    snapshot.native_subtitle_size = native_size;
    snapshot.radio_caption = RadioCaptionState {
        visible: true,
        station_name: "Coast FM".into(),
        program_name: "Night Drive".into(),
        speaker: Some("DJ".into()),
        source: "Clear skies tonight. Take the long way home.".into(),
        translated: "今晚天晴，绕点远路回家吧。".into(),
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
                translated: "车灯在海湾上连成一线".to_string(),
                is_active: false,
                progress: 1.0,
            },
            LyricsLine {
                index: 1,
                start_sec: 40.0,
                end_sec: 46.0,
                source: "The last bridge turns to gold".to_string(),
                translated: "最后一座桥染上了金色".to_string(),
                is_active: true,
                progress: 0.45,
            },
            LyricsLine {
                index: 2,
                start_sec: 46.0,
                end_sec: 52.0,
                source: "And the city slips away".to_string(),
                translated: "城市渐渐退向身后".to_string(),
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
        translated: "嘿，在罪恶海滩开车长点眼睛！".to_string(),
    }];
    snapshot.police = PoliceHudState {
        visible: true,
        wanted_level: 2,
        visual_state: PoliceVisualState::VisualConfirmed,
        visual_headline: "目视追捕".to_string(),
        visual_age_sec: 2.0,
        mobility_text: Some("向北步行".to_string()),
        location_text: Some("罪恶海滩 · 海洋大道".to_string()),
        location_age_sec: 2.0,
        tracker_text: None,
        threat_tags: vec!["持械".to_string()],
        suspects_count_label: Some("1 名嫌疑人".to_string()),
        suspects: vec![PoliceSuspectCard {
            label: "嫌疑人".to_string(),
            appearance: "男性 · 中等身材".to_string(),
            clothing: ClothingSnapshot {
                top: Some("深色短袖".to_string()),
                top_color_hex: Some(0x2B3A4A),
                bottom: Some("蓝色牛仔裤".to_string()),
                bottom_color_hex: Some(0x3B6EA5),
                ..Default::default()
            },
        }],
        deployments: vec![DeploymentItem {
            unit_label: "巡逻车".to_string(),
            stage_label: "正在接近".to_string(),
            direction: Some("北侧".to_string()),
            remaining_sec: 18.0,
            is_urgent: false,
        }],
        major_event: MajorEventBanner {
            visible: true,
            title: "请求增援".to_string(),
            detail: "海洋大道北段".to_string(),
            alpha: 1.0,
        },
        caption_source: "Suspect spotted heading north on Ocean Drive.".to_string(),
        caption_translated: "发现嫌疑人，正沿海洋大道北行。".to_string(),
        caption_visible: true,
        card_alpha: 1.0,
        caption_alpha: 1.0,
    };
    snapshot.probe_status = Some("LeonidaSub  ·  布局预览".to_string());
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
}
