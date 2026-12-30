#![allow(non_snake_case)]
//! LeonidaSub ASI entry point. ViceHook owns the subtitle state and a dedicated DComp host draws it.

mod input;
mod lifetime;
mod loader;
#[cfg(test)]
mod pixels_tests;
mod updater;
mod window;

use crate::input::on_keyboard;
use crate::lifetime::{retain_module, PauseWatch};
use crate::loader::Loader;
use crate::updater::{Updater, UpdaterEvent};
use crate::window::{find_game_window, resolve_module_dir, window_client_size};
use leonida_core::config::{ConfigWatcher, LeonidaConfig, RenderBackend};
use leonida_core::controls::Chord;
use leonida_core::diag::{format_diagnostic_report, DiagnosticReportInput};
use leonida_core::i18n::{system_locale, Locale, Message};
use leonida_core::panel::{Event, Settings};
use leonida_core::placement::{Edit, LayoutEditor};
use leonida_core::snapshot::HudSnapshot;
use leonida_probe::{LiveProbeEngine, ResolvedAnchors};
use leonida_render::{
    emergency_hide_overlay_hwnd, present_dx12, resolve_auto_backend, Dx12PresentOverhead,
    EnvironmentProbe, OverlayHost, OverlayHostOptions, VicehookRenderer, VicehookTextureOps,
};
use leonida_vicehook::abi::{
    VH_BLOCK_KEYBOARD, VH_BLOCK_MOUSE, VH_BLOCK_MOUSE_POINTER, VH_BLOCK_PAD_NAV,
};
use leonida_vicehook::{ViceHook, ViceHookHost};
use parking_lot::RwLock;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, BOOL, HANDLE, HMODULE, HWND, WAIT_OBJECT_0};
use windows::Win32::System::LibraryLoader::DisableThreadLibraryCalls;
use windows::Win32::System::Threading::{
    CreateSemaphoreW, GetCurrentProcessId, ReleaseSemaphore, WaitForSingleObject,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON};
use windows::Win32::UI::WindowsAndMessaging::IsWindow;

const DLL_PROCESS_ATTACH: u32 = 1;
const DLL_PROCESS_DETACH: u32 = 0;

static ASI_MODULE_RAW: AtomicUsize = AtomicUsize::new(0);
static SINGLETON_SEM_RAW: AtomicUsize = AtomicUsize::new(0);
static IS_PRIMARY_INSTANCE: AtomicBool = AtomicBool::new(false);
static SHUTDOWN_FLAG: AtomicBool = AtomicBool::new(false);
static HIDE_ON_INTERRUPT: AtomicBool = AtomicBool::new(false);
static EXIT_PREVIEW: AtomicBool = AtomicBool::new(false);
static OVERLAY_HWND_RAW: AtomicUsize = AtomicUsize::new(0);
static PRESENT_CB_ID: AtomicI32 = AtomicI32::new(0);

const XINPUT_PAD_NAV_MASK: u32 = 0x330F;
const PRESENT_DRAIN_TIMEOUT: Duration = Duration::from_millis(500);
const DLSS_FG_POLL_INTERVAL: Duration = Duration::from_secs(2);
const RENDERER_RETRY_COOLDOWN: Duration = Duration::from_secs(5);
const MOUSE_RELEASE_DRAIN_TIMEOUT: Duration = Duration::from_millis(250);

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct MouseReleaseDrain {
    was_editing: bool,
    deadline: Option<Instant>,
}

impl MouseReleaseDrain {
    fn update(&mut self, editing: bool, buttons_held: bool, now: Instant) -> bool {
        if editing {
            self.was_editing = true;
            self.deadline = None;
            return true;
        }
        if self.was_editing {
            self.was_editing = false;
            if buttons_held {
                self.deadline = Some(now + MOUSE_RELEASE_DRAIN_TIMEOUT);
                return true;
            }
            self.deadline = None;
            return false;
        }
        if let Some(deadline) = self.deadline {
            if buttons_held && now < deadline {
                return true;
            }
            self.deadline = None;
        }
        false
    }
}

fn physical_mouse_buttons_held() -> bool {
    unsafe {
        GetAsyncKeyState(VK_LBUTTON.0 as i32) < 0 || GetAsyncKeyState(VK_RBUTTON.0 as i32) < 0
    }
}

