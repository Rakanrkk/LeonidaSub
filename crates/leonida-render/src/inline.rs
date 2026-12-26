//! Single-threaded DirectComposition overlay driven directly from the host's script thread.
//!
//! Designed specifically for `.asi` plugins hosted by ViceHook so ZERO background threads stay
//! alive inside the DLL during `FreeLibrary` (`Insert` plugin reload), completely eliminating
//! both Windows OS Loader Lock deadlocks and unmapped-code crashes on unload.
//!
//! When `target_hwnd != 0`, the overlay HWND is created as a child of the game window. A one-shot
//! thread hook is attempted first, with a script-thread child fallback for hosts that do not pump
//! the hooked message class. The child relationship keeps frame-generation layers from selecting
//! the overlay as a presentation target.

use crate::dcomp::DCompRenderer;
use crate::host::{OverlayHostOptions, OverlayInitReport};
use crate::police::PoliceView;
use anyhow::{Context, Result};
use leonida_core::config::{HdrWhiteLevelMode, LeonidaConfig};
use leonida_core::snapshot::HudSnapshot;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicUsize, Ordering};
use std::time::{Duration, Instant};
use windows::core::{s, w, PCWSTR};
use windows::Win32::Foundation::{
    BOOL, FARPROC, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM,
};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::HiDpi::{
    SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, CreateWindowExW, DestroyWindow, DispatchMessageW, EnumChildWindows,
    EnumWindows, GetClassNameW, GetClientRect, GetForegroundWindow, GetParent, GetSystemMetrics,
    GetWindow, GetWindowLongW, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindow,
    IsWindowVisible, PeekMessageW, PostMessageW, SetWindowLongPtrW, SetWindowPos,
    SetWindowsHookExW, ShowWindowAsync, TranslateMessage, UnhookWindowsHookEx, GWLP_WNDPROC,
    GWL_EXSTYLE, GW_OWNER, HHOOK, HWND_NOTOPMOST, HWND_TOPMOST, MSG, PM_REMOVE, SM_CXSCREEN,
    SM_CYSCREEN, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOOWNERZORDER, SWP_NOSENDCHANGING,
    SWP_NOZORDER, SW_HIDE, SW_SHOWNOACTIVATE, WH_GETMESSAGE, WM_CLOSE, WM_NULL, WNDPROC,
    WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_EX_TRANSPARENT, WS_POPUP,
};

const INLINE_CLASS_NAME: PCWSTR = w!("STATIC");
const INLINE_CLASS_STR: &str = "Static";
const INLINE_WINDOW_TITLE: PCWSTR = w!("LeonidaSub Overlay");
const INLINE_WINDOW_TITLE_STR: &str = "LeonidaSub Overlay";

/// Inset overlay height by 2 px so the game window (e.g. 3840x2160) is strictly larger than
/// the overlay (3840x2158), preventing ViceHook's window finder from ever picking the overlay.
#[inline]
pub(crate) fn inset_overlay_rect(rect: RECT) -> RECT {
    let h = (rect.bottom - rect.top - 2).max(1);
    RECT {
        left: rect.left,
        top: rect.top,
        right: rect.right,
        bottom: rect.top + h,
    }
}

#[inline]
fn overlay_rect_for_target(target_hwnd: usize, rect: RECT) -> RECT {
    if target_hwnd == 0 {
        inset_overlay_rect(rect)
    } else {
        rect
    }
}

struct ScopedPerMonitorDpi(DPI_AWARENESS_CONTEXT);

impl ScopedPerMonitorDpi {
    fn enter() -> Self {
        let prev =
            unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        Self(prev)
    }
}

impl Drop for ScopedPerMonitorDpi {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            unsafe {
                let _ = SetThreadDpiAwarenessContext(self.0);
            }
        }
    }
}

// One-shot state for creating the overlay HWND on the game's UI thread via a thread hook.
static HOOK_PENDING: AtomicBool = AtomicBool::new(false);
static HOOK_DONE: AtomicBool = AtomicBool::new(false);
static HOOK_RESULT_HWND: AtomicIsize = AtomicIsize::new(0);
static HOOK_OWNER_HWND: AtomicIsize = AtomicIsize::new(0);
static HOOK_RECT_LEFT: AtomicIsize = AtomicIsize::new(0);
static HOOK_RECT_TOP: AtomicIsize = AtomicIsize::new(0);
static HOOK_RECT_RIGHT: AtomicIsize = AtomicIsize::new(0);
static HOOK_RECT_BOTTOM: AtomicIsize = AtomicIsize::new(0);
static ARMED_HOOK_HANDLE: AtomicUsize = AtomicUsize::new(0);

unsafe extern "system" fn one_shot_create_hook(
    code: i32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if code >= 0 && HOOK_PENDING.swap(false, Ordering::AcqRel) {
        let rect = RECT {
            left: HOOK_RECT_LEFT.load(Ordering::Acquire) as i32,
            top: HOOK_RECT_TOP.load(Ordering::Acquire) as i32,
            right: HOOK_RECT_RIGHT.load(Ordering::Acquire) as i32,
            bottom: HOOK_RECT_BOTTOM.load(Ordering::Acquire) as i32,
        };
        let owner_raw = HOOK_OWNER_HWND.load(Ordering::Acquire);
        let owner = if owner_raw != 0 {
            Some(HWND(owner_raw as *mut _))
        } else {
            None
        };
        if let Ok(hwnd) = create_inline_window(rect, owner) {
            HOOK_RESULT_HWND.store(hwnd.0 as isize, Ordering::Release);
        }
        HOOK_DONE.store(true, Ordering::Release);
    }
    CallNextHookEx(HHOOK::default(), code, wparam, lparam)
}

