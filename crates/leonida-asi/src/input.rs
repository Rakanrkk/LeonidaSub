use crate::{
    emergency_hide_overlay_hwnd, HIDE_ON_INTERRUPT, IS_PRIMARY_INSTANCE, OVERLAY_HWND_RAW,
};
use leonida_core::config::HotkeysConfig;
use leonida_core::controls::{Chord, ALT, CTRL, SHIFT};
use leonida_vicehook::types::Bool;
use parking_lot::Mutex;
use std::sync::atomic::Ordering;
use windows::Win32::Foundation::HWND;
use windows::Win32::Globalization::GetUserDefaultUILanguage;
use windows::Win32::UI::Input::Ime::{
    ImmGetCompositionStringW, ImmGetContext, ImmReleaseContext, GCS_COMPSTR,
};
use windows::Win32::UI::Input::KeyboardAndMouse::GetKeyState;
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetGUIThreadInfo, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
    GUITHREADINFO,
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

fn accepts_input(target: usize) -> bool {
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
    if matches!(vk, 0x1B | 0xCF | 0x5B | 0x5C) || (vk == 0x09 && with_alt != 0) {
        HIDE_ON_INTERRUPT.store(true, Ordering::Release);
        emergency_hide_overlay_hwnd(OVERLAY_HWND_RAW.load(Ordering::Acquire));
        return;
    }
    if matches!(vk, 0..=6 | 0x10..=0x12 | 0xa0..=0xa5 | 0xe5 | 0xe7 | 0x100..) {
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
