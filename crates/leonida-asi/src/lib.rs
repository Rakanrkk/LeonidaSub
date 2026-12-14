#![allow(non_snake_case)]
//! LeonidaSub ASI entry point. The ViceHook script thread owns the inline overlay.

mod anchors;
mod probe;
mod window;

use crate::anchors::ResolvedAnchors;
use crate::probe::LiveProbeEngine;
use crate::window::{find_game_window, resolve_module_dir};
use leonida_core::config::{ChannelDisplayMode, ConfigWatcher, LeonidaConfig};
use leonida_core::snapshot::HudSnapshot;
use leonida_db::SubtitleDatabase;
use leonida_render::{
    cancel_pending_game_thread_hook, emergency_hide_overlay_hwnd, GameThreadHwndSpawner,
    InlineOverlay, OverlayHostOptions, SpawnerPoll,
};
use leonida_vicehook::abi::ViceHook;
use leonida_vicehook::types::Bool;
use parking_lot::{Mutex, RwLock};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, BOOL, HANDLE, HMODULE, WAIT_OBJECT_0};
use windows::Win32::System::LibraryLoader::DisableThreadLibraryCalls;
use windows::Win32::System::Threading::{
    CreateSemaphoreW, GetCurrentProcessId, ReleaseSemaphore, WaitForSingleObject,
};

const DLL_PROCESS_ATTACH: u32 = 1;
const DLL_PROCESS_DETACH: u32 = 0;

static ASI_MODULE_RAW: AtomicUsize = AtomicUsize::new(0);
static SINGLETON_SEM_RAW: AtomicUsize = AtomicUsize::new(0);
static IS_PRIMARY_INSTANCE: AtomicBool = AtomicBool::new(false);
static SHUTDOWN_FLAG: AtomicBool = AtomicBool::new(false);
static MASTER_VISIBLE: AtomicBool = AtomicBool::new(true);
static REQ_CYCLE_BILINGUAL: AtomicBool = AtomicBool::new(false);
static REQ_RELOAD_CONFIG: AtomicBool = AtomicBool::new(false);
static REQ_FORCE_PROBE_DUMP: AtomicBool = AtomicBool::new(false);
static SMOKE_PREVIEW_ON: AtomicBool = AtomicBool::new(false);

static ACTIVE_OVERLAY: Mutex<Option<InlineOverlay>> = Mutex::new(None);
static OVERLAY_HWND_RAW: AtomicUsize = AtomicUsize::new(0);
static CONFIG_HOTKEY_REQUIRE_ALT: AtomicBool = AtomicBool::new(false);
static CONFIG_HOTKEY_TOGGLE: AtomicUsize = AtomicUsize::new(0x21); // PageUp
static CONFIG_HOTKEY_BILINGUAL: AtomicUsize = AtomicUsize::new(0x22); // PageDown
static CONFIG_HOTKEY_RELOAD_CFG: AtomicUsize = AtomicUsize::new(0);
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
    // Only the active primary instance handles hotkeys (prevents double-toggle if loader loaded twice)
    if !IS_PRIMARY_INSTANCE.load(Ordering::Relaxed) {
        return;
    }

    // Trigger on key-down edge only
    if is_up_now != 0 || was_down_before != 0 {
        return;
    }

    // Immediately demote & hide overlay on Win key or Alt+Tab even if GTA VI Pause Menu has
    // paused script thread 7 (zero locks, pure async Win32 calls).
    if key == 0x5B || key == 0x5C || (key == 0x09 && is_with_alt != 0) {
        emergency_hide_overlay_hwnd(OVERLAY_HWND_RAW.load(Ordering::Acquire));
    }

    if CONFIG_HOTKEY_REQUIRE_ALT.load(Ordering::Relaxed) && is_with_alt == 0 {
        return;
    }
    let toggle_vk = CONFIG_HOTKEY_TOGGLE.load(Ordering::Relaxed) as u32;
    let bilingual_vk = CONFIG_HOTKEY_BILINGUAL.load(Ordering::Relaxed) as u32;
    let reload_cfg_vk = CONFIG_HOTKEY_RELOAD_CFG.load(Ordering::Relaxed) as u32;
    let preview_vk = CONFIG_HOTKEY_PREVIEW.load(Ordering::Relaxed) as u32;
    let dump_vk = CONFIG_HOTKEY_PROBE_DUMP.load(Ordering::Relaxed) as u32;

    if toggle_vk != 0 && key == toggle_vk {
        MASTER_VISIBLE.fetch_xor(true, Ordering::SeqCst);
    } else if bilingual_vk != 0 && key == bilingual_vk {
        REQ_CYCLE_BILINGUAL.store(true, Ordering::SeqCst);
    } else if reload_cfg_vk != 0 && key == reload_cfg_vk {
        REQ_RELOAD_CONFIG.store(true, Ordering::SeqCst);
    } else if dump_vk != 0 && key == dump_vk {
        REQ_FORCE_PROBE_DUMP.store(true, Ordering::SeqCst);
    } else if preview_vk != 0 && key == preview_vk {
        SMOKE_PREVIEW_ON.fetch_xor(true, Ordering::SeqCst);
    }
}