#[inline]
fn is_window_topmost(hwnd: HWND) -> bool {
    let ex = unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 };
    (ex & WS_EX_TOPMOST.0) != 0
}

fn is_inline_window(hwnd: HWND) -> bool {
    let mut pid = 0;
    let mut class = [0u16; 64];
    unsafe {
        if GetWindowThreadProcessId(hwnd, Some(&mut pid)) == 0 || pid != GetCurrentProcessId() {
            return false;
        }
        let len = GetClassNameW(hwnd, &mut class) as usize;
        if !String::from_utf16_lossy(&class[..len]).eq_ignore_ascii_case(INLINE_CLASS_STR) {
            return false;
        }
        let mut title = [0u16; 64];
        let title_len = GetWindowTextW(hwnd, &mut title) as usize;
        String::from_utf16_lossy(&title[..title_len]) == INLINE_WINDOW_TITLE_STR
    }
}

fn belongs_to_target(hwnd: HWND, target: HWND) -> bool {
    !target.0.is_null()
        && unsafe { GetParent(hwnd) == Ok(target) || GetWindow(hwnd, GW_OWNER) == Ok(target) }
}

fn position_overlay(hwnd: HWND, target: HWND, rect: RECT) -> Result<()> {
    if !target.0.is_null() && unsafe { GetParent(hwnd) } == Ok(target) {
        let flags = SWP_NOACTIVATE
            | SWP_NOOWNERZORDER
            | SWP_NOSENDCHANGING
            | SWP_ASYNCWINDOWPOS
            | SWP_NOZORDER;
        return unsafe {
            SetWindowPos(
                hwnd,
                HWND::default(),
                0,
                0,
                (rect.right - rect.left).max(1),
                (rect.bottom - rect.top).max(1),
                flags,
            )
        }
        .context("SetWindowPos child overlay failed");
    }
    let mut flags = SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_NOSENDCHANGING | SWP_ASYNCWINDOWPOS;
    let topmost = !target.0.is_null() && is_window_topmost(target);
    if topmost == is_window_topmost(hwnd) {
        flags |= SWP_NOZORDER;
    }
    unsafe {
        SetWindowPos(
            hwnd,
            if topmost {
                HWND_TOPMOST
            } else {
                HWND_NOTOPMOST
            },
            rect.left,
            rect.top,
            rect.right - rect.left,
            rect.bottom - rect.top,
            flags,
        )
    }
    .context("SetWindowPos failed")
}

/// Immediately unhooks any in-flight window-creation hook. Safe to call from
/// `DllMain(DLL_PROCESS_DETACH)` if reload happens during the first few frames.
pub fn cancel_pending_game_thread_hook() {
    HOOK_PENDING.store(false, Ordering::SeqCst);
    let raw = ARMED_HOOK_HANDLE.swap(0, Ordering::SeqCst);
    if raw != 0 {
        unsafe {
            let _ = UnhookWindowsHookEx(HHOOK(raw as *mut _));
        }
    }
}

pub(crate) fn is_overlay_window(hwnd: HWND) -> bool {
    let mut pid = 0;
    let mut class = [0u16; 64];
    unsafe {
        if GetWindowThreadProcessId(hwnd, Some(&mut pid)) == 0 || pid != GetCurrentProcessId() {
            return false;
        }
        let len = GetClassNameW(hwnd, &mut class) as usize;
        let cls = String::from_utf16_lossy(&class[..len]);
        if cls == "LeonidaSubDCompOverlay" {
            return true;
        }
        if !cls.eq_ignore_ascii_case(INLINE_CLASS_STR) {
            return false;
        }
        let mut title = [0u16; 64];
        let title_len = GetWindowTextW(hwnd, &mut title) as usize;
        String::from_utf16_lossy(&title[..title_len]) == INLINE_WINDOW_TITLE_STR
    }
}

pub(crate) fn cleanup_orphaned_dcomp_windows(keep_hwnd: HWND) {
    struct Ctx {
        pid: u32,
        keep: isize,
    }
    unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = &*(lparam.0 as *const Ctx);
        if hwnd.0 as isize == ctx.keep {
            return BOOL(1);
        }
        let mut pid: u32 = 0;
        let tid = GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid != ctx.pid {
            return BOOL(1);
        }
        let mut class = [0u16; 64];
        let len = GetClassNameW(hwnd, &mut class) as usize;
        if String::from_utf16_lossy(&class[..len]) == "LeonidaSubDCompOverlay" {
            let _ = ShowWindowAsync(hwnd, SW_HIDE);
            if tid == windows::Win32::System::Threading::GetCurrentThreadId() {
                let _ = DestroyWindow(hwnd);
            } else {
                let _ = PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
            }
        }
        BOOL(1)
    }

    let ctx = Ctx {
        pid: unsafe { GetCurrentProcessId() },
        keep: keep_hwnd.0 as isize,
    };
    unsafe {
        let _ = EnumWindows(Some(enum_cb), LPARAM(&ctx as *const Ctx as isize));
    }
}

/// Demoting an owned popup can also demote its owner. Hide it without changing Z order.
pub fn emergency_hide_overlay_hwnd(raw_hwnd: usize) {
    if raw_hwnd == 0 {
        return;
    }
    let hwnd = HWND(raw_hwnd as *mut _);
    if is_overlay_window(hwnd) {
        unsafe {
            let _ = ShowWindowAsync(hwnd, SW_HIDE);
        }
    }
}

/// Non-blocking multi-frame spawner that yields back to the game loop (`script_wait(0)`) so the
/// game's main UI thread can run its message pump and execute our one-shot thread hook without
/// blocking or stalling.
pub struct GameThreadHwndSpawner {
    target_hwnd: usize,
    rect: RECT,
    frames_waited: u32,
    max_frames: u32,
    armed: bool,
}

