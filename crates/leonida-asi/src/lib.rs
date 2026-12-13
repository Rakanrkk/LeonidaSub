#![allow(non_snake_case)]
//! LeonidaSub `.asi` entry point (M1/M2/M3 zero-stutter runtime host).
//!
//! Uses single-threaded `InlineOverlay` owned directly by ViceHook's script thread so ZERO
//! persistent background threads exist inside the DLL, guaranteeing deadlock-free, crash-free
//! `Insert` hot-reloads under ViceHook `0.3.x` and `0.9.0+`.

mod anchors;
mod probe;
mod window;

use crate::anchors::ResolvedAnchors;
use crate::probe::LiveProbeEngine;
use crate::window::{find_game_window, resolve_module_dir};
use leonida_core::config::{ChannelDisplayMode, ConfigWatcher, LeonidaConfig};
use leonida_core::snapshot::HudSnapshot;
use leonida_db::SubtitleDatabase;
use leonida_render::{InlineOverlay, OverlayHostOptions};
use leonida_vicehook::abi::ViceHook;
use leonida_vicehook::types::Bool;
use parking_lot::{Mutex, RwLock};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Instant;
use windows::Win32::Foundation::{BOOL, HMODULE};
use windows::Win32::System::LibraryLoader::DisableThreadLibraryCalls;

const DLL_PROCESS_ATTACH: u32 = 1;
const DLL_PROCESS_DETACH: u32 = 0;

static ASI_MODULE_RAW: AtomicUsize = AtomicUsize::new(0);
static SHUTDOWN_FLAG: AtomicBool = AtomicBool::new(false);
static MASTER_VISIBLE: AtomicBool = AtomicBool::new(true);
static REQ_CYCLE_BILINGUAL: AtomicBool = AtomicBool::new(false);
static REQ_FORCE_PROBE_DUMP: AtomicBool = AtomicBool::new(false);
static SMOKE_PREVIEW_ON: AtomicBool = AtomicBool::new(false);

static ACTIVE_OVERLAY: Mutex<Option<InlineOverlay>> = Mutex::new(None);
static CONFIG_HOTKEY_REQUIRE_ALT: AtomicBool = AtomicBool::new(false);
static CONFIG_HOTKEY_TOGGLE: AtomicUsize = AtomicUsize::new(0x21); // PageUp
static CONFIG_HOTKEY_BILINGUAL: AtomicUsize = AtomicUsize::new(0x22); // PageDown
static CONFIG_HOTKEY_PREVIEW: AtomicUsize = AtomicUsize::new(0x23); // End
static CONFIG_HOTKEY_PROBE_DUMP: AtomicUsize = AtomicUsize::new(0x13); // Pause

unsafe extern "C" fn on_keyboard(
    key: u32,
    _repeats: u16,
    _scan_code: u8,
    _is_extended: Bool,
    is_with_alt: Bool,
    was_down_before: Bool,
    is_up_now: Bool,
) {
    // Trigger on key-down edge only
    if is_up_now != 0 || was_down_before != 0 {
        return;
    }

    if CONFIG_HOTKEY_REQUIRE_ALT.load(Ordering::Relaxed) && is_with_alt == 0 {
        return;
    }
    let toggle_vk = CONFIG_HOTKEY_TOGGLE.load(Ordering::Relaxed) as u32;
    let bilingual_vk = CONFIG_HOTKEY_BILINGUAL.load(Ordering::Relaxed) as u32;
    let preview_vk = CONFIG_HOTKEY_PREVIEW.load(Ordering::Relaxed) as u32;
    let dump_vk = CONFIG_HOTKEY_PROBE_DUMP.load(Ordering::Relaxed) as u32;

    if toggle_vk != 0 && key == toggle_vk {
        MASTER_VISIBLE.fetch_xor(true, Ordering::SeqCst);
    } else if bilingual_vk != 0 && key == bilingual_vk {
        REQ_CYCLE_BILINGUAL.store(true, Ordering::SeqCst);
    } else if dump_vk != 0 && key == dump_vk {
        REQ_FORCE_PROBE_DUMP.store(true, Ordering::SeqCst);
    } else if preview_vk != 0 && key == preview_vk {
        SMOKE_PREVIEW_ON.fetch_xor(true, Ordering::SeqCst);
    }
}

