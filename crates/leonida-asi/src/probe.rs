//! Zero-stutter M1/M2/M3 live runtime & targeted sub-object verifier.
//!
//! Design invariant: normal 30 Hz game-thread ticks perform only O(1) targeted memory reads
//! (<0.05 ms/tick) and NEVER scan arbitrary pointer tables in the hot loop. Detailed hex dumps
//! run strictly on state transitions (track switch, speech event, police report change, or Alt+F6).

use crate::anchors::ResolvedAnchors;
use leonida_core::config::LeonidaConfig;
use leonida_core::snapshot::{
    ClothingSnapshot, DeploymentItem, HudSnapshot, LyricsLine, LyricsPanelState, MajorEventBanner,
    NativeSubtitleSize, OverheadCaption, PoliceHudState, PoliceSuspectCard, PoliceVisualState,
    RadioCaptionState,
};
use leonida_core::{finalize_joaat, joaat, partial_joaat};
use leonida_db::{PoliceDispatchFsm, SubtitleDatabase};
use leonida_vicehook::memory::{
    is_readable, read_bytes, read_copy, read_ptr, take_virtual_query_count,
};
use leonida_vicehook::natives;
use leonida_vicehook::types::{Entity, Ped};
use rustc_hash::{FxHashMap, FxHashSet};
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::time::Instant;

const DEFAULT_HEAD_Z_FALLBACK: f32 = 0.72;
const VERIFIED_SKEL_HEAD_BONE_IDX: u32 = 218;

#[repr(C, align(16))]
#[derive(Clone, Copy, Default)]
struct AlignedVec4([f32; 4]);

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct PedSphereHit {
    node: usize,
    dist_sq: f32,
    _pad: u32,
}

type FindPedsInSphereFn = unsafe extern "C" fn(
    grid: *mut core::ffi::c_void,
    center: *const AlignedVec4,
    radius: f32,
    out_buf: *mut PedSphereHit,
    max_count: i32,
    flag: u8,
) -> i32;

