//! Dynamic AOB resolution for GTA VI 1.0.2.1 audio, speech, spatial ped grid, and police scanner anchors,
//! plus per-channel health diagnostics for graceful single-signature degradation.

use crate::host::RuntimeHost;
use crate::memory::{find_pattern, resolve_rip_rel32, PeImageBounds};

const PAT_IS_RADIO_RETUNING_INNER: &str =
    "48 83 EC 28 48 8B 0D ? ? ? ? E8 ? ? ? ? 48 85 C0 74 0C 83 B8 ? ? ? ? 03";
const PAT_GET_PLAYER_RADIO_IDX_INNER: &str =
    "48 83 EC 28 48 8B 0D ? ? ? ? E8 ? ? ? ? 48 85 C0 74 13 48 8B 0D ? ? ? ?";
const PAT_AUDIO_IS_MUSIC_PLAYING_HASH: &str = "48 B9 C5 03 A0 7B C1 05 11 B0 48 89 08 EB C2";
const PAT_RESOLVE_PED_HANDLE: &str =
    "56 48 83 EC 20 E8 ? ? ? ? 48 85 C0 74 1E 48 89 C6 48 8B 00 BA 59 16 82 94 48 89 F1";
const PAT_GET_LAST_PLAYED_SPEECH_INNER: &str =
    "56 48 83 EC 20 31 F6 48 85 C9 74 27 8B 89 ? ? ? ? E8 ? ? ? ? 48 85 C0 74 17 8B 80 ? ? ? ?";
const PAT_CANCEL_ALL_POLICE_REPORTS_HASH: &str = "48 B9 50 F0 06 4B 90 4E 8F 89 48 89 08 EB CD";
const PAT_PED_SPATIAL_GRID: &str =
    "C5 F8 28 01 48 8B 05 ? ? ? ? 48 8B B4 24 ? ? ? ? 44 89 CB 48 8D 54 24 50 4C 8D 4C 24 60";
const PAT_WAVE_SLOT_TABLE: &str =
    "48 8B 05 ? ? ? ? 48 8D 0D ? ? ? ? 8B 80 ? ? ? ? C4 E1 FA 2A C0 C5 FA 59 05 ? ? ? ?";
const PAT_SPEECH_EVENT_QUEUE: &str =
    "8B 35 ? ? ? ? 44 8B 35 ? ? ? ? 44 39 F6 74 35 8D 4E 01 89 F0 F0 0F B1 0D ? ? ? ?";
const PAT_GET_BONE_WORLD_POS: &str =
    "48 8B 03 48 89 D9 FF 90 ? ? ? ? 39 B0 ? ? ? ? 76 21 48 8B 03 48 89 D9 FF 90 ? ? ? ? 48 89 C1 48 89 FA";
const PAT_GET_PED_WANTED_LEVEL: &str =
    "56 57 48 83 EC 28 E8 ? ? ? ? 31 F6 48 85 C0 74 1B 8B 88 ? ? ? ?";
const PAT_RADIO_CLOCK_MGR: &str = "B8 60 16 00 00 48 03 05 ? ? ? ? C3";
const PAT_SOUND_POOL_BUCKETS: &str =
    "4C 8B 0D ? ? ? ? 4D 85 C9 74 D3 41 F6 C0 10 75 2B 4C 69 C2 D0 8A 00 00";
const PAT_SCANNER_SPEECH_PHRASE: &str =
    "48 8D 05 ? ? ? ? 48 8D 8E 60 02 00 00 48 89 06 E8 ? ? ? ? 48 89 F0 48 83 C4 20 5E C3";
const PAT_SPEECH_SOUND: &str =
    "48 8D 05 ? ? ? ? 48 8D 8E 26 01 00 00 48 89 06 C7 86 08 01 00 00 FF FF FF FF";
const PAT_ACTIVE_SPEECH_POOL: &str = "48 8B 05 ? ? ? ? 83 78 0C 00 0F 84 ? ? ? ? C5 FA 10 35";
const PAT_SCANNER_SUBMIXES: &str =
    "48 8B 05 ? ? ? ? 48 89 F2 48 8B 48 18 E8 ? ? ? ? 66 89 05 ? ? ? ? 48 89 F1 41 B0 01 41 B1 01 66 44 89 74 24 28 66 44 89 74 24 20 0F BF 15 ? ? ? ? E8 ? ? ? ?";
