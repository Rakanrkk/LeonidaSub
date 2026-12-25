#![allow(non_snake_case)]
//! LeonidaSub ASI entry point. ViceHook owns the subtitle state and a dedicated DComp host draws it.

mod input;
mod lifetime;
mod loader;
#[cfg(test)]
mod pixels_tests;
mod window;

use crate::input::on_keyboard;
use crate::lifetime::{retain_module, PauseWatch};
use crate::loader::Loader;
use crate::window::{find_game_window, resolve_module_dir};
use leonida_core::config::{ConfigWatcher, LeonidaConfig};
use leonida_core::panel::{Event, Settings};
use leonida_core::snapshot::HudSnapshot;
use leonida_probe::{LiveProbeEngine, ResolvedAnchors};
use leonida_render::{emergency_hide_overlay_hwnd, OverlayHost, OverlayHostOptions};
use leonida_vicehook::{ViceHook, ViceHookHost};
use parking_lot::RwLock;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, BOOL, HANDLE, HMODULE, HWND, WAIT_OBJECT_0};
use windows::Win32::System::LibraryLoader::DisableThreadLibraryCalls;
use windows::Win32::System::Threading::{
    CreateSemaphoreW, GetCurrentProcessId, ReleaseSemaphore, WaitForSingleObject,
};
use windows::Win32::UI::WindowsAndMessaging::IsWindow;

const DLL_PROCESS_ATTACH: u32 = 1;
const DLL_PROCESS_DETACH: u32 = 0;

static ASI_MODULE_RAW: AtomicUsize = AtomicUsize::new(0);
static SINGLETON_SEM_RAW: AtomicUsize = AtomicUsize::new(0);
static IS_PRIMARY_INSTANCE: AtomicBool = AtomicBool::new(false);
static SHUTDOWN_FLAG: AtomicBool = AtomicBool::new(false);
static HIDE_ON_INTERRUPT: AtomicBool = AtomicBool::new(false);
static OVERLAY_HWND_RAW: AtomicUsize = AtomicUsize::new(0);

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