pub enum SpawnerPoll {
    Pending,
    /// Hook timed out or failed while `target_hwnd != 0`. The caller re-arms after a short delay
    /// and keeps the overlay as a child window.
    Retry {
        detail: Option<String>,
    },
    Ready {
        hwnd: Option<HWND>,
        rect: RECT,
        on_game_thread: bool,
    },
}

impl GameThreadHwndSpawner {
    pub fn arm(target_hwnd: usize) -> Self {
        let _dpi = ScopedPerMonitorDpi::enter();
        let rect =
            resolve_target_rect(target_hwnd).map(|rect| overlay_rect_for_target(target_hwnd, rect));
        let mut armed = false;

        if let Some(rect) = rect.filter(|_| target_hwnd != 0) {
            let target = HWND(target_hwnd as *mut _);
            let mut pid = 0;
            let target_tid = unsafe { GetWindowThreadProcessId(target, Some(&mut pid)) };
            if target_tid != 0 && pid == unsafe { GetCurrentProcessId() } {
                cancel_pending_game_thread_hook();
                HOOK_RESULT_HWND.store(0, Ordering::Release);
                HOOK_DONE.store(false, Ordering::Release);
                HOOK_OWNER_HWND.store(target_hwnd as isize, Ordering::Release);
                HOOK_RECT_LEFT.store(rect.left as isize, Ordering::Release);
                HOOK_RECT_TOP.store(rect.top as isize, Ordering::Release);
                HOOK_RECT_RIGHT.store(rect.right as isize, Ordering::Release);
                HOOK_RECT_BOTTOM.store(rect.bottom as isize, Ordering::Release);
                HOOK_PENDING.store(true, Ordering::Release);

                // Per Microsoft Win32 spec, `hMod` MUST be `None` when hooking a thread in the
                // current process; passing a DLL HMODULE causes user32 to LoadLibrary a duplicate
                // copy of the `.asi` (with a separate static data segment where HOOK_PENDING is false).
                let hook_res = unsafe {
                    SetWindowsHookExW(WH_GETMESSAGE, Some(one_shot_create_hook), None, target_tid)
                };

                if let Ok(hook) = hook_res {
                    ARMED_HOOK_HANDLE.store(hook.0 as usize, Ordering::SeqCst);
                    unsafe {
                        let _ = PostMessageW(target, WM_NULL, WPARAM(0), LPARAM(0));
                    }
                    armed = true;
                } else {
                    HOOK_PENDING.store(false, Ordering::Release);
                }
            }
        }

        Self {
            target_hwnd,
            rect: rect.unwrap_or_default(),
            frames_waited: 0,
            max_frames: 20,
            armed,
        }
    }

