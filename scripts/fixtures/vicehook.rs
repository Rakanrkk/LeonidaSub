//! ViceHook ABI fixture for scripts/smoke_asi.py, loaded only by its child process.
#![allow(non_snake_case)]
type Script = extern "C" fn();
type Handler = extern "C" fn(u32, u16, u8, i32, i32, i32, i32);
static mut SCRIPT: Option<Script> = None;
static mut HANDLER: Option<Handler> = None;
static mut BASE: usize = 0;
static mut TICK: Option<Script> = None;
static mut WANTED: u64 = 2;
static mut RES: [u64; 2] = [0, 0];
const PLAYER: u64 = 0x6471F11FF69D8A77;
const STARS: u64 = 0xF6740262543ACD06;
#[no_mangle]
pub unsafe extern "C" fn run(base: usize, tick: Script) {
    BASE = base;
    TICK = Some(tick);
    SCRIPT.unwrap()();
}
#[no_mangle]
pub unsafe extern "C" fn set_wanted(n: u64) {
    WANTED = n;
}
#[no_mangle]
pub unsafe extern "C" fn hotkey(key: u32) {
    HANDLER.unwrap()(key, 1, 0, 0, 0, 0, 0);
}
#[no_mangle]
pub unsafe extern "C" fn scriptRegister(_: usize, s: Script) {
    SCRIPT = Some(s);
}
#[no_mangle]
pub unsafe extern "C" fn scriptUnregister(_: usize) {
    SCRIPT = None;
}
#[no_mangle]
pub unsafe extern "C" fn scriptWait(_: u32) {
    TICK.unwrap()();
}
#[no_mangle]
pub unsafe extern "C" fn nativeInit(hash: u64) {
    RES = match hash {
        PLAYER => [1, 1],
        STARS => [WANTED, 0],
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
    matches!(hash, PLAYER | STARS) as i32
}
#[no_mangle]
pub unsafe extern "C" fn keyboardHandlerRegister(h: Handler) {
    HANDLER = Some(h);
}
#[no_mangle]
pub unsafe extern "C" fn keyboardHandlerUnregister(_: Handler) {
    HANDLER = None;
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
#[no_mangle]
pub extern "C" fn gameInView() -> i32 {
    1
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