/// Acquire a process-wide named Win32 semaphore (`Local\LeonidaSub_Singleton_<pid>`) so that
/// if ViceHook or dual ASI loaders load two copies of `LeonidaSub.asi` into the same game process,
/// the duplicate copy cleanly idles instead of competing for the overlay HWND or log file.
/// Unlike a mutex, a Win32 semaphore can be released safely from any thread during `DLL_PROCESS_DETACH`.
fn acquire_process_singleton() -> bool {
    let pid = unsafe { GetCurrentProcessId() };
    let name: Vec<u16> = format!("Local\\LeonidaSub_Singleton_{pid}\0")
        .encode_utf16()
        .collect();
    let Ok(sem) = (unsafe { CreateSemaphoreW(None, 1, 1, PCWSTR(name.as_ptr())) }) else {
        return true;
    };
    let wait = unsafe { WaitForSingleObject(sem, 0) };
    if wait == WAIT_OBJECT_0 {
        SINGLETON_SEM_RAW.store(sem.0 as usize, Ordering::SeqCst);
        IS_PRIMARY_INSTANCE.store(true, Ordering::SeqCst);
        true
    } else {
        unsafe {
            let _ = CloseHandle(sem);
        }
        false
    }
}

fn release_process_singleton() {
    IS_PRIMARY_INSTANCE.store(false, Ordering::SeqCst);
    let raw = SINGLETON_SEM_RAW.swap(0, Ordering::SeqCst);
    if raw != 0 {
        let sem = HANDLE(raw as *mut _);
        unsafe {
            let _ = ReleaseSemaphore(sem, 1, None);
            let _ = CloseHandle(sem);
        }
    }
}

