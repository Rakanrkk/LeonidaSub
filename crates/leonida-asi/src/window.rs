use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{BOOL, HMODULE, HWND, LPARAM, RECT};
use windows::Win32::System::LibraryLoader::GetModuleFileNameW;
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FindWindowW, GetClassNameW, GetClientRect, GetWindowThreadProcessId, IsIconic,
    IsWindowVisible,
};

/// Resolve the directory containing this `.asi` module (fallback: current exe dir).
pub fn resolve_module_dir(module: HMODULE) -> PathBuf {
    let mut buf = [0u16; 1024];
    let len = unsafe { GetModuleFileNameW(module, &mut buf) } as usize;
    if len > 0 && len < buf.len() {
        let path = PathBuf::from(OsString::from_wide(&buf[..len]));
        if let Some(dir) = path.parent() {
            return dir.to_path_buf();
        }
    }
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}

struct EnumState {
    pid: u32,
    best_hwnd: usize,
    best_area: i64,
    best_is_sga: bool,
    fallback_sga_hwnd: usize,
    fallback_sga_area: i64,
}

unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let state = &mut *(lparam.0 as *mut EnumState);
    if !IsWindowVisible(hwnd).as_bool() {
        return BOOL(1);
    }

    // Skip our own overlay window classes and console windows
    let mut is_sga = false;
    let mut cls = [0u16; 128];
    let cls_len = GetClassNameW(hwnd, &mut cls) as usize;
    if cls_len > 0 {
        let cls_name = String::from_utf16_lossy(&cls[..cls_len]);
        if cls_name == "LeonidaSubDCompOverlay"
            || cls_name.starts_with("LeonidaSubInlineOverlay")
            || cls_name == "ConsoleWindowClass"
            || cls_name.contains("ViceHook")
        {
            return BOOL(1);
        }
        is_sga = cls_name == "sgaWindowClass";
    }

    let mut win_pid: u32 = 0;
    GetWindowThreadProcessId(hwnd, Some(&mut win_pid));
    // VODKA can run the script callback from a helper thread while the game window
    // is owned by the title process.  Keep the strict PID match first, but retain
    // the uniquely named sgaWindowClass as a safe fallback so the overlay can still
    // be parented to the real game window.
    if win_pid != state.pid && !is_sga {
        return BOOL(1);
    }

    let mut rect = RECT::default();
    if GetClientRect(hwnd, &mut rect).is_ok() {
        let w = (rect.right - rect.left) as i64;
        let h = (rect.bottom - rect.top) as i64;
        let area = w.saturating_mul(h);
        if w >= 320 && h >= 200 {
            if is_sga && win_pid != state.pid && area > state.fallback_sga_area {
                state.fallback_sga_area = area;
                state.fallback_sga_hwnd = hwnd.0 as usize;
            }
            if win_pid != state.pid {
                return BOOL(1);
            }
            let better = if is_sga && !state.best_is_sga {
                true
            } else if is_sga == state.best_is_sga {
                area > state.best_area
            } else {
                false
            };
            if better {
                state.best_area = area;
                state.best_hwnd = hwnd.0 as usize;
                state.best_is_sga = is_sga;
            }
        }
    }
    BOOL(1)
}

/// Find the largest visible top-level window belonging to the current game process.
pub fn find_game_window() -> Option<usize> {
    let pid = unsafe { GetCurrentProcessId() };
    if let Ok(hwnd) = unsafe { FindWindowW(windows::core::w!("sgaWindowClass"), PCWSTR::null()) } {
        let mut window_pid = 0;
        let same_process = unsafe {
            GetWindowThreadProcessId(hwnd, Some(&mut window_pid)) != 0 && window_pid == pid
        };
        if same_process
            && unsafe { IsWindowVisible(hwnd).as_bool() }
            && !unsafe { IsIconic(hwnd).as_bool() }
            && drawable(hwnd)
        {
            return Some(hwnd.0 as usize);
        }
    }
    let mut state = EnumState {
        pid,
        best_hwnd: 0,
        best_area: 0,
        best_is_sga: false,
        fallback_sga_hwnd: 0,
        fallback_sga_area: 0,
    };
    unsafe {
        let _ = EnumWindows(
            Some(enum_proc),
            LPARAM((&mut state as *mut EnumState) as isize),
        );
    }
    let hwnd = if state.best_hwnd != 0 {
        state.best_hwnd
    } else {
        state.fallback_sga_hwnd
    };
    (hwnd != 0 && !unsafe { IsIconic(HWND(hwnd as *mut _)).as_bool() }).then_some(hwnd)
}

fn drawable(hwnd: HWND) -> bool {
    let mut rect = RECT::default();
    if unsafe { GetClientRect(hwnd, &mut rect) }.is_err() {
        return false;
    }
    rect.right - rect.left >= 320 && rect.bottom - rect.top >= 200
}