struct VicehookBackendOps {
    vh: &'static ViceHook,
}

struct PresentOverheadSession {
    inner: *mut Dx12PresentOverhead,
}

impl PresentOverheadSession {
    fn register(vh: &ViceHook, snap: HudSnapshot, cfg: LeonidaConfig) -> Option<Self> {
        let raw = Box::into_raw(Box::new(Dx12PresentOverhead::new(snap, cfg)));
        present_dx12::activate_present_overhead(raw);
        match unsafe { vh.present_register(present_dx12::present_callback, raw.cast()) } {
            Some(id) => {
                PRESENT_CB_ID.store(id, Ordering::Release);
                Some(Self { inner: raw })
            }
            None => {
                present_dx12::close_present_gate();
                unsafe { drop(Box::from_raw(raw)) };
                None
            }
        }
    }

    fn update(&self, snap: HudSnapshot, cfg: LeonidaConfig) {
        unsafe { (*self.inner).update(snap, cfg) };
    }

    fn is_active(&self) -> bool {
        unsafe { (*self.inner).is_active() }
    }

    fn has_failed(&self) -> bool {
        unsafe { (*self.inner).has_failed() }
    }
}

impl Drop for PresentOverheadSession {
    fn drop(&mut self) {
        present_dx12::close_present_gate();
        let id = PRESENT_CB_ID.swap(0, Ordering::AcqRel);
        if id > 0 {
            if let Some(vh) = ViceHook::get() {
                vh.present_unregister(id);
            }
        }
        if present_dx12::drain_present_gate(PRESENT_DRAIN_TIMEOUT) {
            unsafe { drop(Box::from_raw(self.inner)) };
        } else if let Some(vh) = ViceHook::get() {
            vh.log(
                "[LeonidaSub] Warning: DX12 present callback did not drain in 500ms; leaking overhead state to avoid UAF",
            );
        }
    }
}

impl VicehookTextureOps for VicehookBackendOps {
    fn create_texture_from_pixels(&mut self, bgra: &[u32], width: i32, height: i32) -> Option<i32> {
        self.vh.create_texture_from_pixels(bgra, width, height)
    }

    fn set_texture_pixels(&mut self, texture: i32, bgra: &[u32], width: i32, height: i32) -> bool {
        self.vh.set_texture_pixels(texture, bgra, width, height)
    }

    fn release_texture(&mut self, texture: i32) {
        self.vh.release_texture(texture);
    }

    fn draw_image(&mut self, texture: i32, x: f32, y: f32, w: f32, h: f32, opacity: f32) {
        self.vh.draw_image(texture, x, y, w, h, opacity);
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

struct Session {
    asi_dir: PathBuf,
    cfg_watcher: ConfigWatcher,
    last_cfg_poll: Instant,
    cfg: LeonidaConfig,
    settings: Settings,
    preview: bool,
    layout: LayoutEditor,
    last_config_error: Option<String>,
    last_overlay_error: Option<String>,
    current_snap: HudSnapshot,
    engine: LiveProbeEngine,
    loader: Loader,
    updater: Updater,
    pause_watch: Option<PauseWatch>,
    hidden_until: Option<Instant>,
    overlay: Option<OverlayHost>,
    vicehook_renderer: Option<VicehookRenderer<VicehookBackendOps>>,
    present_overhead: Option<PresentOverheadSession>,
    active_backend: RenderBackend,
    backend_fallbacks: Vec<String>,
    next_vicehook_retry_at: Option<Instant>,
    next_present_retry_at: Option<Instant>,
    dlss_fg_detected: bool,
    next_dlss_fg_check_at: Option<Instant>,
    present_fg_skipped_logged: bool,
    overlay_config: Arc<RwLock<LeonidaConfig>>,
    input_hwnd: Option<usize>,
    next_overlay_retry_at: Instant,
    input_owner: Option<(i32, u32)>,
    mouse_release_drain: MouseReleaseDrain,
    last_pad_buttons: u16,
    last_frame_at: Instant,
    diag_notice: Option<(Message, bool)>,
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
        let updater = Updater::spawn_startup(asi_dir.clone(), current_cfg.general.auto_update);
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
            layout: LayoutEditor::default(),
            last_config_error: None,
            last_overlay_error: None,
            current_snap: HudSnapshot::default(),
            engine,
            loader,
            updater,
            pause_watch,
            hidden_until: None,
            overlay: None,
            vicehook_renderer: None,
            present_overhead: None,
            active_backend: current_cfg.render.backend,
            backend_fallbacks: Vec::new(),
            next_vicehook_retry_at: None,
            next_present_retry_at: None,
            dlss_fg_detected: false,
            next_dlss_fg_check_at: None,
            present_fg_skipped_logged: false,
            overlay_config: Arc::new(RwLock::new(current_cfg.clone())),
            input_hwnd: None,
            next_overlay_retry_at: Instant::now(),
            input_owner: None,
            mouse_release_drain: MouseReleaseDrain::default(),
            last_pad_buttons: 0,
            last_frame_at: Instant::now(),
            diag_notice: None,
        }
    }

