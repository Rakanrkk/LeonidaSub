use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;
use windows::Win32::Foundation::{BOOL, HMODULE, HWND, LPARAM, RECT};
use windows::Win32::System::LibraryLoader::GetModuleFileNameW;
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetClientRect, GetWindow, GetWindowThreadProcessId, IsIconic,
    IsWindowVisible, GW_OWNER,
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
    best_priority: u8,
}

unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let state = &mut *(lparam.0 as *mut EnumState);
    if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
        return BOOL(1);
    }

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
    if win_pid != state.pid {
        return BOOL(1);
    }

    let unowned = GetWindow(hwnd, GW_OWNER).map_or(true, |owner| owner.0.is_null());
    let priority = match (is_sga, unowned) {
        (true, true) => 3,
        (true, false) => 2,
        (false, true) => 1,
        (false, false) => 0,
    };

    let mut rect = RECT::default();
    if GetClientRect(hwnd, &mut rect).is_ok() {
        let w = (rect.right - rect.left) as i64;
        let h = (rect.bottom - rect.top) as i64;
        let area = w.saturating_mul(h);
        if w >= 320 && h >= 200 {
            let better = priority > state.best_priority
                || (priority == state.best_priority && area > state.best_area);
            if better {
                state.best_area = area;
                state.best_hwnd = hwnd.0 as usize;
                state.best_priority = priority;
            }
        }
    }
    BOOL(1)
}

pub fn find_game_window() -> Option<usize> {
    let pid = unsafe { GetCurrentProcessId() };
    let mut state = EnumState {
        pid,
        best_hwnd: 0,
        best_area: 0,
        best_priority: 0,
    };
    unsafe {
        let _ = EnumWindows(
            Some(enum_proc),
            LPARAM((&mut state as *mut EnumState) as isize),
        );
    }
    let hwnd = state.best_hwnd;
    (hwnd != 0 && !unsafe { IsIconic(HWND(hwnd as *mut _)).as_bool() }).then_some(hwnd)
}

pub fn window_client_size(hwnd: usize) -> Option<(u32, u32)> {
    if hwnd == 0 {
        return None;
    }
    let mut rect = RECT::default();
    unsafe { GetClientRect(HWND(hwnd as *mut _), &mut rect) }.ok()?;
    let w = rect.right - rect.left;
    let h = rect.bottom - rect.top;
    (w >= 16 && h >= 16).then_some((w as u32, h as u32))
}
