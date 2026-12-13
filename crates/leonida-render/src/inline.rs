//! Single-threaded DirectComposition overlay driven directly from the host's script thread.
//!
//! Designed specifically for `.asi` plugins hosted by ViceHook so ZERO background threads stay
//! alive inside the DLL during `FreeLibrary` (`Insert` plugin reload), completely eliminating
//! both Windows OS Loader Lock deadlocks and unmapped-code crashes on unload.
//!
//! When `target_hwnd != 0`, the overlay HWND is created directly on the game's 120 Hz UI thread
//! via a one-shot `WH_GETMESSAGE` hook (immediately unhooked) with `user32.dll!DefWindowProcW`,
//! eliminating pause-menu `Application Hang` while keeping zero code in the DLL on unload.

use crate::dcomp::DCompRenderer;
use crate::host::{OverlayHostOptions, OverlayInitReport};
use anyhow::{Context, Result};
use leonida_core::config::LeonidaConfig;
use leonida_core::snapshot::HudSnapshot;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::time::{Duration, Instant};
use windows::core::{s, w};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::UI::HiDpi::{
    SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
    GetClientRect, GetForegroundWindow, GetSystemMetrics, GetWindow, GetWindowThreadProcessId,
    IsIconic, IsWindow, PeekMessageW, PostMessageW, RegisterClassExW, SetLayeredWindowAttributes,
    SetWindowLongPtrW, SetWindowPos, SetWindowsHookExW, ShowWindowAsync, TranslateMessage,
    UnhookWindowsHookEx, UnregisterClassW, CS_HREDRAW, CS_VREDRAW, GWLP_WNDPROC, GW_HWNDPREV,
    HHOOK, HWND_TOP, LWA_ALPHA, MSG, PM_REMOVE, SM_CXSCREEN, SM_CYSCREEN, SWP_ASYNCWINDOWPOS,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSENDCHANGING, SWP_NOSIZE, SW_HIDE, SW_SHOWNOACTIVATE,
    WH_GETMESSAGE, WM_CLOSE, WM_NULL, WNDCLASSEXW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT, WS_POPUP,
};

const INLINE_CLASS_NAME: windows::core::PCWSTR = w!("LeonidaSubInlineOverlay");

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

fn try_create_hwnd_on_game_thread(target_hwnd: usize, rect: RECT) -> Option<HWND> {
    if target_hwnd == 0 {
        return None;
    }
    let target = HWND(target_hwnd as *mut _);
    let target_tid = unsafe { GetWindowThreadProcessId(target, None) };
    if target_tid == 0 {
        return None;
    }

    HOOK_RESULT_HWND.store(0, Ordering::Release);
    HOOK_DONE.store(false, Ordering::Release);
    HOOK_RECT_LEFT.store(rect.left as isize, Ordering::Release);
    HOOK_RECT_TOP.store(rect.top as isize, Ordering::Release);
    HOOK_RECT_RIGHT.store(rect.right as isize, Ordering::Release);
    HOOK_RECT_BOTTOM.store(rect.bottom as isize, Ordering::Release);
    HOOK_PENDING.store(true, Ordering::Release);

    let hook = unsafe {
        SetWindowsHookExW(WH_GETMESSAGE, Some(one_shot_create_hook), None, target_tid)
    }
    .ok()?;

    // Wake the game UI thread message queue immediately
    unsafe {
        let _ = PostMessageW(target, WM_NULL, WPARAM(0), LPARAM(0));
    }

    let deadline = Instant::now() + Duration::from_millis(250);
    while !HOOK_DONE.load(Ordering::Acquire) && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(2));
    }

    HOOK_PENDING.store(false, Ordering::Release);
    unsafe {
        let _ = UnhookWindowsHookEx(hook);
    }

    let raw = HOOK_RESULT_HWND.load(Ordering::Acquire);
    if raw != 0 {
        Some(HWND(raw as *mut _))
    } else {
        None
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
    is_shown: bool,
    target_eligible: bool,
    last_hud_hash: u64,
    last_rendered_visible: bool,
    last_had_hud_content: bool,
}

// SAFETY: Accessed strictly from ViceHook's single script/tick thread (including DLL_PROCESS_DETACH
// during `reloadPlugins()`, which ViceHook runs on the same tick thread after deleting fibers).
unsafe impl Send for InlineOverlay {}

