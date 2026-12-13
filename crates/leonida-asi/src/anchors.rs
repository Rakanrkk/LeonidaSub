//! Dynamic AOB resolution for GTA VI 1.0.2.1 audio, speech, spatial ped grid, and police scanner anchors.
//!
//! All patterns are verified 1/1 unique against `game_scarlett_master.exe` (PE timestamp `1794606036`)
//! and work across VODKA, LarpCity, Darner, and VIctory regardless of dynamic base address.

use leonida_vicehook::memory::{find_pattern, resolve_rip_rel32, PeImageBounds};

const PAT_IS_RADIO_RETUNING_INNER: &str =
    "48 83 EC 28 48 8B 0D ? ? ? ? E8 ? ? ? ? 48 85 C0 74 0C 83 B8 ? ? ? ? 03";
const PAT_GET_PLAYER_RADIO_IDX_INNER: &str =
    "48 83 EC 28 48 8B 0D ? ? ? ? E8 ? ? ? ? 48 85 C0 74 13 48 8B 0D ? ? ? ?";
const PAT_AUDIO_IS_MUSIC_PLAYING_HASH: &str =
    "48 B9 C5 03 A0 7B C1 05 11 B0 48 89 08 EB C2";
const PAT_RESOLVE_PED_HANDLE: &str =
    "56 48 83 EC 20 E8 ? ? ? ? 48 85 C0 74 1E 48 89 C6 48 8B 00 BA 59 16 82 94 48 89 F1";
const PAT_GET_LAST_PLAYED_SPEECH_INNER: &str =
    "56 48 83 EC 20 31 F6 48 85 C9 74 27 8B 89 ? ? ? ? E8 ? ? ? ? 48 85 C0 74 17 8B 80 ? ? ? ?";
const PAT_CANCEL_ALL_POLICE_REPORTS_HASH: &str =
    "48 B9 50 F0 06 4B 90 4E 8F 89 48 89 08 EB CD";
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

    /// Static global instance `audPoliceScanner` (`.data` RVA `0xA9F69E0`).
    pub g_police_scanner: Option<usize>,

    /// Global audio wave slot table (`.data` RVA `0xAA282E0`).
    pub g_wave_slot_table: Option<usize>,
    /// Global speech event ring/queue (`.data` RVA `0x7BC8E00`).
    pub g_speech_event_queue: Option<usize>,
}

impl ResolvedAnchors {
    /// Scan the mapped game PE image's `.text` section for all verified anchors.
    pub fn resolve(game_base: usize, game_version: u32) -> Self {
        let mut out = Self {
            game_base,
            ..Default::default()
        };
        if game_base == 0 {
            return out;
        }
        let Some(bounds) = PeImageBounds::from_base(game_base) else {
            return out;
        };
        out.image_size = bounds.image_size;

        let (scan_start, scan_len) = if bounds.text_size > 0 {
            (bounds.text_start, bounds.text_size)
        } else {
            (bounds.image_base, bounds.image_size)
        };
        out.text_size = scan_len;

        // SAFETY: `PeImageBounds::from_base` validated PE headers; slice stays inside `.text`.
        let text_slice = unsafe { core::slice::from_raw_parts(scan_start as *const u8, scan_len) };

        if let Some(off) = find_pattern(text_slice, PAT_IS_RADIO_RETUNING_INNER) {
            let addr = scan_start + off;
            out.g_radio_manager_slot = resolve_rip_rel32(addr + 4, 3, 7);
            out.fn_get_player_radio_entity = resolve_rip_rel32(addr + 11, 1, 5);
        }

        if let Some(off) = find_pattern(text_slice, PAT_GET_PLAYER_RADIO_IDX_INNER) {
            let addr = scan_start + off;
            if out.g_radio_manager_slot.is_none() {
                out.g_radio_manager_slot = resolve_rip_rel32(addr + 4, 3, 7);
            }
            out.fn_get_current_radio_station = resolve_rip_rel32(addr + 11, 1, 5);
        }

        if let Some(off) = find_pattern(text_slice, PAT_AUDIO_IS_MUSIC_PLAYING_HASH) {
            let hash_addr = scan_start + off;
            if hash_addr >= scan_start + 0x20 {
                if let Some(inner) = resolve_rip_rel32(hash_addr - 0x20, 1, 5) {
                    out.g_interactive_music_mgr_slot = resolve_rip_rel32(inner, 3, 7);
                }
            }
        }

        if let Some(off) = find_pattern(text_slice, PAT_RESOLVE_PED_HANDLE) {
            out.fn_resolve_ped_handle = Some(scan_start + off);
        }

        if let Some(off) = find_pattern(text_slice, PAT_GET_LAST_PLAYED_SPEECH_INNER) {
            let addr = scan_start + off;
            out.fn_get_speech_audio_entity = resolve_rip_rel32(addr + 0x12, 1, 5);
        }

        if let Some(off) = find_pattern(text_slice, PAT_PED_SPATIAL_GRID) {
            let addr = scan_start + off;
            out.g_ped_spatial_grid_slot = resolve_rip_rel32(addr + 4, 3, 7);
            // Verified: `call FindPedsInSphere (0x4F8D270)` opcode E8 is at +0x3F
            out.fn_find_peds_in_sphere = resolve_rip_rel32(addr + 0x3F, 1, 5);
        }

        if let Some(off) = find_pattern(text_slice, PAT_CANCEL_ALL_POLICE_REPORTS_HASH) {
            let hash_addr = scan_start + off;
            if hash_addr >= scan_start + 0x15 {
                if let Some(inner) = resolve_rip_rel32(hash_addr - 0x15, 1, 5) {
                    out.g_police_scanner = resolve_rip_rel32(inner, 3, 7);
                }
            }
        }

        if let Some(off) = find_pattern(text_slice, PAT_WAVE_SLOT_TABLE) {
            let addr = scan_start + off;
            // +0x07: 48 8D 0D <rel32> (len 7) -> g_WaveSlotTable (RVA 0xAA282E0)
            out.g_wave_slot_table = resolve_rip_rel32(addr + 7, 3, 7);
        }

        if let Some(off) = find_pattern(text_slice, PAT_SPEECH_EVENT_QUEUE) {
            let addr = scan_start + off;
            // +0x06: 44 8B 35 <rel32> (len 7) -> g_SpeechEventQueue base / capacity (RVA 0x7BC8E00)
            out.g_speech_event_queue = resolve_rip_rel32(addr + 6, 3, 7);
        }

        if let Some(off) = find_pattern(text_slice, PAT_GET_BONE_WORLD_POS) {
            let addr = scan_start + off;
            // Verified via 0x5DAADAE: `jmp GetBoneWorldPos (0x4FB4F10)` E9 opcode is at +0x30
            out.fn_get_bone_world_pos = resolve_rip_rel32(addr + 0x30, 1, 5);
        }

        if let Some(off) = find_pattern(text_slice, PAT_GET_PED_WANTED_LEVEL) {
            out.fn_get_ped_wanted_level = Some(scan_start + off);
        }

        if let Some(off) = find_pattern(text_slice, PAT_RADIO_CLOCK_MGR) {
            let addr = scan_start + off;
            // `48 03 05 <rel32>` at +5 (len 7) -> g_RadioClockMgr_slot (RVA 0xA924088)
            out.g_radio_clock_mgr_slot = resolve_rip_rel32(addr + 5, 3, 7);
        }

        let _ = game_version;
        out
    }

