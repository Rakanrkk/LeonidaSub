//! Extended ViceHook ABI fixture for scripts/test_vicehook_abi_matrix.py.
//! Supports three compile-time profiles:
//! - `--cfg profile_vise`: VISE 0.30-compat (pixel texture exports, no 0.21..0.33 input/pause exports)
//! - `--cfg profile_fds`: macOS FDS / Wine Auto->Vicehook (exports FdsGetModHostApi + pixel textures)
//! - `--cfg profile_full`: Full ViceHook 0.33.0 (pixel textures + pauseRow + inputOwner + holdGamePad + getPadState)
#![allow(non_snake_case, unused_imports, dead_code)]

use std::collections::HashMap;
use std::ffi::{c_char, c_int, c_void, CStr};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicUsize, Ordering};
use std::sync::Mutex;

type Script = extern "C" fn();
type Handler = extern "C" fn(u32, u16, u8, i32, i32, i32, i32);
type PauseRowFn = unsafe extern "C" fn(c_int, *mut c_void);

#[derive(Default)]
struct Plugin {
    module: usize,
    script: Option<Script>,
    handler: Option<Handler>,
    fiber: usize,
}

static PLUGINS: Mutex<Vec<Plugin>> = Mutex::new(Vec::new());
static PENDING_HANDLER: Mutex<Option<Handler>> = Mutex::new(None);
static mut BASE: usize = 0;
static mut HOST: usize = 0;

fn plugin<T>(module: usize, op: impl FnOnce(&mut Plugin) -> T) -> T {
    let mut plugins = PLUGINS.lock().unwrap();
    let p = plugins
        .iter_mut()
        .find(|p| p.module == module)
        .expect("missing plugin registration");
    op(p)
}

#[link(name = "kernel32")]
extern "system" {
    fn ConvertThreadToFiber(data: usize) -> usize;
    fn CreateFiber(stack: usize, start: unsafe extern "system" fn(usize), data: usize) -> usize;
    fn SwitchToFiber(fiber: usize);
    fn DeleteFiber(fiber: usize);
}

static mut WANTED: u64 = 2;
static mut IN_VEHICLE: bool = false;
static mut RES: [u64; 2] = [0, 0];
const PLAYER: u64 = 0x6471F11FF69D8A77;
const STARS: u64 = 0xF6740262543ACD06;
const IS_PED_IN_ANY_VEHICLE: u64 = 0xE2DA35F466854298;

unsafe extern "system" fn script_entry(module: usize) {
    let main = plugin(module, |p| p.script.unwrap());
    main();
    plugin(module, |p| p.script = None);
    loop {
        SwitchToFiber(HOST);
    }
}

#[no_mangle]
pub unsafe extern "C" fn start(base: usize, module: usize) -> bool {
    BASE = base;
    if HOST == 0 {
        HOST = ConvertThreadToFiber(0);
    }
    if HOST == 0 || !PLUGINS.lock().unwrap().iter().any(|p| p.module == module) {
        return false;
    }
    plugin(module, |p| {
        p.fiber = CreateFiber(1 << 20, script_entry, module);
        p.fiber != 0
    })
}

#[no_mangle]
pub unsafe extern "C" fn tick(module: usize) -> bool {
    let fiber = plugin(module, |p| p.fiber);
    SwitchToFiber(fiber);
    plugin(module, |p| p.script.is_some())
}

#[no_mangle]
pub unsafe extern "C" fn purge(module: usize) {
    let mut plugins = PLUGINS.lock().unwrap();
    let index = plugins.iter().position(|p| p.module == module).unwrap();
    let p = plugins.remove(index);
    DeleteFiber(p.fiber);
}

#[no_mangle]
pub unsafe extern "C" fn set_wanted(n: u64) {
    WANTED = n;
}

#[no_mangle]
pub unsafe extern "C" fn set_in_vehicle(inside: i32) {
    IN_VEHICLE = inside != 0;
}

#[no_mangle]
pub extern "C" fn hotkey(key: u32) {
    key_event(key, 0, 0);
    key_event(key, 1, 1);
}

