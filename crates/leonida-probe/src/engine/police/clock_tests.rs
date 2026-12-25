use super::*;
use crate::anchors::ResolvedAnchors;
use crate::host::mock::LocalTestHost;
use leonida_core::PoliceHudState;
use leonida_db::PoliceTrack;
use std::ffi::c_void;
use std::path::PathBuf;

const WAVE: u32 = 0xda40_09f9;
const DURATION: u32 = 1859;
const GENERATION: u32 = 100;
const STRIDE: usize = 608;
const REQUEST: usize = 1600;
const PED: usize = 0x200;
const CAR: usize = 0x700;
const FRONT: u64 = (2u64 << 32) | 300;
const SPATIAL: u64 = (3u64 << 32) | 301;

extern "win64" fn resolve_ped(ped: *const Entity) -> *mut c_void {
    unsafe { (*ped).b as *mut c_void }
}

unsafe extern "win64" fn wanted_level(ped: *mut c_void) -> i32 {
    ped.cast::<u64>().read_unaligned() as i32
}

fn put<const N: usize>(bytes: &mut [u8], offset: usize, value: [u8; N]) {
    bytes[offset..offset + N].copy_from_slice(&value);
}

fn cue(text: &str, start_sec: f32, end_sec: f32) -> SubtitleCue {
    SubtitleCue {
        source: text.into(),
        translated: text.into(),
        start_sec,
        end_sec,
        speaker: Some("Central/heli dispatch".into()),
    }
}

struct Rig {
    engine: LiveProbeEngine,
    ped: Vec<u8>,
    db: SubtitleDatabase,
    cfg: LeonidaConfig,
    scanner: Vec<u8>,
    players: Vec<u8>,
    sounds: Vec<u8>,
    bucket: Vec<u8>,
    requests: Vec<u8>,
    active: Vec<u8>,
    _header: Vec<u8>,
}

struct Mixer {
    globals: Vec<u8>,
    manager: Vec<u8>,
    records: Vec<u8>,
}

impl Mixer {
    fn attach(r: &mut Rig) -> Self {
        let mut globals = vec![0; 0x4500];
        let mut manager = vec![0; 32];
        let mut records = vec![0; 3 * 0x820];
        put(&mut globals, 0, (manager.as_ptr() as usize).to_le_bytes());
        put(&mut globals, 8, 2i16.to_le_bytes());
        put(&mut globals, 10, 1i16.to_le_bytes());
        put(&mut manager, 0x14, 3u32.to_le_bytes());
        put(
            &mut manager,
            0x18,
            (records.as_ptr() as usize).to_le_bytes(),
        );
        for i in 0..3 {
            put(&mut records, i * 0x820 + 0x7d4, (i as u32).to_le_bytes());
        }
        let p = globals.as_ptr() as usize;
        r.engine.anchors.g_radio_clock_mgr_slot = Some(p);
        r.engine.anchors.g_scanner_fe = Some(p + 8);
        r.engine.anchors.g_scanner_pos = Some(p + 10);
        r.engine.anchors.g_scanner_ped_pool_slot = Some(p + 16);
        r.engine.anchors.g_scanner_vehicle_pool_slot = Some(p + 24);
        r.engine.anchors.g_ped_components = Some(p + 32);
        r.engine.anchors.g_scanner_listeners = Some(p + 0x2000);
        put(&mut globals, 0x2030 + 0x1080, 1f32.to_le_bytes());
        put(&mut globals, 0x2030 + 0x280, 1u32.to_le_bytes());
        put(&mut r.ped, 0x9c, 0x60000u32.to_le_bytes());
        put(&mut globals, 32, 0x48u32.to_le_bytes());
        put(&mut globals, 32 + 0xc, (p + 0xc00).to_le_bytes());
        put(&mut globals, 32 + 0x1c, (p + 0xd00).to_le_bytes());
        put(&mut globals, 0xd00 + 0x470, (p + 0x1300).to_le_bytes());
        put(&mut globals, 0xd00 + 0x478, 0x900usize.to_le_bytes());
        globals[0x1310] = 0x20;
        put(&mut globals, 0x1b98, (p + CAR + 0x200).to_le_bytes());
        for (slot, member) in [(16, PED), (24, CAR)] {
            let pool = member - 0x80;
            put(&mut globals, slot, (p + pool).to_le_bytes());
            put(&mut globals, pool, (p + member).to_le_bytes());
            put(&mut globals, pool + 8, 0xa8u32.to_le_bytes());
            put(&mut globals, pool + 12, 1u32.to_le_bytes());
            put(&mut globals, pool + 16, 1u32.to_le_bytes());
            put(&mut globals, pool + 0x28, (p + pool + 0x40).to_le_bytes());
            put(&mut globals, pool + 0x30, 0xffffffu32.to_le_bytes());
            put(&mut globals, pool + 0x40, 0x1ffffffu32.to_le_bytes());
            put(
                &mut globals,
                member + 0x40,
                (p + member + 0x100).to_le_bytes(),
            );
            put(
                &mut globals,
                member + 0x48,
                (p + member + 0x180).to_le_bytes(),
            );
            put(
                &mut globals,
                member + 0x70,
                (p + member + 0x200).to_le_bytes(),
            );
            put(
                &mut globals,
                member + 0x88,
                (p + member + 0x300).to_le_bytes(),
            );
            globals[member + 0x19e] = 8;
            put(&mut globals, member + 0x314, 40f32.to_le_bytes());
        }
        for (i, handle) in [(2, FRONT), (3, SPATIAL)] {
            put(&mut r.bucket, 0x6208 + i * 4, (handle as u32).to_le_bytes());
            put(&mut r.sounds, STRIDE * i + 0xd4, (i as u16).to_le_bytes());
            r.requests[REQUEST * i + 0x63a] = 1;
        }
        Self {
            globals,
            manager,
            records,
        }
    }