    fn sync_input_isolation(&mut self, vh: &ViceHook, editing: bool) {
        let mouse_editing = editing && vh.api().get_mouse_state.is_some();
        let isolate_mouse = self.mouse_release_drain.update(
            mouse_editing,
            physical_mouse_buttons_held(),
            Instant::now(),
        );
        let module = HMODULE(ASI_MODULE_RAW.load(Ordering::Relaxed) as *mut _);
        let mask = if self.settings.open {
            VH_BLOCK_KEYBOARD | VH_BLOCK_PAD_NAV
        } else if isolate_mouse {
            VH_BLOCK_MOUSE | VH_BLOCK_MOUSE_POINTER
        } else {
            0
        };
        if self.input_owner.map_or(0, |(_, old)| old) != mask {
            if let Some((id, _)) = self.input_owner.take() {
                vh.input_owner_pop(id);
            }
            if mask != 0 && vh.api().input_owner_pop.is_some() {
                self.input_owner = vh
                    .input_owner_push(module, "LeonidaSub", mask)
                    .map(|id| (id, mask));
            }
        }
        if self.settings.open {
            vh.hold_game_pad(module, "LeonidaSub", XINPUT_PAD_NAV_MASK);
            if mask != 0 && self.input_owner.is_none() {
                unsafe { (vh.api().block_game_input)(mask) };
            }
        } else if isolate_mouse && self.owns_input(vh) {
            if editing {
                vh.hold_game_pad(module, "LeonidaSub", 0x2000);
            }
            if mask != 0 && self.input_owner.is_none() {
                unsafe { (vh.api().block_game_input)(mask) };
            }
        }
    }

    fn owns_input(&self, vh: &ViceHook) -> bool {
        self.input_owner
            .is_none_or(|(id, _)| vh.input_owner_is_top(id))
    }

    fn update_layout(&mut self, vh: &ViceHook, in_view: bool) {
        let editing = self.preview
            && !self.settings.open
            && in_view
            && (self.overlay.is_some() || self.vicehook_renderer.is_some())
            && self.input_hwnd.is_some_and(input::accepts_input);
        self.sync_input_isolation(vh, editing);
        let sample = self
            .input_hwnd
            .filter(|_| editing && self.owns_input(vh))
            .and_then(|target| {
                let (w, h) = window_client_size(target)?;
                let size = (w as f32, h as f32);
                Some((input::pointer(vh, target, size)?, size))
            });
        let cursor = sample.and_then(|(pointer, _)| pointer.cursor());
        let edit = if let Some((pointer, size)) = sample {
            self.layout.update_preview(&self.cfg, pointer, size)
        } else {
            self.layout.cancel()
        };
        if cursor != self.current_snap.layout_cursor || edit != Edit::Idle {
            if self.preview && cursor.is_some() != self.current_snap.layout_cursor.is_some() {
                self.current_snap.probe_status = None;
            }
            self.current_snap.layout_cursor = cursor;
            self.current_snap.revision = self.current_snap.revision.wrapping_add(1);
        }
        match edit {
            Edit::Idle => (),
            Edit::Preview(position) => position.apply(&mut self.overlay_config.write()),
            Edit::Cancel => *self.overlay_config.write() = self.cfg.clone(),
            Edit::Save(position) => {
                let mut next = self.cfg.clone();
                position.apply(&mut next);
                match self.cfg_watcher.persist(&self.cfg, &next) {
                    Ok(()) => self.apply_config(next, false),
                    Err(err) => {
                        *self.overlay_config.write() = self.cfg.clone();
                        self.config_error("save layout", err);
                        let locale = Locale::resolve_system(&self.cfg.general.ui_language);
                        self.current_snap.probe_status =
                            Some(locale.text(Message::SaveError).to_owned());
                    }
                }
            }
        }
        if self.cfg.render.opacity <= 0.01 {
            let opacity = if self.preview {
                1.0
            } else {
                self.cfg.render.opacity
            };
            if self.overlay_config.read().render.opacity != opacity {
                self.overlay_config.write().render.opacity = opacity;
            }
        }
    }