    pub fn summary_lines(&self) -> Vec<String> {
        let fmt = |name: &str, opt: Option<usize>| match opt {
            Some(a) => format!(
                "  {name:<30} OK   VA=0x{a:016X}  RVA=0x{:X}",
                a.saturating_sub(self.game_base)
            ),
            None => format!("  {name:<30} MISS"),
        };
        vec![
            format!(
                "Anchors (game_base=0x{:016X}, image=0x{:X}, text=0x{:X}):",
                self.game_base, self.image_size, self.text_size
            ),
            fmt("g_RadioManager_slot", self.g_radio_manager_slot),
            fmt("GetPlayerRadioEntity", self.fn_get_player_radio_entity),
            fmt("GetCurrentRadioStation", self.fn_get_current_radio_station),
            fmt("g_RadioClockMgr_slot", self.g_radio_clock_mgr_slot),
            fmt("g_InteractiveMusicMgr_slot", self.g_interactive_music_mgr_slot),
            fmt("ResolvePedHandle", self.fn_resolve_ped_handle),
            fmt("GetSpeechAudioEntity", self.fn_get_speech_audio_entity),
            fmt("g_PedSpatialGrid_slot", self.g_ped_spatial_grid_slot),
            fmt("FindPedsInSphere", self.fn_find_peds_in_sphere),
            fmt("GetBoneWorldPos", self.fn_get_bone_world_pos),
            fmt("GetPedWantedLevel", self.fn_get_ped_wanted_level),
            fmt("g_PoliceScanner", self.g_police_scanner),
            fmt("g_WaveSlotTable", self.g_wave_slot_table),
            fmt("g_SpeechEventQueue", self.g_speech_event_queue),
        ]
    }

    pub fn resolved_count(&self) -> usize {
        [
            self.g_radio_manager_slot,
            self.fn_get_player_radio_entity,
            self.fn_get_current_radio_station,
            self.g_radio_clock_mgr_slot,
            self.g_interactive_music_mgr_slot,
            self.fn_resolve_ped_handle,
            self.fn_get_speech_audio_entity,
            self.g_ped_spatial_grid_slot,
            self.fn_find_peds_in_sphere,
            self.fn_get_bone_world_pos,
            self.fn_get_ped_wanted_level,
            self.g_police_scanner,
            self.g_wave_slot_table,
            self.g_speech_event_queue,
        ]
        .into_iter()
        .flatten()
        .count()
    }
}