    fn receivers(&mut self, fe: i32, pos: i32) {
        put(
            &mut self.globals,
            CAR + 0x80,
            (if fe > 0 { FRONT } else { 0 }).to_le_bytes(),
        );
        put(
            &mut self.globals,
            PED + 0x78,
            (if pos > 0 { SPATIAL } else { 0 }).to_le_bytes(),
        );
        put(&mut self.records, 2 * 0x820 + 0x7e0, fe.to_le_bytes());
        put(&mut self.records, 0x820 + 0x7e0, pos.to_le_bytes());
    }
}

#[test]
fn a_permanent_frontend_reference_on_foot_never_admits_background_dispatch() {
    let mut r = Rig::new();
    let mut m = Mixer::attach(&mut r);
    m.receivers(1, 0);
    m.globals[0x1310] = 0;
    for (index, ms) in [50, 30, 54].into_iter().enumerate() {
        let generation = GENERATION + index as u32;
        put(&mut r.players, 0x1c8, generation.to_le_bytes());
        put(&mut r.bucket, 0x6208, generation.to_le_bytes());
        put(
            &mut m.globals,
            CAR + 0x80,
            (if index == 2 { FRONT } else { 0 }).to_le_bytes(),
        );
        if index == 1 {
            put(
                &mut m.globals,
                PED + 0x70,
                (r.ped.as_ptr() as usize).to_le_bytes(),
            );
            put(&mut m.globals, PED + 0x80, FRONT.to_le_bytes());
        }
        assert!(!r.tick(0, ms, 0.08).visible);
        let rx = r
            .engine
            .police_playback
            .last_status
            .as_ref()
            .unwrap()
            .reception;
        assert_eq!(rx.receiver, Receiver::Silent);
        assert_eq!(
            rx.reason,
            ["no_emitter", "ped_fe_only", "other_vehicle"][index]
        );
        if index == 1 {
            assert!(rx.diagnostics().contains("local_fe=1 raw_local_fe=1"));
        }
        for pos in (100..1800).step_by(80) {
            assert!(!r.tick(0, pos, 0.08).visible);
        }
    }
    m.globals[0x1310] = 0x20;
    put(&mut m.globals, 0x1b98, 1usize.to_le_bytes());
    assert!(!r.tick(0, 1750, 0.08).visible);
    let car = m.globals.as_ptr() as usize + CAR + 0x200;
    put(&mut m.globals, 0x1b98, car.to_le_bytes());
    assert!(r.tick(0, 1800, 0.08).caption_visible);
}

#[test]
fn a_missing_player_blocks_only_frontend_and_wanted_reads_do_not_own_the_pointer() {
    let mut r = Rig::new();
    let mut m = Mixer::attach(&mut r);
    m.receivers(1, 0);
    let resolver = r.engine.anchors.fn_resolve_ped_handle.take();
    assert!(!r.tick(0, 100, 0.08).visible);
    assert_eq!(
        r.engine
            .police_playback
            .last_status
            .as_ref()
            .unwrap()
            .reception
            .reason,
        "no_player"
    );
    m.receivers(1, 1);
    assert!(r.tick(0, 200, 0.08).caption_visible);
    m.receivers(1, 0);
    assert!(!r.tick(0, 300, 0.08).visible);
    r.engine.anchors.fn_resolve_ped_handle = resolver;
    r.engine.anchors.fn_get_ped_wanted_level = None;
    assert!(r.tick(0, 400, 0.08).caption_visible);
    put(&mut m.globals, 0x1b98, 1usize.to_le_bytes());
    assert!(!r.tick(0, 500, 0.08).visible);
    r.engine.anchors.fn_resolve_ped_handle = None;
    r.engine.last_wanted_level = 2;
    put(&mut r.players, 0x1c8, (GENERATION + 1).to_le_bytes());
    put(&mut r.bucket, 0x6208, (GENERATION + 1).to_le_bytes());
    let pursuit = r.tick(2, 600, 0.08);
    assert!(pursuit.caption_visible && pursuit.has_dispatch_facts());
}

#[test]
fn spatial_scanner_uses_the_closest_active_listener_and_the_emitters_own_range() {
    let mut r = Rig::new();
    let mut m = Mixer::attach(&mut r);
    m.receivers(1, 1);
    m.globals[0x1310] = 0;
    put(&mut m.globals, PED + 0x27c, 1i16.to_le_bytes());
    put(&mut m.globals, PED + 0x270, 8f32.to_le_bytes());
    assert!(r.tick(0, 100, 0.08).caption_visible);
    put(&mut m.globals, PED + 0x270, 8.1f32.to_le_bytes());
    assert!(!r.tick(0, 200, 0.08).caption_visible);
    let rx = r
        .engine
        .police_playback
        .last_status
        .as_ref()
        .unwrap()
        .reception;
    assert!(rx.diagnostics().contains("reason=out_of_range"));
    put(&mut m.globals, 0x2030 + 0x10b0 + 0x280, 2u32.to_le_bytes());
    put(&mut m.globals, 0x2030 + 0x10b0 + 0x230, 30f32.to_le_bytes());
    assert!(!r.tick(0, 300, 0.08).caption_visible);
    put(&mut m.globals, 0x2030 + 0x10b0 + 0x1080, 1f32.to_le_bytes());
    assert!(r.tick(0, 400, 0.08).caption_visible);
    put(&mut m.globals, PED + 0x78, 0u64.to_le_bytes());
    put(&mut m.globals, CAR + 0x78, SPATIAL.to_le_bytes());
    assert!(r.tick(0, 450, 0.08).caption_visible);
    r.engine.anchors.g_scanner_listeners = None;
    assert!(!r.tick(0, 500, 0.08).caption_visible);
}

