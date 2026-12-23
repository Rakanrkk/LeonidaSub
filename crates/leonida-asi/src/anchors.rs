//! Dynamic AOB resolution for GTA VI 1.0.2.1 audio, speech, spatial ped grid, and police scanner anchors.
//!
//! Run `scripts/probe_rvas.py --exe <path> verify-all` to check signature uniqueness.

use leonida_vicehook::memory::{find_pattern, resolve_rip_rel32, PeImageBounds};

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

        let Some(text_slice) = (unsafe { bounds.text_slice() }) else {
            return out;
        };
        let scan_start = bounds.text_start;
        out.text_size = text_slice.len();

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

        if let Some(off) = find_pattern(text_slice, PAT_SOUND_POOL_BUCKETS) {
            let addr = scan_start + off;
            // `4C 8B 0D <rel32>` at +0 (len 7) -> g_SoundPoolBuckets (RVA 0xAB73AA0)
            out.g_sound_pool_buckets_slot = resolve_rip_rel32(addr, 3, 7);
            // `0F AF 05 <rel32>` at +0x2D (len 7) -> g_SoundSlotStride (RVA 0xAB73A88)
            out.g_sound_slot_stride = resolve_rip_rel32(addr + 0x2D, 3, 7);
        }

        let rip_target = |pattern| {
            let off = find_pattern(text_slice, pattern)?;
            let target = resolve_rip_rel32(scan_start + off, 3, 7)?;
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
                || resolve_rip_rel32(init, 3, 7)? != manager
            {
                return None;
            }
            let fe = resolve_rip_rel32(init + 0x13, 3, 7)?;
            let pos = resolve_rip_rel32(init + 0x2f, 3, 7)?;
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
            let slot = resolve_rip_rel32(site + 0x35, 3, 7)?;
            (slot >= game_base
                && slot.is_multiple_of(8)
                && slot.checked_add(8)? <= game_base.checked_add(bounds.image_size)?)
            .then_some(slot)
        };
        out.g_scanner_ped_pool_slot = emitter_pool(PAT_SCANNER_PED_POOL);
        out.g_scanner_vehicle_pool_slot = emitter_pool(PAT_SCANNER_VEHICLE_POOL);
        out.g_scanner_listeners = (|| {
            let site = scan_start + find_pattern(text_slice, PAT_SCANNER_LISTENERS)?;
            let table = resolve_rip_rel32(site + 8, 3, 7)?;
            (table >= game_base
                && table.checked_add(0x30 + 2 * 0x10b0)?
                    <= game_base.checked_add(bounds.image_size)?)
            .then_some(table)
        })();
        out.g_ped_components = (|| {
            let caller = scan_start + find_pattern(text_slice, PAT_PED_VEHICLE)?;
            let site = resolve_rip_rel32(caller + 6, 1, 5)?;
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
            let stride = resolve_rip_rel32(site + 0x14, 3, 7)?;
            (stride >= game_base
                && stride.checked_add(0x24)? <= game_base.checked_add(bounds.image_size)?
                && resolve_rip_rel32(site + 0x1b, 3, 7)? == stride + 0xc
                && resolve_rip_rel32(site + 0x31, 3, 7)? == stride + 0x1c)
                .then_some(stride)
        })();

        let _ = game_version;
        out
    }

    fn entries(&self) -> [(&'static str, Option<usize>); 25] {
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
    let anchors = ResolvedAnchors::resolve(base, 1_794_606_036);
    assert_eq!(
        anchors.coverage(),
        (25, 25),
        "{:?}",
        anchors.summary_lines()
    );
    for (actual, expected) in [
        (anchors.g_police_scanner, 0xa9f69e0),
        (anchors.g_radio_clock_mgr_slot, 0xa924088),
        (anchors.g_scanner_fe, 0xaa3692e),
        (anchors.g_scanner_pos, 0xaa36930),
        (anchors.g_scanner_ped_pool_slot, 0x99fb0a0),
        (anchors.g_scanner_vehicle_pool_slot, 0x9e2f3f0),
        (anchors.g_ped_components, 0xabbeecc),
        (anchors.g_scanner_listeners, 0xab73c10),
        (anchors.vt_scanner_speech_phrase, 0x631d310),
        (anchors.vt_speech_sound, 0x65f93a0),
        (anchors.g_active_speech_pool_slot, 0x7bc85c8),
        (anchors.g_sound_pool_buckets_slot, 0xab73aa0),
        (anchors.g_sound_slot_stride, 0xab73a88),
    ] {
        assert_eq!(actual, Some(base + expected));
    }
    for offset in [0x13d554, 0x5cb29b8, 0x5cb29bb] {
        image[offset] ^= 1;
        let degraded = ResolvedAnchors::resolve(base, 1_794_606_036);
        assert_eq!(degraded.coverage(), (23, 25));
        assert_eq!(degraded.g_scanner_fe, None);
        assert_eq!(degraded.g_scanner_pos, None);
        assert_eq!(
            degraded.g_radio_clock_mgr_slot,
            anchors.g_radio_clock_mgr_slot
        );
        assert_eq!(degraded.g_police_scanner, anchors.g_police_scanner);
        image[offset] ^= 1;
    }
    for offset in [0x5b9be24, 0x5ba1af4, 0x4dd755e, 0x4ea6020] {
        image[offset] ^= 1;
        let degraded = ResolvedAnchors::resolve(base, 1_794_606_036);
        assert_eq!(degraded.coverage(), (24, 25));
        assert_eq!(degraded.g_scanner_fe, anchors.g_scanner_fe);
        assert_eq!(degraded.g_scanner_pos, anchors.g_scanner_pos);
        image[offset] ^= 1;
    }
}