type GetBoneWorldPosFn = unsafe extern "C" fn(
    skel: *mut core::ffi::c_void,
    out_pos: *mut AlignedVec4,
    bone_idx: u32,
);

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
            for w in chunk.chunks_exact(4) {
                let v = u32::from_le_bytes([w[0], w[1], w[2], w[3]]);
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

#[derive(Clone, Copy)]
struct TrackedSpeaker {
    cped: usize,
    track_idx: usize,
    started: Instant,
}

pub struct LiveProbeEngine {
    pub anchors: ResolvedAnchors,
    pub logger: ProbeLogger,
    last_tick: Instant,
    last_slow_poll: Instant,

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

    // M2 Multi-Ped Speech state
    last_speech_q_count: u32,
    last_nearby_speech: (u64, u32),
    last_player_speech: u32,
    last_player_pos: Option<[f32; 3]>,
    speaker_start_times: FxHashMap<(usize, u32, usize), Instant>,
    speaker_resolved: FxHashMap<(usize, u32, usize), usize>,
    npc_exact_log_budget: u8,
    tracked_speakers: Vec<TrackedSpeaker>,

    // M3 Police Scanner state
    police_fsm: PoliceDispatchFsm,
    last_wanted_level: i32,
    last_wanted_poll: Instant,
    last_police_count: u16,
    seen_police_reports: FxHashSet<(usize, u32)>,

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
        let mut station_name_cache = FxHashMap::default();
        station_name_cache.insert(0x5869_FB39, "V-Rock".to_string());
        station_name_cache.insert(0xE3D4_F136, "Circoloco Records Radio".to_string());
        station_name_cache.insert(0x2D31_AB60, "Radio On-U".to_string());

        Self {
            anchors,
            logger,
            last_tick: Instant::now(),
            last_slow_poll: Instant::now() - std::time::Duration::from_secs(1),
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
            last_speech_q_count: 0,
            last_nearby_speech: (0, 0),
            last_player_speech: 0,
            last_player_pos: None,
            speaker_start_times: FxHashMap::default(),
            speaker_resolved: FxHashMap::default(),
            npc_exact_log_budget: 5,
            tracked_speakers: Vec::new(),
            police_fsm: PoliceDispatchFsm::default(),
            last_wanted_level: 0,
            last_wanted_poll: Instant::now() - std::time::Duration::from_secs(1),
            last_police_count: 0,
            seen_police_reports: FxHashSet::default(),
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
        let dt_sec = (now - self.last_tick).as_secs_f32().clamp(0.001, 0.25);
        self.last_tick = now;

        snapshot.native_subtitle_size = cfg.npc.native_subtitle_size;

        if smoke_preview {
            snapshot.revision = snapshot.revision.wrapping_add(1);
            fill_smoke_preview_snapshot(snapshot, cfg.npc.native_subtitle_size);
            return;
        }

        let prev_probe = snapshot.probe_status.clone();
        let prev_lyrics_vis = snapshot.lyrics.visible;
        let prev_lyrics_idx = snapshot.lyrics.active_index;
        let prev_lyrics_title = snapshot.lyrics.track_title.clone();
        let prev_radio_text = snapshot.radio_caption.translated.clone();
        let prev_police_vis = snapshot.police.visible;

        let slow_due = force_dump || self.last_slow_poll.elapsed().as_millis() >= 75;
        let slow_dt_sec = if slow_due {
            let d = self.last_slow_poll.elapsed().as_secs_f32().clamp(0.001, 0.5);
            self.last_slow_poll = now;
            d
        } else {
            dt_sec
        };

        snapshot.overhead_captions.clear();
        if slow_due {
            snapshot.lyrics = LyricsPanelState::default();
            snapshot.radio_caption = RadioCaptionState::default();
        }

        let player = natives::player_ped_id().unwrap_or(Entity::NONE);
        if !player.is_valid() {
            self.tracked_speakers.clear();
            snapshot.lyrics = LyricsPanelState::default();
            snapshot.radio_caption = RadioCaptionState::default();
            snapshot.police = PoliceHudState::default();
            snapshot.probe_status = None;
            if snapshot.probe_status != prev_probe {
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
        if !self.head_bone_probed || force_dump {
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
        let police_summary = if slow_due {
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
            if cfg.general.probe_mode || force_window || self.perf_max_total_us >= 500 || vq_calls > 100 {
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
                for entry in buf.chunks_exact(0x20) {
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
        let off = if offset_sec.is_finite() { offset_sec } else { 0.0 };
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
                            let f: unsafe extern "C" fn(*mut core::ffi::c_void) -> *mut core::ffi::c_void =
                                core::mem::transmute(fn_ent_addr);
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
                        let station_count = read_copy::<u32>(mgr + 0x840).unwrap_or(0).min(256) as usize;
                        if station_count > 0 && is_readable(mgr + 0x40, station_count * 8) {
                            let arr = unsafe {
                                core::slice::from_raw_parts((mgr + 0x40) as *const usize, station_count)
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
                                slot_diag[i] = (
                                    sp,
                                    st_state,
                                    play_t.unwrap_or(-1.0),
                                    dur,
                                    t80,
                                    stream318,
                                );

                                // Exact active-slot identification: station+0x398 (play_b) equals the
                                // active ring slot's +0x80 start timestamp while slot+0x94 == 2 (Playing).
                                let matches_play_b =
                                    play_b > 0.0 && t80 > 0.0 && (t80 - play_b).abs() < 0.05;
                                let in_bounds = play_t.is_some_and(|pt| {
                                    dur > 1.0 && pt >= 0.0 && pt <= dur + 1.0
                                });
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
                            let mut s = format!(
                                "[RADIO_SLOTS] play_a={play_a:.2} play_b={play_b:.2}"
                            );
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

        let st_log_label = self
            .resolved_station_name
            .clone()
            .unwrap_or(fallback_label);
        let ui_station_name = self.resolved_station_name.as_deref().unwrap_or("");

        let pos_sec = if slot_play_pos >= 0.0 && slot_play_pos < 7200.0 {
            if slot_duration > 1.0 {
                (slot_play_pos as f32).clamp(0.0, slot_duration as f32)
            } else {
                slot_play_pos as f32
            }
        } else {
            0.0
        };

        let slot_playing = active_slot_state == 2
            && (slot_duration <= 1.0 || (slot_play_pos >= 0.0 && slot_play_pos <= slot_duration + 1.0));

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

    /// Directly query a `CPed*`'s bone world position via verified vtable[+0xA8] + `GetBoneWorldPos (0x4FB4F10)`.
    unsafe fn get_cped_bone_world_pos(&self, cped: usize, bone_idx: u32) -> Option<[f32; 3]> {
        let fn_bone_addr = self.anchors.fn_get_bone_world_pos?;
        if cped < 0x1_0000_0000 || !is_readable(cped, 0x10) {
            return None;
        }
        let vtable = read_ptr(cped)?;
        if vtable < self.anchors.game_base
            || vtable >= self.anchors.game_base.saturating_add(self.anchors.image_size)
            || !is_readable(vtable + 0xA8, 8)
        {
            return None;
        }
        let get_skel_addr = read_ptr(vtable + 0xA8)?;
        if get_skel_addr < 0x1_0000_0000 {
            return None;
        }
        let get_skel: unsafe extern "C" fn(*mut core::ffi::c_void) -> *mut core::ffi::c_void =
            core::mem::transmute(get_skel_addr);
        let skel = get_skel(cped as *mut core::ffi::c_void) as usize;
        if skel < 0x1_0000_0000 || !is_readable(skel + 0x1D4, 4) {
            return None;
        }
        let bone_count = read_copy::<u32>(skel + 0x1D4).unwrap_or(0);
        if bone_idx >= bone_count {
            return None;
        }
        let get_bone_pos: GetBoneWorldPosFn = core::mem::transmute(fn_bone_addr);
        let mut out = AlignedVec4::default();
        get_bone_pos(skel as *mut core::ffi::c_void, &mut out, bone_idx);
        let [x, y, z, _] = out.0;
        if x.is_finite() && y.is_finite() && z.is_finite() && (x != 0.0 || y != 0.0 || z != 0.0) {
            Some([x, y, z])
        } else {
            None
        }
    }

    fn poll_ped_speech(
        &mut self,
        player: Ped,
        db: Option<&SubtitleDatabase>,
        cfg: &LeonidaConfig,
        snapshot: &mut HudSnapshot,
        slow_due: bool,
        force_dump: bool,
    ) -> String {
        // 1. Optional diagnostic watch of g_SpeechEventQueue (probe_mode / force_dump only)
        if (cfg.general.probe_mode || force_dump) && slow_due {
            if let Some(q_base) = self.anchors.g_speech_event_queue {
                let cap = read_copy::<u32>(q_base).unwrap_or(0);
                let count = read_copy::<u32>(q_base + 0x04).unwrap_or(0);
                if (count != self.last_speech_q_count && count > 0) || (force_dump && count > 0) {
                    self.last_speech_q_count = count;
                    let idx = (count.saturating_sub(1) as usize)
                        .min(cap.saturating_sub(1) as usize)
                        .min(31);
                    let entry_va = q_base + 0x10 + idx * 0x1E0;
                    let mut ebuf = [0u8; 0x1E0];
                    if read_bytes(entry_va, &mut ebuf) {
                        let ped_pool_handle = u32::from_le_bytes(ebuf[0..4].try_into().unwrap());
                        self.logger.line(&format!(
                            "[SPEECH_Q] cap={cap} count={count} idx={idx} pedPoolHandle=0x{ped_pool_handle:08X}"
                        ));
                        self.logger
                            .hex_dump(&format!("g_SpeechEventQueue[{idx}]"), entry_va, &ebuf);
                        if let Some(db) = db {
                            self.scan_u32s_against_npc(db, "speechQ", &ebuf);
                        }
                    }
                }
            }
        }

        // Fast-path exit on non-slow frames when no active ped speakers are tracked (0 us)
        if !slow_due && self.tracked_speakers.is_empty() {
            return "Speech:idle".to_string();
        }

        let gameplay_cam = natives::is_gameplay_cam_rendering();
        if !gameplay_cam {
            if slow_due {
                self.tracked_speakers.clear();
            }
            return "Speech:nocam".to_string();
        }

        let bone_idx = self
            .head_bone_idx
            .map(|i| i as u32)
            .unwrap_or(VERIFIED_SKEL_HEAD_BONE_IDX);

        // 2. Slow-tier (12.5 Hz): Zero-GC Multi-Pedestrian Spatial Discovery via g_PedSpatialGrid
        let mut used_spatial = true;
        if slow_due {
            let player_pos = natives::get_entity_coords(player, true);
            let player_cped: usize = self
                .anchors
                .fn_resolve_ped_handle
                .map(|fn_resolve| unsafe {
                    let resolve: extern "C" fn(*const Entity) -> *mut core::ffi::c_void =
                        core::mem::transmute(fn_resolve);
                    resolve(&player) as usize
                })
                .unwrap_or(0);

            used_spatial = if let (
                Some(grid_slot),
                Some(fn_find_addr),
                Some(fn_speech_addr),
                Some(ppos),
                Some(db),
            ) = (
                self.anchors.g_ped_spatial_grid_slot,
                self.anchors.fn_find_peds_in_sphere,
                self.anchors.fn_get_speech_audio_entity,
                player_pos,
                db,
            ) {
                if let Some(grid_ptr) = read_ptr(grid_slot) {
                    if grid_ptr > 0x1_0000_0000 {
                        let mut hits = [PedSphereHit::default(); 64];
                        let center = AlignedVec4([ppos.x, ppos.y, ppos.z, 0.0]);
                        let count = unsafe {
                            let find_fn: FindPedsInSphereFn = core::mem::transmute(fn_find_addr);
                            find_fn(
                                grid_ptr as *mut core::ffi::c_void,
                                &center,
                                cfg.npc.max_distance_m,
                                hits.as_mut_ptr(),
                                hits.len() as i32,
                                0,
                            )
                        };
                        let get_speech: unsafe extern "C" fn(u32) -> *mut core::ffi::c_void =
                            unsafe { core::mem::transmute(fn_speech_addr) };

                        let mut seen_keys: Vec<(usize, u32, usize)> = Vec::new();
                        let mut next_tracked: Vec<TrackedSpeaker> = Vec::new();
                        let n = (count.max(0) as usize).min(hits.len());
                        self.perf_last_ped_hits = n;
                        for hit in &hits[..n] {
                            if hit.node < 0x1_0000_0020 {
                                continue;
                            }
                            let Some(raw) = read_ptr(hit.node - 0x20) else {
                                continue;
                            };
                            let cped = raw & !0xFusize;
                            if cped < 0x1_0000_0000 || cped == player_cped {
                                continue;
                            }
                            let Some(audio_id) = read_copy::<u32>(cped + 0x9C) else {
                                continue;
                            };
                            let speech_ptr = unsafe { get_speech(audio_id) } as usize;
                            if speech_ptr < 0x1_0000_0000 {
                                continue;
                            }
                            let Some(bits) = read_copy::<u32>(speech_ptr + 0x58) else {
                                continue;
                            };
                            // Ambient speech bit (0x2); explicitly exclude scripted story dialogue (0x4)
                            if (bits & 0x2) == 0 || (bits & 0x4) != 0 {
                                continue;
                            }
                            let pre_final = read_copy::<u32>(speech_ptr + 0x94).unwrap_or(0);
                            if pre_final == 0 {
                                continue;
                            }
                            let active_count = read_copy::<u16>(speech_ptr + 0x18).unwrap_or(0);
                            let (first_active_ptr, sound_player_ptr) =
                                Self::first_active_speech_and_sound(speech_ptr);
                            if active_count > 0 && first_active_ptr == 0 {
                                continue;
                            }
                            let key_tag = if sound_player_ptr != 0 {
                                sound_player_ptr
                            } else {
                                first_active_ptr
                            };
                            let key = (cped, pre_final, key_tag);
                            seen_keys.push(key);
                            let resolved_idx = if let Some(&cached) = self.speaker_resolved.get(&key) {
                                Some(cached)
                            } else {
                                let res = self.resolve_ped_speech_exact(db, speech_ptr, pre_final);
                                if let Some(idx) = res {
                                    self.speaker_resolved.insert(key, idx);
                                }
                                res
                            };
                            if let Some(track_idx) = resolved_idx {
                                let started = *self
                                    .speaker_start_times
                                    .entry(key)
                                    .or_insert_with(Instant::now);
                                next_tracked.push(TrackedSpeaker {
                                    cped,
                                    track_idx,
                                    started,
                                });
                            }
                        }
                        self.speaker_start_times
                            .retain(|k, _| seen_keys.contains(k));
                        self.speaker_resolved
                            .retain(|k, _| seen_keys.contains(k));
                        self.tracked_speakers = next_tracked;
                        true
                    } else {
                        false
                    }
                } else {
                    false
                }
            } else {
                false
            };

            if !used_spatial {
                self.tracked_speakers.clear();
            }
            if !used_spatial || force_dump {
                let cam_pos = natives::get_final_rendered_cam_coord().or(player_pos);
                self.poll_closest_ped_fallback(
                    player,
                    player_pos,
                    cam_pos,
                    gameplay_cam,
                    db,
                    cfg,
                    snapshot,
                    force_dump,
                );
            }
        }

        // 3. Fast-tier (EVERY native game frame ~40 Hz): project tracked active speakers' real
        //    SKEL_Head bone to screen coords so DirectComposition's 144 Hz GPU animator glides
        //    without frame-skipping.
        if let Some(ppos) = natives::get_entity_coords(player, true) {
            if let Some([lx, ly, lz]) = self.last_player_pos {
                let dx = ppos.x - lx;
                let dy = ppos.y - ly;
                let dz = ppos.z - lz;
                if dx * dx + dy * dy + dz * dz > 2500.0 {
                    // Scene switch / teleport (> 50 m in a single frame): drop stale CPed* immediately
                    self.tracked_speakers.clear();
                }
            }
            self.last_player_pos = Some([ppos.x, ppos.y, ppos.z]);
        }

        let mut active_speakers: usize = 0;
        if let Some(db) = db {
            if !self.tracked_speakers.is_empty() {
                let cam_pos = natives::get_final_rendered_cam_coord()
                    .or_else(|| natives::get_entity_coords(player, true));
                for sp in &self.tracked_speakers {
                    let Some(track) = db.npc.tracks.get(sp.track_idx) else {
                        continue;
                    };
                    if sp.cped < 0x1_0000_0000 || !is_readable(sp.cped, 0x10) {
                        continue;
                    }
                    let Some(vt) = read_ptr(sp.cped) else {
                        continue;
                    };
                    if vt < 0x1_0000_0000 || !is_readable(vt, 0xB0) {
                        continue;
                    }
                    let elapsed_sec = sp.started.elapsed().as_secs_f32();
                    if elapsed_sec > track.duration_sec.max(1.0) + 0.5 {
                        continue;
                    }
                    let Some(cue) = db.npc.cue_at(track, elapsed_sec).or_else(|| {
                        if elapsed_sec < 0.35 {
                            db.npc.track_cues(track).first()
                        } else {
                            None
                        }
                    }) else {
                        continue;
                    };
                    if let Some([bx, by, bz]) =
                        unsafe { self.get_cped_bone_world_pos(sp.cped, bone_idx) }
                    {
                        let hz = bz + cfg.npc.head_z_offset_m;
                        let dist = cam_pos.map_or(8.0, |c| {
                            let dx = bx - c.x;
                            let dy = by - c.y;
                            let dz = hz - c.z;
                            (dx * dx + dy * dy + dz * dz).sqrt()
                        });
                        if dist <= cfg.npc.max_distance_m {
                            if let Some((sx, sy)) =
                                natives::get_screen_coord_from_world_coord(bx, by, hz)
                            {
                                let dist_scale = (1.0
                                    - (dist / cfg.npc.max_distance_m) * 0.35)
                                    .clamp(0.65, 1.0);
                                let alpha = if dist <= cfg.npc.fade_start_distance_m {
                                    1.0
                                } else {
                                    let span = (cfg.npc.max_distance_m
                                        - cfg.npc.fade_start_distance_m)
                                        .max(0.5);
                                    (1.0 - (dist - cfg.npc.fade_start_distance_m) / span)
                                        .clamp(0.0, 1.0)
                                };
                                snapshot.overhead_captions.push(OverheadCaption {
                                    entity_id: (sp.cped & 0xFFFF_FFFF) as u32,
                                    screen_x: sx,
                                    screen_y: sy,
                                    distance_m: dist,
                                    distance_scale: dist_scale,
                                    alpha,
                                    source: cue.source.clone(),
                                    translated: cue.translated.clone(),
                                });
                                active_speakers += 1;
                            }
                        }
                    }
                }
                snapshot.overhead_captions.sort_by(|a, b| {
                    a.distance_m
                        .partial_cmp(&b.distance_m)
                        .unwrap_or(std::cmp::Ordering::Equal)
                });
                snapshot
                    .overhead_captions
                    .truncate(cfg.npc.max_simultaneous.max(1));
            }
        }

        let _ = used_spatial;
        if active_speakers > 0 {
            format!("Speech:spatial({active_speakers})")
        } else if !snapshot.overhead_captions.is_empty() {
            format!("Speech:active({})", snapshot.overhead_captions.len())
        } else {
            "Speech:idle".to_string()
        }
    }

    /// Returns `(active_speech_ptr, sound_player_ptr)` for the first playing `audActiveSpeech*`
    /// (`+0x2AC & 2 != 0` and `+0x214 == 5` Playing, or non-null `*(act + 0x1C8)` sound player).
    fn first_active_speech_and_sound(speech_ptr: usize) -> (usize, usize) {
        let active_count = read_copy::<u16>(speech_ptr + 0x18).unwrap_or(0).min(4) as usize;
        if active_count > 0 {
            if let Some(arr_ptr) = read_ptr(speech_ptr + 0x10) {
                if arr_ptr > 0x1_0000_0000 && is_readable(arr_ptr, active_count * 8) {
                    for i in 0..active_count {
                        if let Some(act) = read_ptr(arr_ptr + i * 8) {
                            if act > 0x1_0000_0000 && is_readable(act, 0x2B0) {
                                let flags = read_copy::<u8>(act + 0x2AC).unwrap_or(0);
                                let state = read_copy::<u32>(act + 0x214).unwrap_or(6);
                                let sound_player = read_ptr(act + 0x1C8)
                                    .filter(|&p| p > 0x1_0000_0000)
                                    .unwrap_or(0);
                                if (flags & 2) != 0 && (state == 5 || (state != 6 && sound_player != 0)) {
                                    return (act, sound_player);
                                }
                            }
                        }
                    }
                }
            }
        }
        (0, 0)
    }

    /// Resolve the exact spoken NPC track by scanning `audActiveSpeech*` (`+0x10/+0x18`),
    /// its active `audSpeechSound*` (`*(act + 0x1C8)` + streaming sub-pointer `+0x48 -> +0xC0 -> +0x04`),
    /// and `audSpeechAudioEntity` (`+0x00..+0x180`).
    fn resolve_ped_speech_exact(
        &mut self,
        db: &SubtitleDatabase,
        speech_ptr: usize,
        pre_final: u32,
    ) -> Option<usize> {
        let mut words: [u32; 512] = [0; 512];
        let mut wlen = 0usize;

        fn push_region(words: &mut [u32; 512], wlen: &mut usize, base: usize, byte_len: usize) {
            if base < 0x1_0000_0000 || !is_readable(base, byte_len) {
                return;
            }
            let mut raw = [0u8; 0x2C0];
            let n = byte_len.min(raw.len());
            if read_bytes(base, &mut raw[..n]) {
                for chunk in raw[..n].chunks_exact(4) {
                    if *wlen >= words.len() {
                        break;
                    }
                    let v = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
                    if v > 32 && v != 0xFFFF_FFFF {
                        words[*wlen] = v;
                        *wlen += 1;
                    }
                }
            }
        }

        // 1. Inspect active `audActiveSpeech*` instances and dereference `sound_player = *(act + 0x1C8)`
        let active_count = read_copy::<u16>(speech_ptr + 0x18).unwrap_or(0).min(4) as usize;
        let mut first_sound_player: usize = 0;
        if active_count > 0 {
            if let Some(arr_ptr) = read_ptr(speech_ptr + 0x10) {
                if arr_ptr > 0x1_0000_0000 && is_readable(arr_ptr, active_count * 8) {
                    for i in 0..active_count {
                        if let Some(act) = read_ptr(arr_ptr + i * 8) {
                            if act > 0x1_0000_0000 && is_readable(act, 0x2B0) {
                                let flags = read_copy::<u8>(act + 0x2AC).unwrap_or(0);
                                let state = read_copy::<u32>(act + 0x214).unwrap_or(6);
                                let sound_player = read_ptr(act + 0x1C8)
                                    .filter(|&p| p > 0x1_0000_0000)
                                    .unwrap_or(0);
                                if (flags & 2) != 0 && (state == 5 || (state != 6 && sound_player != 0)) {
                                    if sound_player != 0 {
                                        if first_sound_player == 0 {
                                            first_sound_player = sound_player;
                                        }
                                        push_region(&mut words, &mut wlen, sound_player, 0x220);
                                        // Dereference primary speech metadata/stream pointer at `sound_player + 0x1C0`
                                        if is_readable(sound_player + 0x1C0, 8) {
                                            if let Some(meta_1c0) = read_ptr(sound_player + 0x1C0)
                                                .filter(|&p| p > 0x1_0000_0000 && is_readable(p, 0x180))
                                            {
                                                push_region(&mut words, &mut wlen, meta_1c0, 0x180);
                                            }
                                        }
                                        // Scan 7 wave/stream playback slots at `sound_player + 0xD00..0xE20` (stride 0x30)
                                        if is_readable(sound_player + 0xD00, 0x120) {
                                            push_region(&mut words, &mut wlen, sound_player + 0xD00, 0x120);
                                        }
                                        // Also check streaming wave player chain: +0x48 -> +0xC0 -> +0x04
                                        if let Some(p48) = read_ptr(sound_player + 0x48)
                                            .filter(|&p| p > 0x1_0000_0000 && is_readable(p, 0xD0))
                                        {
                                            if let Some(pc0) = read_ptr(p48 + 0xC0)
                                                .filter(|&p| p > 0x1_0000_0000 && is_readable(p, 0x10))
                                            {
                                                if let Some(sid) = read_copy::<u32>(pc0 + 0x04) {
                                                    if sid > 32 && sid != 0xFFFF_FFFF && wlen < words.len() {
                                                        words[wlen] = sid;
                                                        wlen += 1;
                                                    }
                                                }
                                            }
                                        }
                                    }
                                    push_region(&mut words, &mut wlen, act, 0x2B0);
                                }
                            }
                        }
                    }
                }
            }
        }

        // 2. Also include `speech_ptr[0x00..0x180]` (contains voice_hash & speech metadata)
        push_region(&mut words, &mut wlen, speech_ptr, 0x180);

        let finalized = finalize_joaat(pre_final);
        if let Some((kind, idx, tr)) =
            db.npc.resolve_exact_from_words(&words[..wlen], pre_final, finalized)
        {
            if self.npc_exact_log_budget > 0 {
                self.npc_exact_log_budget -= 1;
                self.logger.line(&format!(
                    "[M2_NPC_EXACT] kind={kind} ctx=0x{pre_final:08X} active_cnt={active_count} sp=0x{first_sound_player:X} -> {} ({})",
                    tr.audio_id, tr.original_name
                ));
                if kind != "container+stream" && first_sound_player != 0 && is_readable(first_sound_player, 0x60) {
                    let mut sample = [0u8; 0x60];
                    if read_bytes(first_sound_player, &mut sample) {
                        self.logger.hex_dump("audSpeechSound[0..0x60]", first_sound_player, &sample);
                    }
                }
            }
            return Some(idx);
        }

        None
    }

    #[allow(clippy::too_many_arguments)]
    fn poll_closest_ped_fallback(
        &mut self,
        player: Ped,
        player_pos: Option<leonida_vicehook::types::ScrVector3>,
        cam_pos: Option<leonida_vicehook::types::ScrVector3>,
        gameplay_cam: bool,
        db: Option<&SubtitleDatabase>,
        cfg: &LeonidaConfig,
        snapshot: &mut HudSnapshot,
        force_dump: bool,
    ) {
        let mut candidates: Vec<(&'static str, Ped)> = vec![("player", player)];
        if let Some(pos) = player_pos {
            if let Some(closest) = natives::get_closest_ped(
                pos.x,
                pos.y,
                pos.z,
                cfg.npc.max_distance_m,
                true,
                true,
                false,
                false,
                -1,
            ) {
                if closest != player {
                    candidates.push(("nearby", closest));
                }
            }
        }

        for (tag, ped) in candidates {
            let ambient = natives::is_ambient_speech_playing(ped);
            let scripted = natives::is_scripted_speech_playing(ped);
            let speaking = ambient || scripted || natives::is_any_speech_playing(ped);
            let last_speech = natives::get_last_played_speech_for_ped(ped);

            let changed = if tag == "player" {
                last_speech != 0 && last_speech != self.last_player_speech
            } else {
                (ped.a != self.last_nearby_speech.0 || last_speech != self.last_nearby_speech.1)
                    && (speaking || last_speech != 0)
            };

            let mut pre_final_hash: u32 = 0;
            if let (Some(fn_resolve), Some(fn_speech)) = (
                self.anchors.fn_resolve_ped_handle,
                self.anchors.fn_get_speech_audio_entity,
            ) {
                if speaking || changed || force_dump {
                    unsafe {
                        let resolve: extern "C" fn(*const Entity) -> *mut core::ffi::c_void =
                            core::mem::transmute(fn_resolve);
                        let get_speech: extern "C" fn(u32) -> *mut core::ffi::c_void =
                            core::mem::transmute(fn_speech);
                        let cped = resolve(&ped) as usize;
                        if cped != 0 && is_readable(cped, 0xA0) {
                            if let Some(audio_id) = read_copy::<u32>(cped + 0x9C) {
                                let speech_ptr = get_speech(audio_id) as usize;
                                if speech_ptr != 0 && is_readable(speech_ptr, 0x1B0) {
                                    pre_final_hash =
                                        read_copy::<u32>(speech_ptr + 0x94).unwrap_or(0);
                                    if changed || (force_dump && speaking) {
                                        if tag == "player" {
                                            self.last_player_speech = last_speech;
                                        } else {
                                            self.last_nearby_speech = (ped.a, last_speech);
                                        }
                                        let ctrl_ptr = read_ptr(speech_ptr + 0x1A0).unwrap_or(0);
                                        let meta_ptr = read_ptr(speech_ptr + 0x0C0).unwrap_or(0);
                                        self.logger.line(&format!(
                                            "[SPEECH] {tag} amb={ambient} scr={scripted} +0x94=0x{pre_final_hash:08X} fin=0x{last_speech:08X} ctrl1A0=0x{ctrl_ptr:X} metaC0=0x{meta_ptr:X}"
                                        ));
                                        if ctrl_ptr > 0x1_0000_0000 && is_readable(ctrl_ptr, 0x100)
                                        {
                                            let mut cbuf = [0u8; 0x100];
                                            if read_bytes(ctrl_ptr, &mut cbuf) {
                                                self.logger.hex_dump(
                                                    &format!("speech+0x1A0({tag})"),
                                                    ctrl_ptr,
                                                    &cbuf,
                                                );
                                                if let Some(db) = db {
                                                    self.scan_u32s_against_npc(
                                                        db,
                                                        "speech+1A0",
                                                        &cbuf,
                                                    );
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            if ambient && tag == "nearby" && gameplay_cam && snapshot.overhead_captions.is_empty() {
                if let Some(db) = db {
                    let hit = (pre_final_hash != 0)
                        .then(|| db.npc.lookup_any_u32(pre_final_hash))
                        .flatten()
                        .or_else(|| {
                            (last_speech != 0)
                                .then(|| db.npc.lookup_any_u32(last_speech))
                                .flatten()
                        });
                    if let Some((_, _, track)) = hit {
                        if let Some(cue) = db.npc.track_cues(track).first() {
                            let head_pos = self
                                .head_bone_idx
                                .and_then(|idx| natives::get_world_position_of_entity_bone(ped, idx))
                                .or_else(|| {
                                    natives::get_entity_coords(ped, true).map(|mut p| {
                                        p.z += DEFAULT_HEAD_Z_FALLBACK;
                                        p
                                    })
                                });
                            if let Some(mut head) = head_pos {
                                head.z += cfg.npc.head_z_offset_m;
                                let dist = cam_pos.map_or(6.0, |c| {
                                    let dx = head.x - c.x;
                                    let dy = head.y - c.y;
                                    let dz = head.z - c.z;
                                    (dx * dx + dy * dy + dz * dz).sqrt()
                                });
                                let los_ok = !cfg.npc.require_line_of_sight
                                    || natives::has_entity_clear_los_to_entity(player, ped, 1);
                                if los_ok && dist <= cfg.npc.max_distance_m {
                                    if let Some((sx, sy)) =
                                        natives::get_screen_coord_from_world_coord(
                                            head.x, head.y, head.z,
                                        )
                                    {
                                        let dist_scale = (1.0
                                            - (dist / cfg.npc.max_distance_m) * 0.35)
                                            .clamp(0.65, 1.0);
                                        let alpha = if dist <= cfg.npc.fade_start_distance_m {
                                            1.0
                                        } else {
                                            let span = (cfg.npc.max_distance_m
                                                - cfg.npc.fade_start_distance_m)
                                                .max(0.5);
                                            (1.0 - (dist - cfg.npc.fade_start_distance_m) / span)
                                                .clamp(0.0, 1.0)
                                        };
                                        snapshot.overhead_captions.push(OverheadCaption {
                                            entity_id: ped.a as u32,
                                            screen_x: sx,
                                            screen_y: sy,
                                            distance_m: dist,
                                            distance_scale: dist_scale,
                                            alpha,
                                            source: cue.source.clone(),
                                            translated: cue.translated.clone(),
                                        });
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    fn scan_u32s_against_npc(&mut self, db: &SubtitleDatabase, label: &str, buf: &[u8]) {
        for off in (0..buf.len().saturating_sub(3)).step_by(4) {
            let val = u32::from_le_bytes(buf[off..off + 4].try_into().unwrap());
            if val == 0 || val == 0xFFFF_FFFF {
                continue;
            }
            if let Some((kind, _, tr)) = db.npc.lookup_any_u32(val) {
                self.logger.line(&format!(
                    "[M2_NPC_HIT!!] {label}+0x{off:03X}:{kind}=0x{val:08X} -> {} ({})",
                    tr.audio_id, tr.original_name
                ));
            }
        }
    }

    fn poll_police_scanner(
        &mut self,
        player: Ped,
        db: Option<&SubtitleDatabase>,
        cfg: &LeonidaConfig,
        snapshot: &mut HudSnapshot,
        dt_sec: f32,
        force_dump: bool,
    ) -> String {
        // Prefer lock-free `GetPedWantedLevel (0x53C100)` via `ResolvePedHandle`, completely bypassing
        // `g_AudioScriptLock` (`0xAAD44E0`). Falls back to 4 Hz native polling if anchor is absent.
        let prev_wanted = self.last_wanted_level;
        if let (Some(fn_resolve), Some(fn_wanted)) = (
            self.anchors.fn_resolve_ped_handle,
            self.anchors.fn_get_ped_wanted_level,
        ) {
            unsafe {
                let resolve: extern "C" fn(*const Entity) -> *mut core::ffi::c_void =
                    core::mem::transmute(fn_resolve);
                let get_wanted: unsafe extern "C" fn(*mut core::ffi::c_void) -> i32 =
                    core::mem::transmute(fn_wanted);
                let cped = resolve(&player);
                if !cped.is_null() {
                    self.last_wanted_level = get_wanted(cped).clamp(0, 6);
                } else {
                    self.last_wanted_level = 0;
                }
            }
        } else if self.last_wanted_poll.elapsed().as_millis() >= 250 || force_dump {
            self.last_wanted_poll = Instant::now();
            self.last_wanted_level = natives::get_player_wanted_level(player).clamp(0, 6);
        }
        let wanted = self.last_wanted_level.clamp(0, 6) as u8;
        self.police_fsm.set_config(cfg.police.clone());
        self.police_fsm.set_wanted_level(wanted);
        self.police_fsm.tick(dt_sec);

        let mut report_count: u16 = 0;
        let mut active_wave_id: u32 = 0;

        if let Some(scanner) = self.anchors.g_police_scanner {
            report_count = read_copy::<u16>(scanner + 0x5398).unwrap_or(0);
            let reports_arr = read_ptr(scanner + 0x5390).unwrap_or(0);
            if reports_arr != 0 && report_count > 0 {
                let prev_police_count = self.last_police_count;
                let n = (report_count as usize).min(8);
                let mut current_keys: Vec<(usize, u32)> = Vec::with_capacity(n);
                for i in 0..n {
                    let Some(rep) = read_ptr(reports_arr + i * 8) else {
                        continue;
                    };
                    if rep == 0 || !is_readable(rep, 0xC0) {
                        continue;
                    }
                    let rep_state = read_copy::<u32>(rep + 0x58).unwrap_or(0);
                    let sent_base = read_ptr(rep + 0x70).unwrap_or(0);
                    let meta_ptr = read_ptr(rep + 0xA8).unwrap_or(0);

                    let mut sent_state = 0u32;
                    let mut wave_slot = -1i32;
                    let mut wave_id = 0u32;
                    let mut slot_table_id = 0u32;

                    if sent_base > 0x1_0000_0000 && is_readable(sent_base, 0x80) {
                        let sent = sent_base + 0x10;
                        sent_state = read_copy::<u32>(sent + 0x54).unwrap_or(0);
                        wave_slot = read_copy::<i32>(sent + 0x5C).unwrap_or(-1);
                        wave_id = read_copy::<u32>(sent + 0x2C).unwrap_or(0);
                        if wave_slot >= 0 && wave_slot < 512 {
                            if let Some(wt) = self.anchors.g_wave_slot_table {
                                slot_table_id = read_copy::<u32>(
                                    wt + 0x979C + (wave_slot as usize) * 0x20,
                                )
                                .unwrap_or(0);
                            }
                        }
                    }

                    if wave_id != 0 {
                        active_wave_id = wave_id;
                    }

                    let rep_key = (rep, wave_id);
                    current_keys.push(rep_key);
                    let is_new_report = self.seen_police_reports.insert(rep_key);
                    let changed = is_new_report
                        || (wanted as i32) != prev_wanted
                        || report_count != prev_police_count;

                    if changed || force_dump {
                        let dump_hex = cfg.general.probe_mode || force_dump;

                        if dump_hex {
                            self.logger.line(&format!(
                                "[POLICE] wanted={wanted} cnt={report_count} rep[{i}]=0x{rep:X} state={rep_state} sent=0x{sent_base:X}(st={sent_state},slot={wave_slot},wave=0x{wave_id:08X},tbl=0x{slot_table_id:08X}) meta=0x{meta_ptr:X}"
                            ));
                        }
                        let mut matched_track: Option<leonida_db::PoliceTrack> = None;
                        if sent_base > 0x1_0000_0000 && is_readable(sent_base, 0x3B0) {
                            let mut pbuf = [0u8; 0x180];
                            if read_bytes(sent_base + 0x118, &mut pbuf) {
                                if dump_hex {
                                    self.logger.hex_dump(
                                        "audScannerReport.sent[+0x118..+0x298](phrases)",
                                        sent_base + 0x118,
                                        &pbuf,
                                    );
                                }
                                if let Some(db) = db {
                                    if db.police.loaded {
                                        for off in (0..pbuf.len().saturating_sub(3)).step_by(4) {
                                            let val = u32::from_le_bytes(
                                                pbuf[off..off + 4].try_into().unwrap(),
                                            );
                                            if val == 0 || val == 0xFFFF_FFFF {
                                                continue;
                                            }
                                            if let Some((kind, tr)) = db.police.resolve_u32(val) {
                                                self.logger.line(&format!(
                                                    "[M3_POLICE_HIT!!] sent+0x{:03X}:{kind}=0x{val:08X} -> {}",
                                                    0x118 + off,
                                                    tr.id
                                                ));
                                                if matched_track.is_none() {
                                                    matched_track = Some(tr);
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        if dump_hex && meta_ptr > 0x1_0000_0000 && is_readable(meta_ptr, 0x80) {
                            let mut mbuf = [0u8; 0x80];
                            if read_bytes(meta_ptr, &mut mbuf) {
                                self.logger
                                    .hex_dump("audScannerReport.meta(+0xA8)", meta_ptr, &mbuf);
                            }
                        }

                        if let Some(db) = db {
                            if db.police.loaded {
                                let track_owned = matched_track
                                    .or_else(|| {
                                        (wave_id != 0)
                                            .then(|| db.police.resolve_u32(wave_id).map(|(_, t)| t))
                                            .flatten()
                                    })
                                    .or_else(|| {
                                        (slot_table_id != 0)
                                            .then(|| {
                                                db.police.resolve_u32(slot_table_id).map(|(_, t)| t)
                                            })
                                            .flatten()
                                    });
                                if let Some(tr) = track_owned {
                                    let (src, zh) = tr
                                        .cues
                                        .first()
                                        .map(|c| (c.source.as_str(), c.translated.as_str()))
                                        .unwrap_or(("", ""));
                                    self.police_fsm.apply_annotation(
                                        tr.ui_annotation.as_deref().unwrap_or("{}"),
                                        Some(src),
                                        Some(zh),
                                        tr.duration_sec.max(3.0),
                                    );
                                }
                            }
                        }
                    }
                }
                self.last_police_count = report_count;
                self.seen_police_reports
                    .retain(|k| current_keys.contains(k));
            } else {
                self.seen_police_reports.clear();
                if (wanted as i32) != prev_wanted || report_count != self.last_police_count {
                    self.last_police_count = report_count;
                    self.logger
                        .line(&format!("[POLICE] wanted={wanted} cnt=0"));
                }
            }
        }

        snapshot.police = self.police_fsm.snapshot();
        format!("W:{wanted} Q:{report_count} w={active_wave_id:08X}")
    }
}

fn fill_smoke_preview_snapshot(snapshot: &mut HudSnapshot, native_size: NativeSubtitleSize) {
    snapshot.native_subtitle_size = native_size;
    snapshot.lyrics = LyricsPanelState {
        visible: true,
        station_name: "AFROBANK FM".to_string(),
        track_title: "Talk Talk".to_string(),
        artist: "Talk Talk".to_string(),
        position_sec: 42.0,
        duration_sec: 183.0,
        active_index: Some(1),
        alpha: 1.0,
        lines: vec![
            LyricsLine {
                index: 0,
                start_sec: 35.0,
                end_sec: 40.0,
                source: "All you do to me is talk talk".to_string(),
                translated: "你对我做的不过是空谈".to_string(),
                is_active: false,
                progress: 1.0,
            },
            LyricsLine {
                index: 1,
                start_sec: 40.0,
                end_sec: 46.0,
                source: "Talk talk, talk talk".to_string(),
                translated: "满口空谈，说个没完".to_string(),
                is_active: true,
                progress: 0.45,
            },
            LyricsLine {
                index: 2,
                start_sec: 46.0,
                end_sec: 52.0,
                source: "I wish I could feel the same".to_string(),
                translated: "我真希望我也有同样的感受".to_string(),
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
        visual_headline: "警方目击锁定".to_string(),
        visual_age_sec: 2.0,
        mobility_text: Some("徒步逃窜 · Vice Beach".to_string()),
        location_text: Some("Ocean Drive".to_string()),
        location_age_sec: 2.0,
        threat_tags: vec!["持械".to_string()],
        suspects_count_label: Some("1 名嫌疑人".to_string()),
        suspects: vec![PoliceSuspectCard {
            label: "嫌疑人".to_string(),
            appearance: "深色短袖 · 蓝色牛仔裤".to_string(),
            clothing: ClothingSnapshot {
                top: Some("深色上衣".to_string()),
                top_color_hex: Some(0x2B3A4A),
                bottom: Some("蓝色下装".to_string()),
                bottom_color_hex: Some(0x3B6EA5),
                ..Default::default()
            },
        }],
        deployments: vec![DeploymentItem {
            unit_label: "巡逻单位".to_string(),
            stage_label: "正在接近".to_string(),
            direction: Some("北侧".to_string()),
            remaining_sec: 18.0,
            is_urgent: false,
        }],
        major_event: MajorEventBanner::default(),
        caption_source: "Dispatch, suspect spotted heading north on Ocean Drive.".to_string(),
        caption_translated: "调度中心，发现嫌疑人沿海洋大道向北逃窜。".to_string(),
        caption_visible: true,
        card_alpha: 1.0,
        caption_alpha: 1.0,
    };
    snapshot.probe_status = Some(
        "LeonidaSub Layout Preview [End exit | PageUp hide | PageDown bilingual]"
            .to_string(),
    );
}