#[test]
fn a_released_muted_or_unreadable_emitter_cannot_open_auto_or_block_a_new_pursuit() {
    for case in 0..14 {
        let mut r = Rig::new();
        let mut m = Mixer::attach(&mut r);
        m.receivers(1, 0);
        let req = REQUEST * 2 + 0x63a;
        match case {
            0 => r.requests[req] = 5,
            1 => r.requests[req] = 0x21,
            2 => r.requests[req] = 0,
            3 => put(&mut m.globals, CAR + 0x304, (-300f32).to_le_bytes()),
            4 => put(&mut m.globals, CAR + 0x304, f32::NAN.to_le_bytes()),
            5 => m.globals[CAR + 0x19e] = 0,
            6 => put(&mut r.bucket, 0x6210, 0u32.to_le_bytes()),
            7 => put(&mut m.globals, CAR - 0x40, 0u32.to_le_bytes()),
            8 => put(&mut m.globals, CAR + 0x88, usize::MAX.to_le_bytes()),
            9 => r.engine.anchors.g_scanner_vehicle_pool_slot = None,
            10 => r.engine.anchors.g_ped_components = None,
            11 => put(&mut r.sounds, STRIDE * 2 + 0xd4, u16::MAX.to_le_bytes()),
            12 => r.sounds[STRIDE * 2 + 0x7e] = 0xff,
            _ => put(&mut m.globals, CAR - 0x80 + 8, 0x90u32.to_le_bytes()),
        }
        assert!(!r.tick(0, 100, 0.08).visible, "case {case}");
        put(&mut r.players, 0x1c8, (GENERATION + 1).to_le_bytes());
        put(&mut r.bucket, 0x6208, (GENERATION + 1).to_le_bytes());
        let pursuit = r.tick(2, 300, 0.08);
        assert!(
            pursuit.caption_visible && pursuit.has_dispatch_facts(),
            "case {case}"
        );
    }
    let mut r = Rig::new();
    let mut m = Mixer::attach(&mut r);
    m.receivers(1, 0);
    put(
        &mut m.globals,
        CAR + 0x80,
        (FRONT | (1 << 52)).to_le_bytes(),
    );
    assert!(!r.tick(0, 100, 0.08).caption_visible);
    put(&mut r.bucket, 0x7610, (FRONT as u32).to_le_bytes());
    assert!(r.tick(0, 200, 0.08).caption_visible);
}

#[test]
fn auto_follows_receivers_during_a_call_and_never_grants_ambient_intel() {
    let mut r = Rig::new();
    let mut mixer = Mixer::attach(&mut r);
    r.db.police.tracks[0].cues = vec![cue("First", 0.0, 0.25), cue("Later", 0.45, 1.6)];
    assert!(!r.tick(0, 130, 0.08).visible);
    mixer.receivers(0, 2);
    let near = r.tick(0, 520, 0.08);
    assert_eq!(near.caption_source, "Later");
    assert!(near.caption_visible && !near.has_dispatch_facts());
    mixer.receivers(0, 0);
    assert!(!r.tick(0, 520, 0.08).visible);
    mixer.receivers(1, 0);
    assert_eq!(r.tick(0, 520, 0.08).caption_source, "Later");
    mixer.receivers(0, 0);
    assert!(!r.tick(0, 600, 0.08).visible);
    mixer.receivers(1, 1);
    assert_eq!(r.tick(0, 740, 0.08).caption_source, "Later");
    mixer.receivers(1, 0);
    assert!(r.tick(0, 900, 0.08).caption_visible);
    r.cfg.police.caption_trigger = PoliceCaptionTrigger::WantedOnly;
    assert!(!r.tick(0, 970, 0.08).visible);
    mixer.receivers(0, 0);
    r.cfg.police.caption_trigger = PoliceCaptionTrigger::Always;
    assert_eq!(r.tick(0, 1010, 0.08).caption_source, "Later");
    r.cfg.police.caption_trigger = PoliceCaptionTrigger::Auto;
    assert!(!r.tick(0, 1190, 0.08).visible);
    mixer.receivers(1, 0);
    let wanted = r.tick(1, 1240, 0.08);
    assert!(wanted.caption_visible && wanted.has_dispatch_facts());
    mixer.receivers(0, 0);
    assert!(r.tick(1, 1320, 0.08).caption_visible);
    assert!(!r.tick(0, 1400, 0.08).visible);
}

#[test]
fn a_waiting_sample_with_a_receiver_does_not_promote_old_silent_speech() {
    let mut r = Rig::new();
    let mut mixer = Mixer::attach(&mut r);
    assert!(!r.tick(0, 200, 0.08).visible);
    mixer.receivers(1, 0);
    assert!(!r.tick(0, 0, 0.08).visible);
    mixer.receivers(0, 0);
    assert!(!r.tick(2, 420, 0.08).visible);
}

