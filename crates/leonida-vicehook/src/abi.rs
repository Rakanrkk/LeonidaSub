//! Dynamic runtime bindings to `ViceHook.dll` (zero `.lib` static link dependency).
//!
//! Resolves 0.3.x core exports via `GetModuleHandleW("ViceHook.dll")` + `GetProcAddress`,
//! with optional bindings for newer releases and compatibility-layer extensions.

use core::ffi::{c_char, c_int, c_void};
use std::ffi::CString;

use once_cell::sync::OnceCell;
use thiserror::Error;
use windows::core::{w, PCSTR};
use windows::Win32::Foundation::HMODULE;
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};

use crate::types::{Bool, Ped, ScrVector3, Vector3, Vehicle, VhPad};

/// Keyboard/pad transition callback signature matching Script Hook V & ViceHook.
pub type KeyboardHandler = unsafe extern "C" fn(
    key: u32,
    repeats: u16,
    scan_code: u8,
    is_extended: Bool,
    is_with_alt: Bool,
    was_down_before: Bool,
    is_up_now: Bool,
);

pub type ScriptMain = unsafe extern "C" fn();

pub type VhPauseRowFn = unsafe extern "C" fn(id: c_int, ctx: *mut c_void);

pub const VH_BLOCK_KEYBOARD: u32 = 1;
pub const VH_BLOCK_PAD_NAV: u32 = 2;
pub const VH_BLOCK_MOUSE: u32 = 4;
pub const VH_BLOCK_MOUSE_POINTER: u32 = 8;

#[repr(C)]
#[derive(Default)]
pub struct VhMouse {
    pub size: u32,
    pub x: f32,
    pub y: f32,
    pub inside: Bool,
    pub buttons: u32,
    pub wheel: i32,
}

const _: () = assert!(size_of::<VhMouse>() == 24);

#[derive(Debug, Error)]
pub enum ViceHookError {
    #[error("ViceHook.dll is not loaded in the current process")]
    NotLoaded,
    #[error("required ViceHook export `{0}` not found")]
    MissingExport(&'static str),
}

/// Raw function pointers resolved from `ViceHook.dll`.
#[derive(Clone, Copy)]
pub struct ViceHookApi {
    // ---- Core 0.3.x exports ----
    pub script_register: unsafe extern "C" fn(module: HMODULE, main: ScriptMain),
    pub script_unregister: unsafe extern "C" fn(module: HMODULE),
    pub script_wait: unsafe extern "C" fn(ms: u32),
    pub native_init: unsafe extern "C" fn(id: u64),
    pub native_push64: unsafe extern "C" fn(cell: u64),
    pub native_call: unsafe extern "C" fn() -> *mut u64,
    pub native_exists: unsafe extern "C" fn(id: u64) -> Bool,
    pub keyboard_handler_register: unsafe extern "C" fn(handler: KeyboardHandler),
    pub keyboard_handler_unregister: unsafe extern "C" fn(handler: KeyboardHandler),
    pub block_game_input: unsafe extern "C" fn(what: u32),
    pub draw_rect: unsafe extern "C" fn(x: f32, y: f32, w: f32, h: f32, rgba: u32),
    pub draw_text: unsafe extern "C" fn(
        utf8: *const c_char,
        x: f32,
        y: f32,
        size: f32,
        rgba: u32,
        align: c_int,
    ),
    pub create_texture: unsafe extern "C" fn(utf8_path: *const c_char) -> c_int,
    pub draw_image:
        unsafe extern "C" fn(texture: c_int, x: f32, y: f32, w: f32, h: f32, opacity: f32),
    pub show_notification: unsafe extern "C" fn(utf8: *const c_char),
    pub get_game_version: unsafe extern "C" fn() -> u32,
    pub get_hook_version: unsafe extern "C" fn() -> u32,
    pub log_line: unsafe extern "C" fn(utf8: *const c_char),
    pub get_game_base: unsafe extern "C" fn() -> *mut c_void,

