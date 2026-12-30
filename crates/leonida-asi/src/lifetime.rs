//! ViceHook discards suspended fibers without unwinding script stacks.

use crate::{
    emergency_hide_overlay_hwnd, release_process_singleton, Session, OVERLAY_HWND_RAW,
    SHUTDOWN_FLAG,
};
use parking_lot::Mutex;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::{Duration, Instant};
use windows::core::{Error, Result, PCWSTR};
use windows::Win32::Foundation::{FreeLibrary, FILETIME, HMODULE};
use windows::Win32::System::LibraryLoader::{
    GetModuleHandleExW, GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS,
};
use windows::Win32::System::Threading::{
    CloseThreadpoolTimer, CreateThreadpoolTimer, FlsAlloc, FlsFree, FlsSetValue,
    SetThreadpoolTimer, WaitForThreadpoolTimerCallbacks, FLS_OUT_OF_INDEXES, PTP_CALLBACK_INSTANCE,
    PTP_TIMER,
};

static PURGED: AtomicBool = AtomicBool::new(false);
static FIBER_KEY: AtomicU32 = AtomicU32::new(FLS_OUT_OF_INDEXES);

pub(super) fn is_shutting_down() -> bool {
    SHUTDOWN_FLAG.load(Ordering::Acquire)
}

pub(super) fn retain_module() -> Result<HMODULE> {
    let mut handle = HMODULE::default();
    unsafe {
        GetModuleHandleExW(
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS,
            PCWSTR(std::ptr::addr_of!(FIBER_KEY).cast()),
            &mut handle,
        )?;
    }
    Ok(handle)
}

unsafe extern "system" fn on_fiber_deleted(data: *const c_void) {
    OVERLAY_HWND_RAW.store(0, Ordering::Release);
    let mut session = Box::from_raw(data.cast_mut().cast::<Session>());
    if SHUTDOWN_FLAG.load(Ordering::Acquire) {
        session.updater.signal_stop_nonblocking();
        if let Some(ref mut watch) = session.pause_watch {
            watch.cancel_for_dll_unload();
        }
        if let Some(mut overlay) = session.overlay.take() {
            overlay.detach_for_dll_unload();
        }
        leonida_render::present_dx12::close_present_gate();
        std::mem::forget(session);
    } else {
        PURGED.store(true, Ordering::Release);
        crate::input::detach();
        drop(session);
    }
    release_process_singleton();
}

pub(super) fn attach(session: Box<Session>) -> Result<*mut Session> {
    unsafe {
        let key = FlsAlloc(Some(on_fiber_deleted));
        if key == FLS_OUT_OF_INDEXES {
            return Err(Error::from_win32());
        }
        let raw = Box::into_raw(session);
        if let Err(e) = FlsSetValue(key, Some(raw.cast())) {
            drop(Box::from_raw(raw));
            let _ = FlsFree(key);
            return Err(e);
        }
        FIBER_KEY.store(key, Ordering::Release);
        Ok(raw)
    }
}

pub(super) fn detach() -> bool {
    let key = FIBER_KEY.swap(FLS_OUT_OF_INDEXES, Ordering::AcqRel);
    if key != FLS_OUT_OF_INDEXES {
        unsafe {
            let _ = FlsFree(key);
        }
    }
    PURGED.load(Ordering::Acquire)
}

static LAST_PULSE: Mutex<Option<Instant>> = Mutex::new(None);
const STALL: Duration = Duration::from_millis(900);
const REFRESH: Duration = Duration::from_millis(150);

pub(super) struct PauseWatch {
    timer: PTP_TIMER,
    module: HMODULE,
}

unsafe extern "system" fn on_timeout(_: PTP_CALLBACK_INSTANCE, _: *mut c_void, _: PTP_TIMER) {
    if SHUTDOWN_FLAG.load(Ordering::Acquire) {
        return;
    }
    if LAST_PULSE
        .lock()
        .is_some_and(|t| t.elapsed() >= STALL - REFRESH)
    {
        crate::HIDE_ON_INTERRUPT.store(true, Ordering::Release);
        emergency_hide_overlay_hwnd(OVERLAY_HWND_RAW.load(Ordering::Acquire));
    }
}

impl PauseWatch {
    pub(super) fn new() -> Result<Self> {
        let module = retain_module()?;
        let timer = unsafe { CreateThreadpoolTimer(Some(on_timeout), None, None) };
        match timer {
            Ok(timer) => Ok(Self { timer, module }),
            Err(e) => {
                unsafe {
                    let _ = FreeLibrary(module);
                }
                Err(e)
            }
        }
    }

    pub(super) fn cancel_for_dll_unload(&mut self) {
        let timer = self.timer;
        if timer.0 != 0 {
            self.timer = PTP_TIMER::default();
            unsafe {
                SetThreadpoolTimer(timer, None, 0, 0);
                CloseThreadpoolTimer(timer);
            }
        }
    }

    pub(super) fn disarm(&self) {
        *LAST_PULSE.lock() = None;
        if self.timer.0 != 0 {
            unsafe {
                SetThreadpoolTimer(self.timer, None, 0, 0);
                WaitForThreadpoolTimerCallbacks(self.timer, true);
            }
        }
    }

    pub(super) fn pulse(&self) {
        if self.timer.0 == 0 {
            return;
        }
        let mut last = LAST_PULSE.lock();
        if last.is_some_and(|t| t.elapsed() < REFRESH) {
            return;
        }
        *last = Some(Instant::now());
        let due = -(STALL.as_nanos() as i64 / 100);
        let time = FILETIME {
            dwLowDateTime: due as u32,
            dwHighDateTime: (due >> 32) as u32,
        };
        unsafe {
            SetThreadpoolTimer(self.timer, Some(&time), 0, 0);
        }
    }
}

impl Drop for PauseWatch {
    fn drop(&mut self) {
        // DeleteFiber runs outside the loader lock, before ViceHook releases its reference.
        let timer = self.timer;
        if timer.0 != 0 {
            self.timer = PTP_TIMER::default();
            unsafe {
                SetThreadpoolTimer(timer, None, 0, 0);
                WaitForThreadpoolTimerCallbacks(timer, true);
                CloseThreadpoolTimer(timer);
            }
        }
        unsafe {
            let _ = FreeLibrary(self.module);
        }
    }
}
