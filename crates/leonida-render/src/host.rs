//! Dedicated Win32 click-through DirectComposition overlay host thread.

use crate::dcomp::DCompRenderer;
use crate::hdr::DisplayColorInfo;
use anyhow::{Context, Result};
use leonida_core::config::LeonidaConfig;
use leonida_core::snapshot::HudSnapshot;
use parking_lot::RwLock;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc;
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use windows::core::w;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{
    SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClientRect,
    GetForegroundWindow, GetSystemMetrics, IsIconic, IsWindow, PeekMessageW, PostMessageW,
    PostQuitMessage, RegisterClassExW, SetLayeredWindowAttributes, SetWindowPos, ShowWindow,
    TranslateMessage, CS_HREDRAW, CS_VREDRAW, HWND_TOPMOST, LWA_ALPHA, MSG, PM_REMOVE, SM_CXSCREEN,
    SM_CYSCREEN, SWP_NOACTIVATE, SW_HIDE, SW_SHOWNOACTIVATE, WM_CLOSE, WM_DESTROY, WNDCLASSEXW,
    WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_EX_TRANSPARENT, WS_POPUP,
};

#[derive(Debug, Clone)]
pub struct OverlayHostOptions {
    /// Target game window handle (`0` = cover primary monitor).
    pub target_hwnd: usize,
    /// Force SDR `B8G8R8A8_UNORM` mode even on HDR10 displays.
    pub force_sdr: bool,
}

