use super::*;
use crate::host::mock::LocalTestHost;
use leonida_core::snapshot::SubtitleCue;
use leonida_db::PoliceTrack;
use std::ffi::c_void;

const WAVE: u32 = 0xA978_FF02;

extern "win64" fn resolve_ped(ped: *const Entity) -> *mut c_void {
    ped.cast_mut().cast()
}

unsafe extern "win64" fn wanted_level(ped: *mut c_void) -> i32 {
    (*ped.cast::<Entity>()).a as i32
}

fn put<const N: usize>(buf: &mut [u8], offset: usize, value: [u8; N]) {
    buf[offset..offset + N].copy_from_slice(&value);
}

fn database() -> SubtitleDatabase {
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
            source: "Dispatch".into(),
            translated: "调度".into(),
            speaker: None,
        }],
        ui_annotation: Some(r#"{"location":"港口"}"#.into()),
    });
    db
}

struct Scanner {
    engine: LiveProbeEngine,
    scanner: Vec<u8>,
    active: Vec<u8>,
    player: Vec<u8>,
    entries: Box<[usize; 1]>,
    snapshot: HudSnapshot,
    cfg: LeonidaConfig,
}

impl Scanner {
    fn new() -> Self {
        let mut scanner = vec![0; 0x5600];
        let mut active = vec![0; 0x2b0];
        let mut player = vec![0; 0xa48];
        put(&mut player, 0xa38, WAVE.to_le_bytes());
        put(&mut player, 0x1c8, 2_169_255u32.to_le_bytes());
        put(&mut active, 0x1c8, (player.as_ptr() as usize).to_le_bytes());
        put(&mut active, 0x214, 5u32.to_le_bytes());
        active[0x2ac] = 0x13;
        let entries = Box::new([active.as_ptr() as usize]);
        put(
            &mut scanner,
            0x258,
            (entries.as_ptr() as usize).to_le_bytes(),
        );
        put(&mut scanner, 0x260, 1u16.to_le_bytes());
        put(&mut scanner, 0x262, 4u16.to_le_bytes());
        let anchors = ResolvedAnchors {
            g_police_scanner: Some(scanner.as_ptr() as usize),
            fn_resolve_ped_handle: Some(resolve_ped as *const () as usize),
            fn_get_ped_wanted_level: Some(wanted_level as *const () as usize),
            ..Default::default()
        };
        Self {
            engine: LiveProbeEngine::new(anchors, PathBuf::new()),
            scanner,
            active,
            player,
            entries,
            snapshot: HudSnapshot::default(),
            cfg: LeonidaConfig::default(),
        }
    }

    fn tick(&mut self, stars: u64, db: Option<&SubtitleDatabase>, dt: f32) -> &PoliceHudState {
        self.engine.poll_police_scanner(
            &LocalTestHost::default(),
            Ped { a: stars, b: 1 },
            db,
            &self.cfg,
            &mut self.snapshot,
            dt,
            false,
        );
        &self.snapshot.police
    }
}

#[test]
fn playing_dispatch_survives_late_database_and_masks_the_stream_id() {
    let mut s = Scanner::new();
    let db = database();
    let waiting = s.tick(2, None, 0.08);
    assert!(!waiting.visible && waiting.card_alpha == 0.0 && !waiting.caption_visible);
    let live = s.tick(2, Some(&db), 0.08);
    assert!(live.caption_visible);
    assert_eq!(live.caption_translated, "调度");
    assert_eq!(live.location_text.as_deref(), Some("港口"));
    assert!(!s.tick(3, Some(&db), 3.1).caption_visible);
    put(&mut s.player, 0x1c8, 2_169_256u32.to_le_bytes());
    assert!(s.tick(3, Some(&db), 0.08).caption_visible);
}

