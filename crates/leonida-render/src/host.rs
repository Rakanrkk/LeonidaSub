//! Dedicated Win32 click-through DirectComposition overlay host thread.

use crate::dcomp::DCompRenderer;
use crate::hdr::DisplayColorInfo;
use crate::inline::{compute_hud_content_hash, resolve_target_rect};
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
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{
    SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetForegroundWindow,
    IsIconic, IsWindow, IsWindowVisible, PeekMessageW, PostMessageW, PostQuitMessage,
    RegisterClassExW, SetLayeredWindowAttributes, SetWindowPos, ShowWindow, TranslateMessage,
    CS_HREDRAW, CS_VREDRAW, HWND_TOPMOST, LWA_ALPHA, MSG, PM_REMOVE, SWP_NOACTIVATE, SW_HIDE,
    SW_SHOWNOACTIVATE, WM_CLOSE, WM_DESTROY, WNDCLASSEXW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

#[derive(Debug, Clone, Default)]
pub struct OverlayHostOptions {
    /// Target game window handle (`0` = cover primary monitor).
    pub target_hwnd: usize,
    /// Force SDR `B8G8R8A8_UNORM` mode even on HDR10 displays.
    pub force_sdr: bool,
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
    alive: Arc<AtomicBool>,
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
        let alive = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel::<Result<OverlayInitReport>>();

        let snap_clone = Arc::clone(&snapshot);
        let cfg_clone = Arc::clone(&config);
        let stop_clone = Arc::clone(&stop_flag);
        let hwnd_clone = Arc::clone(&overlay_hwnd);
        let alive_clone = Arc::clone(&alive);

        let thread = thread::Builder::new()
            .name("leonida-dcomp-overlay".to_string())
            .spawn(move || {
                run_overlay_thread(
                    snap_clone,
                    cfg_clone,
                    stop_clone,
                    hwnd_clone,
                    alive_clone,
                    options,
                    tx,
                );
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
            alive,
            init_report,
            thread: Some(thread),
        })
    }

    pub fn init_report(&self) -> &OverlayInitReport {
        &self.init_report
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
    alive: Arc<AtomicBool>,
    options: OverlayHostOptions,
    init_tx: mpsc::Sender<Result<OverlayInitReport>>,
) {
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

    let result = (|| -> Result<(HWND, DCompRenderer, RECT)> {
        let rect = resolve_target_rect(options.target_hwnd).context("No drawable client area")?;
        let hwnd = create_overlay_window(rect)?;
        let initial_cfg = config.read().clone();
        let renderer = DCompRenderer::new(hwnd, rect, &initial_cfg, options.force_sdr)
            .inspect_err(|_| unsafe {
                let _ = DestroyWindow(hwnd);
            })?;
        Ok((hwnd, renderer, rect))
    })();

    let (hwnd, renderer, mut last_rect) = match result {
        Ok(ok) => {
            overlay_hwnd_slot.store(ok.0 .0 as usize, Ordering::Release);
            _alive_guard.0.store(true, Ordering::Release);
            let report = OverlayInitReport {
                display_info: ok.1.display_info(),
                os_sdr_white_nits: ok.1.os_sdr_white_nits(),
                width: (ok.2.right - ok.2.left).max(1) as u32,
                height: (ok.2.bottom - ok.2.top).max(1) as u32,
                native_font_family: ok.1.native_font_family().to_string(),
                ui_font_family: ok.1.ui_font_family().to_string(),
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
    let mut last_frame = start_time;
    let mut current = Some(renderer);
    let mut next_retry = start_time;
    let mut last_display_check = start_time;
    let mut is_shown = false;
    let mut target_eligible = options.target_hwnd == 0;
    let mut last_rendered_rev: u64 = u64::MAX;
    let mut last_hud_content = None;
    let mut last_rect_check = start_time - Duration::from_secs(1);

    while !stop_flag.load(Ordering::Relaxed) {
        // Pump Win32 messages without blocking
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
        let now = Instant::now();
        if last_rect_check.elapsed() >= Duration::from_millis(250) {
            last_rect_check = now;
            let target = HWND(options.target_hwnd as *mut _);
            let visible = options.target_hwnd == 0
                || unsafe {
                    IsWindowVisible(target).as_bool()
                        && !IsIconic(target).as_bool()
                        && (!cfg.general.hide_when_unfocused || GetForegroundWindow() == target)
                };
            let rect = visible
                .then(|| resolve_target_rect(options.target_hwnd))
                .flatten();
            target_eligible = rect.is_some();
            if let Some(rect) = rect {
                let moved = rect != last_rect;
                if moved || last_display_check.elapsed() >= Duration::from_secs(3) {
                    let width = rect.right - rect.left;
                    let height = rect.bottom - rect.top;
                    if moved {
                        unsafe {
                            let _ = SetWindowPos(
                                hwnd,
                                HWND_TOPMOST,
                                rect.left,
                                rect.top,
                                width,
                                height,
                                SWP_NOACTIVATE,
                            );
                        }
                        last_rect = rect;
                        last_rendered_rev = u64::MAX;
                    }
                    if current.as_mut().is_some_and(|r| {
                        !r.refresh_display_info(rect, &cfg)
                            || (moved && r.resize(width as u32, height as u32).is_err())
                    }) {
                        current = None;
                    }
                    last_display_check = now;
                }
            }
        }
        if current.is_none() {
            if is_shown {
                unsafe {
                    let _ = ShowWindow(hwnd, SW_HIDE);
                }
                is_shown = false;
            }
            if target_eligible && now >= next_retry {
                current = DCompRenderer::new(hwnd, last_rect, &cfg, options.force_sdr).ok();
                next_retry = now + Duration::from_secs(3);
            }
        }
        let Some(renderer) = current.as_mut() else {
            thread::sleep(Duration::from_millis(25));
            continue;
        };
        let dt_sec = (now - last_frame).as_secs_f32().clamp(0.001, 0.1);
        let elapsed_sec = (now - start_time).as_secs_f32();

        let snap = snapshot.read().clone();
        let hud_content = compute_hud_content_hash(&snap, &cfg);
        let has_overhead = renderer.has_active_overhead(&snap, &cfg);
        let hud_animating = renderer.has_active_hud_animations(&snap, &cfg);
        let want_window_visible = target_eligible
            && snap.visible
            && cfg.render.opacity > 0.01
            && (hud_content.is_some()
                || renderer.has_active_lyrics(&snap, &cfg)
                || has_overhead
                || hud_animating);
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
                || hud_content != last_hud_content
                || hud_animating;

            if let Some(update) = frame_update(needs_draw, has_overhead) {
                last_frame = now;
                let result = match update {
                    FrameUpdate::Full => renderer.render_frame(&snap, &cfg, dt_sec, elapsed_sec),
                    FrameUpdate::Overhead => renderer.update_overhead_only(&snap, &cfg, dt_sec),
                };
                match result {
                    Ok(_) if update == FrameUpdate::Overhead => {}
                    Ok(true) => {
                        last_rendered_rev = snap.revision;
                        last_hud_content = hud_content;
                    }
                    Err(err) if DCompRenderer::device_lost(&err) => current = None,
                    _ => last_rendered_rev = u64::MAX,
                }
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
    drop(current);
    unsafe {
        let _ = DestroyWindow(hwnd);
        CoUninitialize();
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

    if let Err(err) = unsafe { SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA) } {
        unsafe {
            let _ = DestroyWindow(hwnd);
        }
        return Err(err).context("SetLayeredWindowAttributes failed");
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

#[derive(Debug, PartialEq, Eq)]
enum FrameUpdate {
    Full,
    Overhead,
}

fn frame_update(hud_changed: bool, has_overhead: bool) -> Option<FrameUpdate> {
    // Full frames already step overhead. Otherwise keep tracking speakers even
    // after fade-in: neither their positions nor their lines affect the HUD hash.
    if hud_changed {
        Some(FrameUpdate::Full)
    } else if has_overhead {
        Some(FrameUpdate::Overhead)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::overhead::OverheadAnimator;
    use leonida_core::snapshot::OverheadCaption;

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
        assert_eq!(frame_update(true, true), Some(FrameUpdate::Full));
        anim.step(&snap.overhead_captions, &cfg.npc, 0.06);
        assert!(!anim.is_animating());

        snap.overhead_captions[0].screen_x = 0.6;
        snap.overhead_captions[0].translated = "Two".into();
        let tick = |snap: &HudSnapshot, anim: &mut OverheadAnimator| {
            let changed = compute_hud_content_hash(snap, &cfg) != initial;
            let active = !snap.overhead_captions.is_empty() || anim.has_any();
            assert_eq!(frame_update(changed, active), Some(FrameUpdate::Overhead));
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
        assert_eq!(frame_update(false, anim.has_any()), None);
    }
}