const PAT_SUBMIX_REFCOUNT: &str =
    "48 8B 05 ? ? ? ? 48 69 CB 20 08 00 00 48 8B 40 18 FF 84 08 E0 07 00 00";
const PAT_SCANNER_PED_POOL: &str =
    "41 B8 64 7A 68 9D 41 B9 01 00 00 00 48 8B 48 08 8B 50 10 E8 ? ? ? ? 48 89 F1 89 C2 41 B8 A8 00 00 00 48 C7 46 20 00 00 00 00 E8 ? ? ? ? 48 8B 4C 24 28 48 89 35 ? ? ? ?";
const PAT_SCANNER_VEHICLE_POOL: &str =
    "41 B8 B6 F9 0C E2 41 B9 01 00 00 00 48 8B 48 08 8B 50 10 E8 ? ? ? ? 48 89 F1 89 C2 41 B8 A8 00 00 00 48 C7 46 20 00 00 00 00 E8 ? ? ? ? 48 8B 4C 24 28 48 89 35 ? ? ? ?";
const PAT_PED_VEHICLE: &str =
    "8B 8F 9C 00 00 00 E8 ? ? ? ? 48 85 C0 74 40 48 8B 88 98 08 00 00 48 85 C9 74 34 F6 40 10 20 74 2E 8B 89 9C 00 00 00 E8 ? ? ? ? 48 85 C0 74 1E";
const PAT_SCANNER_LISTENERS: &str =
    "80 F9 02 73 17 0F B6 C1 48 8D 0D ? ? ? ? 48 69 C0 B0 10 00 00 48 8D 44 08 30 C3";

/// Per-channel anchor health for graceful degradation and startup/diagnostic reporting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProbeChannelHealth {
    Active,
    Degraded(String),
    Disabled(Vec<&'static str>),
}

impl ProbeChannelHealth {
    pub fn is_disabled(&self) -> bool {
        matches!(self, Self::Disabled(_))
    }

    pub fn is_degraded(&self) -> bool {
        matches!(self, Self::Degraded(_))
    }

    pub fn summary(&self) -> String {
        match self {
            Self::Active => "Active".to_string(),
            Self::Degraded(reason) => format!("Degraded({reason})"),
            Self::Disabled(missing) => format!("Disabled(missing: {})", missing.join(", ")),
        }
    }
}

/// Aggregated channel health across the four subtitle channels (Radio & Lyrics share one anchor set).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FourChannelHealth {
    pub radio_lyrics: ProbeChannelHealth,
    pub pedestrians: ProbeChannelHealth,
    pub police: ProbeChannelHealth,
}

impl FourChannelHealth {
    pub fn summary_lines(&self) -> Vec<String> {
        vec![
            "ChannelHealth:".to_string(),
            format!("  Radio & Lyrics: {}", self.radio_lyrics.summary()),
            format!("  Pedestrians:    {}", self.pedestrians.summary()),
            format!("  Police:         {}", self.police.summary()),
        ]
    }
}

#[derive(Debug, Default, Clone)]
pub struct ResolvedAnchors {
    pub game_base: usize,
    pub image_size: usize,
    pub text_size: usize,

    /// Address holding `audRadioManager*` (`.data` RVA `0xAB5CDF8`).
    pub g_radio_manager_slot: Option<usize>,
    /// `audRadioAudioEntity* (*)(audRadioManager*)` (RVA `0x4FD4560`).
    pub fn_get_player_radio_entity: Option<usize>,
    /// `audRadioStation* (*)(audRadioManager*)` (RVA `0x127200`).
    pub fn_get_current_radio_station: Option<usize>,
    /// Address holding global audio clock manager base (`+0x1660` -> clock table, `.data` RVA `0xA924088`).
    pub g_radio_clock_mgr_slot: Option<usize>,

    /// Address holding `audInteractiveMusicManager*` (`.data` RVA `0xAB73228`).
    pub g_interactive_music_mgr_slot: Option<usize>,

    /// `CPed* (*)(const Entity*)` (RVA `0x526E340`).
    pub fn_resolve_ped_handle: Option<usize>,
    /// `audSpeechAudioEntity* (*)(uint32_t audioId)` (RVA `0x5009180`).
    pub fn_get_speech_audio_entity: Option<usize>,