    fn poll_gamepad_nav(&mut self, vh: &ViceHook, in_view: bool) -> Vec<Chord> {
        if !in_view || !self.input_hwnd.is_some_and(input::accepts_input) {
            self.last_pad_buttons = 0;
            return Vec::new();
        }
        let vh_pad = vh.get_pad_state().map(|p| p.buttons);
        let xinput_pad = input::poll_xinput_buttons();
        let winmm_pad = input::poll_winmm_playstation_buttons();
        if vh_pad.is_none() && xinput_pad.is_none() && winmm_pad.is_none() {
            return Vec::new();
        }
        let buttons = vh_pad.unwrap_or(0) | xinput_pad.unwrap_or(0) | winmm_pad.unwrap_or(0);
        let prev = self.last_pad_buttons;
        self.last_pad_buttons = buttons;

        if leonida_core::controls::pad_chord_triggered(
            prev,
            buttons,
            self.cfg.hotkeys.panel_pad_mask,
        ) {
            self.settings.toggle_by_pad();
            self.diag_notice = None;
            self.current_snap.settings = None;
            input::update(&self.cfg.hotkeys, self.settings.open);
            return Vec::new();
        }
        if !self.settings.open {
            if self.preview && buttons & !prev & 0x2000 != 0 && self.owns_input(vh) {
                self.preview = false;
            }
            return Vec::new();
        }
        let pressed = buttons & !prev;
        if pressed == 0 {
            return Vec::new();
        }
        let map: &[(u16, u32)] = &[
            (0x0001, 0xcb), // DPAD_UP
            (0x0002, 0xcc), // DPAD_DOWN
            (0x0004, 0xcd), // DPAD_LEFT
            (0x0008, 0xce), // DPAD_RIGHT
            (0x0100, 0xc7), // LB
            (0x0200, 0xc8), // RB
            (0x1000, 0xc3), // A
            (0x2000, 0xc4), // B
        ];
        map.iter()
            .filter_map(|&(bit, vk)| ((pressed & bit) != 0).then_some(Chord { vk, mods: 0 }))
            .collect()
    }

    fn export_diagnostics(&mut self, vh: &ViceHook) {
        let health = self.engine.anchors.channel_health();
        let map_health = |h: leonida_probe::ProbeChannelHealth| match h {
            leonida_probe::ProbeChannelHealth::Active => leonida_core::diag::ChannelHealth::Active,
            leonida_probe::ProbeChannelHealth::Degraded(r) => {
                leonida_core::diag::ChannelHealth::Degraded(r)
            }
            leonida_probe::ProbeChannelHealth::Disabled(m) => {
                leonida_core::diag::ChannelHealth::Disabled(m)
            }
        };
        let channels = vec![
            (
                "Radio & Lyrics".into(),
                self.cfg.general.language.clone(),
                map_health(health.radio_lyrics),
            ),
            (
                "Pedestrians".into(),
                self.cfg.general.language.clone(),
                map_health(health.pedestrians),
            ),
            (
                "Police".into(),
                self.cfg.general.language.clone(),
                map_health(health.police),
            ),
        ];
        let log_path = self.asi_dir.join("LeonidaSub.probe.log");
        let probe_log_tail = std::fs::read_to_string(&log_path)
            .map(|s| {
                let lines: Vec<String> = s.lines().map(str::to_owned).collect();
                let start = lines.len().saturating_sub(40);
                lines[start..].to_vec()
            })
            .unwrap_or_default();
        let host_loader = format!(
            "{} (hook=0x{:X}, build={})",
            vh.layer_name().unwrap_or_else(|| "unknown/0.3.x".into()),
            vh.hook_version(),
            vh.hook_build().unwrap_or_else(|| "n/a".into()),
        );
        let input = DiagnosticReportInput {
            version: env!("CARGO_PKG_VERSION").to_string(),
            os_summary: format!("Windows ({})", std::env::consts::ARCH),
            host_loader,
            requested_backend: self.cfg.render.backend.as_str().to_string(),
            active_backend: self.active_backend.as_str().to_string(),
            backend_fallbacks: self.backend_fallbacks.clone(),
            ui_language: self.cfg.general.ui_language.clone(),
            subtitle_language: self.cfg.general.language.clone(),
            channels,
            anchor_rvas: Vec::new(),
            probe_log_tail,
            known_paths: vec![(
                self.asi_dir.to_string_lossy().into_owned(),
                "<MODS_DIR>".into(),
            )],
            issues_url: "https://github.com/Rakanrkk/LeonidaSub/issues".into(),
        };
        let report = format_diagnostic_report(&input);
        let out_path = self.asi_dir.join("LeonidaSub.diag.txt");
        match std::fs::write(&out_path, report) {
            Ok(()) => {
                self.diag_notice = Some((Message::DiagSaved, false));
                self.engine
                    .logger
                    .line("Diagnostics exported to LeonidaSub.diag.txt");
            }
            Err(err) => {
                self.settings.diag_failed();
                self.diag_notice = None;
                self.engine
                    .logger
                    .line(&format!("Diagnostics export failed: {err}"));
            }
        }
        self.current_snap.settings = None;
    }