#[no_mangle]
pub extern "C" fn key_event(key: u32, was_down: i32, is_up: i32) {
    let handlers: Vec<_> = PLUGINS
        .lock()
        .unwrap()
        .iter()
        .filter_map(|p| p.handler)
        .collect();
    for h in handlers {
        h(key, 1, 0, 0, i32::from(key == 9), was_down, is_up);
    }
}

// ---- Core 0.3.x exports ----
#[no_mangle]
pub extern "C" fn scriptRegister(module: usize, s: Script) {
    let handler = PENDING_HANDLER.lock().unwrap().take();
    PLUGINS.lock().unwrap().push(Plugin {
        module,
        script: Some(s),
        handler,
        ..Default::default()
    });
}
#[no_mangle]
pub extern "C" fn scriptUnregister(module: usize) {
    PLUGINS.lock().unwrap().retain(|p| p.module != module);
}
#[no_mangle]
pub unsafe extern "C" fn scriptWait(_: u32) {
    SwitchToFiber(HOST);
}
#[no_mangle]
pub unsafe extern "C" fn nativeInit(hash: u64) {
    RES = match hash {
        PLAYER => [1, 1],
        STARS => [WANTED, 0],
        IS_PED_IN_ANY_VEHICLE => [IN_VEHICLE as u64, 0],
        _ => [0, 0],
    };
}
#[no_mangle]
pub extern "C" fn nativePush64(_: u64) {}
#[no_mangle]
pub extern "C" fn nativeCall() -> *mut u64 {
    std::ptr::addr_of_mut!(RES).cast()
}
#[no_mangle]
pub extern "C" fn nativeExists(hash: u64) -> i32 {
    matches!(hash, PLAYER | STARS | IS_PED_IN_ANY_VEHICLE) as i32
}
#[no_mangle]
pub extern "C" fn keyboardHandlerRegister(h: Handler) {
    *PENDING_HANDLER.lock().unwrap() = Some(h);
}
#[no_mangle]
pub extern "C" fn keyboardHandlerUnregister(h: Handler) {
    for p in PLUGINS.lock().unwrap().iter_mut() {
        if p.handler.is_some_and(|v| std::ptr::fn_addr_eq(v, h)) {
            p.handler = None;
        }
    }
}
#[no_mangle]
pub extern "C" fn blockGameInput(_: u32) {}
#[no_mangle]
pub extern "C" fn drawRect(_: f32, _: f32, _: f32, _: f32, _: u32) {}
#[no_mangle]
pub extern "C" fn drawText(_: usize, _: f32, _: f32, _: f32, _: u32, _: i32) {}
#[no_mangle]
pub extern "C" fn createTexture(_: usize) -> i32 {
    0
}
#[no_mangle]
pub extern "C" fn showNotification(_: usize) {}
#[no_mangle]
pub extern "C" fn getGameVersion() -> u32 {
    1794606036
}
#[no_mangle]
pub extern "C" fn getHookVersion() -> u32 {
    #[cfg(profile_vise)]
    {
        0x001E0000 // VISE 0.30-compat
    }
    #[cfg(profile_fds)]
    {
        0x00200000 // FDS / Wine
    }
    #[cfg(not(any(profile_vise, profile_fds)))]
    {
        0x00210000 // ViceHook 0.33.0
    }
}
#[no_mangle]
pub extern "C" fn logLine(_: usize) {}
#[no_mangle]
pub unsafe extern "C" fn getGameBase() -> usize {
    BASE
}

// ---- Pixel texture tracking (0.15..0.20+, present in all 3 profiles) ----
#[derive(Default)]
struct TexStats {
    next_id: i32,
    live: HashMap<i32, (i32, i32, usize)>, // id -> (w, h, nonzero_pixels)
    create_calls: usize,
    set_calls: usize,
    release_calls: usize,
    draw_calls: usize,
    nonzero_creates: usize,
    nonzero_sets: usize,
}