#[test]
fn dispatch_cues_follow_their_own_timestamps_without_refreshing_tactics() {
    let mut s = Scanner::new();
    s.cfg.police.keep_intel_until_clear = false;
    s.cfg.police.fact_expire_sec = 1.0;
    let mut db = database();
    let cues = &mut db.police.tracks[0].cues;
    cues[0].start_sec = 0.35;
    cues[0].end_sec = 0.8;
    cues.push(SubtitleCue {
        start_sec: 1.35,
        end_sec: 1.9,
        translated: "第二句".into(),
        ..cues[0].clone()
    });
    let live = s.tick(2, Some(&db), 0.08);
    assert!(!live.caption_visible);
    assert_eq!(live.location_text.as_deref(), Some("港口"));
    assert_eq!(s.tick(2, None, 0.42).caption_translated, "调度");
    assert!(!s.tick(2, None, 0.48).caption_visible);
    let live = s.tick(2, None, 0.50);
    assert_eq!(live.caption_translated, "第二句");
    assert!(live.location_text.is_none());
    assert!(!s.tick(2, None, 0.7).caption_visible);
}

#[test]
fn the_last_report_survives_radio_silence_only_during_its_own_pursuit() {
    let mut s = Scanner::new();
    let db = database();
    assert!(s.tick(2, Some(&db), 0.08).caption_visible);
    put(&mut s.scanner, 0x260, 0u16.to_le_bytes());
    for dt in [20.1, 10.0, 15.0, 15.0, 240.0] {
        let quiet = s.tick(2, Some(&db), dt);
        assert!(quiet.visible && quiet.card_alpha > 0.0);
        assert_eq!(quiet.location_text.as_deref(), Some("港口"));
        assert!(!quiet.caption_visible && !quiet.major_event.visible);
    }
    assert!(s.snapshot.police.report_age_sec >= 300.0);
    assert!(!s.tick(0, Some(&db), 0.08).visible);
    let next = s.tick(3, Some(&db), 0.08);
    assert!(!next.visible && !next.has_dispatch_facts());
}

#[test]
fn preloading_finished_and_unreadable_entries_are_not_subtitles() {
    let mut s = Scanner::new();
    let db = database();
    for state in [3u32, 6] {
        put(&mut s.active, 0x214, state.to_le_bytes());
        assert!(!s.tick(1, Some(&db), 0.08).caption_visible);
    }
    put(&mut s.active, 0x214, 5u32.to_le_bytes());
    let entry = s.entries[0];
    s.entries[0] = usize::MAX;
    assert!(!s.tick(1, Some(&db), 0.08).caption_visible);
    s.entries[0] = entry;
    put(&mut s.scanner, 0x262, 0u16.to_le_bytes());
    assert!(!s.tick(1, Some(&db), 0.08).caption_visible);
    put(&mut s.scanner, 0x262, 4u16.to_le_bytes());
    assert!(s.tick(1, Some(&db), 0.08).caption_visible);
}

#[test]
fn clearing_stars_suppresses_the_old_clip_but_not_a_new_scanner_call() {
    let mut s = Scanner::new();
    s.cfg.police.caption_trigger = leonida_core::PoliceCaptionTrigger::Always;
    let db = database();
    assert!(s.tick(2, Some(&db), 0.08).caption_visible);
    assert!(!s.tick(0, Some(&db), 0.08).visible);
    assert!(!s.tick(0, Some(&db), 0.08).visible);
    put(&mut s.player, 0x1c8, 2_169_256u32.to_le_bytes());
    let new_call = s.tick(0, Some(&db), 0.08);
    assert!(new_call.visible && new_call.caption_visible);
    assert_eq!(new_call.card_alpha, 0.0);
    assert!(new_call.location_text.is_none());
    assert!(s.tick(0, Some(&db), 0.08).caption_visible);
    assert!(!s.tick(0, Some(&db), 3.1).visible);
}

#[test]
fn a_new_pursuit_does_not_restore_a_suppressed_clip() {
    let db = database();
    for disabled in [false, true] {
        let mut s = Scanner::new();
        assert!(s.tick(2, Some(&db), 0.08).caption_visible);
        if disabled {
            s.cfg.police.display = leonida_core::ChannelDisplayMode::Off;
        }
        assert!(!s.tick(0, Some(&db), 0.08).visible);
        s.cfg.police.display = leonida_core::ChannelDisplayMode::TargetOnly;
        let live = s.tick(1, Some(&db), 0.08);
        assert!(!live.visible && live.card_alpha == 0.0);
        assert!(!live.caption_visible && live.location_text.is_none());
        put(&mut s.player, 0x1c8, 2_169_256u32.to_le_bytes());
        assert!(s.tick(1, Some(&db), 0.08).caption_visible);
    }
}