#[test]
fn broken_mixer_or_unrelated_submix_never_enables_zero_star_captions() {
    for case in 0..10 {
        let mut r = Rig::new();
        let mut mixer = Mixer::attach(&mut r);
        mixer.receivers(1, 1);
        match case {
            0 => r.engine.anchors.g_scanner_fe = None,
            1 => r.engine.anchors.g_scanner_pos = None,
            2 => put(&mut mixer.globals, 8, (-1i16).to_le_bytes()),
            3 => put(&mut mixer.globals, 10, 2i16.to_le_bytes()),
            4 => put(&mut mixer.manager, 0x14, 2u32.to_le_bytes()),
            5 => put(&mut mixer.manager, 0x18, usize::MAX.to_le_bytes()),
            6 => put(&mut mixer.globals, 0, 0usize.to_le_bytes()),
            7 => put(&mut mixer.records, 0x820 + 0x7d4, 0u32.to_le_bytes()),
            8 => mixer.receivers(-1, 0),
            _ => {
                mixer.receivers(0, 0);
                put(&mut mixer.records, 0x7e0, 1i32.to_le_bytes());
            }
        }
        assert!(!r.tick(0, 0, 0.08).visible);
        assert!(r.tick(2, 150, 0.08).caption_visible);
        assert!(!r.tick(0, 300, 0.08).visible, "case {case}");
        put(&mut r.players, 0x1c8, (GENERATION + 1).to_le_bytes());
        put(&mut r.bucket, 0x6208, (GENERATION + 1).to_le_bytes());
        assert!(!r.tick(0, 410, 0.08).visible, "case {case}");
    }
}