struct Session {
    asi_dir: PathBuf,
    cfg_watcher: ConfigWatcher,
    last_cfg_poll: Instant,
    cfg: LeonidaConfig,
    settings: Settings,
    preview: bool,
    last_config_error: Option<String>,
    last_overlay_error: Option<String>,
    current_snap: HudSnapshot,
    engine: LiveProbeEngine,
    loader: Loader,
    pause_watch: Option<PauseWatch>,
    hidden_until: Option<Instant>,
    overlay: Option<OverlayHost>,
    overlay_config: Arc<RwLock<LeonidaConfig>>,
    input_hwnd: Option<usize>,
    next_overlay_retry_at: Instant,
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
        let host = ViceHookHost::new(vh);
        let anchors = ResolvedAnchors::resolve(&host);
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
            cfg: current_cfg.clone(),
            settings: Settings::default(),
            preview: false,
            last_config_error: None,
            last_overlay_error: None,
            current_snap: HudSnapshot::default(),
            engine,
            loader,
            pause_watch,
            hidden_until: None,
            overlay: None,
            overlay_config: Arc::new(RwLock::new(current_cfg.clone())),
            input_hwnd: None,
            next_overlay_retry_at: Instant::now(),
        }
    }

    fn apply_config(&mut self, next: LeonidaConfig, force_reload: bool) {
        if force_reload
            || next.general.language != self.cfg.general.language
            || next.general.db_dir != self.cfg.general.db_dir
        {
            self.loader.request(&next, &self.asi_dir);
        }
        self.cfg = next;
        *self.overlay_config.write() = self.cfg.clone();
        if self.preview {
            self.current_snap.probe_status = None;
        }
        self.last_config_error = None;
        self.current_snap.settings = None;
        input::update(&self.cfg.hotkeys, self.settings.open);
    }

    fn config_error(&mut self, action: &str, err: anyhow::Error) {
        let message = format!("Config: {action} failed for LeonidaSub.toml: {err:#}");
        if self.last_config_error.as_ref() != Some(&message) {
            self.engine.logger.line(&message);
            self.last_config_error = Some(message);
        }
    }

    fn process_input(&mut self, in_view: bool) -> bool {
        let mut force_reload = false;
        let mut dump = false;
        match input::take(in_view) {
            None if self.settings.open => {
                self.settings.dismiss();
                self.current_snap.settings = None;
                input::update(&self.cfg.hotkeys, false);
            }
            Some(keys) if !keys.is_empty() => {
                let installed = self
                    .loader
                    .active
                    .as_ref()
                    .map_or(&[][..], |db| db.stats.available_languages.as_slice());
                let mut next = self.cfg.clone();
                let mut changed = false;
                for key in keys {
                    match self.settings.input(key, &mut next, installed) {
                        Event::None => (),
                        Event::Preview => self.preview = !self.preview,
                        Event::Reload => force_reload = true,
                        Event::Dump | Event::ExportDiag => dump = true,
                        Event::Changed => changed = true,
                    }
                }
                if changed {
                    match self.cfg_watcher.persist(&self.cfg, &next) {
                        Ok(()) => self.apply_config(next, false),
                        Err(e) => {
                            self.settings.save_failed();
                            self.config_error("save", e);
                        }
                    }
                }
                self.current_snap.settings = None;
                input::update(&self.cfg.hotkeys, self.settings.open);
            }
            _ => (),
        }
        if force_reload || self.last_cfg_poll.elapsed().as_secs() >= 1 {
            self.last_cfg_poll = Instant::now();
            let result = if force_reload {
                self.cfg_watcher.reload().map(Some)
            } else {
                self.cfg_watcher.try_poll_reload()
            };
            match result {
                Ok(Some(next)) => {
                    self.apply_config(next, force_reload);
                    self.engine
                        .logger
                        .line("Config: hot-reloaded LeonidaSub.toml");
                }
                Ok(None) => (),
                Err(e) => self.config_error("reload", e),
            }
        }
        dump
    }

    fn tick(&mut self, vh: &ViceHook) {
        let engine = &mut self.engine;
        if let Some(overlay) = &self.overlay {
            OVERLAY_HWND_RAW.store(overlay.raw_hwnd(), Ordering::Release);
            let (draw, error) = overlay.take_feedback();
            if let Some(error) = error {
                engine.logger.line(&format!("[OVERLAY_ERR] {error}"));
            }
            if let Some(draw) = draw {
                let (card, banner, caption) = draw.layers;
                engine.logger.line(&format!(
                    "[M3_DRAW] card={card} banner={banner} caption={caption} preview={}",
                    draw.preview
                ));
            }
        }
        if HIDE_ON_INTERRUPT.swap(false, Ordering::AcqRel) {
            self.hidden_until = Some(Instant::now() + Duration::from_millis(300));
        }
        if self
            .input_hwnd
            .is_some_and(|hwnd| !unsafe { IsWindow(HWND(hwnd as *mut _)).as_bool() })
        {
            self.input_hwnd = None;
            input::detach();
        }
        if self.input_hwnd.is_none() {
            if let Some(hwnd) = find_game_window() {
                input::attach(hwnd, &self.cfg.hotkeys);
                self.input_hwnd = Some(hwnd);
            }
        }
        if self.overlay.is_none()
            && (self.cfg.general.enabled || self.settings.open || self.preview)
            && Instant::now() >= self.next_overlay_retry_at
        {
            if let Some(target_hwnd) = find_game_window() {
                match OverlayHost::start(
                    Arc::new(RwLock::new(HudSnapshot::default())),
                    Arc::clone(&self.overlay_config),
                    OverlayHostOptions {
                        target_hwnd,
                        force_sdr: false,
                        backend_override: None,
                    },
                ) {
                    Ok(overlay) => {
                        let rep = overlay.init_report().clone();
                        OVERLAY_HWND_RAW.store(overlay.raw_hwnd(), Ordering::Release);
                        engine.logger.line(&format!(
                            "Overlay: host OK backend={} hwnd=0x{:X} {}x{} hdr={} os_white={:.1}nits fonts=({}/{})",
                            rep.backend.as_str(),
                            overlay.raw_hwnd(),
                            rep.width,
                            rep.height,
                            rep.display_info.is_hdr,
                            rep.os_sdr_white_nits,
                            rep.native_font_family,
                            rep.ui_font_family
                        ));
                        vh.log(&format!(
                            "[LeonidaSub] Overlay host ready (backend={}, {}x{}, hdr={})",
                            rep.backend.as_str(),
                            rep.width,
                            rep.height,
                            rep.display_info.is_hdr
                        ));
                        self.last_overlay_error = None;
                        self.overlay = Some(overlay);
                    }
                    Err(err) => {
                        let message =
                            format!("[OVERLAY_ERR] Overlay: init failed: {err:#}, retrying");
                        if self.last_overlay_error.as_ref() != Some(&message) {
                            engine.logger.line(&message);
                            self.last_overlay_error = Some(message);
                        }
                        self.next_overlay_retry_at = Instant::now() + Duration::from_secs(3);
                    }
                }
            } else {
                self.next_overlay_retry_at = Instant::now() + Duration::from_millis(500);
            }
        }

        if self
            .overlay
            .as_ref()
            .is_some_and(|overlay| !overlay.is_alive())
        {
            OVERLAY_HWND_RAW.store(0, Ordering::Release);
            self.overlay.take();
            self.input_hwnd = None;
            input::detach();
            self.next_overlay_retry_at = Instant::now() + Duration::from_millis(500);
        }

        let in_view = vh.is_game_in_view()
            && self
                .hidden_until
                .is_none_or(|until| Instant::now() >= until);
        let force_dump = self.process_input(in_view);
        let smoke_on = self.preview;
        let visible = self.cfg.general.enabled && in_view;
        let engine = &mut self.engine;

        let replacing = self.loader.active.is_some();
        if self.loader.poll(&mut engine.logger) {
            self.current_snap.settings = None;
            if replacing {
                engine.reset_for_database();
                self.current_snap = HudSnapshot::default();
            }
        }
        self.current_snap.visible = visible;
        if visible || force_dump {
            let host = ViceHookHost::new(vh);
            engine.tick(
                &host,
                self.loader.active.as_ref(),
                &self.cfg,
                &mut self.current_snap,
                force_dump,
                smoke_on,
            );
        }

        if smoke_on && self.current_snap.probe_status.is_none() {
            use leonida_core::i18n::{Locale, Message};
            let locale = Locale::resolve(&self.cfg.general.ui_language, input::system_locale());
            self.current_snap.probe_status =
                Some(format!("LeonidaSub  ·  {}", locale.text(Message::Preview)));
        }
        if self.settings.open && self.current_snap.settings.is_none() {
            let channels = self
                .loader
                .active
                .as_ref()
                .map(|db| &db.stats.channel_languages);
            self.current_snap.settings = Some(self.settings.view(
                &self.cfg,
                input::system_locale(),
                channels.unwrap_or(&Default::default()),
            ));
        }
        if let Some(overlay) = &self.overlay {
            overlay.submit(self.current_snap.clone(), smoke_on, force_dump);
            if let Some(watch) = &self.pause_watch {
                watch.pulse();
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

#[test]
fn startup_identifies_the_build_with_full_and_partial_coverage() {
    for resolved in [12, 25] {
        let line = startup_line(0x304, 0x6af783d4, "test", (resolved, 25));
        assert!(line.ends_with(&format!(
            "anchors={resolved}/25 LeonidaSub={}",
            env!("CARGO_PKG_VERSION")
        )));
    }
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
            if let Ok(vh) = ViceHook::init() {
                vh.keyboard_handler_register(on_keyboard);
                vh.script_register(module, script_main);
            }
        }
        DLL_PROCESS_DETACH => {
            SHUTDOWN_FLAG.store(true, Ordering::SeqCst);
            OVERLAY_HWND_RAW.store(0, Ordering::Release);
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
