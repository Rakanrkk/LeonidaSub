//! Single-threaded DirectComposition overlay driven directly from the host's script thread.
//!
//! Designed specifically for `.asi` plugins hosted by ViceHook so ZERO background threads stay
//! alive inside the DLL during `FreeLibrary` (`Insert` plugin reload), completely eliminating
//! both Windows OS Loader Lock deadlocks and unmapped-code crashes on unload.
//!
//! When `target_hwnd != 0`, the overlay HWND is created asynchronously across game frames directly
//! on the game's 120 Hz UI thread via a one-shot `WH_GETMESSAGE` hook (immediately unhooked once
//! fired) bound strictly to `user32.dll!DefWindowProcW`, eliminating pause-menu `Application Hang`
//! while leaving zero DLL code pointers on the game's UI thread.

use crate::dcomp::DCompRenderer;
use crate::host::{OverlayHostOptions, OverlayInitReport};
use crate::police::PoliceView;
use anyhow::{Context, Result};
use leonida_core::config::{ChannelDisplayMode, HdrWhiteLevelMode, LeonidaConfig};
use leonida_core::snapshot::HudSnapshot;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicUsize, Ordering};
use std::time::{Duration, Instant};
use windows::core::{s, w, PCWSTR};
use windows::Win32::Foundation::{BOOL, COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::HiDpi::{
    SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, EnumWindows,
    GetClassNameW, GetClientRect, GetForegroundWindow, GetSystemMetrics, GetWindow, GetWindowLongW,
    GetWindowThreadProcessId, IsIconic, IsWindow, IsWindowVisible, PeekMessageW, PostMessageW,
    RegisterClassExW, SetLayeredWindowAttributes, SetWindowLongPtrW, SetWindowPos,
    SetWindowsHookExW, ShowWindowAsync, TranslateMessage, UnhookWindowsHookEx, UnregisterClassW,
    CS_HREDRAW, CS_VREDRAW, GWLP_WNDPROC, GWL_EXSTYLE, GW_HWNDPREV, HHOOK, HWND_NOTOPMOST,
    HWND_TOPMOST, LWA_ALPHA, MSG, PM_REMOVE, SM_CXSCREEN, SM_CYSCREEN, SWP_ASYNCWINDOWPOS,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSENDCHANGING, SWP_NOSIZE, SW_HIDE, SW_SHOWNOACTIVATE,
    WH_GETMESSAGE, WM_CLOSE, WM_NULL, WNDCLASSEXW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

const INLINE_CLASS_NAME: PCWSTR = w!("LeonidaSubInlineOverlay");
const INLINE_CLASS_STR: &str = "LeonidaSubInlineOverlay";

/// Inset overlay height by 2 px so the game window (e.g. 3840x2160) is strictly larger than
/// the overlay (3840x2158), preventing ViceHook's window finder from ever picking the overlay.
#[inline]
fn inset_overlay_rect(rect: RECT) -> RECT {
    let h = (rect.bottom - rect.top - 2).max(1);
    RECT {
        left: rect.left,
        top: rect.top,
        right: rect.right,
        bottom: rect.top + h,
    }
}

struct ScopedPerMonitorDpi(DPI_AWARENESS_CONTEXT);

impl ScopedPerMonitorDpi {
    fn enter() -> Self {
        let prev = unsafe {
            SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)
        };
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

// One-shot state for creating the overlay HWND on the game's UI thread via WH_GETMESSAGE.
static HOOK_PENDING: AtomicBool = AtomicBool::new(false);
static HOOK_DONE: AtomicBool = AtomicBool::new(false);
static HOOK_RESULT_HWND: AtomicIsize = AtomicIsize::new(0);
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
        let _dpi = ScopedPerMonitorDpi::enter();
        let rect = RECT {
            left: HOOK_RECT_LEFT.load(Ordering::Acquire) as i32,
            top: HOOK_RECT_TOP.load(Ordering::Acquire) as i32,
            right: HOOK_RECT_RIGHT.load(Ordering::Acquire) as i32,
            bottom: HOOK_RECT_BOTTOM.load(Ordering::Acquire) as i32,
        };
        if let Ok(hwnd) = create_inline_window(rect) {
            HOOK_RESULT_HWND.store(hwnd.0 as isize, Ordering::Release);
        }
        HOOK_DONE.store(true, Ordering::Release);
    }
    CallNextHookEx(HHOOK::default(), code, wparam, lparam)
}

/// Immediately unhooks any in-flight `WH_GETMESSAGE` window-creation hook. Safe to call from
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

/// Lock-free async hide + demote callable directly from keyboard hooks (e.g. Alt+Tab / Win key
/// pressed while GTA VI's Pause Menu has frozen the script thread).
pub fn emergency_hide_overlay_hwnd(raw_hwnd: usize) {
    if raw_hwnd == 0 {
        return;
    }
    let hwnd = HWND(raw_hwnd as *mut _);
    unsafe {
        if IsWindow(hwnd).as_bool() {
            let _ = SetWindowPos(
                hwnd,
                HWND_NOTOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE
                    | SWP_NOSIZE
                    | SWP_NOACTIVATE
                    | SWP_NOSENDCHANGING
                    | SWP_ASYNCWINDOWPOS,
            );
            let _ = ShowWindowAsync(hwnd, SW_HIDE);
        }
    }
}

/// Non-blocking multi-frame spawner that yields back to the game loop (`script_wait(0)`) so the
/// game's main UI thread can run its once-per-frame `PeekMessage` pump and execute our one-shot
/// `WH_GETMESSAGE` hook without blocking or stalling.
pub struct GameThreadHwndSpawner {
    target_hwnd: usize,
    rect: RECT,
    frames_waited: u32,
    max_frames: u32,
    armed: bool,
}

pub enum SpawnerPoll {
    Pending,
    /// Hook timed out or failed while `target_hwnd != 0`: caller must re-arm after a short delay
    /// instead of falling back to creating a top-level HWND on the script thread (which causes
    /// Event 1002 Application Hang when the game pauses script threads).
    Retry,
    Ready {
        hwnd: Option<HWND>,
        rect: RECT,
        on_game_thread: bool,
    },
}

impl GameThreadHwndSpawner {
    pub fn arm(target_hwnd: usize) -> Self {
        let _dpi = ScopedPerMonitorDpi::enter();
        let rect = inset_overlay_rect(resolve_target_rect(target_hwnd));
        let mut armed = false;

        if target_hwnd != 0 {
            let target = HWND(target_hwnd as *mut _);
            let target_tid = unsafe { GetWindowThreadProcessId(target, None) };
            if target_tid != 0 {
                cancel_pending_game_thread_hook();
                HOOK_RESULT_HWND.store(0, Ordering::Release);
                HOOK_DONE.store(false, Ordering::Release);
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
            rect,
            frames_waited: 0,
            max_frames: 20,
            armed,
        }
    }

    pub fn poll(&mut self) -> SpawnerPoll {
        if !self.armed {
            // Only offline preview (target_hwnd == 0) is allowed to create an HWND on the caller thread.
            if self.target_hwnd != 0 {
                return SpawnerPoll::Retry;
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
            return if self.target_hwnd != 0 {
                SpawnerPoll::Retry
            } else {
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
                SpawnerPoll::Retry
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
                let _ = PostMessageW(HWND(self.target_hwnd as *mut _), WM_NULL, WPARAM(0), LPARAM(0));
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
fn cleanup_orphaned_overlay_windows(keep_hwnd: HWND) {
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
        let mut buf = [0u16; 64];
        let len = GetClassNameW(hwnd, &mut buf) as usize;
        if len > 0 && String::from_utf16_lossy(&buf[..len]) == INLINE_CLASS_STR {
            let _ = SetWindowPos(
                hwnd,
                HWND_NOTOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE
                    | SWP_NOSIZE
                    | SWP_NOACTIVATE
                    | SWP_NOSENDCHANGING
                    | SWP_ASYNCWINDOWPOS,
            );
            let _ = ShowWindowAsync(hwnd, SW_HIDE);
            if tid == windows::Win32::System::Threading::GetCurrentThreadId() {
                if let Some(def_proc) = os_def_window_proc() {
                    let _ = SetWindowLongPtrW(hwnd, GWLP_WNDPROC, def_proc as isize);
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
        let rect = inset_overlay_rect(resolve_target_rect(options.target_hwnd));
        let (hwnd, hwnd_on_game_thread) = if let Some(h) = precreated_hwnd {
            (h, hwnd_on_game_thread)
        } else {
            (create_inline_window(rect)?, false)
        };

        cleanup_orphaned_overlay_windows(hwnd);

        let renderer = match DCompRenderer::new(hwnd, rect, cfg, options.force_sdr)
            .and_then(|mut renderer| {
                renderer.set_visual_attached(false)?;
                Ok(renderer)
            })
        {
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

    /// Non-blocking single tick called from the script loop (up to full native game framerate).
    /// Returns `Some(error_msg)` once if a DirectComposition / Direct2D error occurs.
    pub fn tick(&mut self, snap: &HudSnapshot, cfg: &LeonidaConfig) -> Option<String> {
        let renderer = self.renderer.as_mut()?;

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

        // Fast ~50 ns foreground check every tick so Alt-Tab / Win key hides on the very next frame
        if self.target_hwnd != 0 {
            let target = HWND(self.target_hwnd as *mut _);
            let valid = unsafe { IsWindow(target).as_bool() };
            let minimized = valid && unsafe { IsIconic(target).as_bool() };
            let focused = !cfg.general.hide_when_unfocused
                || (valid && unsafe { GetForegroundWindow() } == target);
            self.target_eligible = valid && !minimized && focused;

            // Geometry & Z-order audit at 4 Hz
            if self.target_eligible && self.last_rect_check.elapsed() >= Duration::from_millis(250) {
                self.last_rect_check = Instant::now();
                let _dpi = ScopedPerMonitorDpi::enter();
                let cur_rect = inset_overlay_rect(resolve_target_rect(self.target_hwnd));
                if cur_rect != self.last_rect {
                    let w = (cur_rect.right - cur_rect.left).max(1);
                    let h = (cur_rect.bottom - cur_rect.top).max(1);
                    let z_after = if self.is_shown {
                        HWND_TOPMOST
                    } else {
                        HWND_NOTOPMOST
                    };
                    unsafe {
                        let _ = SetWindowPos(
                            self.hwnd,
                            z_after,
                            cur_rect.left,
                            cur_rect.top,
                            w,
                            h,
                            SWP_NOACTIVATE | SWP_NOSENDCHANGING | SWP_ASYNCWINDOWPOS,
                        );
                    }
                    if let Err(err) = renderer.resize(w as u32, h as u32) {
                        return Some(format!("resize failed: {err:#}"));
                    }
                    renderer.refresh_display_info(cur_rect, cfg);
                    self.last_rect = cur_rect;
                    self.last_display_check = Instant::now();
                    self.last_hud_hash = u64::MAX;
                } else if self.last_display_check.elapsed() >= Duration::from_secs(3) {
                    renderer.refresh_display_info(self.last_rect, cfg);
                    self.last_display_check = Instant::now();
                } else if self.is_shown {
                    // Ensure overlay stays strictly above sgaWindowClass (including when vodka-src
                    // promotes sgaWindowClass to HWND_TOPMOST on WM_ACTIVATE in borderless mode)
                    // and recovers seamlessly if emergency_hide_overlay_hwnd hid it on Alt+Tab.
                    let ex = unsafe { GetWindowLongW(self.hwnd, GWL_EXSTYLE) as u32 };
                    let is_topmost = (ex & WS_EX_TOPMOST.0) != 0;
                    let is_vis = unsafe { IsWindowVisible(self.hwnd).as_bool() };
                    let above_target = unsafe { GetWindow(target, GW_HWNDPREV) } == Ok(self.hwnd);
                    if !is_topmost || !is_vis || !above_target {
                        let w = (self.last_rect.right - self.last_rect.left).max(1);
                        let h = (self.last_rect.bottom - self.last_rect.top).max(1);
                        unsafe {
                            let _ = SetWindowPos(
                                self.hwnd,
                                HWND_TOPMOST,
                                self.last_rect.left,
                                self.last_rect.top,
                                w,
                                h,
                                SWP_NOACTIVATE | SWP_NOSENDCHANGING | SWP_ASYNCWINDOWPOS,
                            );
                            if !is_vis {
                                let _ = ShowWindowAsync(self.hwnd, SW_SHOWNOACTIVATE);
                            }
                        }
                    }
                }
            }
        }

        let hud_content = compute_hud_content_hash(snap, cfg);
        let has_hud_content = hud_content.is_some();
        let has_lyrics = renderer.has_active_lyrics(snap, cfg);
        let has_overhead = renderer.has_active_overhead(snap, cfg);
        let hud_animating = renderer.has_active_hud_animations(snap, cfg);

        let want_visible =
            self.target_eligible && (has_hud_content || has_lyrics || has_overhead || hud_animating);
        if want_visible != self.is_shown {
            let _dpi = ScopedPerMonitorDpi::enter();
            let attached = renderer.set_visual_attached(want_visible);
            if want_visible {
                if let Err(err) = attached {
                    return Some(format!("attach HUD failed: {err:#}"));
                }
                let w = (self.last_rect.right - self.last_rect.left).max(1);
                let h = (self.last_rect.bottom - self.last_rect.top).max(1);
                unsafe {
                    let _ = SetWindowPos(
                        self.hwnd,
                        HWND_TOPMOST,
                        self.last_rect.left,
                        self.last_rect.top,
                        w,
                        h,
                        SWP_NOACTIVATE | SWP_NOSENDCHANGING | SWP_ASYNCWINDOWPOS,
                    );
                    let _ = ShowWindowAsync(self.hwnd, SW_SHOWNOACTIVATE);
                }
                renderer.refresh_display_info(self.last_rect, cfg);
                self.last_display_check = Instant::now();
            } else {
                renderer.clear_lyrics();
                self.presented_police = None;
                unsafe {
                    let _ = SetWindowPos(
                        self.hwnd,
                        HWND_NOTOPMOST,
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE
                            | SWP_NOSIZE
                            | SWP_NOACTIVATE
                            | SWP_NOSENDCHANGING
                            | SWP_ASYNCWINDOWPOS,
                    );
                    let _ = ShowWindowAsync(self.hwnd, SW_HIDE);
                }
                if let Err(err) = attached {
                    self.last_hud_hash = u64::MAX;
                    return Some(format!("detach HUD failed: {err:#}"));
                }
            }
            self.is_shown = want_visible;
            self.last_hud_hash = u64::MAX;
        }

        if !self.is_shown {
            return None;
        }

        let now = Instant::now();
        let mut first_err: Option<String> = None;

        // Path 1A: Independent 144 Hz C0-continuous GPU-interpolated NPC overhead captions (zero 4K Present!)
        if has_overhead {
            let dt_overhead = (now - self.last_overhead_frame)
                .as_secs_f32()
                .clamp(0.001, 0.1);
            self.last_overhead_frame = now;
            if let Err(err) = renderer.update_overhead_only(snap, cfg, dt_overhead) {
                if !self.logged_render_error {
                    self.logged_render_error = true;
                    first_err = Some(format!("update_overhead_only failed: {err:#}"));
                }
            }
        }

        // Path 1B: Independent 120/144/240 Hz GPU-scrolled right-side lyrics subtree (zero 4K Present!)
        if has_lyrics {
            if let Err(err) = renderer.update_lyrics_only(snap, cfg) {
                if !self.logged_render_error {
                    self.logged_render_error = true;
                    first_err = Some(format!("update_lyrics_only failed: {err:#}"));
                }
            }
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

            match renderer.render_hud_frame(snap, cfg, dt_hud, elapsed_sec) {
                Ok(true) => {
                    self.last_hud_frame = now;
                    self.last_hud_hash = hud_hash;
                    self.last_rendered_visible = snap.visible;
                    self.last_had_hud_content = has_hud_content;
                    let police = PoliceView::new(&snap.police, &cfg.police, cfg.render.opacity);
                    self.presented_police = (snap.visible && police.visible()).then(|| police.layers());
                }
                Ok(false) => {}
                Err(err) => {
                    if !self.logged_render_error {
                        self.logged_render_error = true;
                        first_err = Some(format!("render_hud_frame failed: {err:#}"));
                    }
                }
            }
        }

        first_err
    }

    /// Safe teardown callable from `DllMain(DLL_PROCESS_DETACH)` under the Windows OS Loader Lock:
    /// demotes, hides, and closes HWND asynchronously via `WM_CLOSE` (safe from any thread!) while
    /// skipping `ID3D11Device`/`IDCompositionDevice::Release()` to avoid NVIDIA Loader Lock deadlock.
    pub fn teardown_from_dll_main(&mut self) {
        cancel_pending_game_thread_hook();
        if !self.hwnd.0.is_null() {
            unsafe {
                let _ = SetWindowPos(
                    self.hwnd,
                    HWND_NOTOPMOST,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE
                        | SWP_NOSIZE
                        | SWP_NOACTIVATE
                        | SWP_NOSENDCHANGING
                        | SWP_ASYNCWINDOWPOS,
                );
                let _ = ShowWindowAsync(self.hwnd, SW_HIDE);
                if self.hwnd_on_game_thread {
                    let _ = PostMessageW(self.hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
                } else {
                    if let Some(def_proc) = os_def_window_proc() {
                        let _ = SetWindowLongPtrW(self.hwnd, GWLP_WNDPROC, def_proc as isize);
                    }
                    if DestroyWindow(self.hwnd).is_err() {
                        let _ = PostMessageW(self.hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
                    }
                    if let Ok(hinst) = GetModuleHandleW(None) {
                        let _ = UnregisterClassW(INLINE_CLASS_NAME, hinst);
                    }
                }
            }
            self.hwnd = HWND(core::ptr::null_mut());
        }
        if let Some(renderer) = self.renderer.take() {
            core::mem::forget(renderer);
        }
    }

    /// Full teardown for normal (non-`DllMain`) shutdown paths.
    pub fn teardown_for_unload(&mut self) {
        cancel_pending_game_thread_hook();
        if let Some(ref mut renderer) = self.renderer {
            let _ = renderer.set_visual_attached(false);
        }
        if !self.hwnd.0.is_null() {
            unsafe {
                let _ = SetWindowPos(
                    self.hwnd,
                    HWND_NOTOPMOST,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE
                        | SWP_NOSIZE
                        | SWP_NOACTIVATE
                        | SWP_NOSENDCHANGING
                        | SWP_ASYNCWINDOWPOS,
                );
                let _ = ShowWindowAsync(self.hwnd, SW_HIDE);
            }
        }
        self.renderer = None;
        if !self.hwnd.0.is_null() {
            unsafe {
                if self.hwnd_on_game_thread {
                    let _ = PostMessageW(self.hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
                } else {
                    if let Some(def_proc) = os_def_window_proc() {
                        let _ = SetWindowLongPtrW(self.hwnd, GWLP_WNDPROC, def_proc as isize);
                    }
                    if DestroyWindow(self.hwnd).is_err() {
                        let _ = PostMessageW(self.hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
                    }
                    if let Ok(hinst) = GetModuleHandleW(None) {
                        let _ = UnregisterClassW(INLINE_CLASS_NAME, hinst);
                    }
                }
            }
            self.hwnd = HWND(core::ptr::null_mut());
        }
    }
}

impl Drop for InlineOverlay {
    fn drop(&mut self) {
        self.teardown_for_unload();
    }
}

fn resolve_target_rect(target_hwnd: usize) -> RECT {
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
            unsafe {
                let _ = ClientToScreen(target, &mut tl);
                let _ = ClientToScreen(target, &mut br);
            }
            if br.x > tl.x && br.y > tl.y {
                return RECT {
                    left: tl.x,
                    top: tl.y,
                    right: br.x,
                    bottom: br.y,
                };
            }
        }
    }
    let w = unsafe { GetSystemMetrics(SM_CXSCREEN) }.max(1280);
    let h = unsafe { GetSystemMetrics(SM_CYSCREEN) }.max(720);
    RECT {
        left: 0,
        top: 0,
        right: w,
        bottom: h,
    }
}

fn os_def_window_proc() -> Option<unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT> {
    unsafe {
        let user32 = GetModuleHandleW(w!("user32.dll")).ok()?;
        let proc = GetProcAddress(user32, s!("DefWindowProcW"))?;
        Some(core::mem::transmute(proc))
    }
}

fn create_inline_window(rect: RECT) -> Result<HWND> {
    let _dpi = ScopedPerMonitorDpi::enter();
    let hinstance = unsafe { GetModuleHandleW(None) }?;
    let wnd_proc = os_def_window_proc().unwrap_or(inline_wnd_proc);
    let wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(wnd_proc),
        hInstance: hinstance.into(),
        lpszClassName: INLINE_CLASS_NAME,
        ..Default::default()
    };
    unsafe {
        RegisterClassExW(&wc);
    }

    // Start hidden and non-topmost; promoted to HWND_TOPMOST strictly while target_eligible
    // and demoted back to HWND_NOTOPMOST + SW_HIDE the instant focus leaves or content clears.
    let ex_style = WS_EX_NOREDIRECTIONBITMAP
        | WS_EX_LAYERED
        | WS_EX_TRANSPARENT
        | WS_EX_NOACTIVATE
        | WS_EX_TOOLWINDOW;

    let hwnd = unsafe {
        CreateWindowExW(
            ex_style,
            INLINE_CLASS_NAME,
            w!("LeonidaSub Overlay"),
            WS_POPUP,
            rect.left,
            rect.top,
            (rect.right - rect.left).max(1),
            (rect.bottom - rect.top).max(1),
            None,
            None,
            hinstance,
            None,
        )
    }
    .context("CreateWindowExW for InlineOverlay failed")?;

    unsafe {
        let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA);
    }

    Ok(hwnd)
}

unsafe extern "system" fn inline_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

/// Fast content hash covering ONLY main-swapchain HUD fields (radio, police, probe,
/// native subtitle size), deliberately excluding `revision`, `lyrics`, and `overhead_captions`
/// so 40 Hz NPC updates and 120/144 Hz lyrics scrolls never trigger a 4K main swapchain redraw.
fn compute_hud_content_hash(snap: &HudSnapshot, cfg: &LeonidaConfig) -> Option<u64> {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let opacity = cfg.render.opacity.clamp(0.0, 1.0);
    if !snap.visible || opacity <= 0.01 {
        return None;
    }
    let police = PoliceView::new(&snap.police, &cfg.police, opacity);
    let radio = &snap.radio_caption;
    let show_radio = radio.visible
        && cfg.radio.display != ChannelDisplayMode::Off
        && radio.alpha * opacity > 0.01
        && (!radio.translated.trim().is_empty() || !radio.source.trim().is_empty());
    let probe = snap.probe_status.as_deref().filter(|s| !s.is_empty());
    if !show_radio && !police.visible() && probe.is_none() {
        return None;
    }
    let mut h = DefaultHasher::new();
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
        cfg.radio.max_width_px.to_bits().hash(&mut h);
        snap.native_subtitle_size.scale_factor().to_bits().hash(&mut h);
        radio.alpha.to_bits().hash(&mut h);
        radio.station_name.hash(&mut h);
        radio.speaker.hash(&mut h);
        radio.source.hash(&mut h);
        radio.translated.hash(&mut h);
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
    fn static_police_hud_reacts_to_config_and_hidden_layers_stay_idle() {
        let mut snap = wanted();
        let mut cfg = LeonidaConfig::default();
        let hash = compute_hud_content_hash;
        let card = hash(&snap, &cfg).unwrap();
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
        cfg.render.ui_scale = 1.5;
        assert_ne!(hash(&snap, &cfg), Some(bilingual));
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
            remaining_sec: 12.9,
            ..Default::default()
        });
        changed(&snap);
        snap.police.deployments[0].stage_label = "已抵达".into();
        changed(&snap);
        snap.police.deployments[0].remaining_sec = 11.9;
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
            remaining_sec: 5.9,
            ..Default::default()
        });
        let countdown = hash(&snap);
        snap.police.deployments[0].remaining_sec = 5.8;
        assert_eq!(countdown, hash(&snap));
        snap.police.deployments[0].remaining_sec = 4.8;
        assert_ne!(countdown, hash(&snap));
    }
}