    /// Address holding `g_PedSpatialGrid*` (`.data` RVA `0xAB72E08`).
    pub g_ped_spatial_grid_slot: Option<usize>,
    /// `FindPedsInSphere` (RVA `0x4F8D270`).
    pub fn_find_peds_in_sphere: Option<usize>,
    /// `GetBoneWorldPos(skel, *mut AlignedVec4, u32 boneIdx)` (RVA `0x4FB4F10`).
    pub fn_get_bone_world_pos: Option<usize>,
    /// Lock-free `GetPedWantedLevel(CPed*) -> i32` (RVA `0x53C100`, bypasses `g_AudioScriptLock`).
    pub fn_get_ped_wanted_level: Option<usize>,
    /// Derived helper `GetPedWantedObject(CPed*) -> *mut c_void` (RVA `0x53C150`), not counted in the 25 anchors.
    pub fn_get_ped_wanted_object: Option<usize>,
    /// Derived active wanted-level field offset inside the wanted object (`0x5F2C`), not counted in the 25 anchors.
    pub wanted_level_offset: Option<usize>,

    /// Static global instance `audPoliceScanner` (`.data` RVA `0xA9F69E0`).
    pub g_police_scanner: Option<usize>,
    pub g_scanner_fe: Option<usize>,
    pub g_scanner_pos: Option<usize>,
    pub g_scanner_ped_pool_slot: Option<usize>,
    pub g_scanner_vehicle_pool_slot: Option<usize>,
    pub g_ped_components: Option<usize>,
    pub g_scanner_listeners: Option<usize>,

    /// Diagnostic audio timing table. Slot timestamps are not police wave IDs.
    pub g_wave_slot_table: Option<usize>,
    /// Global speech event ring/queue (`.data` RVA `0x7BC8E00`).
    pub g_speech_event_queue: Option<usize>,

    /// Lock-free `audSound` pool buckets pointer slot (`.data` RVA `0xAB73AA0`).
    pub g_sound_pool_buckets_slot: Option<usize>,
    /// `audSound` slot stride `u32` (`.data` RVA `0xAB73A88`; `+4` = `g_ReqSettingsStride`).
    pub g_sound_slot_stride: Option<usize>,
    pub vt_scanner_speech_phrase: Option<usize>,
    pub vt_speech_sound: Option<usize>,
    pub g_active_speech_pool_slot: Option<usize>,
}

impl ResolvedAnchors {
    /// Scan the mapped game PE image's `.text` section via `host` for all 25 verified anchors.
    pub fn resolve(host: &dyn RuntimeHost) -> Self {
        Self::resolve_from_base(host, host.game_base(), host.game_version())
    }