#[test]
fn muted_local_fallback_advances_while_the_trigger_is_off() {
    let mut s = Scanner::new();
    let db = database();
    assert!(!s.tick(0, Some(&db), 0.08).visible);
    assert!(!s.tick(0, Some(&db), 3.0).visible);
    s.cfg.police.caption_trigger = leonida_core::PoliceCaptionTrigger::Always;
    assert!(!s.tick(0, Some(&db), 0.08).visible);
}

#[test]
fn gaining_stars_promotes_the_report_without_restarting_its_caption() {
    let mut s = Scanner::new();
    s.cfg.police.caption_trigger = leonida_core::PoliceCaptionTrigger::Always;
    let db = database();
    assert!(s.tick(0, Some(&db), 0.08).caption_visible);
    let live = s.tick(1, Some(&db), 1.6);
    assert!(live.caption_visible);
    assert_eq!(live.location_text.as_deref(), Some("港口"));
    assert!(!s.tick(1, Some(&db), 1.4).caption_visible);
}

#[test]
fn a_wave_flag_change_is_not_a_new_line() {
    let mut s = Scanner::new();
    let db = database();
    assert!(s.tick(1, Some(&db), 0.08).caption_visible);
    put(&mut s.player, 0xa38, (WAVE & 0x1fff_ffff).to_le_bytes());
    assert!(!s.tick(1, Some(&db), 3.1).caption_visible);
}

#[test]
fn late_loaded_database_does_not_resurrect_pre_clear_audio() {
    let mut s = Scanner::new();
    s.cfg.police.caption_trigger = leonida_core::PoliceCaptionTrigger::Always;
    let db = database();
    assert!(!s.tick(2, None, 0.08).visible);
    assert!(!s.tick(0, None, 0.08).visible);
    assert!(!s.tick(0, Some(&db), 0.08).visible);
    put(&mut s.player, 0x1c8, 2_169_256u32.to_le_bytes());
    assert!(s.tick(0, Some(&db), 0.08).caption_visible);
}

#[test]
fn a_new_dispatch_in_the_clear_frame_waits_for_the_next_poll() {
    let mut s = Scanner::new();
    s.cfg.police.caption_trigger = leonida_core::PoliceCaptionTrigger::Always;
    let db = database();
    assert!(s.tick(2, Some(&db), 0.08).caption_visible);
    put(&mut s.player, 0x1c8, 2_169_256u32.to_le_bytes());
    assert!(!s.tick(0, Some(&db), 0.08).visible);
    let hud = s.tick(0, Some(&db), 0.08);
    assert!(hud.caption_visible && hud.card_alpha == 0.0);
}