impl InlineOverlay {
    pub fn new(cfg: &LeonidaConfig, options: OverlayHostOptions) -> Result<Self> {
        let _dpi = ScopedPerMonitorDpi::enter();
        let rect = inset_overlay_rect(resolve_target_rect(options.target_hwnd));
        let (hwnd, hwnd_on_game_thread) =
            if let Some(h) = try_create_hwnd_on_game_thread(options.target_hwnd, rect) {
                (h, true)
            } else {
                (create_inline_window(rect)?, false)
            };

        let mut renderer = match DCompRenderer::new(hwnd, rect, cfg, options.force_sdr) {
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

        // Start with both DComp visual detached AND HWND hidden (no ShowWindow call at init):
        // preserves 4x MFG Independent Flip and never steals desktop clicks.
        renderer.set_visual_attached(false);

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
            is_shown: false,
            target_eligible: options.target_hwnd == 0,
            last_hud_hash: u64::MAX,
            last_rendered_visible: false,
            last_had_hud_content: false,
        })
    }

    pub fn init_report(&self) -> &OverlayInitReport {
        &self.init_report
    }

    pub fn is_hwnd_on_game_thread(&self) -> bool {
        self.hwnd_on_game_thread
    }

    /// Non-blocking single tick called from the script loop (up to full native game framerate).
    /// - Overhead NPC captions update every tick via GPU-interpolated DComp layers (zero 4K Present).
    /// - Main 4K HUD swapchain only redraws on content changes or 15 Hz animations.
    pub fn tick(&mut self, snap: &HudSnapshot, cfg: &LeonidaConfig) {
        let Some(ref mut renderer) = self.renderer else {
            return;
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

        // Check game window focus & bounds at 4 Hz
        if self.target_hwnd != 0 && self.last_rect_check.elapsed() >= Duration::from_millis(250) {
            self.last_rect_check = Instant::now();
            let _dpi = ScopedPerMonitorDpi::enter();
            let target = HWND(self.target_hwnd as *mut _);
            let valid = unsafe { IsWindow(target).as_bool() };
            let minimized = valid && unsafe { IsIconic(target).as_bool() };
            let focused = !cfg.general.hide_when_unfocused
                || (valid && unsafe { GetForegroundWindow() } == target);
            self.target_eligible = valid && !minimized && focused;

            if self.target_eligible {
                let cur_rect = inset_overlay_rect(resolve_target_rect(self.target_hwnd));
                if cur_rect != self.last_rect {
                    let w = (cur_rect.right - cur_rect.left).max(1);
                    let h = (cur_rect.bottom - cur_rect.top).max(1);
                    unsafe {
                        let _ = SetWindowPos(
                            self.hwnd,
                            HWND_TOP,
                            cur_rect.left,
                            cur_rect.top,
                            w,
                            h,
                            SWP_NOACTIVATE | SWP_NOSENDCHANGING | SWP_ASYNCWINDOWPOS,
                        );
                    }
                    let _ = renderer.resize(w as u32, h as u32);
                    renderer.refresh_display_info(cur_rect, cfg);
                    self.last_rect = cur_rect;
                    self.last_hud_hash = u64::MAX;
                } else if self.is_shown
                    && unsafe { GetForegroundWindow() == target }
                    && unsafe { GetWindow(target, GW_HWNDPREV) } != Ok(self.hwnd)
                {
                    // Keep non-topmost overlay directly above the focused game window when user
                    // clicks back into the game, while still letting other apps cover it immediately.
                    unsafe {
                        let _ = SetWindowPos(
                            self.hwnd,
                            HWND_TOP,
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
                    }
                }
            }
        }

        let has_hud_content = snap.visible
            && (snap.lyrics.visible
                || snap.radio_caption.visible
                || snap.police.visible
                || snap.police.caption_visible
                || snap.probe_status.as_ref().is_some_and(|s| !s.is_empty()));
        let has_overhead = renderer.has_active_overhead(snap, cfg);
        let hud_animating = renderer.has_active_hud_animations(snap, cfg);

        let want_visible =
            self.target_eligible && (has_hud_content || has_overhead || hud_animating);
        if want_visible != self.is_shown {
            if want_visible {
                let w = (self.last_rect.right - self.last_rect.left).max(1);
                let h = (self.last_rect.bottom - self.last_rect.top).max(1);
                unsafe {
                    let _ = SetWindowPos(
                        self.hwnd,
                        HWND_TOP,
                        self.last_rect.left,
                        self.last_rect.top,
                        w,
                        h,
                        SWP_NOACTIVATE | SWP_NOSENDCHANGING | SWP_ASYNCWINDOWPOS,
                    );
                    let _ = ShowWindowAsync(self.hwnd, SW_SHOWNOACTIVATE);
                }
                renderer.set_visual_attached(true);
            } else {
                renderer.set_visual_attached(false);
                unsafe {
                    let _ = ShowWindowAsync(self.hwnd, SW_HIDE);
                }
            }
            self.is_shown = want_visible;
            self.last_hud_hash = u64::MAX;
        }

        if !self.is_shown {
            return;
        }

        let now = Instant::now();

        // Path 1: Independent 144 Hz C0-continuous GPU-interpolated NPC overhead captions (zero 4K Present!)
        if has_overhead {
            let dt_overhead = (now - self.last_overhead_frame)
                .as_secs_f32()
                .clamp(0.001, 0.1);
            self.last_overhead_frame = now;
            let _ = renderer.update_overhead_only(snap, cfg, dt_overhead);
        }

        // Path 2: Main 4K HUD swapchain (lyrics / radio / police / probe), only redrawn on content
        // change or at 15 Hz (~66 ms) for equalizer/pulse animations.
        let hud_hash = compute_hud_content_hash(snap);
        let hud_dirty = hud_hash != self.last_hud_hash
            || snap.visible != self.last_rendered_visible
            || has_hud_content != self.last_had_hud_content;
        let hud_anim_due =
            hud_animating && (now - self.last_hud_frame) >= Duration::from_millis(66);

        if hud_dirty || hud_anim_due {
            let dt_hud = (now - self.last_hud_frame).as_secs_f32().clamp(0.001, 0.1);
            let elapsed_sec = (now - self.start_time).as_secs_f32();

            // Only mark HUD clean if Present succeeded (never swallow DXGI_ERROR_WAS_STILL_DRAWING)
            if let Ok(true) = renderer.render_hud_frame(snap, cfg, dt_hud, elapsed_sec) {
                self.last_hud_frame = now;
                self.last_hud_hash = hud_hash;
                self.last_rendered_visible = snap.visible;
                self.last_had_hud_content = has_hud_content;
            }
        }
    }

    /// Safe teardown callable from `DllMain(DLL_PROCESS_DETACH)` under the Windows OS Loader Lock:
    /// hides and posts `WM_CLOSE` (when on game UI thread) or destroys HWND, while skipping
    /// `ID3D11Device`/`IDCompositionDevice::Release()` to avoid NVIDIA driver Loader Lock deadlock.
    pub fn teardown_from_dll_main(&mut self) {
        if !self.hwnd.0.is_null() {
            unsafe {
                let _ = ShowWindowAsync(self.hwnd, SW_HIDE);
                if self.hwnd_on_game_thread {
                    let _ = PostMessageW(self.hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
                } else {
                    if let Some(def_proc) = os_def_window_proc() {
                        let _ = SetWindowLongPtrW(self.hwnd, GWLP_WNDPROC, def_proc as isize);
                    }
                    let _ = DestroyWindow(self.hwnd);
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
        if let Some(ref mut renderer) = self.renderer {
            renderer.set_visual_attached(false);
        }
        if !self.hwnd.0.is_null() {
            unsafe {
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
                    let _ = DestroyWindow(self.hwnd);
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

    // No WS_EX_TOPMOST: normal z-order window sits immediately above the focused game window
    // (via HWND_TOP) and naturally drops behind other apps the instant the user Alt-Tabs.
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

/// Fast content hash covering ONLY main-swapchain HUD fields (lyrics, radio, police, probe,
/// native subtitle size), deliberately excluding `revision` and `overhead_captions` so 40 Hz
/// NPC coordinate updates never trigger a 4K main swapchain redraw.
fn compute_hud_content_hash(snap: &HudSnapshot) -> u64 {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let mut h = DefaultHasher::new();
    snap.visible.hash(&mut h);
    (snap.native_subtitle_size.scale_factor().to_bits()).hash(&mut h);
    snap.lyrics.visible.hash(&mut h);
    snap.lyrics.track_title.hash(&mut h);
    snap.lyrics.artist.hash(&mut h);
    snap.lyrics.active_index.hash(&mut h);
    snap.lyrics.lines.len().hash(&mut h);
    snap.radio_caption.visible.hash(&mut h);
    snap.radio_caption.station_name.hash(&mut h);
    snap.radio_caption.speaker.hash(&mut h);
    snap.radio_caption.source.hash(&mut h);
    snap.radio_caption.translated.hash(&mut h);
    snap.police.visible.hash(&mut h);
    snap.police.wanted_level.hash(&mut h);
    snap.police.visual_headline.hash(&mut h);
    snap.police.caption_visible.hash(&mut h);
    snap.police.caption_translated.hash(&mut h);
    snap.police.caption_source.hash(&mut h);
    snap.police.major_event.visible.hash(&mut h);
    snap.police.major_event.title.hash(&mut h);
    snap.police.deployments.len().hash(&mut h);
    snap.probe_status.hash(&mut h);
    h.finish()
}
