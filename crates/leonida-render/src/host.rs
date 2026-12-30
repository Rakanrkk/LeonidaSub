//! Dedicated Win32 click-through DirectComposition overlay host thread.

use crate::dcomp::DCompRenderer;
use crate::hdr::DisplayColorInfo;
use crate::inline::{
    cleanup_orphaned_dcomp_windows, compute_hud_content_hash, inset_overlay_rect,
    resolve_target_rect,
};
use crate::layered::LayeredRenderer;
use crate::police::PoliceView;
use anyhow::{Context, Result};
use leonida_core::config::{LeonidaConfig, RenderBackend};
use leonida_core::snapshot::HudSnapshot;
use parking_lot::{Mutex, RwLock};
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, AtomicUsize, Ordering};
use std::sync::mpsc;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};
use windows::core::{s, w, PCWSTR};
use windows::Win32::Foundation::{
    CloseHandle, FreeLibrary, HANDLE, HMODULE, HWND, LPARAM, LRESULT, RECT, WAIT_TIMEOUT, WPARAM,
};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
use windows::Win32::System::LibraryLoader::{
    FreeLibraryAndExitThread, GetModuleHandleExW, GetModuleHandleW, GetProcAddress,
    GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
};
use windows::Win32::System::Threading::{
    CreateThread, CreateWaitableTimerExW, SetWaitableTimer, WaitForSingleObject,
    CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, INFINITE, THREAD_CREATION_FLAGS, TIMER_ALL_ACCESS,
};
use windows::Win32::UI::HiDpi::{
    SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, DispatchMessageW, GetForegroundWindow, IsIconic, IsWindow,
    IsWindowVisible, PeekMessageW, PostMessageW, RegisterClassExW, SetWindowPos, ShowWindowAsync,
    TranslateMessage, UnregisterClassW, CS_HREDRAW, CS_VREDRAW, MSG, PM_REMOVE, SWP_ASYNCWINDOWPOS,
    SWP_NOACTIVATE, SWP_NOOWNERZORDER, SWP_NOSENDCHANGING, SWP_NOZORDER, SW_HIDE,
    SW_SHOWNOACTIVATE, WM_CLOSE, WNDCLASSEXW, WNDPROC, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

const OVERLAY_CLASS_NAME: PCWSTR = w!("LeonidaSubDCompOverlay");
const HUD_ANIM_INTERVAL: Duration = Duration::from_millis(250);
const STOP_JOIN_TIMEOUT_MS: u32 = 1500;
const SHOW_SETTLE_GRACE: Duration = Duration::from_millis(100);

#[derive(Debug, Clone, Default)]
pub struct OverlayHostOptions {
    /// Target game window handle (`0` = cover primary monitor).
    pub target_hwnd: usize,
    /// Force SDR `B8G8R8A8_UNORM` mode even on HDR10 displays.
    pub force_sdr: bool,
    /// Optional explicit backend override (defaults to `config.render.backend`).
    pub backend_override: Option<RenderBackend>,
}

#[derive(Debug, Clone)]
pub struct OverlayInitReport {
    pub backend: RenderBackend,
    pub fallbacks: Vec<String>,
    pub display_info: DisplayColorInfo,
    pub os_sdr_white_nits: f32,
    pub width: u32,
    pub height: u32,
    pub native_font_family: String,
    pub ui_font_family: String,
}

enum OverlayRenderer {
    DComp(Box<DCompRenderer>),
    Layered(Box<LayeredRenderer>),
}

impl OverlayRenderer {
    fn new(
        hwnd: HWND,
        rect: RECT,
        cfg: &LeonidaConfig,
        force_sdr: bool,
        backend: RenderBackend,
    ) -> Result<Self> {
        match backend {
            RenderBackend::Auto | RenderBackend::Dcomp | RenderBackend::Vicehook => {
                Ok(Self::DComp(Box::new(DCompRenderer::new_with_mode(
                    hwnd, rect, cfg, force_sdr, false,
                )?)))
            }
            RenderBackend::SingleSwapchain => Ok(Self::DComp(Box::new(
                DCompRenderer::new_with_mode(hwnd, rect, cfg, force_sdr, true)?,
            ))),
            RenderBackend::Layered => Ok(Self::Layered(Box::new(LayeredRenderer::new(rect, cfg)?))),
        }
    }

    fn display_info(&self) -> DisplayColorInfo {
        match self {
            Self::DComp(r) => r.display_info(),
            Self::Layered(r) => r.display_info(),
        }
    }

    fn os_sdr_white_nits(&self) -> f32 {
        match self {
            Self::DComp(r) => r.os_sdr_white_nits(),
            Self::Layered(r) => r.os_sdr_white_nits(),
        }
    }

    fn native_font_family(&self) -> &str {
        match self {
            Self::DComp(r) => r.native_font_family(),
            Self::Layered(r) => r.native_font_family(),
        }
    }

    fn ui_font_family(&self) -> &str {
        match self {
            Self::DComp(r) => r.ui_font_family(),
            Self::Layered(r) => r.ui_font_family(),
        }
    }

    fn display_refresh_hz(&self, rect: RECT) -> u32 {
        match self {
            Self::DComp(r) => r.display_refresh_hz(rect),
            Self::Layered(r) => r.display_refresh_hz(rect),
        }
    }

    fn refresh_display_info(&mut self, rect: RECT, cfg: &LeonidaConfig) -> bool {
        match self {
            Self::DComp(r) => r.refresh_display_info(rect, cfg),
            Self::Layered(r) => r.check_device_ok(),
        }
    }

    fn resize(&mut self, width: u32, height: u32) -> Result<()> {
        match self {
            Self::DComp(r) => r.resize(width, height),
            Self::Layered(r) => r.resize(width, height),
        }
    }

    fn set_visual_attached(&mut self, attached: bool) -> Result<()> {
        match self {
            Self::DComp(r) => r.set_visual_attached(attached),
            Self::Layered(r) => {
                if !attached {
                    r.reset_animations();
                }
                Ok(())
            }
        }
    }

    fn has_active_lyrics(&self, snapshot: &HudSnapshot, cfg: &LeonidaConfig) -> bool {
        match self {
            Self::DComp(r) => r.has_active_lyrics(snapshot, cfg),
            Self::Layered(r) => r.has_active_lyrics(snapshot, cfg),
        }
    }

    fn has_active_overhead(&self, snapshot: &HudSnapshot, cfg: &LeonidaConfig) -> bool {
        match self {
            Self::DComp(r) => r.has_active_overhead(snapshot, cfg),
            Self::Layered(r) => r.has_active_overhead(snapshot, cfg),
        }
    }

    fn has_active_hud_animations(&self, snapshot: &HudSnapshot, cfg: &LeonidaConfig) -> bool {
        match self {
            Self::DComp(r) => r.has_active_hud_animations(snapshot, cfg),
            Self::Layered(r) => r.has_active_hud_animations(snapshot, cfg),
        }
    }

    fn device_lost(err: &anyhow::Error) -> bool {
        DCompRenderer::device_lost(err) || LayeredRenderer::device_lost(err)
    }
}

struct ThreadHandle(HANDLE);

unsafe impl Send for ThreadHandle {}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PresentedPolice {
    pub layers: (bool, bool, bool),
    pub preview: bool,
}

impl PresentedPolice {
    fn from_frame(snap: &HudSnapshot, cfg: &LeonidaConfig, preview: bool) -> Self {
        let layers = if snap.visible {
            PoliceView::from_hud(snap, cfg).layers()
        } else {
            (false, false, false)
        };
        Self { layers, preview }
    }

    fn record(&mut self, next: Self, force: bool) -> bool {
        std::mem::replace(self, next) != next || force
    }
}

#[derive(Default)]
struct FrameFeedback {
    preview: bool,
    dump: bool,
    draw: Option<PresentedPolice>,
    error: Option<String>,
    last_error: Option<Instant>,
}

impl FrameFeedback {
    fn failed(&mut self, err: &anyhow::Error) {
        if self
            .last_error
            .is_none_or(|t| t.elapsed() >= Duration::from_secs(3))
        {
            self.error = Some(format!("{err:#}"));
            self.last_error = Some(Instant::now());
        }
    }
}

fn encode_backend(backend: RenderBackend) -> u8 {
    match backend {
        RenderBackend::Auto => 0,
        RenderBackend::Dcomp => 1,
        RenderBackend::SingleSwapchain => 2,
        RenderBackend::Layered => 3,
        RenderBackend::Vicehook => 4,
    }
}

fn decode_backend(raw: u8) -> RenderBackend {
    match raw {
        1 => RenderBackend::Dcomp,
        2 => RenderBackend::SingleSwapchain,
        3 => RenderBackend::Layered,
        4 => RenderBackend::Vicehook,
        _ => RenderBackend::Auto,
    }
}

struct OverlayThreadArgs {
    snapshot: Arc<RwLock<HudSnapshot>>,
    config: Arc<RwLock<LeonidaConfig>>,
    stop_flag: Arc<AtomicBool>,
    overlay_hwnd_slot: Arc<AtomicUsize>,
    active_backend_slot: Arc<AtomicU8>,
    submit_gen: Arc<AtomicU64>,
    alive: Arc<AtomicBool>,
    options: OverlayHostOptions,
    init_tx: mpsc::Sender<Result<OverlayInitReport>>,
    module_raw: usize,
    feedback: Arc<Mutex<FrameFeedback>>,
}

/// Manages the background Win32 DirectComposition overlay thread.
pub struct OverlayHost {
    snapshot: Arc<RwLock<HudSnapshot>>,
    config: Arc<RwLock<LeonidaConfig>>,
    stop_flag: Arc<AtomicBool>,
    overlay_hwnd: Arc<AtomicUsize>,
    active_backend: Arc<AtomicU8>,
    submit_gen: Arc<AtomicU64>,
    alive: Arc<AtomicBool>,
    init_report: OverlayInitReport,
    thread: Option<ThreadHandle>,
    feedback: Arc<Mutex<FrameFeedback>>,
}

impl OverlayHost {
    pub fn start(
        snapshot: Arc<RwLock<HudSnapshot>>,
        config: Arc<RwLock<LeonidaConfig>>,
        options: OverlayHostOptions,
    ) -> Result<Self> {
        let stop_flag = Arc::new(AtomicBool::new(false));
        let overlay_hwnd = Arc::new(AtomicUsize::new(0));
        let active_backend = Arc::new(AtomicU8::new(encode_backend(RenderBackend::Auto)));
        let submit_gen = Arc::new(AtomicU64::new(0));
        let alive = Arc::new(AtomicBool::new(false));
        let feedback = Arc::new(Mutex::new(FrameFeedback::default()));
        let (tx, rx) = mpsc::channel::<Result<OverlayInitReport>>();

        let module_raw = retain_self_module().map_or(0usize, |m| m.0 as usize);
        let args = Box::into_raw(Box::new(OverlayThreadArgs {
            snapshot: Arc::clone(&snapshot),
            config: Arc::clone(&config),
            stop_flag: Arc::clone(&stop_flag),
            overlay_hwnd_slot: Arc::clone(&overlay_hwnd),
            active_backend_slot: Arc::clone(&active_backend),
            submit_gen: Arc::clone(&submit_gen),
            alive: Arc::clone(&alive),
            options,
            init_tx: tx,
            module_raw,
            feedback: Arc::clone(&feedback),
        }));

        let handle = match unsafe {
            CreateThread(
                None,
                0,
                Some(overlay_thread_proc),
                Some(args.cast::<c_void>()),
                THREAD_CREATION_FLAGS(0),
                None,
            )
        } {
            Ok(h) => ThreadHandle(h),
            Err(err) => {
                unsafe {
                    drop(Box::from_raw(args));
                    if module_raw != 0 {
                        let _ = FreeLibrary(HMODULE(module_raw as *mut _));
                    }
                }
                return Err(err).context("Failed to spawn DirectComposition overlay thread");
            }
        };

        let init_report = match rx.recv_timeout(Duration::from_secs(5)) {
            Ok(Ok(report)) => report,
            Ok(Err(err)) => {
                unsafe {
                    let _ = WaitForSingleObject(handle.0, 2000);
                    let _ = CloseHandle(handle.0);
                }
                return Err(err);
            }
            Err(err) => {
                stop_flag.store(true, Ordering::SeqCst);
                unsafe {
                    let _ = CloseHandle(handle.0);
                }
                return Err(err)
                    .context("Timed out waiting for DirectComposition overlay initialization");
            }
        };

        Ok(Self {
            snapshot,
            config,
            stop_flag,
            overlay_hwnd,
            active_backend,
            submit_gen,
            alive,
            init_report,
            thread: Some(handle),
            feedback,
        })
    }

    pub fn init_report(&self) -> &OverlayInitReport {
        &self.init_report
    }

    pub fn active_backend(&self) -> RenderBackend {
        decode_backend(self.active_backend.load(Ordering::Acquire))
    }

    pub fn raw_hwnd(&self) -> usize {
        self.overlay_hwnd.load(Ordering::Acquire)
    }

    pub fn is_alive(&self) -> bool {
        self.alive.load(Ordering::Acquire)
    }

    pub fn snapshot(&self) -> &Arc<RwLock<HudSnapshot>> {
        &self.snapshot
    }

    pub fn submit(&self, snap: HudSnapshot, preview: bool, force_dump: bool) {
        {
            let mut frame = self.snapshot.write();
            *frame = snap;
            let mut feedback = self.feedback.lock();
            feedback.preview = preview;
            feedback.dump |= force_dump;
        }
        self.submit_gen.fetch_add(1, Ordering::Release);
    }

    pub fn take_feedback(&self) -> (Option<PresentedPolice>, Option<String>) {
        let mut feedback = self.feedback.lock();
        (feedback.draw.take(), feedback.error.take())
    }

    pub fn config(&self) -> &Arc<RwLock<LeonidaConfig>> {
        &self.config
    }

    /// Non-blocking stop signal safe to call from a keyboard hook or `DllMain(DLL_PROCESS_DETACH)`.
    pub fn signal_stop_nonblocking(&self) {
        self.stop_flag.store(true, Ordering::SeqCst);
        let raw = self.overlay_hwnd.load(Ordering::Acquire);
        if raw != 0 {
            unsafe {
                let _ = PostMessageW(HWND(raw as *mut _), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
        }
    }

    /// Detach the thread handle without joining — MUST be used inside `DllMain(DLL_PROCESS_DETACH)`
    /// to avoid Windows OS Loader Lock deadlock.
    pub fn detach_for_dll_unload(&mut self) {
        self.signal_stop_nonblocking();
        if let Some(handle) = self.thread.take() {
            unsafe {
                let _ = CloseHandle(handle.0);
            }
        }
    }

    pub fn stop(&mut self) {
        let raw = self.overlay_hwnd.load(Ordering::Acquire);
        if raw != 0 {
            unsafe {
                let _ = ShowWindowAsync(HWND(raw as *mut _), SW_HIDE);
            }
        }
        self.signal_stop_nonblocking();
        if let Some(handle) = self.thread.take() {
            unsafe {
                let wait = WaitForSingleObject(handle.0, STOP_JOIN_TIMEOUT_MS);
                if wait == WAIT_TIMEOUT {
                    self.feedback.lock().error = Some(format!(
                        "OverlayHost::stop timed out after {STOP_JOIN_TIMEOUT_MS} ms waiting for overlay thread"
                    ));
                }
                let _ = CloseHandle(handle.0);
            }
        }
    }
}

impl Drop for OverlayHost {
    fn drop(&mut self) {
        self.stop();
    }
}

struct HighResPacer {
    timer: Option<HANDLE>,
}

impl HighResPacer {
    fn new() -> Self {
        let timer = unsafe {
            CreateWaitableTimerExW(
                None,
                None,
                CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
                TIMER_ALL_ACCESS.0,
            )
            .ok()
        };
        Self { timer }
    }

    fn sleep(&self, dur: Duration) {
        if dur.is_zero() {
            return;
        }
        if let Some(timer) = self.timer {
            let ticks = -((dur.as_nanos() / 100).max(1) as i64);
            unsafe {
                if SetWaitableTimer(timer, &ticks, 0, None, None, false).is_ok() {
                    let _ = WaitForSingleObject(timer, INFINITE);
                    return;
                }
            }
        }
        thread::sleep(dur);
    }
}

impl Drop for HighResPacer {
    fn drop(&mut self) {
        if let Some(timer) = self.timer.take() {
            unsafe {
                let _ = CloseHandle(timer);
            }
        }
    }
}

fn retain_self_module() -> Option<HMODULE> {
    let mut handle = HMODULE::default();
    unsafe {
        GetModuleHandleExW(
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS,
            PCWSTR(overlay_thread_proc as *const () as *const u16),
            &mut handle,
        )
        .ok()
        .map(|()| handle)
    }
}

unsafe extern "system" fn overlay_thread_proc(param: *mut c_void) -> u32 {
    let module_raw = {
        let args = Box::from_raw(param.cast::<OverlayThreadArgs>());
        let module_raw = args.module_raw;
        run_overlay_thread_inner(*args);
        module_raw
    };
    if module_raw != 0 {
        FreeLibraryAndExitThread(HMODULE(module_raw as *mut _), 0);
    }
    0
}

fn run_overlay_thread_inner(args: OverlayThreadArgs) {
    let OverlayThreadArgs {
        snapshot,
        config,
        stop_flag,
        overlay_hwnd_slot,
        active_backend_slot,
        submit_gen,
        alive,
        options,
        init_tx,
        feedback,
        ..
    } = args;
    struct AliveGuard(Arc<AtomicBool>);
    impl Drop for AliveGuard {
        fn drop(&mut self) {
            self.0.store(false, Ordering::Release);
        }
    }
    let _alive_guard = AliveGuard(alive);

    unsafe {
        // Never mutate process-wide DPI awareness inside an injected game `.asi`;
        // scope Per-Monitor V2 strictly to our dedicated overlay thread.
        let _ = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }

    let probe = crate::vicehook_backend::EnvironmentProbe::detect(false);
    let initial_cfg = config.read().clone();
    let mut active_requested = options
        .backend_override
        .unwrap_or(initial_cfg.render.backend);
    let result =
        (|| -> Result<(HWND, HMODULE, OverlayRenderer, RECT, RenderBackend, Vec<String>)> {
            let rect = resolve_target_rect(options.target_hwnd)
                .map(inset_overlay_rect)
                .context("No drawable client area")?;
            let candidates =
                crate::vicehook_backend::backend_fallback_chain(active_requested, &probe);
            let mut fallbacks = Vec::new();
            let mut last_err = None;
            for candidate in candidates {
                let (hwnd, class_module) =
                    match create_overlay_window(rect, options.target_hwnd, candidate) {
                        Ok(v) => v,
                        Err(err) => {
                            fallbacks.push(format!("{}: {err:#}", candidate.as_str()));
                            last_err = Some(err);
                            continue;
                        }
                    };
                cleanup_orphaned_dcomp_windows(hwnd);
                match OverlayRenderer::new(hwnd, rect, &initial_cfg, options.force_sdr, candidate) {
                    Ok(renderer) => {
                        return Ok((hwnd, class_module, renderer, rect, candidate, fallbacks));
                    }
                    Err(err) => {
                        destroy_overlay_window(hwnd, class_module);
                        fallbacks.push(format!("{}: {err:#}", candidate.as_str()));
                        last_err = Some(err);
                    }
                }
            }
            Err(last_err.unwrap_or_else(|| anyhow::anyhow!("No overlay backend available")))
        })();

    let (mut hwnd, mut class_module, renderer, mut last_rect, mut active_backend, _fallbacks) =
        match result {
            Ok(ok) => {
                overlay_hwnd_slot.store(ok.0 .0 as usize, Ordering::Release);
                active_backend_slot.store(encode_backend(ok.4), Ordering::Release);
                _alive_guard.0.store(true, Ordering::Release);
                let report = OverlayInitReport {
                    backend: ok.4,
                    fallbacks: ok.5.clone(),
                    display_info: ok.2.display_info(),
                    os_sdr_white_nits: ok.2.os_sdr_white_nits(),
                    width: (ok.3.right - ok.3.left).max(1) as u32,
                    height: (ok.3.bottom - ok.3.top).max(1) as u32,
                    native_font_family: ok.2.native_font_family().to_string(),
                    ui_font_family: ok.2.ui_font_family().to_string(),
                };
                if init_tx.send(Ok(report)).is_err() {
                    stop_flag.store(true, Ordering::Release);
                }
                ok
            }
            Err(err) => {
                let _ = init_tx.send(Err(err));
                unsafe { CoUninitialize() };
                return;
            }
        };

    let start_time = Instant::now();
    let pacer = HighResPacer::new();
    let mut last_hud_frame = start_time;
    let mut last_overhead_frame = start_time;
    let mut display_hz = renderer.display_refresh_hz(last_rect);
    let mut current = Some(renderer);
    let mut next_retry = start_time;
    let mut last_display_check = start_time;
    let mut is_shown = false;
    let mut last_show_request: Option<Instant> = None;
    let mut externally_hidden_at_gen: Option<u64> = None;
    let mut target_eligible = options.target_hwnd == 0;
    let mut last_hud_content = None;
    let mut last_lyrics_content = None;
    let mut last_rendered_visible = false;
    let mut last_had_hud_content = false;
    let mut last_had_lyrics = false;
    let mut force_hud_redraw = false;
    let mut last_rect_check = start_time - Duration::from_secs(1);
    let mut presented = PresentedPolice::default();
    let mut dump_pending = false;
    let report_error = |err: &anyhow::Error| feedback.lock().failed(err);
    let mut report_draw = |draw: PresentedPolice, force: bool| {
        if presented.record(draw, force) {
            feedback.lock().draw = Some(draw);
        }
    };

    while !stop_flag.load(Ordering::Relaxed) {
        unsafe {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }

        if !unsafe { IsWindow(hwnd).as_bool() } {
            break;
        }
        if options.target_hwnd != 0
            && !unsafe { IsWindow(HWND(options.target_hwnd as *mut _)).as_bool() }
        {
            break;
        }
        let cfg = config.read().clone();
        let desired_requested = options.backend_override.unwrap_or(cfg.render.backend);
        if desired_requested != active_requested {
            let candidates: Vec<RenderBackend> =
                crate::vicehook_backend::backend_fallback_chain(desired_requested, &probe)
                    .into_iter()
                    .filter(|&b| b != RenderBackend::Vicehook)
                    .collect();
            let first_candidate = candidates.first().copied().unwrap_or(RenderBackend::Dcomp);
            if first_candidate == active_backend {
                active_requested = desired_requested;
            } else {
                let in_place_dcomp_switch = matches!(
                    (active_backend, first_candidate),
                    (RenderBackend::Dcomp, RenderBackend::SingleSwapchain)
                        | (RenderBackend::SingleSwapchain, RenderBackend::Dcomp)
                );
                if in_place_dcomp_switch {
                    let switch_result = match current.as_mut() {
                        Some(OverlayRenderer::DComp(r)) => r.set_single_swapchain(
                            first_candidate == RenderBackend::SingleSwapchain,
                        ),
                        _ => Ok(()),
                    };
                    match switch_result {
                        Ok(()) => {
                            active_requested = desired_requested;
                            active_backend = first_candidate;
                            active_backend_slot
                                .store(encode_backend(first_candidate), Ordering::Release);
                            last_hud_content = None;
                            last_lyrics_content = None;
                            force_hud_redraw = true;
                        }
                        Err(err) => {
                            report_error(&err);
                            if OverlayRenderer::device_lost(&err) {
                                current = None;
                            }
                        }
                    }
                } else {
                    active_requested = desired_requested;
                    current = None;
                    is_shown = false;
                    last_show_request = None;
                    externally_hidden_at_gen = None;
                    last_hud_content = None;
                    last_lyrics_content = None;
                    last_had_hud_content = false;
                    last_had_lyrics = false;
                    force_hud_redraw = false;
                    overlay_hwnd_slot.store(0, Ordering::Release);
                    destroy_overlay_window(hwnd, class_module);
                    report_draw(PresentedPolice::default(), false);
                    let mut switched = None;
                    let mut last_err = None;
                    for candidate in candidates {
                        let (new_hwnd, new_mod) = match create_overlay_window(
                            last_rect,
                            options.target_hwnd,
                            candidate,
                        ) {
                            Ok(v) => v,
                            Err(err) => {
                                last_err = Some(err);
                                continue;
                            }
                        };
                        match OverlayRenderer::new(
                            new_hwnd,
                            last_rect,
                            &cfg,
                            options.force_sdr,
                            candidate,
                        ) {
                            Ok(new_renderer) => {
                                switched = Some((new_hwnd, new_mod, new_renderer, candidate));
                                break;
                            }
                            Err(err) => {
                                destroy_overlay_window(new_hwnd, new_mod);
                                last_err = Some(err);
                            }
                        }
                    }
                    if let Some((new_hwnd, new_mod, new_renderer, chosen)) = switched {
                        hwnd = new_hwnd;
                        class_module = new_mod;
                        display_hz = new_renderer.display_refresh_hz(last_rect);
                        current = Some(new_renderer);
                        active_backend = chosen;
                        active_backend_slot.store(encode_backend(chosen), Ordering::Release);
                        overlay_hwnd_slot.store(hwnd.0 as usize, Ordering::Release);
                        next_retry = Instant::now();
                    } else {
                        if let Some(err) = last_err {
                            report_error(&err);
                        }
                        break;
                    }
                }
            }
        }
        let now = Instant::now();
        let target = HWND(options.target_hwnd as *mut _);
        let visible = options.target_hwnd == 0
            || unsafe {
                IsWindowVisible(target).as_bool()
                    && !IsIconic(target).as_bool()
                    && (!cfg.general.hide_when_unfocused || GetForegroundWindow() == target)
            };
        if visible != target_eligible || last_rect_check.elapsed() >= Duration::from_millis(250) {
            last_rect_check = now;
            let rect = visible
                .then(|| resolve_target_rect(options.target_hwnd).map(inset_overlay_rect))
                .flatten();
            target_eligible = rect.is_some();
            if let Some(rect) = rect {
                let moved = rect != last_rect;
                if moved || last_display_check.elapsed() >= Duration::from_secs(3) {
                    let width = (rect.right - rect.left).max(1);
                    let height = (rect.bottom - rect.top).max(1);
                    if moved {
                        unsafe {
                            let _ = SetWindowPos(
                                hwnd,
                                HWND::default(),
                                rect.left,
                                rect.top,
                                width,
                                height,
                                SWP_NOACTIVATE
                                    | SWP_NOZORDER
                                    | SWP_NOOWNERZORDER
                                    | SWP_NOSENDCHANGING
                                    | SWP_ASYNCWINDOWPOS,
                            );
                        }
                        last_rect = rect;
                        last_hud_content = None;
                        last_lyrics_content = None;
                        force_hud_redraw = true;
                    }
                    if let Some(r) = current.as_mut() {
                        display_hz = r.display_refresh_hz(rect);
                        if !r.refresh_display_info(rect, &cfg)
                            || (moved
                                && r.resize(width as u32, height as u32)
                                    .inspect_err(report_error)
                                    .is_err())
                        {
                            current = None;
                        }
                    }
                    last_display_check = now;
                }
            }
        }
        if current.is_none() {
            if is_shown {
                unsafe {
                    let _ = ShowWindowAsync(hwnd, SW_HIDE);
                }
                is_shown = false;
                last_show_request = None;
            }
            externally_hidden_at_gen = None;
            if target_eligible && now >= next_retry {
                current =
                    OverlayRenderer::new(hwnd, last_rect, &cfg, options.force_sdr, active_backend)
                        .inspect_err(report_error)
                        .ok();
                if let Some(ref r) = current {
                    display_hz = r.display_refresh_hz(last_rect);
                }
                last_hud_content = None;
                last_lyrics_content = None;
                next_retry = now + Duration::from_secs(3);
            }
        }
        let Some(renderer) = current.as_mut() else {
            if !unsafe { IsWindowVisible(hwnd).as_bool() } {
                report_draw(PresentedPolice::default(), false);
            }
            thread::sleep(Duration::from_millis(25));
            continue;
        };

        let cur_gen = submit_gen.load(Ordering::Acquire);
        let (snap, preview) = {
            let frame = snapshot.read();
            let snap = frame.clone();
            let mut status = feedback.lock();
            dump_pending |= std::mem::take(&mut status.dump);
            (snap, status.preview)
        };
        let hud_content = compute_hud_content_hash(&snap, &cfg);
        let has_hud_content = hud_content.is_some();
        let has_lyrics = renderer.has_active_lyrics(&snap, &cfg);
        let has_overhead = renderer.has_active_overhead(&snap, &cfg);
        let hud_animating = renderer.has_active_hud_animations(&snap, &cfg);
        let window_eligible = is_window_eligible(target_eligible, &snap, &cfg);
        let actually_visible = unsafe { IsWindowVisible(hwnd).as_bool() };

        if !window_eligible {
            externally_hidden_at_gen = None;
            if is_shown || actually_visible {
                if let Err(err) = renderer.set_visual_attached(false) {
                    report_error(&err);
                }
                unsafe {
                    let _ = ShowWindowAsync(hwnd, SW_HIDE);
                }
                is_shown = false;
                last_show_request = None;
                last_hud_content = None;
                last_lyrics_content = None;
                last_rendered_visible = false;
                last_had_hud_content = false;
                last_had_lyrics = false;
                force_hud_redraw = false;
            }
            report_draw(
                PresentedPolice {
                    preview,
                    ..Default::default()
                },
                std::mem::take(&mut dump_pending),
            );
            pacer.sleep(Duration::from_millis(25));
            continue;
        }

        let lyrics_hash = crate::dcomp::lyrics_content_hash(&snap, &cfg);
        let show_settled =
            last_show_request.is_none_or(|t| now.saturating_duration_since(t) >= SHOW_SETTLE_GRACE);
        let show_action = evaluate_show_state(
            is_shown,
            actually_visible,
            show_settled,
            cur_gen,
            &mut externally_hidden_at_gen,
        );
        match show_action {
            ShowAction::SuppressExternalHide => {
                if let Err(err) = renderer.set_visual_attached(false) {
                    report_error(&err);
                }
                is_shown = false;
                last_show_request = None;
                last_hud_content = None;
                last_lyrics_content = None;
                last_rendered_visible = false;
                last_had_hud_content = false;
                last_had_lyrics = false;
                force_hud_redraw = false;
                report_draw(
                    PresentedPolice {
                        preview,
                        ..Default::default()
                    },
                    std::mem::take(&mut dump_pending),
                );
                pacer.sleep(Duration::from_millis(25));
                continue;
            }
            ShowAction::WaitWhileExternallyHidden => {
                report_draw(
                    PresentedPolice {
                        preview,
                        ..Default::default()
                    },
                    std::mem::take(&mut dump_pending),
                );
                pacer.sleep(Duration::from_millis(25));
                continue;
            }
            ShowAction::DrawAndShow | ShowAction::StayShown => {}
        }

        if show_action == ShowAction::DrawAndShow {
            // Render or clear to transparent BEFORE attaching the visual and showing the HWND
            // so a newly shown overlay never exposes stale swapchain contents.
            let dt_hud = (now - last_hud_frame).as_secs_f32().clamp(0.001, 0.1);
            let dt_overhead = (now - last_overhead_frame).as_secs_f32().clamp(0.001, 0.1);
            let elapsed_sec = (now - start_time).as_secs_f32();
            let mut lost = false;
            let mut ready = false;

            match renderer {
                OverlayRenderer::DComp(r) if !r.is_single_swapchain() => {
                    if let Err(err) = r.update_overhead_only(&snap, &cfg, dt_overhead) {
                        report_error(&err);
                        if OverlayRenderer::device_lost(&err) {
                            lost = true;
                        }
                    }
                    if !lost {
                        if let Err(err) = r.update_lyrics_only(&snap, &cfg) {
                            report_error(&err);
                            if OverlayRenderer::device_lost(&err) {
                                lost = true;
                            }
                        }
                    }
                    if !lost {
                        match r
                            .render_hud_frame(&snap, &cfg, dt_hud, elapsed_sec)
                            .inspect_err(report_error)
                        {
                            Ok(true) => ready = true,
                            Ok(false) => {}
                            Err(err) if OverlayRenderer::device_lost(&err) => lost = true,
                            Err(_) => {}
                        }
                    }
                }
                OverlayRenderer::DComp(r) => {
                    match r
                        .render_hud_frame(&snap, &cfg, dt_hud, elapsed_sec)
                        .inspect_err(report_error)
                    {
                        Ok(true) => ready = true,
                        Ok(false) => {}
                        Err(err) if OverlayRenderer::device_lost(&err) => lost = true,
                        Err(_) => {}
                    }
                }
                OverlayRenderer::Layered(r) => {
                    match r
                        .render_frame(hwnd, last_rect, &snap, &cfg, dt_hud, elapsed_sec)
                        .inspect_err(report_error)
                    {
                        Ok(true) => ready = true,
                        Ok(false) => {}
                        Err(err) if OverlayRenderer::device_lost(&err) => lost = true,
                        Err(_) => {}
                    }
                }
            }

            if lost {
                current = None;
                continue;
            }
            if !ready {
                pacer.sleep(Duration::from_millis(4));
                continue;
            }

            if let Err(err) = renderer.set_visual_attached(true) {
                report_error(&err);
                if OverlayRenderer::device_lost(&err) {
                    current = None;
                    continue;
                }
            }
            unsafe {
                let _ = ShowWindowAsync(hwnd, SW_SHOWNOACTIVATE);
            }
            is_shown = true;
            last_show_request = Some(now);
            last_hud_frame = now;
            last_overhead_frame = now;
            last_hud_content = hud_content;
            last_lyrics_content = lyrics_hash;
            last_rendered_visible = snap.visible;
            last_had_hud_content = has_hud_content;
            last_had_lyrics = has_lyrics;
            force_hud_redraw = false;
            report_draw(
                PresentedPolice::from_frame(&snap, &cfg, preview),
                std::mem::take(&mut dump_pending),
            );
            pacer.sleep(Duration::from_millis(16));
            continue;
        }

        let lyrics_dirty =
            lyrics_hash != last_lyrics_content || (lyrics_hash.is_none() && has_lyrics);
        let is_multi_visual_dcomp = matches!(
            renderer,
            OverlayRenderer::DComp(r) if !r.is_single_swapchain()
        );
        let hud_dirty = force_hud_redraw
            || dump_pending
            || hud_content != last_hud_content
            || snap.visible != last_rendered_visible
            || has_hud_content != last_had_hud_content
            || (!is_multi_visual_dcomp && has_lyrics != last_had_lyrics);
        let hud_anim_due = hud_animating && (now - last_hud_frame) >= HUD_ANIM_INTERVAL;
        let plan = frame_update_plan(hud_dirty || hud_anim_due, lyrics_dirty, has_overhead);

        if plan.any() {
            let frame_start = Instant::now();
            let mut lost = false;
            let mut hud_presented = false;

            match renderer {
                OverlayRenderer::DComp(r) if !r.is_single_swapchain() => {
                    if plan.overhead {
                        let dt_overhead =
                            (now - last_overhead_frame).as_secs_f32().clamp(0.001, 0.1);
                        last_overhead_frame = now;
                        if let Err(err) = r.update_overhead_only(&snap, &cfg, dt_overhead) {
                            report_error(&err);
                            if OverlayRenderer::device_lost(&err) {
                                lost = true;
                            }
                        }
                    }

                    if !lost && plan.lyrics {
                        match r.update_lyrics_only(&snap, &cfg) {
                            Ok(_) => {
                                last_lyrics_content = lyrics_hash;
                                last_had_lyrics = has_lyrics;
                            }
                            Err(err) => {
                                report_error(&err);
                                last_lyrics_content = None;
                                if OverlayRenderer::device_lost(&err) {
                                    lost = true;
                                }
                            }
                        }
                    }

                    if !lost && plan.hud {
                        let dt_hud = (now - last_hud_frame).as_secs_f32().clamp(0.001, 0.1);
                        let elapsed_sec = (now - start_time).as_secs_f32();
                        match r
                            .render_hud_frame(&snap, &cfg, dt_hud, elapsed_sec)
                            .inspect_err(report_error)
                        {
                            Ok(true) => {
                                hud_presented = true;
                                force_hud_redraw = false;
                                last_hud_frame = now;
                                last_hud_content = hud_content;
                                last_rendered_visible = snap.visible;
                                last_had_hud_content = has_hud_content;
                                last_had_lyrics = has_lyrics;
                            }
                            Err(err) if OverlayRenderer::device_lost(&err) => lost = true,
                            _ => last_hud_content = None,
                        }
                    }
                }
                OverlayRenderer::DComp(r) => {
                    let dt_hud = (now - last_hud_frame).as_secs_f32().clamp(0.001, 0.1);
                    let elapsed_sec = (now - start_time).as_secs_f32();
                    match r
                        .render_hud_frame(&snap, &cfg, dt_hud, elapsed_sec)
                        .inspect_err(report_error)
                    {
                        Ok(true) => {
                            hud_presented = true;
                            force_hud_redraw = false;
                            last_hud_frame = now;
                            last_overhead_frame = now;
                            last_hud_content = hud_content;
                            last_lyrics_content = lyrics_hash;
                            last_rendered_visible = snap.visible;
                            last_had_hud_content = has_hud_content;
                            last_had_lyrics = has_lyrics;
                        }
                        Err(err) if OverlayRenderer::device_lost(&err) => lost = true,
                        _ => {
                            last_hud_content = None;
                            last_lyrics_content = None;
                        }
                    }
                }
                OverlayRenderer::Layered(r) => {
                    let dt_hud = (now - last_hud_frame).as_secs_f32().clamp(0.001, 0.1);
                    let elapsed_sec = (now - start_time).as_secs_f32();
                    match r
                        .render_frame(hwnd, last_rect, &snap, &cfg, dt_hud, elapsed_sec)
                        .inspect_err(report_error)
                    {
                        Ok(true) => {
                            hud_presented = true;
                            force_hud_redraw = false;
                            last_hud_frame = now;
                            last_overhead_frame = now;
                            last_hud_content = hud_content;
                            last_lyrics_content = lyrics_hash;
                            last_rendered_visible = snap.visible;
                            last_had_hud_content = has_hud_content;
                            last_had_lyrics = has_lyrics;
                        }
                        Err(err) if OverlayRenderer::device_lost(&err) => lost = true,
                        _ => {
                            last_hud_content = None;
                            last_lyrics_content = None;
                        }
                    }
                }
            }

            if hud_presented {
                report_draw(
                    PresentedPolice::from_frame(&snap, &cfg, preview),
                    std::mem::take(&mut dump_pending),
                );
            }
            if lost {
                current = None;
            } else {
                let max_allowed = if active_backend == RenderBackend::Layered {
                    60
                } else {
                    240
                };
                let cap_fps = if cfg.render.max_fps > 0 {
                    cfg.render.max_fps.clamp(30, max_allowed)
                } else {
                    display_hz.clamp(60, max_allowed)
                };
                let target_dt = Duration::from_secs_f64(1.0 / cap_fps as f64);
                let spent = frame_start.elapsed();
                if spent < target_dt {
                    pacer.sleep(target_dt - spent);
                }
            }
        } else {
            pacer.sleep(Duration::from_millis(16));
        }
    }

    overlay_hwnd_slot.store(0, Ordering::Release);
    drop(current);
    destroy_overlay_window(hwnd, class_module);
    report_draw(PresentedPolice::default(), false);
    unsafe {
        CoUninitialize();
    }
}

fn self_module_handle() -> Result<HMODULE> {
    let mut handle = HMODULE::default();
    unsafe {
        GetModuleHandleExW(
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
            PCWSTR(overlay_thread_proc as *const () as *const u16),
            &mut handle,
        )
    }
    .context("GetModuleHandleExW failed for overlay module")?;
    Ok(handle)
}

fn system_def_window_proc() -> Result<WNDPROC> {
    let user32 = unsafe { GetModuleHandleW(w!("user32.dll")) }
        .context("GetModuleHandleW(user32.dll) failed")?;
    let proc = unsafe { GetProcAddress(user32, s!("DefWindowProcW")) }
        .context("GetProcAddress(user32!DefWindowProcW) failed")?;
    Ok(Some(unsafe {
        std::mem::transmute::<
            unsafe extern "system" fn() -> isize,
            unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT,
        >(proc)
    }))
}

fn destroy_overlay_window(hwnd: HWND, class_module: HMODULE) {
    unsafe {
        let _ = DestroyWindow(hwnd);
        let _ = UnregisterClassW(OVERLAY_CLASS_NAME, class_module);
    }
}

fn create_overlay_window(
    rect: RECT,
    target_hwnd: usize,
    backend: RenderBackend,
) -> Result<(HWND, HMODULE)> {
    let hinstance = self_module_handle()?;
    let wnd_proc = system_def_window_proc()?;

    let wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: wnd_proc,
        hInstance: hinstance.into(),
        lpszClassName: OVERLAY_CLASS_NAME,
        ..Default::default()
    };
    unsafe {
        let _ = UnregisterClassW(OVERLAY_CLASS_NAME, hinstance);
        RegisterClassExW(&wc);
    }

    let mut ex_style = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
    if backend != RenderBackend::Layered {
        ex_style |= WS_EX_NOREDIRECTIONBITMAP;
    }
    if target_hwnd == 0 {
        ex_style |= WS_EX_TOPMOST;
    }
    let owner = HWND(target_hwnd as *mut _);

    let hwnd = unsafe {
        CreateWindowExW(
            ex_style,
            OVERLAY_CLASS_NAME,
            w!("LeonidaSub Overlay"),
            WS_POPUP,
            rect.left,
            rect.top,
            (rect.right - rect.left).max(1),
            (rect.bottom - rect.top).max(1),
            owner,
            None,
            hinstance,
            None,
        )
    }
    .inspect_err(|_| unsafe {
        let _ = UnregisterClassW(OVERLAY_CLASS_NAME, hinstance);
    })
    .context("CreateWindowExW for overlay failed")?;

    Ok((hwnd, hinstance))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct FrameUpdatePlan {
    hud: bool,
    lyrics: bool,
    overhead: bool,
}

impl FrameUpdatePlan {
    fn any(self) -> bool {
        self.hud || self.lyrics || self.overhead
    }
}

fn frame_update_plan(hud_due: bool, has_lyrics: bool, has_overhead: bool) -> FrameUpdatePlan {
    FrameUpdatePlan {
        hud: hud_due,
        lyrics: has_lyrics,
        overhead: has_overhead,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ShowAction {
    StayShown,
    SuppressExternalHide,
    WaitWhileExternallyHidden,
    DrawAndShow,
}

fn evaluate_show_state(
    is_shown: bool,
    actually_visible: bool,
    show_settled: bool,
    cur_gen: u64,
    externally_hidden_at_gen: &mut Option<u64>,
) -> ShowAction {
    if let Some(hidden_gen) = *externally_hidden_at_gen {
        if cur_gen == hidden_gen {
            return ShowAction::WaitWhileExternallyHidden;
        }
        *externally_hidden_at_gen = None;
    }
    if is_shown && !actually_visible && show_settled {
        *externally_hidden_at_gen = Some(cur_gen);
        return ShowAction::SuppressExternalHide;
    }
    if !is_shown {
        ShowAction::DrawAndShow
    } else {
        ShowAction::StayShown
    }
}

fn is_window_eligible(target_eligible: bool, snap: &HudSnapshot, cfg: &LeonidaConfig) -> bool {
    target_eligible && (snap.settings.is_some() || (snap.visible && cfg.render.opacity > 0.01))
}

#[cfg(test)]
fn has_overlay_content(
    snap: &HudSnapshot,
    cfg: &LeonidaConfig,
    has_hud_content: bool,
    has_lyrics: bool,
    has_overhead: bool,
    hud_animating: bool,
) -> bool {
    snap.settings.is_some()
        || (snap.visible
            && cfg.render.opacity > 0.01
            && (has_hud_content || has_lyrics || has_overhead || hud_animating))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::overhead::OverheadAnimator;
    use leonida_core::panel::Settings;
    use leonida_core::snapshot::OverheadCaption;

    #[test]
    fn presentation_tracks_drawn_layers_preview_and_forced_samples() {
        let mut snap = HudSnapshot {
            visible: true,
            ..Default::default()
        };
        snap.police.visible = true;
        snap.police.caption_visible = true;
        snap.police.caption_alpha = 1.0;
        snap.police.caption_source = "All units".into();
        let mut cfg = LeonidaConfig::default();
        let mut previous = PresentedPolice::default();
        let draw = PresentedPolice::from_frame(&snap, &cfg, false);
        assert_eq!(draw.layers, (false, false, true));
        assert!(previous.record(draw, false));
        assert!(!previous.record(draw, false));
        assert!(previous.record(draw, true));
        assert!(previous.record(PresentedPolice::from_frame(&snap, &cfg, true), false));
        snap.visible = false;
        assert_eq!(
            PresentedPolice::from_frame(&snap, &cfg, false),
            PresentedPolice::default()
        );
        snap.visible = true;
        cfg.render.opacity = 0.0;
        assert_eq!(
            PresentedPolice::from_frame(&snap, &cfg, false),
            PresentedPolice::default()
        );
        cfg.render.opacity = 1.0;
        cfg.police.show_caption = false;
        assert_eq!(
            PresentedPolice::from_frame(&snap, &cfg, false),
            PresentedPolice::default()
        );
    }

    #[test]
    fn static_hud_keeps_tracking_speech_until_fade_out_finishes() {
        let mut cfg = LeonidaConfig::default();
        cfg.npc.fade_in_ms = 50;
        cfg.npc.fade_out_ms = 100;
        let mut snap = HudSnapshot {
            visible: true,
            ..Default::default()
        };
        let initial = compute_hud_content_hash(&snap, &cfg);
        let mut anim = OverheadAnimator::default();
        snap.overhead_captions.push(OverheadCaption {
            entity_id: 7,
            screen_x: 0.4,
            screen_y: 0.3,
            distance_m: 6.0,
            distance_scale: 1.0,
            alpha: 1.0,
            source: "First".into(),
            translated: "One".into(),
        });
        assert_eq!(
            frame_update_plan(true, false, true),
            FrameUpdatePlan {
                hud: true,
                lyrics: false,
                overhead: true
            }
        );
        anim.step(&snap.overhead_captions, &cfg.npc, 0.06);
        assert!(!anim.is_animating());

        snap.overhead_captions[0].screen_x = 0.6;
        snap.overhead_captions[0].translated = "Two".into();
        let tick = |snap: &HudSnapshot, anim: &mut OverheadAnimator| {
            let changed = compute_hud_content_hash(snap, &cfg) != initial;
            let active = !snap.overhead_captions.is_empty() || anim.has_any();
            assert_eq!(
                frame_update_plan(changed, false, active),
                FrameUpdatePlan {
                    hud: false,
                    lyrics: false,
                    overhead: true
                }
            );
            anim.step(&snap.overhead_captions, &cfg.npc, 0.06);
        };
        tick(&snap, &mut anim);
        let captions = anim.resolved_captions();
        assert_eq!(captions[0].translated, "Two");
        assert!((captions[0].screen_x - 0.6).abs() < 1e-5);

        snap.overhead_captions.clear();
        tick(&snap, &mut anim);
        assert!(anim.is_animating());
        tick(&snap, &mut anim);
        assert!(!anim.has_any());
        assert!(!frame_update_plan(false, false, anim.has_any()).any());
    }

    #[test]
    fn static_hud_routes_scrolling_lyrics_independently() {
        let plan = frame_update_plan(false, true, false);
        assert_eq!(
            plan,
            FrameUpdatePlan {
                hud: false,
                lyrics: true,
                overhead: false
            }
        );
        assert!(plan.any());
    }

    #[test]
    fn window_eligibility_stays_true_during_content_gaps_and_hides_on_unfocus_or_pause() {
        let mut cfg = LeonidaConfig::default();
        let mut snap = HudSnapshot {
            visible: true,
            ..Default::default()
        };
        // Active gameplay with no captions/lyrics/overhead: keep HWND shown & attached (no SW_HIDE blink)
        assert!(is_window_eligible(true, &snap, &cfg));
        assert!(!has_overlay_content(
            &snap, &cfg, false, false, false, false
        ));
        // Active gameplay with radio/police content
        assert!(has_overlay_content(&snap, &cfg, true, false, false, false));

        // Focus loss / minimized: hide HWND
        assert!(!is_window_eligible(false, &snap, &cfg));

        // Paused or globally hidden HUD: hide HWND
        snap.visible = false;
        assert!(!is_window_eligible(true, &snap, &cfg));

        // Zero opacity with no settings panel: hide HWND
        snap.visible = true;
        cfg.render.opacity = 0.0;
        assert!(!is_window_eligible(true, &snap, &cfg));
        assert!(!has_overlay_content(&snap, &cfg, true, true, true, true));

        // Settings panel forces window eligible even when HUD is hidden at zero opacity
        snap.visible = false;
        let panel = Settings::default();
        snap.settings = Some(panel.view(&cfg, "en", &Default::default()));
        assert!(is_window_eligible(true, &snap, &cfg));
        assert!(has_overlay_content(&snap, &cfg, true, false, false, false));
        assert!(!is_window_eligible(false, &snap, &cfg));
    }

    #[test]
    fn external_hide_stays_suppressed_until_submit_gen_advances() {
        let mut hidden_gen = None;

        // Initial show
        assert_eq!(
            evaluate_show_state(false, false, true, 10, &mut hidden_gen),
            ShowAction::DrawAndShow
        );
        assert_eq!(hidden_gen, None);

        // Before show settles, !actually_visible must neither re-show nor suppress
        assert_eq!(
            evaluate_show_state(true, false, false, 10, &mut hidden_gen),
            ShowAction::StayShown
        );
        assert_eq!(hidden_gen, None);

        // External SW_HIDE (e.g. PauseWatch) after show settled suppresses re-showing
        assert_eq!(
            evaluate_show_state(true, false, true, 10, &mut hidden_gen),
            ShowAction::SuppressExternalHide
        );
        assert_eq!(hidden_gen, Some(10));

        // Subsequent ticks with unchanged submit_gen keep overlay hidden
        assert_eq!(
            evaluate_show_state(false, false, true, 10, &mut hidden_gen),
            ShowAction::WaitWhileExternallyHidden
        );
        assert_eq!(hidden_gen, Some(10));

        // Once script fiber resumes and submits a fresh snapshot, overlay restores cleanly
        assert_eq!(
            evaluate_show_state(false, false, true, 11, &mut hidden_gen),
            ShowAction::DrawAndShow
        );
        assert_eq!(hidden_gen, None);
    }

    static OVERLAY_WINDOW_TEST_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn overlay_host_switches_dcomp_and_single_swapchain_in_place() {
        let _guard = OVERLAY_WINDOW_TEST_LOCK.lock();
        let snap = Arc::new(RwLock::new(HudSnapshot::default()));
        let mut initial_cfg = LeonidaConfig::default();
        initial_cfg.render.backend = RenderBackend::Dcomp;
        let cfg = Arc::new(RwLock::new(initial_cfg));
        let Ok(mut host) = OverlayHost::start(
            snap,
            Arc::clone(&cfg),
            OverlayHostOptions {
                target_hwnd: 0,
                force_sdr: true,
                backend_override: None,
            },
        ) else {
            return;
        };
        if host.active_backend() != RenderBackend::Dcomp {
            host.stop();
            return;
        }
        let initial_hwnd = host.raw_hwnd();
        assert_ne!(initial_hwnd, 0);

        cfg.write().render.backend = RenderBackend::SingleSwapchain;
        let deadline = Instant::now() + Duration::from_secs(2);
        while host.active_backend() != RenderBackend::SingleSwapchain && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(host.active_backend(), RenderBackend::SingleSwapchain);
        assert_eq!(host.raw_hwnd(), initial_hwnd);

        cfg.write().render.backend = RenderBackend::Dcomp;
        let deadline = Instant::now() + Duration::from_secs(2);
        while host.active_backend() != RenderBackend::Dcomp && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(host.active_backend(), RenderBackend::Dcomp);
        assert_eq!(host.raw_hwnd(), initial_hwnd);

        host.stop();
        assert!(!host.is_alive());
    }

    #[test]
    fn overlay_host_starts_and_stops_cleanly_across_all_backends() {
        let _guard = OVERLAY_WINDOW_TEST_LOCK.lock();
        for backend in [
            RenderBackend::Dcomp,
            RenderBackend::SingleSwapchain,
            RenderBackend::Layered,
        ] {
            let snap = Arc::new(RwLock::new(HudSnapshot::default()));
            let cfg = Arc::new(RwLock::new(LeonidaConfig::default()));
            if let Ok(mut host) = OverlayHost::start(
                snap,
                cfg,
                OverlayHostOptions {
                    target_hwnd: 0,
                    force_sdr: true,
                    backend_override: Some(backend),
                },
            ) {
                assert_eq!(host.init_report().backend, backend);
                assert!(host.is_alive());
                assert_ne!(host.raw_hwnd(), 0);
                host.stop();
                assert!(!host.is_alive());
            }
        }
    }

    #[test]
    #[ignore = "requires a Windows desktop with DirectComposition"]
    fn hidden_windows_render_live_layout_changes_on_all_overlay_backends() -> Result<()> {
        let rect = RECT {
            left: 0,
            top: 0,
            right: 1280,
            bottom: 720,
        };
        let mut snap = crate::layout::draggable_captions();
        snap.layout_cursor = Some((0.5, 0.5));
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        }
        for backend in [
            RenderBackend::Dcomp,
            RenderBackend::SingleSwapchain,
            RenderBackend::Layered,
        ] {
            let (hwnd, module) = create_overlay_window(rect, 0, backend)?;
            let rendered = (|| -> Result<()> {
                let mut cfg = LeonidaConfig::default();
                let mut renderer = OverlayRenderer::new(hwnd, rect, &cfg, true, backend)?;
                for frame in 0..4 {
                    match frame {
                        1 => {
                            cfg.music.offset_x = -0.45;
                            cfg.radio.offset_y = -0.2;
                            cfg.police.caption_offset_y = -0.6;
                        }
                        2 => {
                            cfg.music.font_scale = 1.5;
                            cfg.music.background_opacity = 0.0;
                            cfg.police.caption_max_width_px = 480.0;
                        }
                        _ => {}
                    }
                    match &mut renderer {
                        OverlayRenderer::DComp(r) => {
                            if !r.is_single_swapchain() {
                                assert_eq!(r.update_lyrics_only(&snap, &cfg)?, frame != 3);
                            }
                            r.render_hud_frame(&snap, &cfg, 0.016, 0.0)?;
                        }
                        OverlayRenderer::Layered(r) => {
                            assert!(r.render_frame(hwnd, rect, &snap, &cfg, 0.016, 0.0)?);
                        }
                    }
                }
                Ok(())
            })();
            destroy_overlay_window(hwnd, module);
            rendered?;
        }
        unsafe {
            CoUninitialize();
        }
        Ok(())
    }

    #[test]
    fn overlay_window_class_uses_system_def_window_proc_and_unregisters() {
        let _guard = OVERLAY_WINDOW_TEST_LOCK.lock();
        let self_module = self_module_handle().unwrap();
        let user32 = unsafe { GetModuleHandleW(w!("user32.dll")) }.unwrap();
        let ntdll = unsafe { GetModuleHandleW(w!("ntdll.dll")) }.unwrap();
        let wnd_proc = system_def_window_proc().unwrap().unwrap();
        let mut proc_module = HMODULE::default();
        unsafe {
            GetModuleHandleExW(
                GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS
                    | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
                PCWSTR(wnd_proc as *const () as *const u16),
                &mut proc_module,
            )
            .unwrap();
        }
        assert_ne!(proc_module, self_module);
        assert!(proc_module == user32 || proc_module == ntdll);

        let rect = RECT {
            left: 0,
            top: 0,
            right: 64,
            bottom: 64,
        };
        for _ in 0..2 {
            let (hwnd, module) = create_overlay_window(rect, 0, RenderBackend::Dcomp).unwrap();
            assert_eq!(module, self_module);
            assert!(unsafe { IsWindow(hwnd).as_bool() });
            destroy_overlay_window(hwnd, module);
            assert!(!unsafe { IsWindow(hwnd).as_bool() });
        }
    }
}