impl Rig {
    fn new() -> Self {
        let mut db = SubtitleDatabase::default();
        db.police.loaded = true;
        let mut scanner = vec![0; 0x5600];
        let mut active = vec![0; 2 * 0x2c0];
        let mut players = vec![0; 2 * 0xa48];
        let mut sounds = vec![0; 4 * STRIDE];
        let mut requests = vec![0; 4 * REQUEST];
        let mut bucket = vec![0; 0x8ad0];
        let mut header = vec![0; 32];
        put(&mut header, 0, (bucket.as_ptr() as usize).to_le_bytes());
        put(&mut header, 8, (STRIDE as u32).to_le_bytes());
        put(&mut header, 12, (REQUEST as u32).to_le_bytes());
        put(&mut header, 16, 1u32.to_le_bytes());
        put(&mut bucket, 0x8aa8, 4u16.to_le_bytes());
        put(&mut bucket, 0x8aae, 4u16.to_le_bytes());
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
        let scanner_base = scanner.as_ptr() as usize;
        for (i, (text, place)) in [("First", "Pier"), ("Other", "Airport")]
            .into_iter()
            .enumerate()
        {
            let wave = WAVE + i as u32;
            db.police.by_stream_id.insert(wave & 0x1fff_ffff, i);
            db.police.tracks.push(PoliceTrack {
                n: i as i64,
                id: text.into(),
                title: text.into(),
                duration_sec: 1.859,
                cues: vec![cue(text, 0.0, 1.859)],
                ui_annotation: Some(format!(r#"{{"location":"{place}"}}"#)),
            });
            let voice = i * 0x2c0;
            let player = i * 0xa48;
            let slot = i * STRIDE;
            let entry = 0x1000 + i * 8;
            put(
                &mut scanner,
                entry,
                (active.as_ptr() as usize + voice).to_le_bytes(),
            );
            put(
                &mut active,
                voice + 0x1c8,
                (players.as_ptr() as usize + player).to_le_bytes(),
            );
            put(&mut active, voice + 0x214, 5u32.to_le_bytes());
            put(&mut players, player + 0xa38, wave.to_le_bytes());
            put(&mut players, player + 0x1c8, GENERATION.to_le_bytes());
            put(&mut players, player + 0x1cc, (i as u16).to_le_bytes());
            put(&mut bucket, 0x6208 + 4 * i, GENERATION.to_le_bytes());
            put(&mut sounds, slot, 0x65f93a0usize.to_le_bytes());
            sounds[slot + 0xfe] = 0x1a;
            put(&mut sounds, slot + 0x118, DURATION.to_le_bytes());
            put(&mut sounds, slot + 0x128, (i as u16).to_le_bytes());
            put(&mut requests, i * REQUEST, wave.to_le_bytes());
        }
        put(&mut scanner, 0x258, (scanner_base + 0x1000).to_le_bytes());
        put(&mut scanner, 0x260, 1u16.to_le_bytes());
        put(&mut scanner, 0x262, 2u16.to_le_bytes());
        let anchors = ResolvedAnchors {
            g_police_scanner: Some(scanner_base),
            fn_resolve_ped_handle: Some(resolve_ped as *const () as usize),
            fn_get_ped_wanted_level: Some(wanted_level as *const () as usize),
            g_sound_pool_buckets_slot: Some(header.as_ptr() as usize),
            g_sound_slot_stride: Some(header.as_ptr() as usize + 8),
            vt_speech_sound: Some(0x65f93a0),
            ..Default::default()
        };
        Self {
            engine: LiveProbeEngine::new(anchors, PathBuf::new()),
            ped: vec![0; 0xa0],
            db,
            cfg: LeonidaConfig::default(),
            scanner,
            players,
            sounds,
            bucket,
            requests,
            active,
            _header: header,
        }
    }

    fn tick(&mut self, wanted: u64, ms: u32, delta: f32) -> PoliceHudState {
        put(&mut self.sounds, 0x114, ms.to_le_bytes());
        put(&mut self.ped, 0, wanted.to_le_bytes());
        let mut snap = HudSnapshot::default();
        self.engine.poll_police_scanner(
            &LocalTestHost::default(),
            Ped {
                a: wanted,
                b: self.ped.as_ptr() as u64,
            },
            Some(&self.db),
            &self.cfg,
            &mut snap,
            delta,
            false,
        );
        snap.police
    }
}

fn measure_poll(label: &str, mut sample: impl FnMut()) {
    let mut batches = [0u128; 100];
    for batch in &mut batches {
        let start = Instant::now();
        for _ in 0..100 {
            sample();
        }
        *batch = start.elapsed().as_nanos() / 100;
    }
    batches.sort_unstable();
    println!(
        "{label} ns/poll median={} p95={} (100 batches of 100)",
        batches[49], batches[94]
    );
}

#[test]
fn scanner_poll_cost() {
    use std::hint::black_box;
    let mut r = Rig::new();
    let mut mixer = Mixer::attach(&mut r);
    for (fe, pos, expected) in [
        (0, 0, Receiver::Silent),
        (0, 3, Receiver::Positional),
        (1, 1, Receiver::Frontend),
    ] {
        mixer.receivers(fe, pos);
        measure_poll(&format!("receiver={}", expected.label()), || {
            assert_eq!(
                scanner_receiver(
                    &LocalTestHost::default(),
                    black_box(&r.engine.anchors),
                    r.ped.as_ptr() as usize
                )
                .receiver,
                expected
            );
        });
    }
    for (label, stars, pos, registered) in [
        ("scanner silent", 0, 0, false),
        ("scanner pos", 0, 1, false),
        ("scanner wanted", 2, 0, false),
        ("one-shot wanted", 2, 0, true),
    ] {
        let mut r = Rig::new();
        let mut mixer = Mixer::attach(&mut r);
        mixer.receivers(0, pos);
        let entries = [[r.active.as_ptr() as usize, 0, 0]];
        if registered {
            put(&mut r.scanner, 0x260, 0u16.to_le_bytes());
            put(&mut r.scanner, 0x53a0, 1u32.to_le_bytes());
            put(&mut r.scanner, 0x53a4, 1u32.to_le_bytes());
            put(
                &mut r.scanner,
                0x53a8,
                (entries.as_ptr() as usize).to_le_bytes(),
            );
        }
        let first = r.tick(stars, 150, 0.08);
        assert_eq!(first.caption_visible, stars > 0 || pos > 0);
        assert_eq!(first.has_dispatch_facts(), stars > 0);
        measure_poll(label, || {
            black_box(r.tick(stars, 150, 0.08));
        });
        black_box((mixer, entries));
    }
    let mut r = Rig::new();
    let mut mixer = Mixer::attach(&mut r);
    mixer.receivers(1, 1);
    mixer.globals[0x1310] = 0;
    let mut members = vec![0u8; 128 * 0xa8];
    let mut flags = [0u32; 128];
    for i in (7..128).step_by(8) {
        flags[i] = 0x1ffffff;
        members[i * 0xa8..(i + 1) * 0xa8].copy_from_slice(&mixer.globals[PED..PED + 0xa8]);
        if i != 127 {
            put(&mut members, i * 0xa8 + 0x78, 0u64.to_le_bytes());
        }
    }
    let pool = PED - 0x80;
    put(
        &mut mixer.globals,
        pool,
        (members.as_ptr() as usize).to_le_bytes(),
    );
    put(&mut mixer.globals, pool + 12, 128u32.to_le_bytes());
    put(&mut mixer.globals, pool + 16, 16u32.to_le_bytes());
    put(
        &mut mixer.globals,
        pool + 0x28,
        (flags.as_ptr() as usize).to_le_bytes(),
    );
    assert!(r.tick(0, 150, 0.08).caption_visible);
    measure_poll("scanner 16 peds + other car", || {
        black_box(r.tick(0, 150, 0.08));
    });
    black_box((mixer, members, flags));
}

#[test]
fn simultaneous_dispatch_metadata_is_independent_of_the_selected_caption() {
    let mut r = Rig::new();
    put(&mut r.scanner, 0x260, 2u16.to_le_bytes());
    put(&mut r.sounds, STRIDE + 0x114, 210u32.to_le_bytes());
    r.db.police.tracks[1].ui_annotation = Some(r#"{"effects":[{"target":"deployment","values":{"unit":"A","stage":"on_scene","instanceScope":"named_unit"}}]}"#.into());
    let first = r.tick(2, 110, 0.08);
    assert_eq!(first.caption_source, "First");
    assert_eq!(first.location_text.as_deref(), Some("Pier"));
    assert_eq!(first.deployments.len(), 1);
    let next = r.tick(2, 350, 0.24);
    assert!(next.deployments[0].age_sec > 0.2);
}

#[test]
fn ambient_dispatch_cannot_enter_a_new_pursuit() {
    let mut r = Rig::new();
    for (stars, elapsed) in [(0, 0), (0, 54), (0, 310), (1, 530)] {
        let state = r.tick(stars, elapsed, 0.08);
        assert!(!state.visible && !state.caption_visible);
        assert!(state.caption_source.is_empty() && !state.has_dispatch_facts());
    }
}

#[test]
fn clearing_stars_keeps_the_playing_call_but_immediately_drops_the_board() {
    let mut r = Rig::new();
    let mut mixer = Mixer::attach(&mut r);
    mixer.receivers(1, 0);
    let active = r.tick(2, 100, 0.08);
    assert!(active.caption_visible && active.has_dispatch_facts());
    for elapsed in [180, 410] {
        let tail = r.tick(0, elapsed, 0.08);
        assert_eq!(tail.caption_source, "First");
        assert!(tail.caption_visible && !tail.has_dispatch_facts());
        assert_eq!(tail.card_alpha, 0.0);
    }
    assert!(!r.tick(0, DURATION, 0.08).visible);
}

#[test]
fn speech_queued_at_zero_stars_can_start_during_a_pursuit() {
    let mut r = Rig::new();
    assert!(!r.tick(0, 0, 0.08).visible);
    let state = r.tick(1, 54, 0.08);
    assert_eq!(state.caption_source, "First");
    assert_eq!(state.location_text.as_deref(), Some("Pier"));
}

#[test]
fn opted_in_ambient_call_waits_for_playback_after_clear() {
    let mut r = Rig::new();
    r.cfg.police.caption_trigger = leonida_core::PoliceCaptionTrigger::Always;
    for elapsed in [0, u32::MAX, 0] {
        let snap = r.tick(2, elapsed, 2.5);
        assert!(!snap.visible && snap.location_text.is_none());
    }
    assert!(!r.tick(0, 0, 0.08).visible);
    let live = r.tick(0, 30, 0.08);
    assert_eq!(live.caption_source, "First");
    assert!(live.location_text.is_none());
    assert!(!r.tick(0, DURATION, 0.08).caption_visible);
}

#[test]
fn stalled_audio_holds_only_the_current_cue_and_never_refreshes_facts() {
    let mut r = Rig::new();
    r.cfg.police.keep_intel_until_clear = false;
    r.cfg.police.fact_expire_sec = 1.0;
    let live = r.tick(2, 150, 0.08);
    assert_eq!(live.caption_source, "First");
    assert_eq!(live.location_text.as_deref(), Some("Pier"));
    let stalled = r.tick(2, 150, 5.3);
    assert!(stalled.caption_visible && stalled.location_text.is_none());
    assert!(!r.tick(2, DURATION, 0.02).caption_visible);
}

#[test]
fn joining_and_seeking_use_sound_time_including_gaps_and_short_cues() {
    let mut r = Rig::new();
    r.db.police.tracks[0].cues = vec![
        cue("One", 0.0, 0.25),
        cue("Two", 0.45, 0.94),
        cue("Three", 1.2, 1.7),
    ];
    assert_eq!(r.tick(2, 520, 4.0).caption_source, "Two");
    assert!(!r.tick(2, 1120, 0.02).caption_visible);
    assert_eq!(r.tick(2, 1300, 0.02).caption_source, "Three");
    assert!(!r.tick(2, 1800, 0.02).caption_visible);
    let mut short = Rig::new();
    short.cfg.police.caption_trigger = leonida_core::PoliceCaptionTrigger::Always;
    short.db.police.tracks[0].duration_sec = 0.045;
    short.db.police.tracks[0].cues[0].end_sec = 0.045;
    put(&mut short.sounds, 0x118, 45u32.to_le_bytes());
    assert!(short.tick(0, 1, 0.08).caption_visible);
    assert!(!short.tick(0, 45, 0.01).caption_visible);
}

#[test]
fn stale_generation_waits_and_an_intermittent_read_does_not_reapply_facts() {
    let mut r = Rig::new();
    r.cfg.police.keep_intel_until_clear = false;
    r.cfg.police.fact_expire_sec = 1.0;
    put(&mut r.bucket, 0x6208, (GENERATION - 1).to_le_bytes());
    assert!(!r.tick(2, 640, 0.08).visible);
    put(&mut r.bucket, 0x6208, GENERATION.to_le_bytes());
    assert_eq!(r.tick(2, 720, 0.08).location_text.as_deref(), Some("Pier"));
    r.sounds[0xfe] = 0;
    assert!(r.tick(2, 820, 0.10).caption_visible);
    r.sounds[0xfe] = 0x1a;
    let resumed = r.tick(2, 830, 0.94);
    assert!(resumed.caption_visible && resumed.location_text.is_none());
}

#[test]
fn an_audible_second_source_wins_over_a_queued_or_finished_first() {
    let mut r = Rig::new();
    put(&mut r.scanner, 0x260, 2u16.to_le_bytes());
    put(&mut r.sounds, STRIDE + 0x114, 126u32.to_le_bytes());
    let live = r.tick(2, 0, 0.08);
    assert_eq!(live.caption_source, "Other");
    assert_eq!(live.location_text.as_deref(), Some("Airport"));
    assert_eq!(r.tick(2, DURATION, 0.08).caption_source, "Other");
}

#[test]
fn valid_secondary_handle_reuse_is_a_new_call_even_when_the_primary_is_unchanged() {
    let mut r = Rig::new();
    r.cfg.police.caption_trigger = leonida_core::PoliceCaptionTrigger::Always;
    put(&mut r.players, 0x1c8, 0u64.to_le_bytes());
    put(&mut r.players, 8, GENERATION.to_le_bytes());
    assert!(r.tick(2, 820, 0.08).caption_visible);
    assert!(r.tick(0, 960, 0.08).caption_visible);
    put(&mut r.players, 8, (GENERATION + 1).to_le_bytes());
    put(&mut r.bucket, 0x6208, (GENERATION + 1).to_le_bytes());
    assert!(r.tick(0, 50, 0.08).caption_visible);
}

#[test]
fn invalid_wanted_read_is_not_a_clear_or_a_new_pursuit() {
    let mut r = Rig::new();
    assert_eq!(r.tick(2, 80, 0.08).wanted_level, 2);
    for invalid in [u64::MAX, 13] {
        let snap = r.tick(invalid, 180, 0.08);
        assert_eq!(snap.wanted_level, 2);
        assert_eq!(snap.location_text.as_deref(), Some("Pier"));
        assert!(snap.caption_visible);
    }
    let cleared = r.tick(0, 240, 0.08);
    assert!(!cleared.caption_visible && !cleared.has_dispatch_facts());
}

#[test]
fn a_recycled_active_slot_drops_the_old_caption_before_the_new_call_starts() {
    let mut r = Rig::new();
    assert_eq!(r.tick(2, 160, 0.08).caption_source, "First");
    put(&mut r.players, 0xa38, (WAVE + 1).to_le_bytes());
    put(&mut r.requests, 0, (WAVE + 1).to_le_bytes());
    put(&mut r.players, 0x1c8, (GENERATION + 1).to_le_bytes());
    put(&mut r.bucket, 0x6208, (GENERATION + 1).to_le_bytes());
    let waiting = r.tick(2, 0, 0.08);
    assert!(!waiting.caption_visible);
    assert_eq!(waiting.location_text.as_deref(), Some("Pier"));
    assert_eq!(r.tick(2, 70, 0.08).caption_source, "Other");
}

#[test]
fn cue_end_bounds_a_clock_without_sound_or_track_duration() {
    let mut r = Rig::new();
    r.cfg.police.caption_trigger = leonida_core::PoliceCaptionTrigger::Always;
    put(&mut r.sounds, 0x118, u32::MAX.to_le_bytes());
    r.db.police.tracks[0].duration_sec = 0.0;
    assert_eq!(r.tick(0, 140, 0.08).caption_source, "First");
    assert!(!r.tick(0, DURATION, 0.08).caption_visible);
}

#[test]
fn a_registered_reply_cannot_escape_a_duration_mismatch_through_the_scanner() {
    let mut r = Rig::new();
    let entries = [[r.active.as_ptr() as usize, 0, 0]];
    put(&mut r.scanner, 0x53a0, 1u32.to_le_bytes());
    put(&mut r.scanner, 0x53a4, 1u32.to_le_bytes());
    put(
        &mut r.scanner,
        0x53a8,
        (entries.as_ptr() as usize).to_le_bytes(),
    );
    put(&mut r.sounds, 0x118, (DURATION + 500).to_le_bytes());
    assert!(!r.tick(2, 40, 0.08).caption_visible);
    assert_eq!(r.engine.police_playback.active.len(), 1);
    put(&mut r.scanner, 0x53a4, 0u32.to_le_bytes());
    assert!(!r.tick(2, 120, 0.08).caption_visible);
    put(&mut r.sounds, 0x118, DURATION.to_le_bytes());
    assert!(r.tick(2, 200, 0.08).caption_visible);
    std::hint::black_box(entries);
}

#[test]
fn a_moving_one_shot_takes_over_from_a_stationary_scanner() {
    let mut r = Rig::new();
    let entries = [[r.active.as_ptr() as usize + 0x2c0, 0, 1usize]];
    put(&mut r.scanner, 0x53a0, 1u32.to_le_bytes());
    put(&mut r.scanner, 0x53a4, 1u32.to_le_bytes());
    put(
        &mut r.scanner,
        0x53a8,
        (entries.as_ptr() as usize).to_le_bytes(),
    );
    assert_eq!(r.tick(2, 150, 0.08).caption_source, "First");
    put(&mut r.sounds, STRIDE + 0x114, 70u32.to_le_bytes());
    assert_eq!(r.tick(2, 150, 0.08).caption_source, "Other");
    put(&mut r.sounds, STRIDE + 0x114, 140u32.to_le_bytes());
    assert_eq!(r.tick(2, 150, 0.08).caption_source, "Other");
    put(&mut r.sounds, STRIDE + 0x114, DURATION.to_le_bytes());
    assert!(!r.tick(2, 150, 0.08).caption_visible);
    assert_eq!(r.tick(2, 240, 0.08).caption_source, "First");
    std::hint::black_box(entries);
}

#[test]
fn a_short_single_cue_does_not_fill_the_silent_tail() {
    let mut r = Rig::new();
    r.db.police.tracks[0].cues[0].end_sec = 0.52;
    assert!(r.tick(2, 310, 0.08).caption_visible);
    assert!(!r.tick(2, 520, 0.08).caption_visible);
    assert!(!r.tick(2, 1800, 0.08).caption_visible);
}

#[test]
fn one_voice_appearing_through_two_wrappers_never_replays_its_report() {
    let mut r = Rig::new();
    r.cfg.police.keep_intel_until_clear = false;
    r.cfg.police.fact_expire_sec = 1.0;
    put(&mut r.players, 0xa48 + 0xa38, WAVE.to_le_bytes());
    put(
        &mut r.players,
        0xa48 + 0x1c8,
        u64::from(GENERATION).to_le_bytes(),
    );
    put(&mut r.scanner, 0x260, 2u16.to_le_bytes());
    let first = r.tick(2, 50, 0.08);
    assert_eq!(first.location_text.as_deref(), Some("Pier"));
    assert_eq!(r.engine.police_playback.active.len(), 1);
    put(&mut r.scanner, 0x260, 1u16.to_le_bytes());
    put(
        &mut r.scanner,
        0x1000,
        (r.active.as_ptr() as usize + 0x2c0).to_le_bytes(),
    );
    let second = r.tick(2, 470, 1.2);
    assert!(second.caption_visible);
    assert!(second.location_text.is_none());
}

fn secondary(r: &mut Rig, offset: usize, ms: u32) {
    let handle = (1u64 << 32) | u64::from(GENERATION);
    put(&mut r.players, offset, handle.to_le_bytes());
    put(&mut r.requests, REQUEST, WAVE.to_le_bytes());
    put(&mut r.sounds, STRIDE + 0x114, ms.to_le_bytes());
}

#[test]
fn a_live_matching_secondary_can_play_past_a_queued_finished_or_unrelated_primary() {
    for offset in [8, 16] {
        for (ms, request) in [(0, WAVE), (DURATION, WAVE), (350, WAVE + 1)] {
            let mut r = Rig::new();
            secondary(&mut r, offset, 230);
            put(&mut r.requests, 0, request.to_le_bytes());
            assert_eq!(r.tick(2, ms, 0.08).caption_source, "First");
            assert_eq!(
                r.engine
                    .police_playback
                    .active
                    .values()
                    .next()
                    .unwrap()
                    .elapsed_sec,
                Some(0.23)
            );
        }
    }
}

#[test]
fn losing_a_wrapper_at_the_end_of_a_live_sound_never_reissues_its_report() {
    let mut r = Rig::new();
    r.tick(2, DURATION - 40, 0.08);
    r.engine
        .police_fsm
        .apply_annotation(r#"{"clear":true}"#, None, None, 0.0);
    put(&mut r.scanner, 0x260, 0u16.to_le_bytes());
    assert!(!r.tick(2, DURATION - 35, 0.08).caption_visible);
    put(&mut r.scanner, 0x260, 1u16.to_le_bytes());
    let resumed = r.tick(2, DURATION - 30, 0.08);
    assert!(resumed.caption_visible && resumed.location_text.is_none());
    put(&mut r.scanner, 0x260, 0u16.to_le_bytes());
    put(&mut r.bucket, 0x6208, (GENERATION + 1).to_le_bytes());
    r.tick(2, DURATION, 0.08);
    assert!(r.engine.police_playback.active.is_empty());
}

#[test]
fn invalid_secondary_cannot_start_a_waiting_primary() {
    for ms in [0, DURATION, DURATION + 10, u32::MAX] {
        let mut r = Rig::new();
        secondary(&mut r, 8, ms);
        assert!(!r.tick(2, 0, 0.08).caption_visible);
    }
    let mut r = Rig::new();
    secondary(&mut r, 8, 230);
    for request in [0, WAVE + 1, u32::MAX] {
        put(&mut r.requests, REQUEST, request.to_le_bytes());
        assert!(!r.tick(2, 0, 0.08).caption_visible);
    }
    put(&mut r.requests, REQUEST, WAVE.to_le_bytes());
    put(&mut r.bucket, 0x620c, (GENERATION - 1).to_le_bytes());
    assert!(!r.tick(2, 0, 0.08).caption_visible);
}

#[test]
fn a_secondary_keeps_its_consumed_report_across_a_transient_read_and_primary_overlap() {
    let mut r = Rig::new();
    secondary(&mut r, 8, 230);
    assert_eq!(r.tick(2, 0, 0.08).location_text.as_deref(), Some("Pier"));
    r.engine
        .police_fsm
        .apply_annotation(r#"{"clear":true}"#, None, None, 0.0);
    put(&mut r.bucket, 0x620c, (GENERATION - 1).to_le_bytes());
    assert!(r.tick(2, 0, 0.08).caption_visible);
    put(&mut r.bucket, 0x620c, GENERATION.to_le_bytes());
    secondary(&mut r, 8, 400);
    assert!(r.tick(2, 0, 0.08).location_text.is_none());
    secondary(&mut r, 8, 480);
    assert!(r.tick(2, 100, 0.08).location_text.is_none());
}

#[test]
fn a_conflicting_or_missing_request_cannot_steal_a_live_sound_or_replay_a_report() {
    for missing in [false, true] {
        for cleared in [false, true] {
            let mut r = Rig::new();
            assert_eq!(r.tick(2, 100, 0.08).location_text.as_deref(), Some("Pier"));
            if cleared {
                assert!(!r.tick(0, 130, 0.08).caption_visible);
            } else {
                r.engine
                    .police_fsm
                    .apply_annotation(r#"{"clear":true}"#, None, None, 0.0);
            }
            if missing {
                put(&mut r.sounds, 0x128, 2u16.to_le_bytes());
            }
            put(&mut r.players, 0xa38, (WAVE + 1).to_le_bytes());
            let uncertain = r.tick(2, 170, 0.08);
            assert_ne!(uncertain.caption_source, "Other");
            assert!(uncertain.location_text.is_none());
            put(&mut r.players, 0xa38, WAVE.to_le_bytes());
            put(&mut r.sounds, 0x128, 0u16.to_le_bytes());
            let resumed = r.tick(2, 240, 0.08);
            assert!(resumed.location_text.is_none());
            assert_eq!(resumed.caption_visible, !cleared);
        }
    }
}

#[test]
fn missing_sound_pool_anchors_degrade_police_and_still_emit_local_clock_captions() {
    let mut r = Rig::new();
    r.engine.anchors.vt_scanner_speech_phrase = Some(1);
    r.engine.anchors.g_sound_pool_buckets_slot = None;
    r.engine.anchors.g_sound_slot_stride = None;
    r.engine.anchors.vt_speech_sound = None;

    let health = r.engine.anchors.channel_health();
    assert!(health.police.is_degraded());
    assert!(!health.police.is_disabled());

    let hud = r.tick(2, 0, 0.08);
    assert!(hud.caption_visible);
    assert_eq!(hud.caption_source, "First");
}

#[test]
fn live_probe_engine_syncs_police_fsm_locale_from_config() {
    use leonida_core::i18n::{Locale, Message};
    for lang in ["en", "ru", "ko"] {
        let expected_visual = Locale::resolve(lang, "auto").text(Message::PoliceSightConfirmed);
        let mut r = Rig::new();
        r.cfg.general.language = lang.to_string();
        r.cfg.general.ui_language = "auto".to_string();
        r.db.police.tracks[0].ui_annotation = Some(
            r#"{"effects":[{"target":"visual","op":"set","values":{"state":"confirmed"}}]}"#.into(),
        );
        let hud = r.tick(2, 100, 0.08);
        assert_eq!(hud.visual_headline, expected_visual);
        assert!(
            !hud.visual_headline
                .chars()
                .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)),
            "lang={lang} leaked CJK: {}",
            hud.visual_headline
        );
    }
}
