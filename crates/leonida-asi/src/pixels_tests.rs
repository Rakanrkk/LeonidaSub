mod pixels;

use leonida_core::config::LeonidaConfig;
use leonida_core::snapshot::{HudSnapshot, NativeSubtitleSize, PoliceHudState, SubtitleCue};
use leonida_db::{PoliceTrack, SubtitleDatabase};
use leonida_probe::engine::fill_smoke_preview_snapshot;
use leonida_probe::{
    call_win64_direct, Entity, LiveProbeEngine, Ped, ResolvedAnchors, RuntimeHost,
};
use std::ffi::c_void;
use std::path::PathBuf;

const WAVE: u32 = 0xA978_FF02;

struct PixelTestHost;

impl RuntimeHost for PixelTestHost {
    fn game_base(&self) -> usize {
        0
    }

    fn game_version(&self) -> u32 {
        0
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

    unsafe fn invoke_native(&self, _hash: u64, _args: &[u64], _results: &mut [u64]) -> usize {
        0
    }

    unsafe fn call_win64(&self, func_va: usize, args: &[u64]) -> Option<u64> {
        call_win64_direct(func_va, args)
    }
}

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
    _active: Vec<u8>,
    player: Vec<u8>,
    _entries: Box<[usize; 1]>,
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
            _active: active,
            player,
            _entries: entries,
            snapshot: HudSnapshot::default(),
            cfg: LeonidaConfig::default(),
        }
    }

    fn tick(&mut self, stars: u64, db: Option<&SubtitleDatabase>, dt: f32) -> &PoliceHudState {
        self.engine.poll_police_scanner(
            &PixelTestHost,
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