impl Default for OverlayHostOptions {
    fn default() -> Self {
        Self {
            target_hwnd: 0,
            force_sdr: false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct OverlayInitReport {
    pub display_info: DisplayColorInfo,
    pub os_sdr_white_nits: f32,
    pub width: u32,
    pub height: u32,
    pub native_font_family: String,
    pub ui_font_family: String,
}

/// Manages the background Win32 DirectComposition overlay thread.
pub struct OverlayHost {
    snapshot: Arc<RwLock<HudSnapshot>>,
    config: Arc<RwLock<LeonidaConfig>>,
    stop_flag: Arc<AtomicBool>,
    overlay_hwnd: Arc<AtomicUsize>,
    init_report: OverlayInitReport,
    thread: Option<JoinHandle<()>>,
}

impl OverlayHost {
    pub fn start(
        snapshot: Arc<RwLock<HudSnapshot>>,
        config: Arc<RwLock<LeonidaConfig>>,
        options: OverlayHostOptions,
    ) -> Result<Self> {
        let stop_flag = Arc::new(AtomicBool::new(false));
        let overlay_hwnd = Arc::new(AtomicUsize::new(0));
        let (tx, rx) = mpsc::channel::<Result<OverlayInitReport>>();

        let snap_clone = Arc::clone(&snapshot);
        let cfg_clone = Arc::clone(&config);
        let stop_clone = Arc::clone(&stop_flag);
        let hwnd_clone = Arc::clone(&overlay_hwnd);

        let thread = thread::Builder::new()
            .name("leonida-dcomp-overlay".to_string())
            .spawn(move || {
                run_overlay_thread(snap_clone, cfg_clone, stop_clone, hwnd_clone, options, tx);
            })
            .context("Failed to spawn DirectComposition overlay thread")?;

        let init_report = rx
            .recv_timeout(Duration::from_secs(5))
            .context("Timed out waiting for DirectComposition overlay initialization")??;

        Ok(Self {
            snapshot,
            config,
            stop_flag,
            overlay_hwnd,
            init_report,
            thread: Some(thread),
        })
    }

    pub fn init_report(&self) -> &OverlayInitReport {
        &self.init_report
    }

    pub fn snapshot(&self) -> &Arc<RwLock<HudSnapshot>> {
        &self.snapshot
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
        let _ = self.thread.take();
    }

    pub fn stop(&mut self) {
        self.signal_stop_nonblocking();
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for OverlayHost {
    fn drop(&mut self) {
        self.stop();
    }
}

fn run_overlay_thread(
    snapshot: Arc<RwLock<HudSnapshot>>,
    config: Arc<RwLock<LeonidaConfig>>,
    stop_flag: Arc<AtomicBool>,
    overlay_hwnd_slot: Arc<AtomicUsize>,
    options: OverlayHostOptions,
    init_tx: mpsc::Sender<Result<OverlayInitReport>>,
) {
    unsafe {
        // Never mutate process-wide DPI awareness inside an injected game `.asi`;
        // scope Per-Monitor V2 strictly to our dedicated overlay thread.
        let _ = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }

    let result = (|| -> Result<(HWND, DCompRenderer, RECT)> {
        let rect = resolve_target_rect(options.target_hwnd);
        let hwnd = create_overlay_window(rect)?;
        let initial_cfg = config.read().clone();
        let renderer = DCompRenderer::new(hwnd, rect, &initial_cfg, options.force_sdr)?;
        Ok((hwnd, renderer, rect))
    })();

    let (hwnd, mut renderer, mut last_rect) = match result {
        Ok(ok) => {
            overlay_hwnd_slot.store(ok.0 .0 as usize, Ordering::Release);
            let report = OverlayInitReport {
                display_info: ok.1.display_info(),
                os_sdr_white_nits: ok.1.os_sdr_white_nits(),
                width: (ok.2.right - ok.2.left).max(1) as u32,
                height: (ok.2.bottom - ok.2.top).max(1) as u32,
                native_font_family: ok.1.native_font_family().to_string(),
                ui_font_family: ok.1.ui_font_family().to_string(),
            };
            let _ = init_tx.send(Ok(report));
            ok
        }
        Err(err) => {
            let _ = init_tx.send(Err(err));
            unsafe { CoUninitialize() };
            return;
        }
    };

    let start_time = Instant::now();
    let mut last_frame = start_time;
    let mut is_shown = options.target_hwnd == 0;
    let mut target_eligible = options.target_hwnd == 0;
    let mut last_rendered_rev: u64 = u64::MAX;
    let mut last_rendered_visible = false;
    let mut last_had_content = false;
    let mut last_rect_check = start_time - Duration::from_secs(1);

    // Keep HWND hidden whenever empty so DWM preserves Hardware Independent Flip for 4x MFG.
    if options.target_hwnd != 0 {
        unsafe {
            let _ = ShowWindow(hwnd, SW_HIDE);
        }
    }

    while !stop_flag.load(Ordering::Relaxed) {
        // Pump Win32 messages without blocking
        unsafe {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }

        let cfg = config.read().clone();

        // Track target game window geometry and focus visibility at ~4 Hz (zero spam)
        if options.target_hwnd != 0 && last_rect_check.elapsed() >= Duration::from_millis(250) {
            last_rect_check = Instant::now();
            let target = HWND(options.target_hwnd as *mut _);
            let valid = unsafe { IsWindow(target).as_bool() };
            let minimized = valid && unsafe { IsIconic(target).as_bool() };
            let focused = !cfg.general.hide_when_unfocused
                || (valid && unsafe { GetForegroundWindow() } == target);
            target_eligible = valid && !minimized && focused;

            if target_eligible {
                let cur_rect = resolve_target_rect(options.target_hwnd);
                if cur_rect != last_rect {
                    let w = (cur_rect.right - cur_rect.left).max(1);
                    let h = (cur_rect.bottom - cur_rect.top).max(1);
                    unsafe {
                        let _ = SetWindowPos(
                            hwnd,
                            HWND_TOPMOST,
                            cur_rect.left,
                            cur_rect.top,
                            w,
                            h,
                            SWP_NOACTIVATE,
                        );
                    }
                    let _ = renderer.resize(w as u32, h as u32);
                    renderer.refresh_display_info(cur_rect, &cfg);
                    last_rect = cur_rect;
                    last_rendered_rev = u64::MAX;
                }
            }
        }

        let now = Instant::now();
        let dt_sec = (now - last_frame).as_secs_f32().clamp(0.001, 0.1);
        let elapsed_sec = (now - start_time).as_secs_f32();

        let snap = snapshot.read().clone();
        let has_content = snap.visible
            && (snap.lyrics.visible
                || snap.radio_caption.visible
                || !snap.overhead_captions.is_empty()
                || snap.police.visible
                || snap.police.caption_visible
                || snap.probe_status.as_ref().is_some_and(|s| !s.is_empty()));
        let animating = renderer.has_active_animations(&snap, &cfg);

        // Hide overlay HWND whenever completely idle so 4x MFG keeps unobstructed Independent Flip.
        let want_window_visible = target_eligible && (has_content || animating);
        if want_window_visible != is_shown {
            unsafe {
                let _ = ShowWindow(
                    hwnd,
                    if want_window_visible {
                        SW_SHOWNOACTIVATE
                    } else {
                        SW_HIDE
                    },
                );
            }
            is_shown = want_window_visible;
            last_rendered_rev = u64::MAX;
        }

        if is_shown {
            let needs_draw = snap.revision != last_rendered_rev
                || snap.visible != last_rendered_visible
                || has_content != last_had_content
                || animating;

            if needs_draw {
                last_frame = now;
                let _ = renderer.render_frame(&snap, &cfg, dt_sec, elapsed_sec);
                last_rendered_rev = snap.revision;
                last_rendered_visible = snap.visible;
                last_had_content = has_content;
                // Cap active overlay animations at 30 Hz default (or user max_fps) to leave 4x MFG pacer untouched
                let cap_fps = if cfg.render.max_fps > 0 {
                    cfg.render.max_fps.min(120)
                } else {
                    30
                };
                let target_dt = Duration::from_secs_f64(1.0 / cap_fps as f64);
                let spent = last_frame.elapsed();
                if spent < target_dt {
                    thread::sleep(target_dt - spent);
                }
            } else {
                // Static visible caption: 0 GPU work, 0 Present, 0 DCompositionCommit!
                thread::sleep(Duration::from_millis(16));
            }
        } else {
            // Window hidden: zero overlay cost, 100% native Independent Flip!
            thread::sleep(Duration::from_millis(25));
        }
    }

    overlay_hwnd_slot.store(0, Ordering::Release);
    drop(renderer);
    unsafe {
        let _ = DestroyWindow(hwnd);
        CoUninitialize();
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

fn create_overlay_window(rect: RECT) -> Result<HWND> {
    let hinstance = unsafe { GetModuleHandleW(None) }?;
    let class_name = w!("LeonidaSubDCompOverlay");

    let wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(overlay_wnd_proc),
        hInstance: hinstance.into(),
        lpszClassName: class_name,
        ..Default::default()
    };
    // Ignore ERROR_CLASS_ALREADY_EXISTS if registered earlier in the same process
    unsafe {
        RegisterClassExW(&wc);
    }

    let ex_style = WS_EX_NOREDIRECTIONBITMAP
        | WS_EX_LAYERED
        | WS_EX_TRANSPARENT
        | WS_EX_TOPMOST
        | WS_EX_NOACTIVATE
        | WS_EX_TOOLWINDOW;

    let hwnd = unsafe {
        CreateWindowExW(
            ex_style,
            class_name,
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
    .context("CreateWindowExW for DirectComposition overlay failed")?;

    unsafe {
        let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA);
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    }
    Ok(hwnd)
}

unsafe extern "system" fn overlay_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_DESTROY {
        PostQuitMessage(0);
        return LRESULT(0);
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}