static TEX_STATS: Mutex<Option<TexStats>> = Mutex::new(None);

fn with_tex<T>(f: impl FnOnce(&mut TexStats) -> T) -> T {
    let mut guard = TEX_STATS.lock().unwrap();
    let stats = guard.get_or_insert_with(TexStats::default);
    f(stats)
}

unsafe fn count_nonzero(bgra: *const u32, width: c_int, height: c_int) -> usize {
    if bgra.is_null() || width <= 0 || height <= 0 {
        return 0;
    }
    let len = (width as usize).saturating_mul(height as usize);
    let slice = std::slice::from_raw_parts(bgra, len);
    slice.iter().filter(|&&px| px != 0).count()
}

#[no_mangle]
pub unsafe extern "C" fn createTextureFromPixels(
    bgra: *const u32,
    width: c_int,
    height: c_int,
) -> c_int {
    let nz = count_nonzero(bgra, width, height);
    with_tex(|s| {
        s.create_calls += 1;
        if nz > 0 {
            s.nonzero_creates += 1;
        }
        s.next_id += 1;
        let id = s.next_id;
        s.live.insert(id, (width, height, nz));
        id
    })
}

#[no_mangle]
pub unsafe extern "C" fn setTexturePixels(
    texture: c_int,
    bgra: *const u32,
    width: c_int,
    height: c_int,
) -> c_int {
    let nz = count_nonzero(bgra, width, height);
    with_tex(|s| {
        s.set_calls += 1;
        if nz > 0 {
            s.nonzero_sets += 1;
        }
        if let Some(entry) = s.live.get_mut(&texture) {
            *entry = (width, height, nz);
            1
        } else {
            0
        }
    })
}

#[no_mangle]
pub extern "C" fn releaseTexture(texture: c_int) {
    with_tex(|s| {
        s.release_calls += 1;
        s.live.remove(&texture);
    });
}

#[no_mangle]
pub extern "C" fn drawImage(texture: c_int, _x: f32, _y: f32, _w: f32, _h: f32, _opacity: f32) {
    with_tex(|s| {
        if s.live.contains_key(&texture) {
            s.draw_calls += 1;
        }
    });
}

#[no_mangle]
pub extern "C" fn get_tex_stats(
    creates: *mut usize,
    sets: *mut usize,
    releases: *mut usize,
    draws: *mut usize,
    live: *mut usize,
    nonzero_creates: *mut usize,
    nonzero_sets: *mut usize,
) {
    with_tex(|s| unsafe {
        if !creates.is_null() {
            *creates = s.create_calls;
        }
        if !sets.is_null() {
            *sets = s.set_calls;
        }
        if !releases.is_null() {
            *releases = s.release_calls;
        }
        if !draws.is_null() {
            *draws = s.draw_calls;
        }
        if !live.is_null() {
            *live = s.live.len();
        }
        if !nonzero_creates.is_null() {
            *nonzero_creates = s.nonzero_creates;
        }
        if !nonzero_sets.is_null() {
            *nonzero_sets = s.nonzero_sets;
        }
    });
}

// ---- Profile B: FDS export ----
#[cfg(profile_fds)]
#[no_mangle]
pub extern "C" fn FdsGetModHostApi() -> *mut c_void {
    std::ptr::null_mut()
}

// ---- Profile C: Full ViceHook 0.33.0 exports ----
#[cfg(profile_full)]
#[repr(C)]
pub struct VhPad {
    pub buttons: u16,
    pub lt: u8,
    pub rt: u8,
    pub lx: i16,
    pub ly: i16,
    pub rx: i16,
    pub ry: i16,
}

#[cfg(profile_full)]
static PAD_BUTTONS: AtomicU32 = AtomicU32::new(0);
#[cfg(profile_full)]
static VISIBLE: AtomicBool = AtomicBool::new(true);

