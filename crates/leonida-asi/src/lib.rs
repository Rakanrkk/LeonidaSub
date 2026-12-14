#![allow(non_snake_case)]
//! LeonidaSub ASI entry point. The ViceHook script thread owns the inline overlay.

mod anchors;
mod lifetime;
mod loader;
mod probe;
mod window;

use crate::anchors::ResolvedAnchors;
use crate::lifetime::{retain_module, PauseWatch};
use crate::loader::Loader;
use crate::probe::LiveProbeEngine;
use crate::window::{find_game_window, resolve_module_dir};
use leonida_core::config::{ChannelDisplayMode, ConfigWatcher, LeonidaConfig};
use leonida_core::snapshot::HudSnapshot;
use leonida_render::{
    cancel_pending_game_thread_hook, emergency_hide_overlay_hwnd, GameThreadHwndSpawner,
    InlineOverlay, OverlayHostOptions, SpawnerPoll,
};
use leonida_vicehook::abi::ViceHook;
use leonida_vicehook::types::Bool;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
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

static HIDE_ON_INTERRUPT: AtomicBool = AtomicBool::new(false);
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

    // Escape, controller Menu and system focus switches may suspend the script.
    if matches!(key, 0x1B | 0xCF | 0x5B | 0x5C) || (key == 0x09 && is_with_alt != 0) {
        HIDE_ON_INTERRUPT.store(true, Ordering::Release);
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
        IS_PRIMARY_INSTANCE.store(true, Ordering::Release);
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

fn startup_line(hook: u32, game: u32, layer: &str, (resolved, total): (usize, usize)) -> String {
    format!(
        concat!(
            "ViceHook: hook=0x{:X} game=0x{:X} layer={} anchors={}/{} LeonidaSub=",
            env!("CARGO_PKG_VERSION")
        ),
        hook, game, layer, resolved, total
    )
}

fn update_hotkeys(current_cfg: &LeonidaConfig) {
    CONFIG_HOTKEY_REQUIRE_ALT.store(current_cfg.hotkeys.require_alt, Ordering::Relaxed);
    CONFIG_HOTKEY_TOGGLE.store(
        current_cfg.hotkeys.toggle_overlay_vk as usize,
        Ordering::Relaxed,
    );
    CONFIG_HOTKEY_BILINGUAL.store(
        current_cfg.hotkeys.cycle_bilingual_vk as usize,
        Ordering::Relaxed,
    );
    CONFIG_HOTKEY_RELOAD_CFG.store(
        current_cfg.hotkeys.reload_config_vk as usize,
        Ordering::Relaxed,
    );
    CONFIG_HOTKEY_PREVIEW.store(current_cfg.hotkeys.preview_vk as usize, Ordering::Relaxed);
    CONFIG_HOTKEY_PROBE_DUMP.store(
        current_cfg.hotkeys.probe_dump_vk as usize,
        Ordering::Relaxed,
    );
}

struct Session {
    asi_dir: PathBuf,
    cfg_watcher: ConfigWatcher,
    last_cfg_poll: Instant,
    cfg: LeonidaConfig,
    current_snap: HudSnapshot,
    engine: LiveProbeEngine,
    loader: Loader,
    pause_watch: Option<PauseWatch>,
    hidden_until: Option<Instant>,
    overlay: Option<InlineOverlay>,
    presented_police: Option<(bool, bool, bool)>,
    hwnd_spawner: Option<(usize, GameThreadHwndSpawner)>,
    next_spawn_retry_at: Instant,
}

impl Session {
    fn new(vh: &ViceHook) -> Self {
        let module = HMODULE(ASI_MODULE_RAW.load(Ordering::SeqCst) as *mut _);
        let asi_dir = resolve_module_dir(module);
        let cfg_path = asi_dir.join("LeonidaSub.toml");
        let created = LeonidaConfig::save_default_if_missing(&cfg_path);
        let mut cfg_watcher = ConfigWatcher::new(cfg_path);
        let mut config_error = None;
        let current_cfg = created
            .and_then(|_| cfg_watcher.reload())
            .unwrap_or_else(|err| {
                config_error = Some(err);
                LeonidaConfig::default()
            });

        update_hotkeys(&current_cfg);
        let layer_info = vh
            .layer_name()
            .unwrap_or_else(|| "unknown/0.3.x".to_string());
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
        engine.logger.line(&startup_line(
            vh.hook_version(),
            vh.game_version(),
            &layer_info,
            engine.anchors.coverage(),
        ));

        if let Some(err) = config_error {
            engine.logger.line(&format!(
                "Config: using defaults, could not read LeonidaSub.toml: {err}"
            ));
        }
        let mut loader = Loader::default();
        loader.request(&current_cfg, &asi_dir);
        let pause_watch = PauseWatch::new()
            .map_err(|e| engine.logger.line(&format!("Pause watch unavailable: {e}")))
            .ok();
        Self {
            asi_dir,
            cfg_watcher,
            last_cfg_poll: Instant::now(),
            cfg: current_cfg,
            current_snap: HudSnapshot::default(),
            engine,
            loader,
            pause_watch,
            hidden_until: None,
            overlay: None,
            presented_police: None,
            hwnd_spawner: None,
            next_spawn_retry_at: Instant::now(),
        }
    }

    fn tick(&mut self, vh: &ViceHook) {
        let engine = &mut self.engine;
        if HIDE_ON_INTERRUPT.swap(false, Ordering::AcqRel) {
            self.hidden_until = Some(Instant::now() + Duration::from_millis(300));
        }
        // Lazily initialize thread-free InlineOverlay: arm non-blocking WH_GETMESSAGE on the game
        // UI thread and yield across script_wait(0) frames so PeekMessage runs without stalling.
        // Never fall back to creating a visible top-level HWND on the script thread (prevents AppHangB1).
        if self.overlay.is_none() {
            if self.hwnd_spawner.is_none() && Instant::now() >= self.next_spawn_retry_at {
                if let Some(hwnd) = find_game_window() {
                    self.hwnd_spawner = Some((hwnd, GameThreadHwndSpawner::arm(hwnd)));
                } else {
                    self.next_spawn_retry_at = Instant::now() + Duration::from_millis(500);
                }
            }
            if let Some((target_hwnd, ref mut spawner)) = self.hwnd_spawner {
                match spawner.poll() {
                    SpawnerPoll::Pending => {}
                    SpawnerPoll::Retry => {
                        self.hwnd_spawner = None;
                        self.next_spawn_retry_at = Instant::now() + Duration::from_millis(500);
                    }
                    SpawnerPoll::Ready {
                        hwnd: pre_hwnd,
                        on_game_thread,
                        ..
                    } => {
                        self.hwnd_spawner = None;
                        match InlineOverlay::from_spawner(
                            &self.cfg,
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
                                self.overlay = Some(overlay);
                            }
                            Err(err) => {
                                engine
                                    .logger
                                    .line(&format!("Overlay: init failed: {err:#}, retrying"));
                                self.next_spawn_retry_at = Instant::now() + Duration::from_secs(3);
                            }
                        }
                    }
                }
            }
        }

        let force_reload = REQ_RELOAD_CONFIG.swap(false, Ordering::SeqCst);
        if force_reload || self.last_cfg_poll.elapsed().as_secs() >= 1 {
            self.last_cfg_poll = Instant::now();
            let reloaded = if force_reload {
                self.cfg_watcher
                    .reload()
                    .map_err(|e| engine.logger.line(&format!("Config: reload failed: {e}")))
                    .ok()
            } else {
                self.cfg_watcher.poll_reload()
            };
            if let Some(cfg) = reloaded {
                if force_reload
                    || cfg.general.language != self.cfg.general.language
                    || cfg.general.db_dir != self.cfg.general.db_dir
                {
                    self.loader.request(&cfg, &self.asi_dir);
                }
                update_hotkeys(&cfg);
                self.cfg = cfg;
                engine.logger.line("Config: hot-reloaded LeonidaSub.toml");
            }
        }
        if REQ_CYCLE_BILINGUAL.swap(false, Ordering::SeqCst) {
            cycle_bilingual(&mut self.cfg);
            engine.logger.line(&format!(
                "Hotkey: radio={:?} npc={:?} police={:?}",
                self.cfg.radio.display, self.cfg.npc.display, self.cfg.police.display
            ));
        }
        let force_dump = REQ_FORCE_PROBE_DUMP.swap(false, Ordering::SeqCst);
        let smoke_on = SMOKE_PREVIEW_ON.load(Ordering::Relaxed);
        let visible = MASTER_VISIBLE.load(Ordering::Relaxed)
            && vh.is_game_in_view()
            && self
                .hidden_until
                .is_none_or(|until| Instant::now() >= until);

        let replacing = self.loader.active.is_some();
        if self.loader.poll(&mut engine.logger) && replacing {
            engine.reset_for_database();
            self.current_snap = HudSnapshot::default();
        }
        self.current_snap.visible = visible;
        if visible || force_dump {
            engine.tick(
                self.loader.active.as_ref(),
                &self.cfg,
                &mut self.current_snap,
                force_dump,
                smoke_on,
            );
        }

        if let Some(overlay) = self.overlay.as_mut() {
            if let Some(watch) = &self.pause_watch {
                watch.pulse();
            }
            let t_ov = Instant::now();
            if let Some(err_msg) = overlay.tick(&self.current_snap, &self.cfg) {
                engine.logger.line(&format!("[OVERLAY_ERR] {err_msg}"));
            }
            let layers = overlay.presented_police();
            if layers != self.presented_police || force_dump {
                let (card, banner, caption) = layers.unwrap_or_default();
                engine.logger.line(&format!(
                    "[M3_DRAW] card={card} banner={banner} caption={caption} preview={smoke_on}"
                ));
                self.presented_police = layers;
            }
            let ov_us = t_ov.elapsed().as_micros() as u64;
            if ov_us >= 2000 {
                engine
                    .logger
                    .line(&format!("[PERF_OVERLAY] tick={}us", ov_us));
            }
            if let Some(reason) = overlay.recreate_reason() {
                engine
                    .logger
                    .line(&format!("Overlay: {reason}, restarting"));
                OVERLAY_HWND_RAW.store(0, Ordering::Release);
                self.overlay = None;
                self.presented_police = None;
                self.next_spawn_retry_at = Instant::now() + Duration::from_millis(500);
            }
        }
    }
}