    // Optional exports
    pub game_in_view: Option<unsafe extern "C" fn() -> Bool>,
    pub get_pad_state: Option<unsafe extern "C" fn(out: *mut VhPad) -> Bool>,
    pub get_mouse_state: Option<unsafe extern "C" fn(out: *mut VhMouse) -> Bool>,
    pub block_game_key: Option<unsafe extern "C" fn(vk: c_int)>,
    pub get_native_count: Option<unsafe extern "C" fn() -> c_int>,
    pub get_layer_name: Option<unsafe extern "C" fn(out: *mut c_char, cap: c_int) -> c_int>,
    pub get_log_path: Option<unsafe extern "C" fn(out: *mut c_char, cap: c_int) -> c_int>,
    pub get_patterns: Option<unsafe extern "C" fn(out: *mut c_char, cap: c_int) -> c_int>,
    pub plugins_reload: Option<unsafe extern "C" fn()>,
    pub get_plugin_count: Option<unsafe extern "C" fn() -> c_int>,
    pub get_plugin_info: Option<
        unsafe extern "C" fn(index: c_int, name: *mut c_char, cap: c_int, error: *mut u32) -> c_int,
    >,
    pub spawn_vehicle: Option<
        unsafe extern "C" fn(model_key: u64, pos: Vector3, heading: f32, out: *mut Vehicle) -> Bool,
    >,
    pub spawn_ped: Option<
        unsafe extern "C" fn(model_key: u64, pos: Vector3, heading: f32, out: *mut Ped) -> Bool,
    >,
    pub give_weapon: Option<unsafe extern "C" fn(ped: Ped, weapon_key: u32) -> Bool>,
    pub create_texture_from_pixels:
        Option<unsafe extern "C" fn(bgra: *const u32, width: c_int, height: c_int) -> c_int>,
    pub set_texture_pixels: Option<
        unsafe extern "C" fn(texture: c_int, bgra: *const u32, width: c_int, height: c_int) -> Bool,
    >,
    pub release_texture: Option<unsafe extern "C" fn(texture: c_int)>,
    pub draw_image_part: Option<
        unsafe extern "C" fn(
            texture: c_int,
            sx: f32,
            sy: f32,
            sw: f32,
            sh: f32,
            x: f32,
            y: f32,
            w: f32,
            h: f32,
            opacity: f32,
        ),
    >,
    pub get_hook_build: Option<unsafe extern "C" fn(out: *mut c_char, cap: c_int) -> c_int>,
    pub get_game_build_name: Option<unsafe extern "C" fn(out: *mut c_char, cap: c_int) -> c_int>,
    pub input_owner_push:
        Option<unsafe extern "C" fn(module: HMODULE, name: *const c_char, block: u32) -> c_int>,
    pub input_owner_pop: Option<unsafe extern "C" fn(id: c_int) -> Bool>,
    pub input_owner_is_top: Option<unsafe extern "C" fn(id: c_int) -> Bool>,
    pub hold_game_pad:
        Option<unsafe extern "C" fn(module: HMODULE, owner: *const c_char, mask: u32) -> Bool>,
    pub pause_row_add: Option<
        unsafe extern "C" fn(
            label: *const c_char,
            text: *const c_char,
            f: VhPauseRowFn,
            ctx: *mut c_void,
        ) -> c_int,
    >,
    pub pause_row_remove: Option<unsafe extern "C" fn(id: c_int) -> Bool>,
}

static INSTANCE: OnceCell<ViceHook> = OnceCell::new();

/// Safe wrapper around `ViceHookApi`.
pub struct ViceHook {
    module: HMODULE,
    api: ViceHookApi,
}

unsafe impl Send for ViceHook {}
unsafe impl Sync for ViceHook {}

unsafe fn resolve_opt<T>(module: HMODULE, name: &'static [u8]) -> Option<T> {
    let proc = GetProcAddress(module, PCSTR(name.as_ptr()))?;
    Some(core::mem::transmute_copy(&proc))
}

unsafe fn resolve_req<T>(
    module: HMODULE,
    name: &'static [u8],
    label: &'static str,
) -> Result<T, ViceHookError> {
    resolve_opt(module, name).ok_or(ViceHookError::MissingExport(label))
}

impl ViceHook {
    /// Resolve `ViceHook.dll` from the current process and initialize the global singleton.
    pub fn init() -> Result<&'static Self, ViceHookError> {
        INSTANCE.get_or_try_init(Self::load_from_process)
    }

