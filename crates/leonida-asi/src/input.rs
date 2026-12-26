use crate::{
    emergency_hide_overlay_hwnd, HIDE_ON_INTERRUPT, IS_PRIMARY_INSTANCE, OVERLAY_HWND_RAW,
};
use leonida_core::config::HotkeysConfig;
use leonida_core::controls::{Chord, ALT, CTRL, SHIFT};
use leonida_core::placement::Pointer;
use leonida_probe::types::Bool;
use leonida_vicehook::ViceHook;
use parking_lot::Mutex;
use std::sync::atomic::Ordering;
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::Globalization::GetUserDefaultUILanguage;
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::UI::Input::Ime::{
    ImmGetCompositionStringW, ImmGetContext, ImmReleaseContext, GCS_COMPSTR,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetKeyState, VK_LBUTTON, VK_RBUTTON,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, GetForegroundWindow, GetGUIThreadInfo, GetWindowThreadProcessId, IsIconic,
    IsWindowVisible, GUITHREADINFO,
};

struct Keyboard {
    target: usize,
    hotkeys: HotkeysConfig,
    panel_open: bool,
    pending: Vec<Chord>,
}

static KEYBOARD: Mutex<Option<Keyboard>> = Mutex::new(None);

pub fn detach() {
    *KEYBOARD.lock() = None;
}

pub fn attach(target: usize, hotkeys: &HotkeysConfig) {
    *KEYBOARD.lock() = Some(Keyboard {
        target,
        hotkeys: hotkeys.clone(),
        panel_open: false,
        pending: Vec::new(),
    });
}

pub fn update(hotkeys: &HotkeysConfig, panel_open: bool) {
    if let Some(state) = KEYBOARD.lock().as_mut() {
        state.hotkeys = hotkeys.clone();
        state.panel_open = panel_open;
    }
}

pub fn system_locale() -> &'static str {
    if unsafe { GetUserDefaultUILanguage() } & 0x03ff == 4 {
        "zh"
    } else {
        "en"
    }
}

pub fn poll_xinput_buttons() -> Option<u16> {
    use std::sync::OnceLock;
    use windows::core::{s, w};
    use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW};

    #[repr(C)]
    #[derive(Default)]
    struct XInputGamepad {
        buttons: u16,
        left_trigger: u8,
        right_trigger: u8,
        thumb_lx: i16,
        thumb_ly: i16,
        thumb_rx: i16,
        thumb_ry: i16,
    }

    #[repr(C)]
    #[derive(Default)]
    struct XInputState {
        packet_number: u32,
        gamepad: XInputGamepad,
    }

    type XInputGetStateFn = unsafe extern "system" fn(u32, *mut XInputState) -> u32;
    static FN: OnceLock<Option<XInputGetStateFn>> = OnceLock::new();
    let get_state = (*FN.get_or_init(|| unsafe {
        for dll in [
            w!("xinput1_4.dll"),
            w!("xinput1_3.dll"),
            w!("xinput9_1_0.dll"),
        ] {
            let hmod = GetModuleHandleW(dll).or_else(|_| LoadLibraryW(dll));
            if let Ok(m) = hmod {
                if !m.is_invalid() {
                    if let Some(proc) = GetProcAddress(m, s!("XInputGetState")) {
                        return Some(core::mem::transmute_copy(&proc));
                    }
                }
            }
        }
        None
    }))?;

    let mut merged = 0u16;
    let mut any_connected = false;
    for user in 0..4u32 {
        let mut state = XInputState::default();
        if unsafe { get_state(user, &mut state) } == 0 {
            any_connected = true;
            merged |= state.gamepad.buttons;
        }
    }
    any_connected.then_some(merged)
}

pub fn accepts_input(target: usize) -> bool {
    let owner = HWND(target as *mut _);
    unsafe {
        let foreground = GetForegroundWindow();
        if (!foreground.0.is_null() && foreground != owner)
            || !IsWindowVisible(owner).as_bool()
            || IsIconic(owner).as_bool()
        {
            return false;
        }
        let mut info = GUITHREADINFO {
            cbSize: size_of::<GUITHREADINFO>() as u32,
            ..Default::default()
        };
        let thread = GetWindowThreadProcessId(owner, None);
        if thread == 0
            || GetGUIThreadInfo(thread, &mut info).is_err()
            || info.hwndActive != owner
            || info.hwndFocus != owner
            || !info.hwndCaret.0.is_null()
            || !info.hwndMenuOwner.0.is_null()
        {
            return false;
        }
        let ime = ImmGetContext(owner);
        if ime.0.is_null() {
            return true;
        }
        let composing = ImmGetCompositionStringW(ime, GCS_COMPSTR, None, 0) > 0;
        let _ = ImmReleaseContext(owner, ime);
        !composing
    }
}

pub fn pointer(vh: &ViceHook, target: usize, size: (f32, f32)) -> Option<Pointer> {
    if vh.api().get_mouse_state.is_some() {
        let mouse = vh.get_mouse_state()?;
        return Some(Pointer {
            x: mouse.x,
            y: mouse.y,
            left: mouse.buttons & 1 != 0,
            right: mouse.buttons & 2 != 0,
        });
    }
    let mut point = POINT::default();
    unsafe {
        GetCursorPos(&mut point).ok()?;
        ScreenToClient(HWND(target as *mut _), &mut point)
            .ok()
            .ok()?;
        Some(Pointer {
            x: point.x as f32 / size.0,
            y: point.y as f32 / size.1,
            left: GetAsyncKeyState(VK_LBUTTON.0.into()) < 0,
            right: GetAsyncKeyState(VK_RBUTTON.0.into()) < 0,
        })
    }
}

pub fn take(in_view: bool) -> Option<Vec<Chord>> {
    let (target, open, pending) = {
        let mut queue = KEYBOARD.lock();
        let state = queue.as_mut()?;
        (
            state.target,
            state.panel_open,
            std::mem::take(&mut state.pending),
        )
    };
    if !in_view || ((open || !pending.is_empty()) && !accepts_input(target)) {
        return None;
    }
    Some(pending)
}

pub unsafe extern "C" fn on_keyboard(
    vk: u32,
    _repeats: u16,
    _scan_code: u8,
    _is_extended: Bool,
    with_alt: Bool,
    was_down: Bool,
    is_up: Bool,
) {
    if !IS_PRIMARY_INSTANCE.load(Ordering::Relaxed) || is_up != 0 || was_down != 0 {
        return;
    }
    if Chord::interrupts(vk, with_alt != 0) {
        if vk == 0x1b {
            crate::EXIT_PREVIEW.store(true, Ordering::Release);
        }
        HIDE_ON_INTERRUPT.store(true, Ordering::Release);
        emergency_hide_overlay_hwnd(OVERLAY_HWND_RAW.load(Ordering::Acquire));
        return;
    }
    if !Chord::accepts_key(vk) {
        return;
    }
    let down = |key| GetKeyState(key) < 0;
    if down(0x5b) || down(0x5c) {
        return;
    }
    let key = Chord {
        vk,
        mods: (u8::from(down(0x11)) * CTRL)
            | (u8::from(down(0x10)) * SHIFT)
            | (u8::from(with_alt != 0 || down(0x12)) * ALT),
    };
    let Some(target) = KEYBOARD.lock().as_ref().and_then(|state| {
        (state.panel_open || !state.pending.is_empty() || state.hotkeys.action(key).is_some())
            .then_some(state.target)
    }) else {
        return;
    };
    if accepts_input(target) {
        if let Some(state) = KEYBOARD.lock().as_mut().filter(|s| s.target == target) {
            state.pending.push(key);
        }
    }
}