unsafe extern "C" fn script_main() {
    let Some(vh) = ViceHook::get() else {
        return;
    };
    if !acquire_process_singleton() {
        vh.log("[LeonidaSub] another copy is already active in this process");
        return;
    }
    let session = match lifetime::attach(Box::new(Session::new(vh))) {
        Ok(session) => session,
        Err(e) => {
            vh.log(&format!(
                "[LeonidaSub] script fiber initialization failed: {e}"
            ));
            release_process_singleton();
            return;
        }
    };
    while !SHUTDOWN_FLAG.load(Ordering::Acquire) {
        (*session).tick(vh);
        vh.script_wait(0);
    }
    lifetime::detach();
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
fn startup_identifies_the_build_with_full_and_partial_coverage() {
    for resolved in [6, 19] {
        let line = startup_line(0x304, 0x6af783d4, "test", (resolved, 19));
        assert!(line.ends_with(&format!(
            "anchors={resolved}/19 LeonidaSub={}",
            env!("CARGO_PKG_VERSION")
        )));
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
pub extern "system" fn DllMain(
    module: HMODULE,
    reason: u32,
    reserved: *mut core::ffi::c_void,
) -> BOOL {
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
            let purged = lifetime::detach();
            release_process_singleton();
            // ViceHook already removed callbacks before deleting a suspended fiber.
            // A deferred DLL detach must not re-enter its script registry under the loader lock.
            if let Some(vh) = ViceHook::get().filter(|_| !purged) {
                vh.keyboard_handler_unregister(on_keyboard);
                vh.script_unregister(module);
            }
        }
        _ => {}
    }
    BOOL(1)
}