    fn apply_config(&mut self, next: LeonidaConfig, force_reload: bool) {
        if force_reload
            || next.general.language != self.cfg.general.language
            || next.general.db_dir != self.cfg.general.db_dir
        {
            self.loader.request(&next, &self.asi_dir);
        }
        if next.render.backend != self.cfg.render.backend {
            self.next_vicehook_retry_at = None;
            self.next_present_retry_at = None;
        }
        self.layout.discard_drag();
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

    fn process_input(&mut self, vh: &ViceHook, in_view: bool) -> bool {
        let mut force_reload = false;
        let mut dump = false;
        let mut export_diag = false;

        let mut keys = match input::take(in_view) {
            None if self.settings.open => {
                self.settings.dismiss();
                self.diag_notice = None;
                self.current_snap.settings = None;
                input::update(&self.cfg.hotkeys, false);
                Vec::new()
            }
            Some(k) => k,
            None => Vec::new(),
        };
        keys.extend(self.poll_gamepad_nav(vh, in_view));

        if !keys.is_empty() {
            let installed = self
                .loader
                .active
                .as_ref()
                .map_or(&[][..], |db| db.stats.available_languages.as_slice());
            let mut next = self.cfg.clone();
            let mut changed = false;
            self.diag_notice = None;
            for key in keys {
                match self.settings.input(key, &mut next, installed) {
                    Event::None => (),
                    Event::Preview => self.preview = !self.preview,
                    Event::EditLayout => self.preview = true,
                    Event::Reload => force_reload = true,
                    Event::Dump => dump = true,
                    Event::ExportDiag => {
                        dump = true;
                        export_diag = true;
                    }
                    Event::CheckUpdate => {
                        self.diag_notice = Some((Message::UpdateChecking, false));
                        self.updater
                            .trigger_manual(self.asi_dir.clone(), self.cfg.general.auto_update);
                    }
                    Event::Changed => changed = true,
                }
            }
            if changed {
                match self.cfg_watcher.persist(&self.cfg, &next) {
                    Ok(()) => {
                        self.apply_config(next, false);
                    }
                    Err(e) => {
                        self.settings.save_failed();
                        self.config_error("save", e);
                    }
                }
            }
            self.current_snap.settings = None;
            input::update(&self.cfg.hotkeys, self.settings.open);
        }
        if export_diag {
            self.export_diagnostics(vh);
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

    fn poll_updater(&mut self, vh: &ViceHook) {
        let events = self.updater.poll();
        if events.is_empty() {
            return;
        }
        let locale = Locale::resolve_system(&self.cfg.general.ui_language);
        for ev in events {
            match ev {
                UpdaterEvent::Updated { latest, .. } => {
                    let ver = latest.as_deref().unwrap_or("?");
                    self.engine
                        .logger
                        .line(&format!("Updater: updated to v{ver}"));
                    self.diag_notice = Some((Message::UpdateApplied, false));
                    self.current_snap.settings = None;
                    vh.show_notification(&format!(
                        "{} (v{ver})",
                        locale.text(Message::UpdateApplied)
                    ));
                }
                UpdaterEvent::UpdateAvailable { latest, .. } => {
                    let ver = latest.as_deref().unwrap_or("?");
                    self.engine
                        .logger
                        .line(&format!("Updater: update available v{ver}"));
                    self.diag_notice = Some((Message::UpdateAvailable, false));
                    self.current_snap.settings = None;
                }
                UpdaterEvent::UpToDate { manual } => {
                    if manual {
                        self.diag_notice = Some((Message::UpdateUpToDate, false));
                        self.current_snap.settings = None;
                    }
                }
                UpdaterEvent::Unavailable { manual } => {
                    if manual {
                        self.diag_notice = Some((Message::UpdateUnavailable, true));
                        self.current_snap.settings = None;
                    }
                }
                UpdaterEvent::Failed { error, manual } => {
                    self.engine
                        .logger
                        .line(&format!("Updater: failed: {error}"));
                    if manual {
                        self.diag_notice = Some((Message::UpdateFailed, true));
                        self.current_snap.settings = None;
                    }
                }
            }
        }
    }

    fn tick(&mut self, vh: &ViceHook) {
        self.poll_updater(vh);
        let engine = &mut self.engine;
        if let Some(overlay) = &self.overlay {
            OVERLAY_HWND_RAW.store(overlay.raw_hwnd(), Ordering::Release);
            self.active_backend = overlay.active_backend();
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
        if EXIT_PREVIEW.swap(false, Ordering::AcqRel) && !self.settings.open {
            self.preview = false;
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
                input::attach(hwnd, &self.cfg.hotkeys, self.settings.open);
                self.input_hwnd = Some(hwnd);
            }
        }
        let now = Instant::now();
        let probe = EnvironmentProbe::detect(vh.supports_pixel_textures());
        let vicehook_retry_ready = self.next_vicehook_retry_at.is_none_or(|at| now >= at);
        let auto_wants_vicehook = self.cfg.render.backend == RenderBackend::Auto
            && resolve_auto_backend(&probe) == RenderBackend::Vicehook
            && vicehook_retry_ready
            && (self.overlay.is_none() || self.next_vicehook_retry_at.is_none());
        let want_vicehook = (self.cfg.render.backend == RenderBackend::Vicehook
            || auto_wants_vicehook)
            && vh.supports_pixel_textures();
        if want_vicehook && self.overlay.is_some() {
            if let Some(watch) = &self.pause_watch {
                watch.disarm();
            }
            OVERLAY_HWND_RAW.store(0, Ordering::Release);
            self.overlay.take();
        } else if !want_vicehook && self.vicehook_renderer.is_some() {
            self.present_overhead.take();
            self.vicehook_renderer.take();
        }

        if self.overlay.is_none()
            && self.vicehook_renderer.is_none()
            && (self.cfg.general.enabled || self.settings.open || self.preview)
            && now >= self.next_overlay_retry_at
        {
            if want_vicehook && vicehook_retry_ready {
                if let Ok(vh_ref) = ViceHook::init() {
                    let (w, h) = self
                        .input_hwnd
                        .or_else(find_game_window)
                        .and_then(window_client_size)
                        .unwrap_or((1920, 1080));
                    match VicehookRenderer::new(VicehookBackendOps { vh: vh_ref }, w, h, &self.cfg)
                    {
                        Ok(renderer) => {
                            self.next_vicehook_retry_at = None;
                            self.active_backend = RenderBackend::Vicehook;
                            self.last_overlay_error = None;
                            engine
                                .logger
                                .line(&format!("Overlay: VicehookRenderer active ({w}x{h})"));
                            self.vicehook_renderer = Some(renderer);
                        }
                        Err(err) => {
                            let entry = format!("vicehook: {err:#}");
                            if !self.backend_fallbacks.contains(&entry)
                                && self.backend_fallbacks.len() < 16
                            {
                                self.backend_fallbacks.push(entry);
                            }
                            self.next_vicehook_retry_at = Some(now + RENDERER_RETRY_COOLDOWN);
                            if self.cfg.render.backend == RenderBackend::Auto {
                                self.next_overlay_retry_at = now;
                            } else {
                                self.next_overlay_retry_at = now + RENDERER_RETRY_COOLDOWN;
                            }
                        }
                    }
                }
            } else if !want_vicehook {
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
                            self.active_backend = rep.backend;
                            self.backend_fallbacks = rep.fallbacks.clone();
                            OVERLAY_HWND_RAW.store(overlay.raw_hwnd(), Ordering::Release);
                            let swap_fmt = if rep.display_info.is_hdr {
                                "fp16"
                            } else {
                                "bgra8"
                            };
                            engine.logger.line(&format!(
                            "Overlay: host OK backend={} hwnd=0x{:X} {}x{} hdr={} fmt={} os_white={:.1}nits fonts=({}/{})",
                            rep.backend.as_str(),
                            overlay.raw_hwnd(),
                            rep.width,
                            rep.height,
                            rep.display_info.display_is_hdr,
                            swap_fmt,
                            rep.os_sdr_white_nits,
                            rep.native_font_family,
                            rep.ui_font_family
                        ));
                            vh.log(&format!(
                            "[LeonidaSub] Overlay host ready (backend={}, {}x{}, hdr={}, fmt={})",
                            rep.backend.as_str(),
                            rep.width,
                            rep.height,
                            rep.display_info.display_is_hdr,
                            swap_fmt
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
        }

        if self
            .overlay
            .as_ref()
            .is_some_and(|overlay| !overlay.is_alive())
        {
            if let Some(watch) = &self.pause_watch {
                watch.disarm();
            }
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
        let force_dump = self.process_input(vh, in_view);
        self.update_layout(vh, in_view);
        let smoke_on = self.preview;
        let visible = (self.cfg.general.enabled || smoke_on) && in_view;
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
            let locale = Locale::resolve_system(&self.cfg.general.ui_language);
            let message = if self.current_snap.layout_cursor.is_some() {
                Message::LayoutGuide
            } else {
                Message::Preview
            };
            self.current_snap.probe_status =
                Some(format!("LeonidaSub  ·  {}", locale.text(message)));
        }
        if self.settings.open && self.current_snap.settings.is_none() {
            let channels = self
                .loader
                .active
                .as_ref()
                .map(|db| &db.stats.channel_languages);
            let mut view = self.settings.view(
                &self.cfg,
                system_locale().bcp47(),
                channels.unwrap_or(&Default::default()),
            );
            if let Some((msg, is_err)) = self.diag_notice {
                let locale = Locale::resolve_system(&self.cfg.general.ui_language);
                view.notice = Some((locale.text(msg), is_err));
            }
            self.current_snap.settings = Some(view);
        }
        if self.vicehook_renderer.is_none() && self.present_overhead.is_some() {
            self.present_overhead.take();
        } else if self.vicehook_renderer.is_some() {
            let fg_now = Instant::now();
            if !self.dlss_fg_detected && self.next_dlss_fg_check_at.is_none_or(|at| fg_now >= at) {
                if present_dx12::is_dlss_fg_active() {
                    self.dlss_fg_detected = true;
                } else {
                    self.next_dlss_fg_check_at = Some(fg_now + DLSS_FG_POLL_INTERVAL);
                }
            }
            if self.dlss_fg_detected {
                if self.present_overhead.is_some() {
                    self.present_overhead.take();
                }
                if !self.present_fg_skipped_logged {
                    self.present_fg_skipped_logged = true;
                    vh.log(
                        "[LeonidaSub] DLSS Frame Generation detected (sl.dlss_g/nvngx_dlssg); using ViceHook sprite overhead instead of DX12 present hook",
                    );
                    engine.logger.line(
                        "Overlay: DLSS Frame Generation detected (sl.dlss_g/nvngx_dlssg); using ViceHook sprite overhead instead of DX12 present hook",
                    );
                }
            } else if self.present_overhead.is_none()
                && vh.supports_present_callback()
                && self
                    .next_present_retry_at
                    .is_none_or(|at| Instant::now() >= at)
            {
                match PresentOverheadSession::register(
                    vh,
                    self.current_snap.clone(),
                    self.overlay_config.read().clone(),
                ) {
                    Some(po) => {
                        self.next_present_retry_at = None;
                        engine.logger.line(
                            "Overlay: presentRegister active for per-present DX12 overhead captions",
                        );
                        self.present_overhead = Some(po);
                    }
                    None => {
                        self.next_present_retry_at = Some(Instant::now() + RENDERER_RETRY_COOLDOWN);
                    }
                }
            }
        }

        let dt_sec = self
            .last_frame_at
            .elapsed()
            .as_secs_f32()
            .clamp(0.001, 0.25);
        self.last_frame_at = Instant::now();
        if let Some(renderer) = &mut self.vicehook_renderer {
            if let Some((w, h)) = self.input_hwnd.and_then(window_client_size) {
                renderer.resize(w, h);
            }
            let cfg_now = self.overlay_config.read().clone();
            let mut skip_overhead = false;
            let mut present_failed = false;
            if let Some(po) = &self.present_overhead {
                if po.has_failed() {
                    present_failed = true;
                } else {
                    po.update(self.current_snap.clone(), cfg_now.clone());
                    skip_overhead = po.is_active();
                }
            }
            if present_failed {
                self.present_overhead.take();
                self.next_present_retry_at = Some(Instant::now() + RENDERER_RETRY_COOLDOWN);
                skip_overhead = false;
                engine.logger.line(
                    "Overlay: presentRegister D3D11On12 failed, falling back to VicehookRenderer overhead",
                );
            }
            renderer.set_skip_overhead(skip_overhead);
            if let Err(err) = renderer.render_frame(&self.current_snap, &cfg_now, dt_sec) {
                engine
                    .logger
                    .line(&format!("[OVERLAY_ERR] VicehookRenderer: {err:#}"));
            }
        } else if let Some(overlay) = &self.overlay {
            overlay.submit(self.current_snap.clone(), smoke_on, force_dump);
            if let Some(watch) = &self.pause_watch {
                watch.pulse();
            }
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.present_overhead.take();
        self.updater.shutdown();
        if let Some(vh) = ViceHook::get() {
            if let Some((id, _)) = self.input_owner.take() {
                vh.input_owner_pop(id);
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
    while !lifetime::is_shutting_down() {
        (*session).tick(vh);
        vh.script_wait(0);
    }
    if let Some(vh) = ViceHook::get() {
        if let Some((id, _)) = (*session).input_owner.take() {
            vh.input_owner_pop(id);
        }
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

#[test]
fn mouse_release_drain_holds_until_release_or_timeout_and_cancels_on_reentry() {
    let t0 = Instant::now();
    let mut drain = MouseReleaseDrain::default();

    assert!(!drain.update(false, true, t0));
    assert!(drain.update(true, true, t0));

    // Exiting while button is held keeps isolation active.
    assert!(drain.update(false, true, t0 + Duration::from_millis(10)));
    assert!(drain.update(false, true, t0 + Duration::from_millis(100)));

    // Releasing clears immediately.
    assert!(!drain.update(false, false, t0 + Duration::from_millis(120)));
    assert!(!drain.update(false, true, t0 + Duration::from_millis(130)));

    // Timeout forces release after 250ms even if button stays held.
    let t1 = t0 + Duration::from_millis(200);
    assert!(drain.update(true, true, t1));
    assert!(drain.update(false, true, t1));
    assert!(drain.update(false, true, t1 + Duration::from_millis(249)));
    assert!(!drain.update(false, true, t1 + MOUSE_RELEASE_DRAIN_TIMEOUT));
    assert!(!drain.update(false, true, t1 + Duration::from_millis(300)));

    // Re-entering editing cancels pending drain cleanly.
    let t2 = t0 + Duration::from_secs(1);
    assert!(drain.update(true, true, t2));
    assert!(drain.update(false, true, t2));
    assert!(drain.update(true, false, t2 + Duration::from_millis(50)));
    assert!(!drain.update(false, false, t2 + Duration::from_millis(60)));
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
            present_dx12::close_present_gate();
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
                let present_id = PRESENT_CB_ID.swap(0, Ordering::AcqRel);
                if present_id > 0 {
                    vh.present_unregister(present_id);
                }
                vh.keyboard_handler_unregister(on_keyboard);
                vh.script_unregister(module);
            }
        }
        _ => {}
    }
    BOOL(1)
}