unsafe extern "C" fn script_main() {
    let Some(vh) = ViceHook::get() else {
        return;
    };

    if !acquire_process_singleton() {
        vh.log("[LeonidaSub] another copy is already active in this process; idling");
        while !SHUTDOWN_FLAG.load(Ordering::Relaxed) {
            vh.script_wait(1000);
        }
        return;
    }

    let module = HMODULE(ASI_MODULE_RAW.load(Ordering::SeqCst) as *mut _);
    let asi_dir = resolve_module_dir(module);
    let cfg_path = asi_dir.join("LeonidaSub.toml");
    let _ = LeonidaConfig::save_default_if_missing(&cfg_path);

    let mut current_cfg = LeonidaConfig::load_or_default(&cfg_path).unwrap_or_default();
    CONFIG_HOTKEY_REQUIRE_ALT.store(current_cfg.hotkeys.require_alt, Ordering::Relaxed);
    CONFIG_HOTKEY_TOGGLE.store(current_cfg.hotkeys.toggle_overlay_vk as usize, Ordering::Relaxed);
    CONFIG_HOTKEY_BILINGUAL.store(current_cfg.hotkeys.cycle_bilingual_vk as usize, Ordering::Relaxed);
    CONFIG_HOTKEY_RELOAD_CFG.store(current_cfg.hotkeys.reload_config_vk as usize, Ordering::Relaxed);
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
    let (resolved, total) = engine.anchors.coverage();
    engine.logger.line(&format!(
        "ViceHook: hook=0x{:X} game=0x{:X} layer={} anchors={resolved}/{total} LeonidaSub={}",
        vh.hook_version(),
        vh.game_version(),
        layer_info,
        env!("CARGO_PKG_VERSION")
    ));

    // The script can show wanted stars while the SQLite indexes load.
    let db_slot: Arc<RwLock<Option<SubtitleDatabase>>> = Arc::new(RwLock::new(None));
    let db_dir: Option<PathBuf> = current_cfg.resolve_db_dir(&asi_dir);
    if let Some(dir) = db_dir {
        engine.logger.line(&format!("DB: loading pure subtitles from {}", dir.display()));
        let db_slot_bg = Arc::clone(&db_slot);
        let lang = current_cfg.general.language.clone();
        let _ = std::thread::Builder::new()
            .name("leonida-db-loader".to_string())
            .spawn(move || {
                if SHUTDOWN_FLAG.load(Ordering::Acquire) {
                    return;
                }
                match SubtitleDatabase::open(&dir, &lang) {
                    Ok(db) => {
                        if SHUTDOWN_FLAG.load(Ordering::Acquire) {
                            return;
                        }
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
                        if !SHUTDOWN_FLAG.load(Ordering::Acquire) {
                            if let Some(vh) = ViceHook::get() {
                                vh.log(&format!("[LeonidaSub] DB load failed: {err}"));
                            }
                        }
                    }
                }
            });
    } else {
        engine.logger.line("DB: no subtitle directory found (configure `general.db_dir` in LeonidaSub.toml)");
    }

    let mut cfg_watcher = ConfigWatcher::new(cfg_path);
    let mut last_cfg_poll = Instant::now();
    let mut overlay_ready = false;
    let mut presented_police = None;
    let mut hwnd_spawner: Option<(usize, GameThreadHwndSpawner)> = None;
    let mut next_spawn_retry_at: Option<Instant> = None;
    let mut db_logged = false;

    while !SHUTDOWN_FLAG.load(Ordering::Relaxed) {
        // Lazily initialize thread-free InlineOverlay: arm non-blocking WH_GETMESSAGE on the game
        // UI thread and yield across script_wait(0) frames so PeekMessage runs without stalling.
        // Never fall back to creating a visible top-level HWND on the script thread (prevents AppHangB1).
        if !overlay_ready {
            let retry_ready = next_spawn_retry_at.map_or(true, |t| Instant::now() >= t);
            if hwnd_spawner.is_none() && retry_ready {
                if let Some(hwnd) = find_game_window() {
                    hwnd_spawner = Some((hwnd, GameThreadHwndSpawner::arm(hwnd)));
                    next_spawn_retry_at = None;
                }
            }
            if let Some((target_hwnd, ref mut spawner)) = hwnd_spawner {
                match spawner.poll() {
                    SpawnerPoll::Pending => {}
                    SpawnerPoll::Retry => {
                        hwnd_spawner = None;
                        next_spawn_retry_at = Some(Instant::now() + Duration::from_millis(500));
                    }
                    SpawnerPoll::Ready {
                        hwnd: pre_hwnd,
                        on_game_thread,
                        ..
                    } => {
                        hwnd_spawner = None;
                        match InlineOverlay::from_spawner(
                            &current_cfg,
                            OverlayHostOptions {
                                target_hwnd,
                                force_sdr: false,
                            },
                            pre_hwnd,
                            on_game_thread,
                        ) {
                            Ok(overlay) => {
                                let rep = overlay.init_report().clone();
                                OVERLAY_HWND_RAW.store(overlay.raw_hwnd(), Ordering::Release);
                                engine.logger.line(&format!(
                                    "Overlay: InlineDComp OK hwnd=0x{target_hwnd:X} {}x{} game_ui_thread={} hdr={} os_white={:.1}nits fonts=({}/{})",
                                    rep.width,
                                    rep.height,
                                    overlay.is_hwnd_on_game_thread(),
                                    rep.display_info.is_hdr,
                                    rep.os_sdr_white_nits,
                                    rep.native_font_family,
                                    rep.ui_font_family
                                ));
                                vh.log(&format!(
                                    "[LeonidaSub] Inline DirectComposition ready ({}x{}, ui_thread={}, hdr={})",
                                    rep.width,
                                    rep.height,
                                    overlay.is_hwnd_on_game_thread(),
                                    rep.display_info.is_hdr
                                ));
                                *ACTIVE_OVERLAY.lock() = Some(overlay);
                                overlay_ready = true;
                            }
                            Err(err) => {
                                engine.logger.line(&format!("Overlay: init failed: {err:#}, retrying"));
                                next_spawn_retry_at = Some(Instant::now() + Duration::from_secs(3));
                            }
                        }
                    }
                }
            }
        }

        // Hot-reload LeonidaSub.toml on hotkey or file change (~1 Hz)
        let force_cfg_reload = REQ_RELOAD_CONFIG.swap(false, Ordering::SeqCst);
        if force_cfg_reload || last_cfg_poll.elapsed().as_secs() >= 1 {
            last_cfg_poll = Instant::now();
            let reloaded = if force_cfg_reload {
                LeonidaConfig::load_or_default(&asi_dir.join("LeonidaSub.toml")).ok()
            } else {
                cfg_watcher.poll_reload()
            };
            if let Some(new_cfg) = reloaded {
                CONFIG_HOTKEY_REQUIRE_ALT.store(new_cfg.hotkeys.require_alt, Ordering::Relaxed);
                CONFIG_HOTKEY_TOGGLE.store(new_cfg.hotkeys.toggle_overlay_vk as usize, Ordering::Relaxed);
                CONFIG_HOTKEY_BILINGUAL.store(new_cfg.hotkeys.cycle_bilingual_vk as usize, Ordering::Relaxed);
                CONFIG_HOTKEY_RELOAD_CFG.store(new_cfg.hotkeys.reload_config_vk as usize, Ordering::Relaxed);
                CONFIG_HOTKEY_PREVIEW.store(new_cfg.hotkeys.preview_vk as usize, Ordering::Relaxed);
                CONFIG_HOTKEY_PROBE_DUMP.store(new_cfg.hotkeys.probe_dump_vk as usize, Ordering::Relaxed);
                current_cfg = new_cfg;
                engine.logger.line("Config: hot-reloaded LeonidaSub.toml");
            }
        }

        // Handle bilingual toggle hotkey (PageDown)
        if REQ_CYCLE_BILINGUAL.swap(false, Ordering::SeqCst) {
            cycle_bilingual(&mut current_cfg);
            engine.logger.line(&format!(
                "Hotkey: radio={:?} npc={:?} police={:?}",
                current_cfg.radio.display, current_cfg.npc.display, current_cfg.police.display
            ));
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
            if let Some(err_msg) = overlay.tick(&current_snap, &current_cfg) {
                engine.logger.line(&format!("[OVERLAY_ERR] {err_msg}"));
            }
            let layers = overlay.presented_police();
            if layers != presented_police || force_dump {
                let (card, banner, caption) = layers.unwrap_or_default();
                engine.logger.line(&format!(
                    "[M3_DRAW] card={card} banner={banner} caption={caption} preview={smoke_on}"
                ));
                presented_police = layers;
            }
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

    OVERLAY_HWND_RAW.store(0, Ordering::Release);
    if let Some(mut overlay) = ACTIVE_OVERLAY.lock().take() {
        overlay.teardown_for_unload();
    }
    drop(engine);
    release_process_singleton();
}

fn cycle_bilingual(config: &mut LeonidaConfig) {
    for mode in [
        &mut config.npc.display,
        &mut config.radio.display,
        &mut config.police.display,
    ] {
        *mode = match *mode {
            ChannelDisplayMode::TargetOnly => ChannelDisplayMode::Bilingual,
            ChannelDisplayMode::Bilingual => ChannelDisplayMode::TargetOnly,
            other => other,
        };
    }
}

#[test]
fn bilingual_hotkey_preserves_channel_overrides() {
    use ChannelDisplayMode::*;
    let mut cfg = LeonidaConfig::default();
    cfg.npc.display = Off;
    cfg.radio.display = SourceOnly;
    cycle_bilingual(&mut cfg);
    assert_eq!(cfg.npc.display, Off);
    assert_eq!(cfg.radio.display, SourceOnly);
    assert_eq!(cfg.police.display, Bilingual);
    cfg.police.display = Off;
    cfg.npc.display = Bilingual;
    cycle_bilingual(&mut cfg);
    assert_eq!(cfg.npc.display, TargetOnly);
    assert_eq!(cfg.police.display, Off);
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
            OVERLAY_HWND_RAW.store(0, Ordering::Release);
            cancel_pending_game_thread_hook();
            if !reserved.is_null() {
                release_process_singleton();
                return BOOL(1);
            }
            // ViceHook `reloadPlugins()` runs FreeLibrary on the exact same tick thread under OS Loader Lock:
            // destroy HWND & skip D3D11/DComp Release() to prevent NVIDIA nvwgf2umx.dll thread-join deadlock.
            if let Some(mut guard) = ACTIVE_OVERLAY.try_lock() {
                if let Some(mut overlay) = guard.take() {
                    overlay.teardown_from_dll_main();
                }
            }
            release_process_singleton();
            if let Some(vh) = ViceHook::get() {
                vh.keyboard_handler_unregister(on_keyboard);
                vh.script_unregister(module);
            }
        }
        _ => {}
    }
    BOOL(1)
}
