//! Cross-platform `MockRuntimeHost` tests for single-signature degradation and channel isolation.

use super::*;
use crate::anchors::ProbeChannelHealth;
use crate::host::{call_win64_direct, RuntimeHost};
use crate::types::{ScrVector3, Vector3};
use leonida_core::config::LeonidaConfig;
use leonida_core::{ChannelDisplayMode, PoliceCaptionTrigger, SubtitleCue};
use leonida_db::{MusicTrack, PoliceTrack};
use std::collections::HashMap;
use std::ffi::c_void;
use std::path::PathBuf;

struct MockRuntimeHost {
    player: Ped,
    entity_coords: HashMap<Ped, ScrVector3>,
    screen_coords: Option<(f32, f32)>,
    live_world_cam: bool,
}

impl Default for MockRuntimeHost {
    fn default() -> Self {
        Self {
            player: Ped { a: 1, b: 2 },
            entity_coords: HashMap::new(),
            screen_coords: Some((0.5, 0.4)),
            live_world_cam: true,
        }
    }
}

impl RuntimeHost for MockRuntimeHost {
    fn game_base(&self) -> usize {
        0x1_0000_0000
    }

    fn game_version(&self) -> u32 {
        1_794_606_036
    }

    fn query_readable_region(&self, addr: usize) -> Option<(usize, usize)> {
        if !(0x1_0000..0x7FFF_FFFF_0000).contains(&addr) {
            return None;
        }
        let page = addr & !0xFFF;
        Some((page, page.saturating_add(0x1000)))
    }

    unsafe fn read_bytes_raw(&self, addr: usize, dst: &mut [u8]) -> bool {
        if dst.is_empty() {
            return true;
        }
        if !(0x1_0000..0x7FFF_FFFF_0000).contains(&addr) {
            return false;
        }
        core::ptr::copy_nonoverlapping(addr as *const u8, dst.as_mut_ptr(), dst.len());
        true
    }

    unsafe fn invoke_native(&self, hash: u64, args: &[u64], results: &mut [u64]) -> usize {
        match hash {
            natives::HASH_PLAYER_PED_ID if results.len() >= 2 => {
                results[0] = self.player.a;
                results[1] = self.player.b;
                2
            }
            natives::HASH_IS_GAMEPLAY_CAM_RENDERING if !results.is_empty() => {
                results[0] = u64::from(self.live_world_cam);
                1
            }
            natives::HASH_GET_ENTITY_COORDS if args.len() >= 2 && results.len() >= 2 => {
                let ped = Ped {
                    a: args[0],
                    b: args[1],
                };
                if let Some(pos) = self.entity_coords.get(&ped) {
                    let packed = natives::push_vec3(Vector3::new(pos.x, pos.y, pos.z));
                    results[0] = packed[0];
                    results[1] = packed[1];
                    2
                } else {
                    0
                }
            }
            natives::HASH_GET_SCREEN_COORD_FROM_WORLD_COORD
                if args.len() >= 4 && !results.is_empty() =>
            {
                if let Some((sx, sy)) = self.screen_coords {
                    *(args[2] as *mut f32) = sx;
                    *(args[3] as *mut f32) = sy;
                    results[0] = 1;
                    1
                } else {
                    results[0] = 0;
                    1
                }
            }
            _ => 0,
        }
    }

    unsafe fn call_win64(&self, func_va: usize, args: &[u64]) -> Option<u64> {
        call_win64_direct(func_va, args)
    }
}

extern "win64" fn mock_resolve_ped(ped: *const Entity) -> *mut c_void {
    ped.cast_mut().cast()
}

unsafe extern "win64" fn mock_wanted_level(ped: *mut c_void) -> i32 {
    (*ped.cast::<Entity>()).a as i32
}

unsafe extern "win64" fn mock_get_player_radio_entity(mgr: *mut c_void) -> *mut c_void {
    let slot = (mgr as usize + 0x0F90) as *const usize;
    (*slot) as *mut c_void
}

fn put<const N: usize>(buf: &mut [u8], offset: usize, value: [u8; N]) {
    buf[offset..offset + N].copy_from_slice(&value);
}