#[test]
fn only_the_current_playing_speech_phrase_can_publish_a_call() {
    let mut s = Scanner::new();
    let db = database();
    let mut report = vec![0; 0xb8];
    let mut sentence = vec![0; 0x94];
    let mut phrase = vec![0; 0x270];
    let reports = [report.as_ptr() as usize];
    let phrases = [0usize, phrase.as_ptr() as usize];
    put(&mut s.scanner, 0x260, 0u16.to_le_bytes());
    put(
        &mut s.scanner,
        0x5390,
        (reports.as_ptr() as usize).to_le_bytes(),
    );
    put(&mut s.scanner, 0x5398, 1u16.to_le_bytes());
    put(&mut s.scanner, 0x539a, 16u16.to_le_bytes());
    put(&mut report, 0x54, 5u32.to_le_bytes());
    put(
        &mut report,
        0x70,
        (sentence.as_ptr() as usize).to_le_bytes(),
    );
    put(
        &mut sentence,
        0x78,
        (phrases.as_ptr() as usize).to_le_bytes(),
    );
    put(&mut sentence, 0x80, 2u16.to_le_bytes());
    put(&mut sentence, 0x82, 16u16.to_le_bytes());
    put(&mut sentence, 0x8c, 1i32.to_le_bytes());
    put(&mut phrase, 0, 0x631d310usize.to_le_bytes());
    put(&mut phrase, 0x54, 5u32.to_le_bytes());
    put(&mut phrase, 0x2c, WAVE.to_le_bytes());
    put(
        &mut phrase,
        0x260,
        (s.active.as_ptr() as usize).to_le_bytes(),
    );
    s.engine.anchors.vt_scanner_speech_phrase = Some(0x631d310);
    for current in [-1i32, 0, 2] {
        put(&mut sentence, 0x88, current.to_le_bytes());
        assert!(!s.tick(2, Some(&db), 0.08).caption_visible);
    }
    put(&mut sentence, 0x88, 1i32.to_le_bytes());
    put(&mut phrase, 0, 0x631d3b0usize.to_le_bytes());
    assert!(!s.tick(2, Some(&db), 0.08).caption_visible);
    put(&mut phrase, 0, 0x631d310usize.to_le_bytes());
    put(&mut s.player, 0xa38, 0u32.to_le_bytes());
    assert!(!s.tick(2, Some(&db), 0.08).caption_visible);
    put(&mut s.player, 0xa38, WAVE.to_le_bytes());
    assert!(s.tick(2, Some(&db), 0.08).caption_visible);
    put(&mut s.scanner, 0x260, 1u16.to_le_bytes());
    put(&mut s.scanner, 0x5398, 0u16.to_le_bytes());
    assert!(!s.tick(2, Some(&db), 3.1).caption_visible);
}