    /// Scan a specific PE image base via `host` for all 25 verified anchors.
    pub fn resolve_from_base(host: &dyn RuntimeHost, game_base: usize, game_version: u32) -> Self {
        let mut out = Self {
            game_base,
            ..Default::default()
        };
        if game_base == 0 {
            return out;
        }
        let Some(bounds) = PeImageBounds::from_base(host, game_base) else {
            return out;
        };
        out.image_size = bounds.image_size;

        let Some(text_slice) = (unsafe { bounds.text_slice(host) }) else {
            return out;
        };
        let scan_start = bounds.text_start;
        out.text_size = text_slice.len();

        if let Some(off) = find_pattern(text_slice, PAT_IS_RADIO_RETUNING_INNER) {
            let addr = scan_start + off;
            out.g_radio_manager_slot = resolve_rip_rel32(host, addr + 4, 3, 7);
            out.fn_get_player_radio_entity = resolve_rip_rel32(host, addr + 11, 1, 5);
        }

        if let Some(off) = find_pattern(text_slice, PAT_GET_PLAYER_RADIO_IDX_INNER) {
            let addr = scan_start + off;
            if out.g_radio_manager_slot.is_none() {
                out.g_radio_manager_slot = resolve_rip_rel32(host, addr + 4, 3, 7);
            }
            out.fn_get_current_radio_station = resolve_rip_rel32(host, addr + 11, 1, 5);
        }

        if let Some(off) = find_pattern(text_slice, PAT_AUDIO_IS_MUSIC_PLAYING_HASH) {
            let hash_addr = scan_start + off;
            if hash_addr >= scan_start + 0x20 {
                if let Some(inner) = resolve_rip_rel32(host, hash_addr - 0x20, 1, 5) {
                    out.g_interactive_music_mgr_slot = resolve_rip_rel32(host, inner, 3, 7);
                }
            }
        }

        if let Some(off) = find_pattern(text_slice, PAT_RESOLVE_PED_HANDLE) {
            out.fn_resolve_ped_handle = Some(scan_start + off);
        }

        if let Some(off) = find_pattern(text_slice, PAT_GET_LAST_PLAYED_SPEECH_INNER) {
            let addr = scan_start + off;
            out.fn_get_speech_audio_entity = resolve_rip_rel32(host, addr + 0x12, 1, 5);
        }

        if let Some(off) = find_pattern(text_slice, PAT_PED_SPATIAL_GRID) {
            let addr = scan_start + off;
            out.g_ped_spatial_grid_slot = resolve_rip_rel32(host, addr + 4, 3, 7);
            out.fn_find_peds_in_sphere = resolve_rip_rel32(host, addr + 0x3F, 1, 5);
        }

        if let Some(off) = find_pattern(text_slice, PAT_CANCEL_ALL_POLICE_REPORTS_HASH) {
            let hash_addr = scan_start + off;
            if hash_addr >= scan_start + 0x15 {
                if let Some(inner) = resolve_rip_rel32(host, hash_addr - 0x15, 1, 5) {
                    out.g_police_scanner = resolve_rip_rel32(host, inner, 3, 7);
                }
            }
        }

        if let Some(off) = find_pattern(text_slice, PAT_WAVE_SLOT_TABLE) {
            let addr = scan_start + off;
            out.g_wave_slot_table = resolve_rip_rel32(host, addr + 7, 3, 7);
        }

        if let Some(off) = find_pattern(text_slice, PAT_SPEECH_EVENT_QUEUE) {
            let addr = scan_start + off;
            out.g_speech_event_queue = resolve_rip_rel32(host, addr + 6, 3, 7);
        }

        if let Some(off) = find_pattern(text_slice, PAT_GET_BONE_WORLD_POS) {
            let addr = scan_start + off;
            out.fn_get_bone_world_pos = resolve_rip_rel32(host, addr + 0x30, 1, 5);
        }

        if let Some(off) = find_pattern(text_slice, PAT_GET_PED_WANTED_LEVEL) {
            let addr = scan_start + off;
            out.fn_get_ped_wanted_level = Some(addr);
            if let Some((obj_fn, field_off)) = derive_wanted_object_fallback(
                host,
                addr,
                text_slice,
                off,
                game_base,
                bounds.image_size,
            ) {
                out.fn_get_ped_wanted_object = Some(obj_fn);
                out.wanted_level_offset = Some(field_off);
            }
        }

        if let Some(off) = find_pattern(text_slice, PAT_RADIO_CLOCK_MGR) {
            let addr = scan_start + off;
            out.g_radio_clock_mgr_slot = resolve_rip_rel32(host, addr + 5, 3, 7);
        }

        if let Some(off) = find_pattern(text_slice, PAT_SOUND_POOL_BUCKETS) {
            let addr = scan_start + off;
            out.g_sound_pool_buckets_slot = resolve_rip_rel32(host, addr, 3, 7);
            out.g_sound_slot_stride = resolve_rip_rel32(host, addr + 0x2D, 3, 7);
        }

        let rip_target = |pattern| {
            let off = find_pattern(text_slice, pattern)?;
            let target = resolve_rip_rel32(host, scan_start + off, 3, 7)?;
            (target >= game_base
                && target.checked_add(8)? <= game_base.checked_add(bounds.image_size)?)
            .then_some(target)
        };
        out.vt_scanner_speech_phrase = rip_target(PAT_SCANNER_SPEECH_PHRASE);
        out.vt_speech_sound = rip_target(PAT_SPEECH_SOUND);
        out.g_active_speech_pool_slot = rip_target(PAT_ACTIVE_SPEECH_POOL);

        let submixes = || {
            let init = scan_start + find_pattern(text_slice, PAT_SCANNER_SUBMIXES)?;
            let manager = out.g_radio_clock_mgr_slot?;
            if rip_target(PAT_SUBMIX_REFCOUNT)? != manager
                || resolve_rip_rel32(host, init, 3, 7)? != manager
            {
                return None;
            }
            let fe = resolve_rip_rel32(host, init + 0x13, 3, 7)?;
            let pos = resolve_rip_rel32(host, init + 0x2f, 3, 7)?;
            let end = game_base.checked_add(bounds.image_size)?;
            (fe != pos
                && [fe, pos]
                    .into_iter()
                    .all(|p| p >= game_base && p.is_multiple_of(2) && p <= end.saturating_sub(2)))
            .then_some((fe, pos))
        };
        if let Some((fe, pos)) = submixes() {
            out.g_scanner_fe = Some(fe);
            out.g_scanner_pos = Some(pos);
        }
        let emitter_pool = |pattern| {
            let site = scan_start + find_pattern(text_slice, pattern)?;
            let slot = resolve_rip_rel32(host, site + 0x35, 3, 7)?;
            (slot >= game_base
                && slot.is_multiple_of(8)
                && slot.checked_add(8)? <= game_base.checked_add(bounds.image_size)?)
            .then_some(slot)
        };
        out.g_scanner_ped_pool_slot = emitter_pool(PAT_SCANNER_PED_POOL);
        out.g_scanner_vehicle_pool_slot = emitter_pool(PAT_SCANNER_VEHICLE_POOL);
        out.g_scanner_listeners = (|| {
            let site = scan_start + find_pattern(text_slice, PAT_SCANNER_LISTENERS)?;
            let table = resolve_rip_rel32(host, site + 8, 3, 7)?;
            (table >= game_base
                && table.checked_add(0x30 + 2 * 0x10b0)?
                    <= game_base.checked_add(bounds.image_size)?)
            .then_some(table)
        })();
        out.g_ped_components = (|| {
            let caller = scan_start + find_pattern(text_slice, PAT_PED_VEHICLE)?;
            let site = resolve_rip_rel32(host, caller + 6, 1, 5)?;
            let code = text_slice
                .get(site.checked_sub(scan_start)?..)?
                .get(..0x48)?;
            if code[0x22..0x25] != [0x83, 0xc1, 0x47]
                || code[0x38..0x48]
                    != [
                        0x48, 0x0f, 0xaf, 0x81, 0x78, 4, 0, 0, 0x48, 3, 0x81, 0x70, 4, 0, 0, 0xc3,
                    ]
            {
                return None;
            }
            let stride = resolve_rip_rel32(host, site + 0x14, 3, 7)?;
            (stride >= game_base
                && stride.checked_add(0x24)? <= game_base.checked_add(bounds.image_size)?
                && resolve_rip_rel32(host, site + 0x1b, 3, 7)? == stride + 0xc
                && resolve_rip_rel32(host, site + 0x31, 3, 7)? == stride + 0x1c)
                .then_some(stride)
        })();

        let _ = game_version;
        out
    }