#[cfg(profile_full)]
#[derive(Default)]
struct Full033State {
    mouse: VhMouse,
    next_owner_id: i32,
    live_owners: HashMap<i32, (usize, String, u32)>,
    owner_push_calls: usize,
    owner_pop_calls: usize,
    hold_pad_calls: usize,
    last_hold_mask: u32,
    next_pause_id: i32,
    live_pause_rows: HashMap<i32, (String, String, PauseRowFn, usize)>,
    pause_add_calls: usize,
    pause_remove_calls: usize,
}

#[cfg(profile_full)]
#[repr(C)]
#[derive(Default, Clone, Copy)]
pub struct VhMouse {
    size: u32,
    x: f32,
    y: f32,
    inside: i32,
    buttons: u32,
    wheel: i32,
}

#[cfg(profile_full)]
#[no_mangle]
pub extern "C" fn set_mouse(x: f32, y: f32, buttons: u32) {
    with_full(|s| {
        s.mouse = VhMouse {
            size: 24,
            x,
            y,
            inside: i32::from((0.0..=1.0).contains(&x) && (0.0..=1.0).contains(&y)),
            buttons,
            wheel: 0,
        };
    })
}

#[cfg(profile_full)]
#[no_mangle]
pub unsafe extern "C" fn getMouseState(out: *mut VhMouse) -> i32 {
    if out.is_null() || (*out).size != 24 || gameInView() == 0 {
        return 0;
    }
    with_full(|s| {
        *out = s.mouse;
        i32::from(s.live_owners.values().any(|(_, _, mask)| mask & 8 != 0))
    })
}

#[cfg(profile_full)]
static FULL_STATE: Mutex<Option<Full033State>> = Mutex::new(None);

#[cfg(profile_full)]
fn with_full<T>(f: impl FnOnce(&mut Full033State) -> T) -> T {
    let mut guard = FULL_STATE.lock().unwrap();
    let st = guard.get_or_insert_with(Full033State::default);
    f(st)
}

#[cfg(profile_full)]
#[no_mangle]
pub extern "C" fn set_in_view(visible: i32) {
    VISIBLE.store(visible != 0, Ordering::Relaxed);
}

#[cfg(profile_full)]
#[no_mangle]
pub extern "C" fn gameInView() -> i32 {
    i32::from(VISIBLE.load(Ordering::Relaxed))
}

#[cfg(profile_full)]
#[no_mangle]
pub unsafe extern "C" fn getPadState(out: *mut VhPad) -> i32 {
    if out.is_null() {
        return 0;
    }
    (*out) = VhPad {
        buttons: PAD_BUTTONS.load(Ordering::Relaxed) as u16,
        lt: 0,
        rt: 0,
        lx: 0,
        ly: 0,
        rx: 0,
        ry: 0,
    };
    1
}

#[cfg(profile_full)]
#[no_mangle]
pub extern "C" fn set_pad_buttons(buttons: u16) {
    PAD_BUTTONS.store(buttons as u32, Ordering::Relaxed);
}

#[cfg(profile_full)]
#[no_mangle]
pub unsafe extern "C" fn inputOwnerPush(module: usize, name: *const c_char, block: u32) -> c_int {
    let name_str = if name.is_null() {
        String::new()
    } else {
        CStr::from_ptr(name).to_string_lossy().into_owned()
    };
    with_full(|s| {
        s.owner_push_calls += 1;
        s.next_owner_id += 1;
        let id = s.next_owner_id;
        s.live_owners.insert(id, (module, name_str, block));
        id
    })
}

#[cfg(profile_full)]
#[no_mangle]
pub extern "C" fn inputOwnerIsTop(id: c_int) -> c_int {
    with_full(|s| i32::from(s.live_owners.keys().max() == Some(&id)))
}

#[cfg(profile_full)]
#[no_mangle]
pub extern "C" fn inputOwnerPop(id: c_int) -> c_int {
    with_full(|s| {
        s.owner_pop_calls += 1;
        i32::from(s.live_owners.remove(&id).is_some())
    })
}

#[cfg(profile_full)]
#[no_mangle]
pub unsafe extern "C" fn holdGamePad(_module: usize, _owner: *const c_char, mask: u32) -> c_int {
    with_full(|s| {
        s.hold_pad_calls += 1;
        s.last_hold_mask = mask;
        1
    })
}

