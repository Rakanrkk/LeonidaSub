//! ViceHook ABI fixture for scripts/smoke_asi.py, loaded only by its child process.
#![allow(non_snake_case)]
type Script = extern "C" fn();
type Handler = extern "C" fn(u32, u16, u8, i32, i32, i32, i32);
use std::sync::Mutex;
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
pub extern "C" fn drawImage(_: i32, _: f32, _: f32, _: f32, _: f32, _: f32) {}
#[no_mangle]
pub extern "C" fn showNotification(_: usize) {}
#[cfg(game_in_view)]
static VISIBLE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
#[cfg(game_in_view)]
#[no_mangle]
pub extern "C" fn set_in_view(visible: i32) {
    VISIBLE.store(visible != 0, std::sync::atomic::Ordering::Relaxed);
}
#[cfg(game_in_view)]
#[no_mangle]
pub extern "C" fn gameInView() -> i32 {
    i32::from(VISIBLE.load(std::sync::atomic::Ordering::Relaxed))
}
#[no_mangle]
pub extern "C" fn getGameVersion() -> u32 {
    1794606036
}
#[no_mangle]
pub extern "C" fn getHookVersion() -> u32 {
    0x304
}
#[no_mangle]
pub extern "C" fn logLine(_: usize) {}
#[no_mangle]
pub unsafe extern "C" fn getGameBase() -> usize {
    BASE
}