    pub fn poll(&mut self) -> SpawnerPoll {
        if !self.armed {
            if self.target_hwnd != 0 {
                return SpawnerPoll::Retry { detail: None };
            }
            return SpawnerPoll::Ready {
                hwnd: None,
                rect: self.rect,
                on_game_thread: false,
            };
        }

        if HOOK_DONE.load(Ordering::Acquire) {
            cancel_pending_game_thread_hook();
            self.armed = false;
            let raw = HOOK_RESULT_HWND.load(Ordering::Acquire);
            if raw != 0 {
                return SpawnerPoll::Ready {
                    hwnd: Some(HWND(raw as *mut _)),
                    rect: self.rect,
                    on_game_thread: true,
                };
            }
            if self.target_hwnd != 0 {
                return SpawnerPoll::Retry { detail: None };
            }
            return {
                SpawnerPoll::Ready {
                    hwnd: None,
                    rect: self.rect,
                    on_game_thread: false,
                }
            };
        }

        self.frames_waited += 1;
        if self.frames_waited >= self.max_frames {
            cancel_pending_game_thread_hook();
            self.armed = false;
            return if self.target_hwnd != 0 {
                SpawnerPoll::Retry { detail: None }
            } else {
                SpawnerPoll::Ready {
                    hwnd: None,
                    rect: self.rect,
                    on_game_thread: false,
                }
            };
        }

        // Re-poke message queue each frame in case PeekMessage filtered an earlier idle tick
        if self.target_hwnd != 0 {
            unsafe {
                let _ = PostMessageW(
                    HWND(self.target_hwnd as *mut _),
                    WM_NULL,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
        }
        SpawnerPoll::Pending
    }
}

impl Drop for GameThreadHwndSpawner {
    fn drop(&mut self) {
        if self.armed {
            cancel_pending_game_thread_hook();
            self.armed = false;
        }
    }
}

/// Close any orphaned `LeonidaSubInlineOverlay` windows belonging to the current process left
/// behind by earlier hot-reloads (safe across threads via async `WM_CLOSE` to `DefWindowProcW`).
fn cleanup_orphaned_overlay_windows(keep_hwnd: HWND, target: Option<HWND>) {
    struct Ctx {
        pid: u32,
        keep: isize,
    }
    unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = &*(lparam.0 as *const Ctx);
        if hwnd.0 as isize == ctx.keep {
            return BOOL(1);
        }
        let mut pid: u32 = 0;
        let tid = GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid != ctx.pid {
            return BOOL(1);
        }
        if is_inline_window(hwnd) {
            let _ = ShowWindowAsync(hwnd, SW_HIDE);
            if tid == windows::Win32::System::Threading::GetCurrentThreadId() {
                if let Some(def_proc) = os_def_window_proc() {
                    let _ = SetWindowLongPtrW(hwnd, GWLP_WNDPROC, def_proc as *const () as isize);
                }
                let _ = DestroyWindow(hwnd);
            } else {
                let _ = PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
            }
        }
        BOOL(1)
    }

    let ctx = Ctx {
        pid: unsafe { GetCurrentProcessId() },
        keep: keep_hwnd.0 as isize,
    };
    unsafe {
        let _ = EnumWindows(Some(enum_cb), LPARAM(&ctx as *const Ctx as isize));
        if let Some(target) = target {
            let _ = EnumChildWindows(target, Some(enum_cb), LPARAM(&ctx as *const Ctx as isize));
        }
    }
}

/// Thread-free DirectComposition overlay intended to be created, ticked, and destroyed on the
/// same thread (ViceHook's game script thread), while its HWND lives on the game's UI thread.
pub struct InlineOverlay {
    hwnd: HWND,
    hwnd_on_game_thread: bool,
    target_hwnd: usize,
    renderer: Option<DCompRenderer>,
    init_report: OverlayInitReport,
    start_time: Instant,
    last_hud_frame: Instant,
    last_overhead_frame: Instant,
    last_rect: RECT,
    last_rect_check: Instant,
    last_display_check: Instant,
    is_shown: bool,
    target_eligible: bool,
    last_hud_hash: u64,
    last_rendered_visible: bool,
    last_had_hud_content: bool,
    presented_police: Option<(bool, bool, bool)>,
    recreate_reason: Option<&'static str>,
    logged_render_error: bool,
}

// SAFETY: Accessed strictly from ViceHook's single script/tick thread (including DLL_PROCESS_DETACH
// during `reloadPlugins()`, which ViceHook runs on the same tick thread after deleting fibers).
unsafe impl Send for InlineOverlay {}

impl InlineOverlay {
    /// Construct from a pre-spawned HWND (from `GameThreadHwndSpawner`) or fall back to creating
    /// one on the calling thread if `precreated_hwnd` is `None`.
    pub fn from_spawner(
        cfg: &LeonidaConfig,
        options: OverlayHostOptions,
        precreated_hwnd: Option<HWND>,
        hwnd_on_game_thread: bool,
    ) -> Result<Self> {
        let _dpi = ScopedPerMonitorDpi::enter();
        let rect = resolve_target_rect(options.target_hwnd)
            .map(|rect| overlay_rect_for_target(options.target_hwnd, rect));
        if let Some(hwnd) = precreated_hwnd {
            anyhow::ensure!(is_inline_window(hwnd), "Overlay window no longer exists");
            if rect.is_none()
                || (hwnd_on_game_thread
                    && !belongs_to_target(hwnd, HWND(options.target_hwnd as *mut _)))
            {
                unsafe {
                    let _ = PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
                }
                anyhow::bail!("Game window changed during overlay initialization");
            }
        }
        let rect = rect.context("Game window has no drawable client area")?;
        let (hwnd, hwnd_on_game_thread) = if let Some(h) = precreated_hwnd {
            (h, hwnd_on_game_thread)
        } else if options.target_hwnd == 0 {
            (create_inline_window(rect, None)?, false)
        } else {
            anyhow::bail!("Game overlay window was not created on the game UI thread")
        };

        cleanup_orphaned_overlay_windows(
            hwnd,
            (options.target_hwnd != 0).then_some(HWND(options.target_hwnd as *mut _)),
        );

        let renderer =
            match DCompRenderer::new(hwnd, rect, cfg, options.force_sdr).and_then(|mut renderer| {
                renderer.set_visual_attached(false)?;
                Ok(renderer)
            }) {
                Ok(r) => r,
                Err(e) => {
                    unsafe {
                        if hwnd_on_game_thread {
                            let _ = PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
                        } else {
                            let _ = DestroyWindow(hwnd);
                        }
                    }
                    return Err(e);
                }
            };

        let init_report = OverlayInitReport {
            backend: leonida_core::config::RenderBackend::Dcomp,
            fallbacks: Vec::new(),
            display_info: renderer.display_info(),
            os_sdr_white_nits: renderer.os_sdr_white_nits(),
            width: (rect.right - rect.left).max(1) as u32,
            height: (rect.bottom - rect.top).max(1) as u32,
            native_font_family: renderer.native_font_family().to_string(),
            ui_font_family: renderer.ui_font_family().to_string(),
        };

        let now = Instant::now();
        Ok(Self {
            hwnd,
            hwnd_on_game_thread,
            target_hwnd: options.target_hwnd,
            renderer: Some(renderer),
            init_report,
            start_time: now,
            last_hud_frame: now,
            last_overhead_frame: now,
            last_rect: rect,
            last_rect_check: now - Duration::from_secs(1),
            last_display_check: now,
            is_shown: false,
            target_eligible: options.target_hwnd == 0,
            last_hud_hash: u64::MAX,
            last_rendered_visible: false,
            last_had_hud_content: false,
            presented_police: None,
            recreate_reason: None,
            logged_render_error: false,
        })
    }

    pub fn new(cfg: &LeonidaConfig, options: OverlayHostOptions) -> Result<Self> {
        Self::from_spawner(cfg, options, None, false)
    }

    pub fn init_report(&self) -> &OverlayInitReport {
        &self.init_report
    }

    pub fn is_hwnd_on_game_thread(&self) -> bool {
        self.hwnd_on_game_thread
    }

    pub fn raw_hwnd(&self) -> usize {
        self.hwnd.0 as usize
    }

    /// Card, event banner and caption in the last successfully presented HUD frame.
    pub fn presented_police(&self) -> Option<(bool, bool, bool)> {
        self.presented_police
    }

    pub fn recreate_reason(&self) -> Option<&'static str> {
        self.recreate_reason
    }

    pub fn tick(&mut self, snap: &HudSnapshot, cfg: &LeonidaConfig) -> Option<String> {
        let result = self.render_tick(snap, cfg);
        if result.as_ref().is_err_and(DCompRenderer::device_lost) {
            self.recreate_reason = Some("graphics device lost");
        }
        if self.recreate_reason.is_some() {
            self.presented_police = None;
        }
        let was_logged = std::mem::replace(&mut self.logged_render_error, result.is_err());
        result
            .err()
            .filter(|_| !was_logged)
            .map(|e| format!("{e:#}"))
    }