    /// Get the initialized global singleton, if `init()` has succeeded.
    #[inline]
    pub fn get() -> Option<&'static Self> {
        INSTANCE.get()
    }

    fn load_from_process() -> Result<Self, ViceHookError> {
        unsafe {
            let module =
                GetModuleHandleW(w!("ViceHook.dll")).map_err(|_| ViceHookError::NotLoaded)?;
            if module.is_invalid() {
                return Err(ViceHookError::NotLoaded);
            }

            let api = ViceHookApi {
                script_register: resolve_req(module, b"scriptRegister\0", "scriptRegister")?,
                script_unregister: resolve_req(module, b"scriptUnregister\0", "scriptUnregister")?,
                script_wait: resolve_req(module, b"scriptWait\0", "scriptWait")?,
                native_init: resolve_req(module, b"nativeInit\0", "nativeInit")?,
                native_push64: resolve_req(module, b"nativePush64\0", "nativePush64")?,
                native_call: resolve_req(module, b"nativeCall\0", "nativeCall")?,
                native_exists: resolve_req(module, b"nativeExists\0", "nativeExists")?,
                keyboard_handler_register: resolve_req(
                    module,
                    b"keyboardHandlerRegister\0",
                    "keyboardHandlerRegister",
                )?,
                keyboard_handler_unregister: resolve_req(
                    module,
                    b"keyboardHandlerUnregister\0",
                    "keyboardHandlerUnregister",
                )?,
                block_game_input: resolve_req(module, b"blockGameInput\0", "blockGameInput")?,
                draw_rect: resolve_req(module, b"drawRect\0", "drawRect")?,
                draw_text: resolve_req(module, b"drawText\0", "drawText")?,
                create_texture: resolve_req(module, b"createTexture\0", "createTexture")?,
                draw_image: resolve_req(module, b"drawImage\0", "drawImage")?,
                show_notification: resolve_req(module, b"showNotification\0", "showNotification")?,
                get_game_version: resolve_req(module, b"getGameVersion\0", "getGameVersion")?,
                get_hook_version: resolve_req(module, b"getHookVersion\0", "getHookVersion")?,
                log_line: resolve_req(module, b"logLine\0", "logLine")?,
                get_game_base: resolve_req(module, b"getGameBase\0", "getGameBase")?,

                game_in_view: resolve_opt(module, b"gameInView\0"),
                get_pad_state: resolve_opt(module, b"getPadState\0"),
                get_mouse_state: resolve_opt(module, b"getMouseState\0"),
                block_game_key: resolve_opt(module, b"blockGameKey\0"),
                get_native_count: resolve_opt(module, b"getNativeCount\0"),
                get_layer_name: resolve_opt(module, b"getLayerName\0"),
                get_log_path: resolve_opt(module, b"getLogPath\0"),
                get_patterns: resolve_opt(module, b"getPatterns\0"),
                plugins_reload: resolve_opt(module, b"pluginsReload\0"),
                get_plugin_count: resolve_opt(module, b"getPluginCount\0"),
                get_plugin_info: resolve_opt(module, b"getPluginInfo\0"),
                spawn_vehicle: resolve_opt(module, b"spawnVehicle\0"),
                spawn_ped: resolve_opt(module, b"spawnPed\0"),
                give_weapon: resolve_opt(module, b"giveWeapon\0"),
                create_texture_from_pixels: resolve_opt(module, b"createTextureFromPixels\0"),
                set_texture_pixels: resolve_opt(module, b"setTexturePixels\0"),
                release_texture: resolve_opt(module, b"releaseTexture\0"),
                draw_image_part: resolve_opt(module, b"drawImagePart\0"),
                get_hook_build: resolve_opt(module, b"getHookBuild\0"),
                get_game_build_name: resolve_opt(module, b"getGameBuildName\0"),
                input_owner_push: resolve_opt(module, b"inputOwnerPush\0"),
                input_owner_pop: resolve_opt(module, b"inputOwnerPop\0"),
                input_owner_is_top: resolve_opt(module, b"inputOwnerIsTop\0"),
                hold_game_pad: resolve_opt(module, b"holdGamePad\0"),
                pause_row_add: resolve_opt(module, b"pauseRowAdd\0"),
                pause_row_remove: resolve_opt(module, b"pauseRowRemove\0"),
            };

            Ok(Self { module, api })
        }
    }

    #[inline]
    pub fn module(&self) -> HMODULE {
        self.module
    }

    #[inline]
    pub fn api(&self) -> &ViceHookApi {
        &self.api
    }

    #[inline]
    pub fn script_register(&self, module: HMODULE, main: ScriptMain) {
        unsafe { (self.api.script_register)(module, main) }
    }

    #[inline]
    pub fn script_unregister(&self, module: HMODULE) {
        unsafe { (self.api.script_unregister)(module) }
    }

    #[inline]
    pub fn script_wait(&self, ms: u32) {
        unsafe { (self.api.script_wait)(ms) }
    }

    #[inline]
    pub fn keyboard_handler_register(&self, handler: KeyboardHandler) {
        unsafe { (self.api.keyboard_handler_register)(handler) }
    }

    #[inline]
    pub fn keyboard_handler_unregister(&self, handler: KeyboardHandler) {
        unsafe { (self.api.keyboard_handler_unregister)(handler) }
    }

    #[inline]
    pub fn native_exists(&self, hash: u64) -> bool {
        unsafe { (self.api.native_exists)(hash) != 0 }
    }

    /// Invoke a RAGE native with raw 64-bit argument cells and return the result cells pointer.
    ///
    /// # Safety
    /// Must be called from a ViceHook script fiber.
    #[inline]
    pub unsafe fn invoke_native_raw(&self, hash: u64, args: &[u64]) -> *mut u64 {
        (self.api.native_init)(hash);
        for &arg in args {
            (self.api.native_push64)(arg);
        }
        (self.api.native_call)()
    }

    #[inline]
    pub fn game_base(&self) -> usize {
        unsafe { (self.api.get_game_base)() as usize }
    }

    #[inline]
    pub fn game_version(&self) -> u32 {
        unsafe { (self.api.get_game_version)() }
    }

    #[inline]
    pub fn hook_version(&self) -> u32 {
        unsafe { (self.api.get_hook_version)() }
    }

    #[inline]
    pub fn is_game_in_view(&self) -> bool {
        // Stock ViceHook leaves focus and visibility checks to the overlay window.
        self.api.game_in_view.is_none_or(|f| unsafe { f() != 0 })
    }

    pub fn log(&self, msg: &str) {
        if let Ok(cstr) = CString::new(msg) {
            unsafe { (self.api.log_line)(cstr.as_ptr()) }
        }
    }

    pub fn show_notification(&self, msg: &str) {
        if let Ok(cstr) = CString::new(msg) {
            unsafe { (self.api.show_notification)(cstr.as_ptr()) }
        }
    }

    pub fn layer_name(&self) -> Option<String> {
        let f = self.api.get_layer_name?;
        let mut buf = [0u8; 256];
        let len = unsafe { f(buf.as_mut_ptr() as *mut c_char, buf.len() as c_int) };
        if len <= 0 {
            return None;
        }
        let n = (len as usize).min(buf.len() - 1);
        let s = String::from_utf8_lossy(&buf[..n]);
        Some(s.split('\0').next().unwrap_or("").to_owned())
    }

    pub fn native_count(&self) -> Option<i32> {
        self.api.get_native_count.map(|f| unsafe { f() })
    }

    pub fn patterns_status(&self) -> Option<String> {
        let f = self.api.get_patterns?;
        let mut buf = [0u8; 512];
        let len = unsafe { f(buf.as_mut_ptr() as *mut c_char, buf.len() as c_int) };
        if len <= 0 {
            return None;
        }
        let n = (len as usize).min(buf.len() - 1);
        let s = String::from_utf8_lossy(&buf[..n]);
        Some(s.split('\0').next().unwrap_or("").to_owned())
    }

    #[inline]
    pub fn supports_pixel_textures(&self) -> bool {
        self.api.create_texture_from_pixels.is_some()
            && self.api.set_texture_pixels.is_some()
            && self.api.release_texture.is_some()
    }

    pub fn create_texture_from_pixels(&self, bgra: &[u32], width: i32, height: i32) -> Option<i32> {
        let f = self.api.create_texture_from_pixels?;
        if width <= 0
            || height <= 0
            || bgra.len() < (width as usize).saturating_mul(height as usize)
        {
            return None;
        }
        let id = unsafe { f(bgra.as_ptr(), width, height) };
        (id >= 0).then_some(id)
    }

    pub fn set_texture_pixels(&self, texture: i32, bgra: &[u32], width: i32, height: i32) -> bool {
        let Some(f) = self.api.set_texture_pixels else {
            return false;
        };
        if texture < 0
            || width <= 0
            || height <= 0
            || bgra.len() < (width as usize).saturating_mul(height as usize)
        {
            return false;
        }
        unsafe { f(texture, bgra.as_ptr(), width, height) != 0 }
    }

    pub fn release_texture(&self, texture: i32) {
        if texture >= 0 {
            if let Some(f) = self.api.release_texture {
                unsafe { f(texture) };
            }
        }
    }

    #[inline]
    pub fn draw_image(&self, texture: i32, x: f32, y: f32, w: f32, h: f32, opacity: f32) {
        if texture >= 0 && w > 0.0 && h > 0.0 && opacity > 0.0 {
            unsafe { (self.api.draw_image)(texture, x, y, w, h, opacity) };
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_image_part(
        &self,
        texture: i32,
        sx: f32,
        sy: f32,
        sw: f32,
        sh: f32,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        opacity: f32,
    ) -> bool {
        let Some(f) = self.api.draw_image_part else {
            return false;
        };
        if texture < 0 || w <= 0.0 || h <= 0.0 || opacity <= 0.0 {
            return false;
        }
        unsafe { f(texture, sx, sy, sw, sh, x, y, w, h, opacity) };
        true
    }

    pub fn hook_build(&self) -> Option<String> {
        let f = self.api.get_hook_build?;
        let mut buf = [0u8; 128];
        let len = unsafe { f(buf.as_mut_ptr() as *mut c_char, buf.len() as c_int) };
        if len <= 0 {
            return None;
        }
        let n = (len as usize).min(buf.len() - 1);
        let s = String::from_utf8_lossy(&buf[..n]);
        Some(s.split('\0').next().unwrap_or("").to_owned())
    }

    pub fn game_build_name(&self) -> Option<String> {
        let f = self.api.get_game_build_name?;
        let mut buf = [0u8; 128];
        let len = unsafe { f(buf.as_mut_ptr() as *mut c_char, buf.len() as c_int) };
        if len <= 0 {
            return None;
        }
        let n = (len as usize).min(buf.len() - 1);
        let s = String::from_utf8_lossy(&buf[..n]);
        Some(s.split('\0').next().unwrap_or("").to_owned())
    }

    pub fn get_pad_state(&self) -> Option<VhPad> {
        let f = self.api.get_pad_state?;
        let mut pad = VhPad::default();
        (unsafe { f(&mut pad) } != 0).then_some(pad)
    }

    pub fn get_mouse_state(&self) -> Option<VhMouse> {
        let f = self.api.get_mouse_state?;
        let mut mouse = VhMouse {
            size: size_of::<VhMouse>() as u32,
            ..Default::default()
        };
        (unsafe { f(&mut mouse) } != 0).then_some(mouse)
    }

    pub fn input_owner_push(&self, module: HMODULE, name: &str, block: u32) -> Option<i32> {
        let f = self.api.input_owner_push?;
        let cstr = CString::new(name).ok()?;
        let id = unsafe { f(module, cstr.as_ptr(), block) };
        (id > 0).then_some(id)
    }

    pub fn input_owner_is_top(&self, id: i32) -> bool {
        self.api
            .input_owner_is_top
            .is_none_or(|f| unsafe { f(id) != 0 })
    }

    pub fn input_owner_pop(&self, id: i32) -> bool {
        let Some(f) = self.api.input_owner_pop else {
            return false;
        };
        id > 0 && unsafe { f(id) != 0 }
    }

    pub fn hold_game_pad(&self, module: HMODULE, owner: &str, mask: u32) -> bool {
        let Some(f) = self.api.hold_game_pad else {
            return false;
        };
        let Ok(cstr) = CString::new(owner) else {
            return false;
        };
        unsafe { f(module, cstr.as_ptr(), mask) != 0 }
    }

    /// # Safety
    /// `ctx` must remain valid for any callback invocation until `pause_row_remove` is called.
    pub unsafe fn pause_row_add(
        &self,
        label: &str,
        text: &str,
        cb: VhPauseRowFn,
        ctx: *mut c_void,
    ) -> Option<i32> {
        let f = self.api.pause_row_add?;
        let c_label = CString::new(label).ok()?;
        let c_text = CString::new(text).ok()?;
        let id = f(c_label.as_ptr(), c_text.as_ptr(), cb, ctx);
        (id > 0).then_some(id)
    }

    pub fn pause_row_remove(&self, id: i32) -> bool {
        let Some(f) = self.api.pause_row_remove else {
            return false;
        };
        id > 0 && unsafe { f(id) != 0 }
    }
}

/// Pack a RAGE 9 `Vector3` into 2 VM 64-bit cells (`[x|y, z|0]`).
#[inline]
pub fn pack_vector3(v: Vector3) -> [u64; 2] {
    let lo = (v.x.to_bits() as u64) | ((v.y.to_bits() as u64) << 32);
    let hi = v.z.to_bits() as u64;
    [lo, hi]
}

/// Read a RAGE 9 16-byte packed `Vector3` from `nativeCall()`'s 2-cell result.
///
/// # Safety
/// `res` must be non-null and point to at least 2 `u64` cells.
#[inline]
pub unsafe fn read_vector3(res: *const u64) -> Vector3 {
    *(res as *const Vector3)
}

/// Legacy helper to read a 24-byte `ScrVector3` (GTA V layout).
///
/// # Safety
/// `res` must be non-null and point to at least 3 `u64` cells.
#[inline]
pub unsafe fn read_scr_vector3(res: *const u64) -> ScrVector3 {
    let ptr = res as *const ScrVector3;
    *ptr
}