#[cfg(profile_full)]
#[no_mangle]
pub unsafe extern "C" fn pauseRowAdd(
    label: *const c_char,
    text: *const c_char,
    cb: PauseRowFn,
    ctx: *mut c_void,
) -> c_int {
    let l = if label.is_null() {
        String::new()
    } else {
        CStr::from_ptr(label).to_string_lossy().into_owned()
    };
    let t = if text.is_null() {
        String::new()
    } else {
        CStr::from_ptr(text).to_string_lossy().into_owned()
    };
    with_full(|s| {
        s.pause_add_calls += 1;
        s.next_pause_id += 1;
        let id = s.next_pause_id;
        s.live_pause_rows.insert(id, (l, t, cb, ctx as usize));
        id
    })
}

#[cfg(profile_full)]
#[no_mangle]
pub extern "C" fn pauseRowRemove(id: c_int) -> c_int {
    with_full(|s| {
        s.pause_remove_calls += 1;
        i32::from(s.live_pause_rows.remove(&id).is_some())
    })
}

#[cfg(profile_full)]
#[no_mangle]
pub unsafe extern "C" fn trigger_pause_row() -> i32 {
    let entry = with_full(|s| {
        s.live_pause_rows
            .iter()
            .next()
            .map(|(&id, (_, _, cb, ctx))| (id, *cb, *ctx))
    });
    if let Some((id, cb, ctx)) = entry {
        cb(id, ctx as *mut c_void);
        1
    } else {
        0
    }
}

#[cfg(profile_full)]
#[no_mangle]
pub extern "C" fn get_full_stats(
    owner_push: *mut usize,
    owner_pop: *mut usize,
    live_owners: *mut usize,
    hold_pad: *mut usize,
    last_hold_mask: *mut u32,
    pause_add: *mut usize,
    pause_remove: *mut usize,
    live_pause: *mut usize,
) {
    with_full(|s| unsafe {
        if !owner_push.is_null() {
            *owner_push = s.owner_push_calls;
        }
        if !owner_pop.is_null() {
            *owner_pop = s.owner_pop_calls;
        }
        if !live_owners.is_null() {
            *live_owners = s.live_owners.len();
        }
        if !hold_pad.is_null() {
            *hold_pad = s.hold_pad_calls;
        }
        if !last_hold_mask.is_null() {
            *last_hold_mask = s.last_hold_mask;
        }
        if !pause_add.is_null() {
            *pause_add = s.pause_add_calls;
        }
        if !pause_remove.is_null() {
            *pause_remove = s.pause_remove_calls;
        }
        if !live_pause.is_null() {
            *live_pause = s.live_pause_rows.len();
        }
    });
}

#[cfg(profile_full)]
#[no_mangle]
pub unsafe extern "C" fn getLayerName(out: *mut c_char, cap: c_int) -> c_int {
    let s = b"ViceHook-0.33-fixture\0";
    if out.is_null() || cap <= 0 {
        return 0;
    }
    let n = (s.len() - 1).min((cap - 1) as usize);
    std::ptr::copy_nonoverlapping(s.as_ptr(), out.cast(), n);
    *out.add(n) = 0;
    n as c_int
}

#[cfg(profile_full)]
#[no_mangle]
pub unsafe extern "C" fn getHookBuild(out: *mut c_char, cap: c_int) -> c_int {
    let s = b"0.33.0-qa\0";
    if out.is_null() || cap <= 0 {
        return 0;
    }
    let n = (s.len() - 1).min((cap - 1) as usize);
    std::ptr::copy_nonoverlapping(s.as_ptr(), out.cast(), n);
    *out.add(n) = 0;
    n as c_int
}

// Keep unused imports quiet in non-full profiles
#[allow(dead_code)]
fn _keep_atomics() {
    let _ = (AtomicI32::new(0), AtomicUsize::new(0), AtomicBool::new(false), AtomicU32::new(0));
}