#[test]
fn missing_receiver_pool_degrades_police_to_wanted_only_without_breaking_pursuit() {
    const WAVE: u32 = 0xA978_FF02;
    let mut scanner = vec![0u8; 0x5600];
    let mut active = vec![0u8; 0x2b0];
    let mut player_obj = vec![0u8; 0xa48];
    put(&mut player_obj, 0xa38, WAVE.to_le_bytes());
    put(&mut player_obj, 0x1c8, 2_169_255u32.to_le_bytes());
    put(
        &mut active,
        0x1c8,
        (player_obj.as_ptr() as usize).to_le_bytes(),
    );
    put(&mut active, 0x214, 5u32.to_le_bytes());
    let entries = Box::new([active.as_ptr() as usize]);
    put(
        &mut scanner,
        0x258,
        (entries.as_ptr() as usize).to_le_bytes(),
    );
    put(&mut scanner, 0x260, 1u16.to_le_bytes());
    put(&mut scanner, 0x262, 1u16.to_le_bytes());

    let anchors = ResolvedAnchors {
        g_police_scanner: Some(scanner.as_ptr() as usize),
        fn_resolve_ped_handle: Some(mock_resolve_ped as *const () as usize),
        fn_get_ped_wanted_level: Some(mock_wanted_level as *const () as usize),
        // Intentionally omit g_scanner_fe, g_scanner_pos, and receiver pool anchors.
        ..Default::default()
    };
    let mut engine = LiveProbeEngine::new(anchors, PathBuf::new());

    let mut db = SubtitleDatabase::default();
    db.police.loaded = true;
    db.police.by_stream_id.insert(WAVE & 0x1fff_ffff, 0);
    db.police.tracks.push(PoliceTrack {
        n: 1,
        id: "dispatch".into(),
        title: String::new(),
        duration_sec: 2.94,
        cues: vec![SubtitleCue {
            start_sec: 0.0,
            end_sec: 2.94,
            source: "Suspect spotted".into(),
            translated: "发现嫌疑人".into(),
            speaker: None,
        }],
        ui_annotation: Some(r#"{"location":"港口"}"#.into()),
    });

    let mut cfg = LeonidaConfig::default();
    cfg.police.display = ChannelDisplayMode::Bilingual;
    cfg.police.caption_trigger = PoliceCaptionTrigger::Auto;

    let mut snap = HudSnapshot::default();
    let host = MockRuntimeHost::default();

    // At wanted=0 with Auto trigger and missing receiver pool, ambient is suppressed (wanted_only fallback).
    engine.poll_police_scanner(
        &host,
        Ped { a: 0, b: 1 },
        Some(&db),
        &cfg,
        &mut snap,
        0.1,
        false,
    );
    assert!(!snap.police.caption_visible);

    // A new pursuit dispatch at wanted=2 still works normally.
    const WAVE2: u32 = 0xA978_FF03;
    db.police.by_stream_id.insert(WAVE2 & 0x1fff_ffff, 0);
    put(&mut player_obj, 0xa38, WAVE2.to_le_bytes());
    engine.poll_police_scanner(
        &host,
        Ped { a: 2, b: 1 },
        Some(&db),
        &cfg,
        &mut snap,
        0.1,
        false,
    );
    assert!(snap.police.visible);
    assert_eq!(snap.police.wanted_level, 2);
    assert!(snap.police.caption_visible);
}

extern "win64" fn mock_resolve_ped_from_b(ped: *const Entity) -> *mut c_void {
    unsafe { (*ped).b as *mut c_void }
}

#[test]
fn missing_bone_world_pos_falls_back_to_entity_coords_plus_offset() {
    let cped_buf = [0u8; 0xa0];
    let cped = cped_buf.as_ptr() as usize;
    let ped = Ped {
        a: 7,
        b: cped as u64,
    };
    let mut host = MockRuntimeHost::default();
    host.entity_coords
        .insert(ped, ScrVector3::new(10.0, 20.0, 30.0));

    let anchors = ResolvedAnchors {
        fn_resolve_ped_handle: Some(mock_resolve_ped_from_b as *const () as usize),
        fn_get_speech_audio_entity: Some(0x1000),
        g_sound_pool_buckets_slot: Some(0x2000),
        g_sound_slot_stride: Some(0x3000),
        vt_speech_sound: Some(0x4000),
        fn_get_bone_world_pos: None,
        ..Default::default()
    };
    assert!(anchors.channel_health().pedestrians.is_degraded());

    let engine = LiveProbeEngine::new(anchors, PathBuf::new());
    let head = engine
        .head_position(&host, cped, Some(ped))
        .expect("entity coords fallback");
    assert_eq!(head.x, 10.0);
    assert_eq!(head.y, 20.0);
    assert!((head.z - 30.72).abs() < 1e-4);
}

#[test]
fn disabled_police_and_ped_channels_do_not_block_active_radio_channel() {
    const MUSIC: u32 = 0x3012_3456;
    const MANAGER: usize = 0x100;
    const ENTITY: usize = 0x1100;
    const STATION: usize = 0x1500;
    const SLOT: usize = 0x1900;
    const ENTRY: usize = 0x1d00;
    const STREAM: usize = 0x1e00;
    const PLAYER: usize = 0x1f00;
    const WAVE: usize = 0x2000;
    const CLOCK: usize = 0x2100;
    const NOW: usize = CLOCK + 0x1660 + 0x3030;

    let mut mem = vec![0u8; 0x7000];
    let base = mem.as_ptr() as usize;
    for (offset, target) in [
        (0, MANAGER),
        (8, CLOCK),
        (MANAGER + 0x0f90, ENTITY),
        (MANAGER + 0x40, STATION),
        (ENTITY + 0x1c0, STATION),
        (STATION + 0x20, SLOT),
        (SLOT + 0x78, CLOCK),
        (SLOT + 0x2f8, ENTRY),
        (SLOT + 0x318, STREAM),
        (STREAM + 0x48, PLAYER),
        (PLAYER + 0xc0, WAVE),
    ] {
        put(&mut mem, offset, (base + target).to_le_bytes());
    }
    put(&mut mem, MANAGER + 0x840, 1u32.to_le_bytes());
    put(&mut mem, ENTITY + 0x38c, 1u32.to_le_bytes());
    mem[ENTITY + 0x3d7] = 1;
    put(&mut mem, STATION + 0x398, 10f64.to_le_bytes());
    put(&mut mem, SLOT + 0x80, 10f64.to_le_bytes());
    put(&mut mem, SLOT + 0x94, 2u32.to_le_bytes());
    put(&mut mem, SLOT + 0x350, 60f64.to_le_bytes());
    mem[CLOCK + 0x1660 + 0x3490] = 1;
    put(&mut mem, NOW, 15f64.to_le_bytes());
    put(&mut mem, ENTRY + 8, MUSIC.to_le_bytes());

    let anchors = ResolvedAnchors {
        g_radio_manager_slot: Some(base),
        fn_get_player_radio_entity: Some(mock_get_player_radio_entity as *const () as usize),
        g_radio_clock_mgr_slot: Some(base + 8),
        g_interactive_music_mgr_slot: Some(base + 16),
        // Police and Pedestrians core anchors are intentionally None -> Disabled.
        ..Default::default()
    };
    let health = anchors.channel_health();
    assert_eq!(health.radio_lyrics, ProbeChannelHealth::Active);
    assert!(health.pedestrians.is_disabled());
    assert!(health.police.is_disabled());

    let mut db = SubtitleDatabase::default();
    db.music.tracks.push(MusicTrack {
        n: 1,
        id: "song".into(),
        title: "Test Song".into(),
        artists: "Test Artist".into(),
        duration_sec: 60.0,
        cues: vec![SubtitleCue {
            start_sec: 0.0,
            end_sec: 30.0,
            source: "Line 1".into(),
            translated: "第一行".into(),
            speaker: None,
        }],
    });
    db.music.by_game_recording_hash.insert(MUSIC, 0);

    let mut engine = LiveProbeEngine::new(anchors, PathBuf::new());
    let host = MockRuntimeHost::default();
    let cfg = LeonidaConfig::default();
    let mut snap = HudSnapshot::default();
    engine.tick(&host, Some(&db), &cfg, &mut snap, true, false);

    assert!(snap.lyrics.visible);
    assert_eq!(snap.lyrics.track_title, "Test Song");
    assert!(snap
        .probe_status
        .as_deref()
        .is_some_and(|s| s.contains("Speech:disabled") && s.contains("Police:disabled")));
}