#[test]
fn only_a_live_scanner_owned_speech_slot_is_used_as_fallback() {
    let mut s = Scanner::new();
    let mut db = database();
    db.police.tracks[0].ui_annotation = Some(r#"{ "ui_annotation": { "effects": [ { "target": "visual", "values": { "state": "lost" } } ] } }"#.into());
    let mut items = vec![0u8; 0x2c0 * 2];
    let mut flags = [0u32, 0x39_fffe];
    let mut pool = vec![0; 0x38];
    let slot = pool.as_ptr() as usize;
    s.engine.anchors.g_active_speech_pool_slot = Some(&slot as *const _ as usize);
    put(&mut s.scanner, 0x260, 0u16.to_le_bytes());
    items[0x2c0..0x2c0 + s.active.len()].copy_from_slice(&s.active);
    put(&mut pool, 0, (items.as_ptr() as usize).to_le_bytes());
    put(&mut pool, 8, 0x2c0u32.to_le_bytes());
    put(&mut pool, 12, 2u32.to_le_bytes());
    put(&mut pool, 16, 1u32.to_le_bytes());
    put(&mut pool, 0x28, (flags.as_ptr() as usize).to_le_bytes());
    put(&mut pool, 0x30, 0x1_ffffu32.to_le_bytes());
    let owner = s.scanner.as_ptr() as usize + 0x248;
    put(&mut items, 0x2c0 + 0x1a8, owner.to_le_bytes());
    assert!(!s.tick(3, Some(&db), 0.08).caption_visible);
    flags[1] = 0x39_ffff;
    put(&mut items, 0x2c0 + 0x1a8, 0usize.to_le_bytes());
    assert!(!s.tick(3, Some(&db), 0.08).caption_visible);
    let shared = s.scanner.as_ptr() as usize + 0x55c0;
    put(&mut items, 0x2c0 + 0x1a8, shared.to_le_bytes());
    assert!(!s.tick(3, Some(&db), 0.08).caption_visible);
    put(&mut items, 0x2c0 + 0x1a8, owner.to_le_bytes());
    let live = s.tick(3, Some(&db), 0.08);
    assert_eq!(live.visual_state, PoliceVisualState::VisualLost);
    assert!(live.caption_visible);
    let reports = [0usize];
    put(
        &mut s.scanner,
        0x5390,
        (reports.as_ptr() as usize).to_le_bytes(),
    );
    put(&mut s.scanner, 0x5398, 1u16.to_le_bytes());
    put(&mut s.scanner, 0x539a, 1u16.to_le_bytes());
    put(&mut s.player, 0x1c8, 2_169_256u32.to_le_bytes());
    assert!(!s.tick(0, Some(&db), 0.08).visible);
    assert!(!s.tick(0, Some(&db), 0.08).visible);
    assert!(!s.tick(2, Some(&db), 0.08).visible);
    std::hint::black_box(reports);
    std::hint::black_box(flags);
}

#[test]
fn only_a_registered_shared_voice_can_supply_a_zero_star_reply() {
    let mut s = Scanner::new();
    s.cfg.police.caption_trigger = leonida_core::PoliceCaptionTrigger::Always;
    let mut db = database();
    db.police.tracks[0].ui_annotation = None;
    assert!(!db.police.tracks[0].is_dispatch());
    put(&mut s.scanner, 0x260, 0u16.to_le_bytes());
    put(
        &mut s.scanner,
        0x55d0,
        (s.entries.as_ptr() as usize).to_le_bytes(),
    );
    put(&mut s.scanner, 0x55d8, 1u16.to_le_bytes());
    put(&mut s.scanner, 0x55da, 1u16.to_le_bytes());
    assert!(!s.tick(0, Some(&db), 0.08).caption_visible);
    let entries = [[0usize, 0, 0], [s.entries[0], 0, 0], [s.entries[0], 0, 1]];
    let data = entries.as_ptr() as usize;
    for (cap, count, ptr) in [
        (3u32, 0u32, data),
        (1, 3, data),
        (3, 3, 0),
        (3, 3, usize::MAX),
        (u32::MAX, u32::MAX, data),
    ] {
        put(&mut s.scanner, 0x53a0, cap.to_le_bytes());
        put(&mut s.scanner, 0x53a4, count.to_le_bytes());
        put(&mut s.scanner, 0x53a8, ptr.to_le_bytes());
        assert!(!s.tick(0, Some(&db), 0.08).caption_visible);
    }
    put(&mut s.scanner, 0x53a0, 3u32.to_le_bytes());
    put(&mut s.scanner, 0x53a4, 3u32.to_le_bytes());
    for state in [4u32, 6, 0] {
        put(&mut s.active, 0x214, state.to_le_bytes());
        assert!(!s.tick(0, Some(&db), 0.08).caption_visible);
    }
    put(&mut s.active, 0x214, 5u32.to_le_bytes());
    let hud = s.tick(0, Some(&db), 0.08);
    assert!(hud.caption_visible && !hud.has_dispatch_facts());
    std::hint::black_box(entries);
}

#[test]
fn speech_request_must_match_type_generation_bounds_and_wave() {
    let mut s = Scanner::new();
    let db = database();
    let strides = [608u32, 1600, 6];
    let sound_slot = 582u16;
    let request_slot = 15u16;
    let sound = sound_slot as usize * 608;
    let request = request_slot as usize * 1600;
    let generation = 0x6208 + sound_slot as usize * 4;
    let mut bucket = vec![0; 6 * 0x8ad0];
    let slot = bucket.as_ptr() as usize;
    let mut sounds = vec![0; 806 * 608];
    let mut requests = vec![0; 140 * 1600];
    s.engine.anchors.g_sound_pool_buckets_slot = Some(&slot as *const _ as usize);
    s.engine.anchors.g_sound_slot_stride = Some(strides.as_ptr() as usize);
    s.engine.anchors.vt_speech_sound = Some(0x65f93a0);
    put(&mut bucket, 0x8aa8, 806u16.to_le_bytes());
    put(&mut bucket, 0x8aae, 140u16.to_le_bytes());
    put(
        &mut bucket,
        0x8ab8,
        (sounds.as_ptr() as usize).to_le_bytes(),
    );
    put(
        &mut bucket,
        0x8ac0,
        (requests.as_ptr() as usize).to_le_bytes(),
    );
    put(&mut s.player, 0x1cc, sound_slot.to_le_bytes());
    put(&mut s.player, 0xa38, 0u32.to_le_bytes());
    put(&mut sounds, sound + 0xfe, [0x1a]);
    put(&mut sounds, sound + 0x114, 882u32.to_le_bytes());
    put(&mut sounds, sound + 0x118, 2940u32.to_le_bytes());
    put(&mut sounds, sound + 0x128, request_slot.to_le_bytes());
    put(&mut requests, request, WAVE.to_le_bytes());
    assert!(!s.tick(2, Some(&db), 0.08).caption_visible);
    put(&mut bucket, generation, 2_169_255u32.to_le_bytes());
    assert!(!s.tick(2, Some(&db), 0.08).caption_visible);
    put(&mut sounds, sound, 0x65f93a0usize.to_le_bytes());
    put(&mut bucket, 0x8aae, request_slot.to_le_bytes());
    assert!(!s.tick(2, Some(&db), 0.08).caption_visible);
    put(&mut bucket, 0x8aae, 140u16.to_le_bytes());
    put(&mut s.player, 0xa38, WAVE.to_le_bytes());
    for elapsed in [u32::MAX, 0, 0, 0] {
        put(&mut sounds, sound + 0x114, elapsed.to_le_bytes());
        let queued = s.tick(2, Some(&db), 1.6);
        assert!(!queued.visible && !queued.caption_visible);
        assert!(!queued.has_dispatch_facts());
    }
    put(&mut sounds, sound + 0x114, 882u32.to_le_bytes());
    put(&mut s.player, 0xa38, 0xdeadbeefu32.to_le_bytes());
    assert!(!s.tick(2, Some(&db), 0.08).caption_visible);
    put(&mut s.player, 0xa38, 0u32.to_le_bytes());
    assert!(s.tick(2, Some(&db), 0.08).caption_visible);
    assert!(s.tick(2, Some(&db), 2.1).caption_visible);
    put(&mut sounds, sound + 0x114, 2940u32.to_le_bytes());
    assert!(!s.tick(2, Some(&db), 0.08).caption_visible);
    put(&mut sounds, sound + 0x114, 882u32.to_le_bytes());
    put(&mut s.player, 0x1c8, 2_169_256u32.to_le_bytes());
    put(&mut bucket, generation, 2_169_256u32.to_le_bytes());
    put(&mut s.player, 0xa38, WAVE.to_le_bytes());
    put(&mut requests, request, (WAVE & 0x1fff_ffff).to_le_bytes());
    assert!(s.tick(2, Some(&db), 0.08).caption_visible);
}

#[test]
fn real_scanner_wave_lookup_and_hud() {
    let Some(root) = std::env::var_os("LEONIDASUB_TEST_DB_DIR") else {
        return;
    };
    let db = SubtitleDatabase {
        police: leonida_db::PoliceIndex::load(&PathBuf::from(root).join("police"), "zh-Hans")
            .unwrap(),
        ..Default::default()
    };
    assert!(db.police.loaded);
    let mut s = Scanner::new();
    let live = s.tick(2, Some(&db), 0.08);
    assert!(live.visible && live.caption_visible && live.card_alpha == 0.0);
    assert!(!live.caption_source.is_empty() && !live.caption_translated.is_empty());
    assert_eq!(live.visual_state, PoliceVisualState::None);
    assert!(!live.has_dispatch_facts() && !live.major_event.visible);
    let (_, track) = db.police.resolve_u32(WAVE).unwrap();
    assert_eq!(track.id, "audio_68c21000_0978ff02");
    assert_eq!(live.caption_translated, track.cues[0].translated);

    put(&mut s.player, 0xa38, 0x9ce7_0da3u32.to_le_bytes());
    let vehicle = s.tick(2, Some(&db), 0.08);
    assert!(vehicle.card_alpha > 0.0);
    assert!(vehicle.caption_translated.contains("肌肉车"));
    assert_eq!(vehicle.mobility_text.as_deref(), Some("驾车 · 肌肉车"));
    put(&mut s.player, 0xa38, 0x81ab_c8fcu32.to_le_bytes());
    assert_eq!(
        s.tick(2, Some(&db), 0.08).visual_state,
        PoliceVisualState::VisualLost
    );

    let shared = 0x8a57_1a11;
    assert!(db.police.resolve_dispatch(shared, None).is_none());
    assert!(db.police.resolve_dispatch(shared, Some(500)).is_none());
    assert_eq!(
        db.police.resolve_dispatch(shared, Some(4040)).unwrap().id,
        "audio_2912f000_0a571a11"
    );
    let mut s = Scanner::new();
    s.cfg.police.caption_trigger = leonida_core::PoliceCaptionTrigger::Always;
    put(&mut s.player, 0xa38, 0x8646_9336u32.to_le_bytes());
    assert!(!s.tick(0, Some(&db), 0.08).caption_visible);
    assert!(s.tick(0, Some(&db), 0.55).caption_visible);
}

#[test]
fn evasion_reads_active_stars_from_wanted_object_when_direct_level_is_zero() {
    #[repr(C)]
    struct FakeWantedObj {
        pad: [u8; 0x5F2C],
        stars: u32,
    }
    unsafe extern "win64" fn always_zero(_ped: *mut c_void) -> i32 {
        0
    }
    unsafe extern "win64" fn wanted_obj_from_ped(ped: *mut c_void) -> usize {
        (*ped.cast::<Entity>()).a as usize
    }

    let wanted_obj = Box::new(FakeWantedObj {
        pad: [0u8; 0x5F2C],
        stars: 2,
    });
    let mut s = Scanner::new();
    s.engine.anchors.fn_get_ped_wanted_level = Some(always_zero as *const () as usize);
    s.engine.anchors.fn_get_ped_wanted_object = Some(wanted_obj_from_ped as *const () as usize);
    s.engine.anchors.wanted_level_offset = Some(0x5F2C);

    let db = database();
    let live = s.tick(
        std::ptr::from_ref(wanted_obj.as_ref()) as usize as u64,
        Some(&db),
        0.08,
    );
    assert!(live.visible && live.caption_visible);
    assert_eq!(live.caption_translated, "调度");
}

#[test]
fn evasion_native_fallback_does_not_flap_between_250ms_polls() {
    struct EvasionScoreHost(LocalTestHost);

    impl RuntimeHost for EvasionScoreHost {
        fn game_base(&self) -> usize {
            self.0.game_base()
        }
        fn game_version(&self) -> u32 {
            self.0.game_version()
        }
        fn query_readable_region(&self, addr: usize) -> Option<(usize, usize)> {
            self.0.query_readable_region(addr)
        }
        unsafe fn read_bytes_raw(&self, addr: usize, dst: &mut [u8]) -> bool {
            self.0.read_bytes_raw(addr, dst)
        }
        fn native_exists(&self, hash: u64) -> bool {
            hash == natives::HASH_GET_WANTED_SCORE || self.0.native_exists(hash)
        }
        unsafe fn invoke_native(&self, hash: u64, args: &[u64], results: &mut [u64]) -> usize {
            if hash == natives::HASH_GET_WANTED_SCORE {
                if let Some(slot) = results.first_mut() {
                    *slot = 500;
                }
                return 1;
            }
            self.0.invoke_native(hash, args, results)
        }
        unsafe fn call_win64(&self, func_va: usize, args: &[u64]) -> Option<u64> {
            self.0.call_win64(func_va, args)
        }
    }

    unsafe extern "win64" fn always_zero(_ped: *mut c_void) -> i32 {
        0
    }

    let mut s = Scanner::new();
    s.engine.anchors.fn_get_ped_wanted_level = Some(always_zero as *const () as usize);
    s.engine.anchors.fn_get_ped_wanted_object = None;
    s.engine.anchors.wanted_level_offset = None;

    let host = EvasionScoreHost(LocalTestHost::default());
    let db = database();

    s.engine.poll_police_scanner(
        &host,
        Ped { a: 0, b: 1 },
        Some(&db),
        &s.cfg,
        &mut s.snapshot,
        0.08,
        false,
    );
    assert!(s.snapshot.police.visible && s.snapshot.police.caption_visible);
    assert_eq!(s.snapshot.police.location_text.as_deref(), Some("港口"));

    // Second tick within 250ms skips native poll; must keep wanted=1 and NOT wipe FSM.
    s.engine.poll_police_scanner(
        &host,
        Ped { a: 0, b: 1 },
        Some(&db),
        &s.cfg,
        &mut s.snapshot,
        0.08,
        false,
    );
    assert!(s.snapshot.police.visible && s.snapshot.police.caption_visible);
    assert_eq!(s.snapshot.police.location_text.as_deref(), Some("港口"));
}