unsafe extern "C" fn script_main() {
    let Some(vh) = ViceHook::get() else {
        return;
    };

    let module = HMODULE(ASI_MODULE_RAW.load(Ordering::SeqCst) as *mut _);
    let asi_dir = resolve_module_dir(module);
    let cfg_path = asi_dir.join("LeonidaSub.toml");
    let _ = LeonidaConfig::save_default_if_missing(&cfg_path);

    let mut current_cfg = LeonidaConfig::load_or_default(&cfg_path).unwrap_or_default();
    CONFIG_HOTKEY_REQUIRE_ALT.store(current_cfg.hotkeys.require_alt, Ordering::Relaxed);
    CONFIG_HOTKEY_TOGGLE.store(current_cfg.hotkeys.toggle_overlay_vk as usize, Ordering::Relaxed);
    CONFIG_HOTKEY_BILINGUAL.store(current_cfg.hotkeys.cycle_bilingual_vk as usize, Ordering::Relaxed);
    CONFIG_HOTKEY_PREVIEW.store(current_cfg.hotkeys.preview_vk as usize, Ordering::Relaxed);
    CONFIG_HOTKEY_PROBE_DUMP.store(current_cfg.hotkeys.probe_dump_vk as usize, Ordering::Relaxed);

    let mut current_snap = HudSnapshot {
        visible: true,
        ..Default::default()
    };

    let layer_info = vh.layer_name().unwrap_or_else(|| "unknown/0.3.x".to_string());
    vh.log(&format!(
        "[LeonidaSub] Init: hook_ver=0x{:X} game_ver=0x{:X} layer={} base=0x{:016X}",
        vh.hook_version(),
        vh.game_version(),
        layer_info,
        vh.game_base()
    ));

    // Resolve 1.0.2.1 memory anchors via verified AOB signatures
    let anchors = ResolvedAnchors::resolve(vh.game_base(), vh.game_version());
    let log_path = asi_dir.join("LeonidaSub.probe.log");
    let mut engine = LiveProbeEngine::new(anchors, log_path);
    engine.logger.line(&format!(
        "ViceHook: hook=0x{:X} game=0x{:X} layer={} anchors={}/14",
        vh.hook_version(),
        vh.game_version(),
        layer_info,
        engine.anchors.resolved_count()
    ));

    // Load pure-subtitle SQLite indexes on a short-lived background thread (~350ms, exits immediately)
    let db_slot: Arc<RwLock<Option<SubtitleDatabase>>> = Arc::new(RwLock::new(None));
    let db_dir: Option<PathBuf> = current_cfg.resolve_db_dir(&asi_dir);
    if let Some(dir) = db_dir {
        engine.logger.line(&format!("DB: loading pure subtitles from {}", dir.display()));
        let db_slot_bg = Arc::clone(&db_slot);
        let lang = current_cfg.general.language.clone();
        let _ = std::thread::Builder::new()
            .name("leonida-db-loader".to_string())
            .spawn(move || match SubtitleDatabase::open(&dir, &lang) {
                Ok(db) => {
                    if let Some(vh) = ViceHook::get() {
                        vh.log(&format!(
                            "[LeonidaSub] DB loaded in {}ms (lang={}, music={}, radio={}, npc={}, police={}/{})",
                            db.stats.load_ms,
                            db.stats.active_language,
                            db.stats.music_tracks,
                            db.stats.radio_tracks,
                            db.stats.npc_tracks,
                            db.stats.police_loaded,
                            db.stats.police_tracks
                        ));
                    }
                    *db_slot_bg.write() = Some(db);
                }
                Err(err) => {
                    if let Some(vh) = ViceHook::get() {
                        vh.log(&format!("[LeonidaSub] DB load failed: {err}"));
                    }
                }
            });
    } else {
        engine.logger.line("DB: no subtitle directory found (configure `general.db_dir` in LeonidaSub.toml)");
    }

    let mut cfg_watcher = ConfigWatcher::new(cfg_path);
    let mut last_cfg_poll = Instant::now();
    let mut overlay_attempted = false;
    let mut db_logged = false;

    while !SHUTDOWN_FLAG.load(Ordering::Relaxed) {
        // Lazily initialize thread-free InlineOverlay directly on ViceHook's script thread
        if !overlay_attempted {
            if let Some(hwnd) = find_game_window() {
                match InlineOverlay::new(
                    &current_cfg,
                    OverlayHostOptions {
                        target_hwnd: hwnd,
                        force_sdr: false,
                    },
                ) {
                    Ok(overlay) => {
                        let rep = overlay.init_report().clone();
                        engine.logger.line(&format!(
                            "Overlay: InlineDComp OK hwnd=0x{hwnd:X} {}x{} game_ui_thread={} hdr={} os_white={:.1}nits fonts=({}/{})",
                            rep.width,
                            rep.height,
                            overlay.is_hwnd_on_game_thread(),
                            rep.display_info.is_hdr,
                            rep.os_sdr_white_nits,
                            rep.native_font_family,
                            rep.ui_font_family
                        ));
                        vh.log(&format!(
                            "[LeonidaSub] Inline DirectComposition ready ({}x{}, hdr={})",
                            rep.width, rep.height, rep.display_info.is_hdr
                        ));
                        *ACTIVE_OVERLAY.lock() = Some(overlay);
                        overlay_attempted = true;
                    }
                    Err(err) => {
                        engine.logger.line(&format!("Overlay: init failed: {err}"));
                        overlay_attempted = true;
                    }
                }
            }
        }

        // Hot-reload LeonidaSub.toml roughly once per second
        if last_cfg_poll.elapsed().as_secs() >= 1 {
            last_cfg_poll = Instant::now();
            if let Some(new_cfg) = cfg_watcher.poll_reload() {
                CONFIG_HOTKEY_REQUIRE_ALT.store(new_cfg.hotkeys.require_alt, Ordering::Relaxed);
                CONFIG_HOTKEY_TOGGLE.store(new_cfg.hotkeys.toggle_overlay_vk as usize, Ordering::Relaxed);
                CONFIG_HOTKEY_BILINGUAL.store(new_cfg.hotkeys.cycle_bilingual_vk as usize, Ordering::Relaxed);
                CONFIG_HOTKEY_PREVIEW.store(new_cfg.hotkeys.preview_vk as usize, Ordering::Relaxed);
                CONFIG_HOTKEY_PROBE_DUMP.store(new_cfg.hotkeys.probe_dump_vk as usize, Ordering::Relaxed);
                current_cfg = new_cfg;
                engine.logger.line("Config: hot-reloaded LeonidaSub.toml");
            }
        }

        // Handle bilingual toggle hotkey (PageDown)
        if REQ_CYCLE_BILINGUAL.swap(false, Ordering::SeqCst) {
            let next = match current_cfg.npc.display {
                ChannelDisplayMode::TargetOnly => ChannelDisplayMode::Bilingual,
                ChannelDisplayMode::Bilingual => ChannelDisplayMode::TargetOnly,
                other => other,
            };
            current_cfg.npc.display = next;
            current_cfg.radio.display = next;
            current_cfg.police.display = next;
            engine.logger.line(&format!("Hotkey: switched radio/npc/police display to {next:?}"));
        }

        let force_dump = REQ_FORCE_PROBE_DUMP.swap(false, Ordering::SeqCst);
        let smoke_on = SMOKE_PREVIEW_ON.load(Ordering::Relaxed);
        let master_vis = MASTER_VISIBLE.load(Ordering::Relaxed) && vh.is_game_in_view();

        let db_guard = db_slot.read();
        if !db_logged {
            if let Some(ref db) = *db_guard {
                engine.logger.line(&format!(
                    "DB Ready: lang={} avail={:?} music={}/{} radio={}/{} npc={}/{} police={}/{} ({}ms)",
                    db.stats.active_language,
                    db.stats.available_languages,
                    db.stats.music_tracks,
                    db.stats.music_cues,
                    db.stats.radio_tracks,
                    db.stats.radio_cues,
                    db.stats.npc_tracks,
                    db.stats.npc_cues,
                    db.stats.police_loaded,
                    db.stats.police_tracks,
                    db.stats.load_ms
                ));
                db_logged = true;
            }
        }

        current_snap.visible = master_vis;
        if master_vis || force_dump {
            engine.tick(
                db_guard.as_ref(),
                &current_cfg,
                &mut current_snap,
                force_dump,
                smoke_on,
            );
        }
        drop(db_guard);

        if let Some(ref mut overlay) = *ACTIVE_OVERLAY.lock() {
            let t_ov = Instant::now();
            overlay.tick(&current_snap, &current_cfg);
            let ov_us = t_ov.elapsed().as_micros() as u64;
            if ov_us >= 2000 {
                engine.logger.line(&format!("[PERF_OVERLAY] tick={}us", ov_us));
            }
        }

        // Wake every native game frame (~40 Hz) so active 3D overhead bone projections feed
        // DirectComposition's 144 Hz hardware GPU compositor without frame-skipping; heavy
        // discovery (radio/spatial grid/police) stays internally throttled at ~12.5 Hz.
        vh.script_wait(0);
    }

    if let Some(mut overlay) = ACTIVE_OVERLAY.lock().take() {
        overlay.teardown_for_unload();
    }
}