    /// Evaluate per-channel health based on the explicit anchor dependency matrix.
    pub fn channel_health(&self) -> FourChannelHealth {
        let missing = |req: &[(&'static str, Option<usize>)]| -> Vec<&'static str> {
            req.iter()
                .filter_map(|&(name, slot)| slot.is_none().then_some(name))
                .collect()
        };

        let radio_missing = missing(&[
            ("g_RadioManager_slot", self.g_radio_manager_slot),
            ("g_RadioClockMgr_slot", self.g_radio_clock_mgr_slot),
        ]);
        let radio_lyrics = if !radio_missing.is_empty() {
            ProbeChannelHealth::Disabled(radio_missing)
        } else {
            let mut notes = Vec::new();
            if self.fn_get_player_radio_entity.is_none() {
                notes.push("missing GetPlayerRadioEntity (mgr+0x0F90 fallback)");
            }
            if self.g_interactive_music_mgr_slot.is_none() {
                notes.push("missing g_InteractiveMusicMgr_slot (interactive music degraded)");
            }
            if notes.is_empty() {
                ProbeChannelHealth::Active
            } else {
                ProbeChannelHealth::Degraded(notes.join("; "))
            }
        };

        let sound_pool_missing = missing(&[
            ("g_SoundPoolBuckets_slot", self.g_sound_pool_buckets_slot),
            ("g_SoundSlotStride", self.g_sound_slot_stride),
            ("SpeechSound_vtable", self.vt_speech_sound),
        ]);

        let ped_missing = missing(&[
            ("ResolvePedHandle", self.fn_resolve_ped_handle),
            ("GetSpeechAudioEntity", self.fn_get_speech_audio_entity),
        ]);
        let pedestrians = if !ped_missing.is_empty() {
            ProbeChannelHealth::Disabled(ped_missing)
        } else {
            let mut notes = Vec::new();
            if !sound_pool_missing.is_empty() {
                notes.push(format!(
                    "local-clock fallback: missing {}",
                    sound_pool_missing.join(", ")
                ));
            }
            if self.fn_get_bone_world_pos.is_none() {
                notes.push("missing GetBoneWorldPos (entity-coords fallback)".to_string());
            }
            if self.g_ped_spatial_grid_slot.is_none() {
                notes.push("missing g_PedSpatialGrid_slot (native nearby-peds path)".to_string());
            }
            if notes.is_empty() {
                ProbeChannelHealth::Active
            } else {
                ProbeChannelHealth::Degraded(notes.join("; "))
            }
        };

        let police_missing = missing(&[
            ("g_PoliceScanner", self.g_police_scanner),
            ("ScannerSpeechPhrase_vtable", self.vt_scanner_speech_phrase),
        ]);
        let police = if !police_missing.is_empty() {
            ProbeChannelHealth::Disabled(police_missing)
        } else {
            let mut notes = Vec::new();
            if !sound_pool_missing.is_empty() {
                notes.push(format!(
                    "local-clock fallback: missing {}",
                    sound_pool_missing.join(", ")
                ));
            }
            let rx_missing = missing(&[
                ("ScannerFE", self.g_scanner_fe),
                ("ScannerPos", self.g_scanner_pos),
                ("ScannerPedPool", self.g_scanner_ped_pool_slot),
                ("ScannerVehiclePool", self.g_scanner_vehicle_pool_slot),
                ("PedComponents", self.g_ped_components),
                ("ScannerListeners", self.g_scanner_listeners),
            ]);
            if !rx_missing.is_empty() {
                notes.push(format!(
                    "wanted_only fallback: missing {}",
                    rx_missing.join(", ")
                ));
            }
            if notes.is_empty() {
                ProbeChannelHealth::Active
            } else {
                ProbeChannelHealth::Degraded(notes.join("; "))
            }
        };

        FourChannelHealth {
            radio_lyrics,
            pedestrians,
            police,
        }
    }

    pub fn entries(&self) -> [(&'static str, Option<usize>); 25] {
        [
            ("g_RadioManager_slot", self.g_radio_manager_slot),
            ("GetPlayerRadioEntity", self.fn_get_player_radio_entity),
            ("GetCurrentRadioStation", self.fn_get_current_radio_station),
            ("g_RadioClockMgr_slot", self.g_radio_clock_mgr_slot),
            (
                "g_InteractiveMusicMgr_slot",
                self.g_interactive_music_mgr_slot,
            ),
            ("ResolvePedHandle", self.fn_resolve_ped_handle),
            ("GetSpeechAudioEntity", self.fn_get_speech_audio_entity),
            ("g_PedSpatialGrid_slot", self.g_ped_spatial_grid_slot),
            ("FindPedsInSphere", self.fn_find_peds_in_sphere),
            ("GetBoneWorldPos", self.fn_get_bone_world_pos),
            ("GetPedWantedLevel", self.fn_get_ped_wanted_level),
            ("g_PoliceScanner", self.g_police_scanner),
            ("ScannerFE", self.g_scanner_fe),
            ("ScannerPos", self.g_scanner_pos),
            ("ScannerPedPool", self.g_scanner_ped_pool_slot),
            ("ScannerVehiclePool", self.g_scanner_vehicle_pool_slot),
            ("PedComponents", self.g_ped_components),
            ("ScannerListeners", self.g_scanner_listeners),
            ("g_WaveSlotTable", self.g_wave_slot_table),
            ("g_SpeechEventQueue", self.g_speech_event_queue),
            ("g_SoundPoolBuckets_slot", self.g_sound_pool_buckets_slot),
            ("g_SoundSlotStride", self.g_sound_slot_stride),
            ("ScannerSpeechPhrase_vtable", self.vt_scanner_speech_phrase),
            ("SpeechSound_vtable", self.vt_speech_sound),
            ("g_ActiveSpeechPool_slot", self.g_active_speech_pool_slot),
        ]
    }

    pub fn summary_lines(&self) -> Vec<String> {
        let fmt = |name: &str, opt: Option<usize>| match opt {
            Some(a) => format!(
                "  {name:<30} OK   VA=0x{a:016X}  RVA=0x{:X}",
                a.saturating_sub(self.game_base)
            ),
            None => format!("  {name:<30} MISS"),
        };
        let mut lines = vec![format!(
            "Anchors (game_base=0x{:016X}, image=0x{:X}, text=0x{:X}):",
            self.game_base, self.image_size, self.text_size
        )];
        lines.extend(self.entries().map(|(name, value)| fmt(name, value)));
        lines
    }

    pub fn coverage(&self) -> (usize, usize) {
        let entries = self.entries();
        (
            entries.iter().filter(|(_, value)| value.is_some()).count(),
            entries.len(),
        )
    }
}

fn derive_wanted_object_fallback(
    host: &dyn RuntimeHost,
    fn_addr: usize,
    text_slice: &[u8],
    off: usize,
    game_base: usize,
    image_size: usize,
) -> Option<(usize, usize)> {
    let bytes = text_slice.get(off..off + 0x2D)?;
    if bytes[0x06] != 0xE8 || bytes[0x27..0x29] != [0x8B, 0xB7] {
        return None;
    }
    let obj_fn = resolve_rip_rel32(host, fn_addr + 0x06, 1, 5)?;
    let image_end = game_base.checked_add(image_size)?;
    if obj_fn < game_base || obj_fn >= image_end {
        return None;
    }
    let field_off = u32::from_le_bytes(bytes[0x29..0x2D].try_into().ok()?) as usize;
    (field_off != 0 && field_off <= 0x20000).then_some((obj_fn, field_off))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::mock::LocalTestHost;

    fn full_anchors() -> ResolvedAnchors {
        ResolvedAnchors {
            game_base: 0x1_0000_0000,
            image_size: 0x1000_0000,
            text_size: 0x500_0000,
            g_radio_manager_slot: Some(1),
            fn_get_player_radio_entity: Some(2),
            fn_get_current_radio_station: Some(3),
            g_radio_clock_mgr_slot: Some(4),
            g_interactive_music_mgr_slot: Some(5),
            fn_resolve_ped_handle: Some(6),
            fn_get_speech_audio_entity: Some(7),
            g_ped_spatial_grid_slot: Some(8),
            fn_find_peds_in_sphere: Some(9),
            fn_get_bone_world_pos: Some(10),
            fn_get_ped_wanted_level: Some(11),
            fn_get_ped_wanted_object: None,
            wanted_level_offset: None,
            g_police_scanner: Some(12),
            g_scanner_fe: Some(13),
            g_scanner_pos: Some(14),
            g_scanner_ped_pool_slot: Some(15),
            g_scanner_vehicle_pool_slot: Some(16),
            g_ped_components: Some(17),
            g_scanner_listeners: Some(18),
            g_wave_slot_table: Some(19),
            g_speech_event_queue: Some(20),
            g_sound_pool_buckets_slot: Some(21),
            g_sound_slot_stride: Some(22),
            vt_scanner_speech_phrase: Some(23),
            vt_speech_sound: Some(24),
            g_active_speech_pool_slot: Some(25),
        }
    }

    #[test]
    fn full_anchors_report_all_active() {
        let h = full_anchors().channel_health();
        assert_eq!(h.radio_lyrics, ProbeChannelHealth::Active);
        assert_eq!(h.pedestrians, ProbeChannelHealth::Active);
        assert_eq!(h.police, ProbeChannelHealth::Active);
    }

    #[test]
    fn missing_receiver_pool_degrades_police_to_wanted_only() {
        let mut a = full_anchors();
        a.g_scanner_fe = None;
        a.g_scanner_pos = None;
        let h = a.channel_health();
        assert_eq!(h.radio_lyrics, ProbeChannelHealth::Active);
        assert_eq!(h.pedestrians, ProbeChannelHealth::Active);
        assert!(matches!(
            h.police,
            ProbeChannelHealth::Degraded(ref s) if s.contains("wanted_only") && s.contains("ScannerFE")
        ));
    }

    #[test]
    fn missing_bone_pos_degrades_pedestrians_only() {
        let mut a = full_anchors();
        a.fn_get_bone_world_pos = None;
        let h = a.channel_health();
        assert_eq!(h.radio_lyrics, ProbeChannelHealth::Active);
        assert_eq!(h.police, ProbeChannelHealth::Active);
        assert!(matches!(
            h.pedestrians,
            ProbeChannelHealth::Degraded(ref s) if s.contains("GetBoneWorldPos")
        ));
    }

    #[test]
    fn missing_core_radio_disables_only_radio() {
        let mut a = full_anchors();
        a.g_radio_manager_slot = None;
        let h = a.channel_health();
        assert_eq!(
            h.radio_lyrics,
            ProbeChannelHealth::Disabled(vec!["g_RadioManager_slot"])
        );
        assert_eq!(h.pedestrians, ProbeChannelHealth::Active);
        assert_eq!(h.police, ProbeChannelHealth::Active);
    }

    #[test]
    fn missing_degradable_anchors_report_degraded_not_disabled() {
        let mut a = full_anchors();
        a.fn_get_player_radio_entity = None;
        a.g_sound_pool_buckets_slot = None;
        a.g_sound_slot_stride = None;
        a.vt_speech_sound = None;
        let h = a.channel_health();
        assert!(h.radio_lyrics.is_degraded());
        assert!(!h.radio_lyrics.is_disabled());
        assert!(h.pedestrians.is_degraded());
        assert!(!h.pedestrians.is_disabled());
        assert!(h.police.is_degraded());
        assert!(!h.police.is_disabled());
    }

    #[test]
    fn real_1021_police_anchors_resolve_from_the_mapped_text_section() {
        let Some(path) = std::env::var_os("LEONIDASUB_TEST_GAME_EXE") else {
            return;
        };
        let mut image = std::fs::read(path).unwrap();
        let u32_at = |p| u32::from_le_bytes(image[p..p + 4].try_into().unwrap()) as usize;
        let nt = u32_at(0x3c);
        assert_eq!(u32_at(nt + 8), 1_794_606_036);
        let text = nt + 24 + (u32_at(nt + 20) & 0xffff);
        assert_eq!(&image[text..text + 5], b".text");
        let (size, rva, raw) = (u32_at(text + 8), u32_at(text + 12), u32_at(text + 20));
        assert_eq!((size, rva, raw), (0x5f3f966, 0x1000, 0x400));
        image.copy_within(raw..raw + size, rva);
        let base = image.as_ptr() as usize;
        let host = LocalTestHost {
            game_base: base,
            game_version: 1_794_606_036,
            live_world_cam: true,
        };
        let anchors = ResolvedAnchors::resolve(&host);
        assert_eq!(
            anchors.coverage(),
            (25, 25),
            "{:?}",
            anchors.summary_lines()
        );
    }

    #[test]
    fn wanted_object_fallback_derives_callee_and_offset_from_real_bytes() {
        let mut buf = vec![0u8; 0x80];
        let real_fn: [u8; 0x2D] = [
            0x56, 0x57, 0x48, 0x83, 0xEC, 0x28, 0xE8, 0x45, 0x00, 0x00, 0x00, 0x31, 0xF6, 0x48,
            0x85, 0xC0, 0x74, 0x1B, 0x8B, 0x88, 0xF0, 0x56, 0x00, 0x00, 0xB2, 0x01, 0x48, 0x89,
            0xC7, 0xE8, 0x7E, 0xF7, 0xDB, 0x04, 0x48, 0x85, 0xC0, 0x75, 0x0F, 0x8B, 0xB7, 0x2C,
            0x5F, 0x00, 0x00,
        ];
        buf[..real_fn.len()].copy_from_slice(&real_fn);
        let base = buf.as_ptr() as usize;
        let host = LocalTestHost::default();
        assert_eq!(
            derive_wanted_object_fallback(&host, base, &buf, 0, base, buf.len()),
            Some((base + 0x50, 0x5F2C))
        );

        let mut truncated = vec![0u8; 0x80];
        truncated[..0x17].copy_from_slice(&real_fn[..0x17]);
        let trunc_base = truncated.as_ptr() as usize;
        assert_eq!(
            derive_wanted_object_fallback(
                &host,
                trunc_base,
                &truncated,
                0,
                trunc_base,
                truncated.len()
            ),
            None
        );
    }
}