    fn render_tick(&mut self, snap: &HudSnapshot, cfg: &LeonidaConfig) -> Result<()> {
        let Some(renderer) = self.renderer.as_mut() else {
            return Ok(());
        };

        // Only pump messages if we fell back to creating the HWND on this thread;
        // when created on the game UI thread, the game already pumps it at 120 Hz.
        if !self.hwnd_on_game_thread {
            unsafe {
                let mut msg = MSG::default();
                while PeekMessageW(&mut msg, self.hwnd, 0, 0, PM_REMOVE).as_bool() {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        }

        let target = HWND(self.target_hwnd as *mut _);
        if self.target_hwnd != 0 {
            if !unsafe { IsWindow(target).as_bool() } {
                self.recreate_reason = Some("game window destroyed");
                return Ok(());
            }
            let was_eligible = self.target_eligible;
            self.target_eligible = unsafe {
                IsWindowVisible(target).as_bool()
                    && !IsIconic(target).as_bool()
                    && (!cfg.general.hide_when_unfocused || GetForegroundWindow() == target)
            };

            if self.target_eligible
                && (!was_eligible || self.last_rect_check.elapsed() >= Duration::from_millis(250))
            {
                self.last_rect_check = Instant::now();
                let _dpi = ScopedPerMonitorDpi::enter();
                if !is_inline_window(self.hwnd)
                    || (self.hwnd_on_game_thread && !belongs_to_target(self.hwnd, target))
                {
                    self.recreate_reason = Some("overlay window lost");
                    return Ok(());
                }

                if let Some(rect) = resolve_target_rect(self.target_hwnd)
                    .map(|rect| overlay_rect_for_target(self.target_hwnd, rect))
                {
                    let changed = rect != self.last_rect;
                    if changed || self.last_display_check.elapsed() >= Duration::from_secs(3) {
                        if !renderer.refresh_display_info(rect, cfg) {
                            self.recreate_reason = Some("display or device changed");
                            return Ok(());
                        }
                        self.last_display_check = Instant::now();
                    }
                    if changed {
                        let width = (rect.right - rect.left) as u32;
                        let height = (rect.bottom - rect.top) as u32;
                        if let Err(err) = renderer.resize(width, height) {
                            self.recreate_reason = Some("swap chain resize failed");
                            return Err(err.context("resize failed"));
                        }
                        self.last_rect = rect;
                        self.last_hud_hash = u64::MAX;
                    }
                    if self.is_shown {
                        let visible = unsafe { IsWindowVisible(self.hwnd).as_bool() };
                        if changed
                            || !visible
                            || is_window_topmost(self.hwnd) != is_window_topmost(target)
                        {
                            position_overlay(self.hwnd, target, rect)?;
                            if !visible {
                                unsafe {
                                    let _ = ShowWindowAsync(self.hwnd, SW_SHOWNOACTIVATE);
                                }
                            }
                        }
                    }
                } else {
                    self.target_eligible = false;
                }
            }
        }

        let hud_content = compute_hud_content_hash(snap, cfg);
        let has_hud_content = hud_content.is_some();
        let has_lyrics = renderer.has_active_lyrics(snap, cfg);
        let has_overhead = renderer.has_active_overhead(snap, cfg);
        let hud_animating = renderer.has_active_hud_animations(snap, cfg);

        let want_visible = self.target_eligible
            && (snap.settings.is_some()
                || (snap.visible
                    && cfg.render.opacity > 0.01
                    && (has_hud_content || has_lyrics || has_overhead || hud_animating)));
        if want_visible != self.is_shown {
            let _dpi = ScopedPerMonitorDpi::enter();
            if !is_inline_window(self.hwnd) {
                self.recreate_reason = Some("overlay window lost");
                return Ok(());
            }
            if want_visible {
                if !renderer.refresh_display_info(self.last_rect, cfg) {
                    self.recreate_reason = Some("display or device changed");
                    return Ok(());
                }
                self.last_display_check = Instant::now();
                position_overlay(self.hwnd, target, self.last_rect)?;
                renderer
                    .set_visual_attached(true)
                    .context("attach HUD failed")?;
                unsafe {
                    let _ = ShowWindowAsync(self.hwnd, SW_SHOWNOACTIVATE);
                }
            } else {
                self.presented_police = None;
                self.last_hud_hash = u64::MAX;
                unsafe {
                    let _ = ShowWindowAsync(self.hwnd, SW_HIDE);
                }
                renderer
                    .set_visual_attached(false)
                    .context("detach HUD failed")?;
            }
            self.is_shown = want_visible;
            self.last_hud_hash = u64::MAX;
        }

        if !self.is_shown {
            return Ok(());
        }

        let now = Instant::now();
        let mut secondary = Ok(());

        // Path 1A: Independent 144 Hz C0-continuous GPU-interpolated NPC overhead captions (zero 4K Present!)
        if has_overhead {
            let dt_overhead = (now - self.last_overhead_frame)
                .as_secs_f32()
                .clamp(0.001, 0.1);
            self.last_overhead_frame = now;
            secondary = renderer
                .update_overhead_only(snap, cfg, dt_overhead)
                .context("update_overhead_only failed")
                .map(|_| ());
        }

        // Path 1B: Independent 120/144/240 Hz GPU-scrolled right-side lyrics subtree (zero 4K Present!)
        if has_lyrics {
            secondary = renderer
                .update_lyrics_only(snap, cfg)
                .context("update_lyrics_only failed")
                .and(secondary);
        }

        // Path 2: Main 4K HUD swapchain (radio / police / probe), only redrawn on content
        // change or at 15 Hz (~66 ms) for police rail pulse animations.
        let hud_hash = hud_content.unwrap_or_default();
        let hud_dirty = hud_hash != self.last_hud_hash
            || snap.visible != self.last_rendered_visible
            || has_hud_content != self.last_had_hud_content;
        let hud_anim_due =
            hud_animating && (now - self.last_hud_frame) >= Duration::from_millis(66);

        if hud_dirty || hud_anim_due {
            let dt_hud = (now - self.last_hud_frame).as_secs_f32().clamp(0.001, 0.1);
            let elapsed_sec = (now - self.start_time).as_secs_f32();

            if renderer
                .render_hud_frame(snap, cfg, dt_hud, elapsed_sec)
                .context("render_hud_frame failed")?
            {
                self.last_hud_frame = now;
                self.last_hud_hash = hud_hash;
                self.last_rendered_visible = snap.visible;
                self.last_had_hud_content = has_hud_content;
                let police = PoliceView::from_hud(snap, cfg);
                self.presented_police = (snap.visible && police.visible()).then(|| police.layers());
            }
        }

        secondary
    }

    fn close_window(&mut self) {
        let hwnd = std::mem::take(&mut self.hwnd);
        if hwnd.0.is_null() || !is_inline_window(hwnd) {
            return;
        }
        unsafe {
            let _ = ShowWindowAsync(hwnd, SW_HIDE);
            if self.hwnd_on_game_thread {
                let _ = PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
            } else {
                if DestroyWindow(hwnd).is_err() {
                    let _ = PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
                }
            }
        }
    }

    /// Releasing graphics resources under the loader lock can deadlock the display driver.
    pub fn teardown_from_dll_main(&mut self) {
        cancel_pending_game_thread_hook();
        self.close_window();
        if let Some(renderer) = self.renderer.take() {
            core::mem::forget(renderer);
        }
    }

    pub fn teardown_for_unload(&mut self) {
        cancel_pending_game_thread_hook();
        if let Some(ref mut renderer) = self.renderer {
            let _ = renderer.set_visual_attached(false);
        }
        self.renderer = None;
        self.close_window();
    }
}

impl Drop for InlineOverlay {
    fn drop(&mut self) {
        self.teardown_for_unload();
    }
}

pub(crate) fn resolve_target_rect(target_hwnd: usize) -> Option<RECT> {
    if target_hwnd != 0 {
        let target = HWND(target_hwnd as *mut _);
        let mut client = RECT::default();
        if unsafe { GetClientRect(target, &mut client) }.is_ok() {
            let mut tl = POINT {
                x: client.left,
                y: client.top,
            };
            let mut br = POINT {
                x: client.right,
                y: client.bottom,
            };
            if unsafe {
                ClientToScreen(target, &mut tl).as_bool()
                    && ClientToScreen(target, &mut br).as_bool()
            } && br.x > tl.x
                && br.y > tl.y
            {
                return Some(RECT {
                    left: tl.x,
                    top: tl.y,
                    right: br.x,
                    bottom: br.y,
                });
            }
        }
        return None;
    }
    let w = unsafe { GetSystemMetrics(SM_CXSCREEN) }.max(1);
    let h = unsafe { GetSystemMetrics(SM_CYSCREEN) }.max(1);
    Some(RECT {
        left: 0,
        top: 0,
        right: w,
        bottom: h,
    })
}

fn os_def_window_proc() -> WNDPROC {
    unsafe {
        let user32 = GetModuleHandleW(w!("user32.dll")).ok()?;
        let proc = GetProcAddress(user32, s!("DefWindowProcW"));
        core::mem::transmute::<FARPROC, WNDPROC>(proc)
    }
}

fn create_inline_window(rect: RECT, owner: Option<HWND>) -> Result<HWND> {
    let _dpi = ScopedPerMonitorDpi::enter();
    let ex_style = WS_EX_LAYERED
        | WS_EX_TRANSPARENT
        | WS_EX_NOACTIVATE
        | WS_EX_TOOLWINDOW
        | WS_EX_NOREDIRECTIONBITMAP;

    let hwnd = unsafe {
        CreateWindowExW(
            ex_style,
            INLINE_CLASS_NAME,
            INLINE_WINDOW_TITLE,
            WS_POPUP,
            rect.left,
            rect.top,
            (rect.right - rect.left).max(1),
            (rect.bottom - rect.top).max(1),
            owner.unwrap_or_default(),
            None,
            HINSTANCE::default(),
            None,
        )
    }
    .context("CreateWindowExW for InlineOverlay failed")?;

    Ok(hwnd)
}

/// Fast content hash covering ONLY main-swapchain HUD fields (radio, police, probe,
/// native subtitle size), excluding `revision`, lyric motion and `overhead_captions`
/// so 40 Hz NPC updates and 120/144 Hz lyrics scrolls never trigger a 4K main swapchain redraw.
pub(crate) fn compute_hud_content_hash(snap: &HudSnapshot, cfg: &LeonidaConfig) -> Option<u64> {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let opacity = cfg.render.opacity.clamp(0.0, 1.0);
    let mut h = DefaultHasher::new();
    snap.settings.hash(&mut h);
    if !snap.visible || opacity <= 0.01 {
        return snap.settings.as_ref().map(|_| h.finish());
    }
    let police = PoliceView::from_hud(snap, cfg);
    let radio = &snap.radio_caption;
    let show_radio = crate::radio::caption_visible(radio, &cfg.radio, opacity);
    let probe = snap.probe_status.as_deref().filter(|s| !s.is_empty());
    if let Some((x, y)) = snap.layout_cursor {
        x.to_bits().hash(&mut h);
        y.to_bits().hash(&mut h);
        crate::lyrics::panel_visible(&snap.lyrics, &cfg.music, opacity).hash(&mut h);
        crate::lyrics::header_visible(&snap.lyrics, &cfg.music).hash(&mut h);
        snap.lyrics.lines.is_empty().hash(&mut h);
        cfg.music.width_px.to_bits().hash(&mut h);
        cfg.music.right_margin_px.to_bits().hash(&mut h);
        cfg.music.offset_x.to_bits().hash(&mut h);
        cfg.music.offset_y.to_bits().hash(&mut h);
    } else if !show_radio && !police.visible() && probe.is_none() && snap.settings.is_none() {
        return None;
    }
    cfg.render.outline.hash(&mut h);
    opacity.to_bits().hash(&mut h);
    cfg.render.ui_scale.clamp(0.5, 2.5).to_bits().hash(&mut h);
    std::mem::discriminant(&cfg.render.hdr_white_level).hash(&mut h);
    if let HdrWhiteLevelMode::FixedNits(nits) = cfg.render.hdr_white_level {
        nits.to_bits().hash(&mut h);
    }
    show_radio.hash(&mut h);
    if show_radio {
        (cfg.radio.display as u8).hash(&mut h);
        cfg.radio.bottom_margin_px.to_bits().hash(&mut h);
        cfg.radio.offset_x.to_bits().hash(&mut h);
        cfg.radio.offset_y.to_bits().hash(&mut h);

        radio.alpha.to_bits().hash(&mut h);
        radio.station_name.hash(&mut h);
        radio.speaker.hash(&mut h);
        radio.source.hash(&mut h);
        radio.translated.hash(&mut h);
    }
    if show_radio || (police.layers().2 && cfg.police.caption_max_width_px == 0.0) {
        cfg.radio.max_width_px.to_bits().hash(&mut h);
    }
    if show_radio || police.layers().2 {
        snap.native_subtitle_size
            .scale_factor()
            .to_bits()
            .hash(&mut h);
    }
    if police.layers().2 {
        cfg.police.caption_bottom_margin_px.to_bits().hash(&mut h);
        cfg.police.caption_max_width_px.to_bits().hash(&mut h);
        cfg.police.caption_offset_x.to_bits().hash(&mut h);
        cfg.police.caption_offset_y.to_bits().hash(&mut h);
    }
    if police.visible() {
        police.hash(&mut h);
    }
    probe.hash(&mut h);
    Some(h.finish())
}

#[cfg(test)]
mod tests {
    use super::*;
    use leonida_core::config::ChannelDisplayMode;
    use leonida_core::{DeploymentItem, PoliceHudState, PoliceSuspectCard, PoliceVisualState};

    fn wanted() -> HudSnapshot {
        HudSnapshot {
            visible: true,
            police: PoliceHudState {
                visible: true,
                wanted_level: 2,
                card_alpha: 1.0,
                ..Default::default()
            },
            ..Default::default()
        }
    }

    #[test]
    fn settings_stay_editable_while_subtitles_are_invisible() {
        use leonida_core::panel::Settings;
        let mut snap = HudSnapshot::default();
        let mut cfg = LeonidaConfig::default();
        cfg.render.opacity = 0.0;
        let panel = Settings::default();
        snap.settings = Some(panel.view(&cfg, "en", &Default::default()));
        let initial = compute_hud_content_hash(&snap, &cfg).unwrap();
        snap.settings = Some(panel.view(&cfg, "zh", &Default::default()));
        let switched = compute_hud_content_hash(&snap, &cfg).unwrap();
        assert_ne!(initial, switched);
        snap.settings = None;
        assert_eq!(compute_hud_content_hash(&snap, &cfg), None);
    }

    #[test]
    fn invalid_game_window_never_falls_back_to_the_primary_monitor() {
        assert!(resolve_target_rect(usize::MAX).is_none());
        let mut spawner = GameThreadHwndSpawner::arm(usize::MAX);
        assert!(matches!(spawner.poll(), SpawnerPoll::Retry { .. }));
        let rect = inset_overlay_rect(RECT {
            left: -1920,
            top: 50,
            right: 0,
            bottom: 1130,
        });
        assert_eq!(
            (rect.left, rect.top, rect.right, rect.bottom),
            (-1920, 50, 0, 1128)
        );
    }

    #[test]
    fn game_overlay_keeps_the_full_client_rect_but_preview_is_inset() {
        let rect = RECT {
            left: 120,
            top: 80,
            right: 2040,
            bottom: 1160,
        };
        assert_eq!(overlay_rect_for_target(0, rect), inset_overlay_rect(rect));
        assert_eq!(overlay_rect_for_target(42, rect), rect);
    }

    #[test]
    fn static_police_hud_reacts_to_config_and_hidden_layers_stay_idle() {
        let mut snap = wanted();
        let mut cfg = LeonidaConfig::default();
        let hash = compute_hud_content_hash;
        assert_eq!(hash(&snap, &cfg), None);
        snap.police.location_text = Some("Pier".into());
        let card = hash(&snap, &cfg).unwrap();
        snap.police.wanted_level = 6;
        assert_eq!(hash(&snap, &cfg), Some(card));
        cfg.police.display = ChannelDisplayMode::Off;
        assert_eq!(hash(&snap, &cfg), None);
        cfg.police.display = ChannelDisplayMode::TargetOnly;
        assert_eq!(hash(&snap, &cfg), Some(card));
        cfg.police.anchor = leonida_core::config::OverlayAnchor::TopRight;
        assert_ne!(hash(&snap, &cfg), Some(card));
        cfg.police.show_status_card = false;
        assert_eq!(hash(&snap, &cfg), None);
        snap.police.caption_visible = true;
        snap.police.caption_alpha = 1.0;
        snap.police.caption_source = "Dispatch".into();
        snap.police.caption_translated = "调度中心".into();
        let translated = hash(&snap, &cfg).unwrap();
        snap.police.location_text = Some("Downtown".into());
        assert_eq!(hash(&snap, &cfg), Some(translated));
        cfg.police.display = ChannelDisplayMode::Bilingual;
        let bilingual = hash(&snap, &cfg).unwrap();
        assert_ne!(translated, bilingual);
        cfg.police.caption_offset_x = 0.1;
        let horizontal = hash(&snap, &cfg);
        assert_ne!(Some(bilingual), horizontal);
        cfg.police.caption_offset_y = -0.2;
        let vertical = hash(&snap, &cfg);
        assert_ne!(horizontal, vertical);
        cfg.radio.max_width_px = 480.0;
        assert_ne!(vertical, hash(&snap, &cfg));
        cfg.police.caption_max_width_px = 750.0;
        let own_width = hash(&snap, &cfg);
        cfg.radio.max_width_px = 600.0;
        assert_eq!(own_width, hash(&snap, &cfg));
        cfg.render.ui_scale = 1.5;
        assert_ne!(hash(&snap, &cfg), own_width);
        cfg.render.opacity = 0.0;
        assert_eq!(hash(&snap, &cfg), None);
    }

    #[test]
    fn tactical_changes_invalidate_the_hud_without_a_new_caption() {
        let mut snap = wanted();
        let cfg = LeonidaConfig::default();
        let hash = |s: &HudSnapshot| compute_hud_content_hash(s, &cfg);
        let mut previous = hash(&snap);
        let mut changed = |s: &HudSnapshot| {
            let next = hash(s);
            assert_ne!(previous, next);
            previous = next;
        };
        snap.police.location_text = Some("Vice Beach".into());
        changed(&snap);
        snap.police.mobility_text = Some("徒步".into());
        changed(&snap);
        snap.police.tracker_text = Some("信号中断".into());
        changed(&snap);
        snap.police.threat_tags.push("高速逃逸".into());
        changed(&snap);
        snap.police.suspects_count_label = Some("2 名嫌疑人".into());
        changed(&snap);
        snap.police.suspects.push(PoliceSuspectCard::default());
        snap.police.suspects[0].clothing.top_color_hex = Some(0x123456);
        changed(&snap);
        snap.police.suspects[0].clothing.headgear = Some("棒球帽".into());
        changed(&snap);
        snap.police.suspects[0].clothing.full_body = Some("连体衣".into());
        changed(&snap);
        snap.police.deployments.push(DeploymentItem {
            unit_label: "巡逻单位".into(),
            age_sec: 7.1,
            ..Default::default()
        });
        changed(&snap);
        snap.police.deployments[0].stage_label = "已抵达".into();
        changed(&snap);
        snap.police.deployments[0].age_sec = 8.1;
        changed(&snap);
        snap.police.major_event.visible = true;
        snap.police.major_event.alpha = 1.0;
        snap.police.major_event.title = "增援".into();
        changed(&snap);
        snap.police.major_event.detail = "已抵达".into();
        changed(&snap);
        snap.police.card_alpha = 0.0;
        changed(&snap);
    }

    #[test]
    fn historical_reports_only_redraw_on_visible_age_or_alert_changes() {
        let mut snap = wanted();
        let cfg = LeonidaConfig::default();
        let hash = |s: &HudSnapshot| compute_hud_content_hash(s, &cfg);
        snap.police.deployments.push(DeploymentItem {
            unit_label: "巡逻车".into(),
            age_sec: 20.0,
            remaining_sec: 0.02,
            ..Default::default()
        });
        let fresh = hash(&snap);
        snap.police.deployments[0].remaining_sec = 0.0;
        assert_ne!(fresh, hash(&snap));
        snap.police.deployments[0].age_sec = 60.3;
        snap.police.mobility_text = Some("徒步".into());
        snap.police.mobility_age_sec = 64.3;
        snap.police.tracker_text = Some("定位中断".into());
        snap.police.tracker_age_sec = 69.0;
        let minute = hash(&snap);
        snap.police.deployments[0].age_sec = 101.0;
        snap.police.mobility_age_sec = 105.0;
        snap.police.tracker_age_sec = 110.0;
        assert_eq!(minute, hash(&snap));
        snap.police.tracker_age_sec = 120.0;
        assert_ne!(minute, hash(&snap));
    }

    #[test]
    fn only_visible_time_changes_trigger_redraws() {
        let mut snap = wanted();
        let cfg = LeonidaConfig::default();
        let hash = |s: &HudSnapshot| compute_hud_content_hash(s, &cfg);
        let idle = hash(&snap);
        snap.revision += 1;
        snap.lyrics.position_sec = 5.0;
        snap.police.visual_age_sec = 2.0;
        assert_eq!(idle, hash(&snap));
        snap.police.visual_state = PoliceVisualState::VisualConfirmed;
        let confirmed = hash(&snap);
        assert_ne!(idle, confirmed);
        snap.police.visual_age_sec = 2.8;
        assert_eq!(confirmed, hash(&snap));
        snap.police.visual_age_sec = 3.0;
        assert_ne!(confirmed, hash(&snap));
        snap.police.visual_age_sec = 61.0;
        let minute = hash(&snap);
        snap.police.visual_age_sec = 73.0;
        assert_eq!(minute, hash(&snap));
        snap.police.deployments.push(DeploymentItem {
            age_sec: 14.1,
            ..Default::default()
        });
        let age_hash = hash(&snap);
        snap.police.deployments[0].age_sec = 14.2;
        assert_eq!(age_hash, hash(&snap));
        snap.police.deployments[0].age_sec = 15.2;
        assert_ne!(age_hash, hash(&snap));
    }
}