#[no_mangle]
pub extern "system" fn DllMain(module: HMODULE, reason: u32, reserved: *mut core::ffi::c_void) -> BOOL {
    match reason {
        DLL_PROCESS_ATTACH => {
            unsafe {
                let _ = DisableThreadLibraryCalls(module);
            }
            ASI_MODULE_RAW.store(module.0 as usize, Ordering::SeqCst);
            SHUTDOWN_FLAG.store(false, Ordering::SeqCst);
            SMOKE_PREVIEW_ON.store(false, Ordering::SeqCst);
            if let Ok(vh) = ViceHook::init() {
                vh.keyboard_handler_register(on_keyboard);
                vh.script_register(module, script_main);
            }
        }
        DLL_PROCESS_DETACH => {
            SHUTDOWN_FLAG.store(true, Ordering::SeqCst);
            if !reserved.is_null() {
                return BOOL(1);
            }
            // ViceHook `reloadPlugins()` runs FreeLibrary on the exact same tick thread under OS Loader Lock:
            // destroy HWND & skip D3D11/DComp Release() to prevent NVIDIA nvwgf2umx.dll thread-join deadlock.
            if let Some(mut guard) = ACTIVE_OVERLAY.try_lock() {
                if let Some(mut overlay) = guard.take() {
                    overlay.teardown_from_dll_main();
                }
            }
            if let Some(vh) = ViceHook::get() {
                vh.keyboard_handler_unregister(on_keyboard);
                vh.script_unregister(module);
            }
        }
        _ => {}
    }
    BOOL(1)
}
