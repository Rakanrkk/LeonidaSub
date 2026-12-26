//! Native Linux Mod ABI v1.8 C-ABI definitions aligned 1:1 with MIT-licensed `pengvin-mod` 0.3.2.

use std::fmt;
use std::mem::{offset_of, size_of};
use std::ptr;

pub const ABI_VERSION: u32 = 1;
pub const ABI_MINOR: u32 = 8;

pub const MEM_COMMIT: u32 = 0x1000;
pub const MEM_RESERVE: u32 = 0x2000;
pub const MEM_FREE: u32 = 0x10000;

pub const PAGE_NOACCESS: u32 = 0x01;
pub const PAGE_READONLY: u32 = 0x02;
pub const PAGE_READWRITE: u32 = 0x04;
pub const PAGE_WRITECOPY: u32 = 0x08;
pub const PAGE_EXECUTE_READ: u32 = 0x20;
pub const PAGE_EXECUTE_READWRITE: u32 = 0x40;
pub const PAGE_EXECUTE_WRITECOPY: u32 = 0x80;
pub const PAGE_GUARD: u32 = 0x100;

pub const PAGE_READABLE_MASK: u32 = PAGE_READONLY
    | PAGE_READWRITE
    | PAGE_WRITECOPY
    | PAGE_EXECUTE_READ
    | PAGE_EXECUTE_READWRITE
    | PAGE_EXECUTE_WRITECOPY;

pub const BLOCK_KEYBOARD: u32 = 1 << 0;
pub const BLOCK_PAD_NAV: u32 = 1 << 1;
pub const BLOCK_ALL_PAD: u32 = 1 << 2;
pub const BLOCK_MOUSE: u32 = 1 << 3;
pub const MOUSE_LEFT: u32 = 1 << 0;
pub const MOUSE_RIGHT: u32 = 1 << 1;

pub const MOD_CTRL: u8 = 1 << 0;
pub const MOD_SHIFT: u8 = 1 << 1;
pub const MOD_ALT: u8 = 1 << 2;
const MOD_MASK: u8 = MOD_CTRL | MOD_SHIFT | MOD_ALT;

pub const PAD_MENU: u32 = 1 << 0;
pub const PAD_VIEW: u32 = 1 << 1;
pub const PAD_A: u32 = 1 << 2;
pub const PAD_B: u32 = 1 << 3;
pub const PAD_X: u32 = 1 << 4;
pub const PAD_Y: u32 = 1 << 5;
pub const PAD_DPAD_UP: u32 = 1 << 6;
pub const PAD_DPAD_DOWN: u32 = 1 << 7;
pub const PAD_DPAD_LEFT: u32 = 1 << 8;
pub const PAD_DPAD_RIGHT: u32 = 1 << 9;
pub const PAD_LEFT_SHOULDER: u32 = 1 << 10;
pub const PAD_RIGHT_SHOULDER: u32 = 1 << 11;
pub const PAD_NAV_MASK: u32 = PAD_A
    | PAD_B
    | PAD_DPAD_UP
    | PAD_DPAD_DOWN
    | PAD_DPAD_LEFT
    | PAD_DPAD_RIGHT
    | PAD_LEFT_SHOULDER
    | PAD_RIGHT_SHOULDER;

pub const VK_RETURN: u8 = 0x0D;
pub const VK_ESCAPE: u8 = 0x1B;
pub const VK_SPACE: u8 = 0x20;
pub const VK_PRIOR: u8 = 0x21;
pub const VK_NEXT: u8 = 0x22;
pub const VK_END: u8 = 0x23;
pub const VK_HOME: u8 = 0x24;
pub const VK_LEFT: u8 = 0x25;
pub const VK_UP: u8 = 0x26;
pub const VK_RIGHT: u8 = 0x27;
pub const VK_DOWN: u8 = 0x28;
pub const VK_OEM_1: u8 = 0xBA;
pub const VK_OEM_5: u8 = 0xDC;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Utf8 {
    pub data: *const u8,
    pub len: usize,
}

impl Default for Utf8 {
    fn default() -> Self {
        Self::empty()
    }
}

impl fmt::Debug for Utf8 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Utf8")
            .field("data", &self.data)
            .field("len", &self.len)
            .finish()
    }
}

impl Utf8 {
    pub const fn empty() -> Self {
        Self {
            data: ptr::null(),
            len: 0,
        }
    }

    pub const fn new(text: &str) -> Self {
        Self {
            data: text.as_ptr(),
            len: text.len(),
        }
    }

    /// # Safety
    /// Backing storage must remain readable for the returned lifetime when `len > 0`.
    pub unsafe fn text(&self, limit: usize) -> Option<&str> {
        if self.len == 0 {
            return Some("");
        }
        if self.data.is_null() || self.len > limit {
            return None;
        }
        let bytes = std::slice::from_raw_parts(self.data, self.len);
        std::str::from_utf8(bytes).ok()
    }
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LogLevel {
    Error = 0,
    Warn = 1,
    #[default]
    Info = 2,
    Debug = 3,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct OpaqueTable<const N: usize>(pub [usize; N]);

impl<const N: usize> Default for OpaqueTable<N> {
    fn default() -> Self {
        Self([0; N])
    }
}

pub type ActionId = u32;
pub type ActionFn = unsafe extern "C" fn(user: usize, id: ActionId);

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct KeyChord {
    pub vk: u8,
    pub modifiers: u8,
}

impl KeyChord {
    pub const UNBOUND: Self = Self {
        vk: 0,
        modifiers: 0,
    };

    pub const fn new(vk: u8, modifiers: u8) -> Self {
        if vk == 0 {
            Self::UNBOUND
        } else {
            Self {
                vk,
                modifiers: modifiers & MOD_MASK,
            }
        }
    }

    pub const fn key(vk: u8) -> Self {
        Self::new(vk, 0)
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct PadChord {
    pub buttons: u32,
}

impl PadChord {
    pub const UNBOUND: Self = Self { buttons: 0 };
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ActionDesc {
    pub size: u32,
    pub id: Utf8,
    pub label: Utf8,
    pub description: Utf8,
    pub default_key: KeyChord,
    pub consume: bool,
    pub default_pad: PadChord,
    pub callback: Option<ActionFn>,
    pub user: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ActionsApi {
    pub ctx: usize,
    pub register: unsafe extern "C" fn(ctx: usize, desc: *const ActionDesc) -> ActionId,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ActionsExtApi {
    pub ctx: usize,
    pub is_down: unsafe extern "C" fn(ctx: usize, id: ActionId) -> bool,
    pub get_binding: unsafe extern "C" fn(
        ctx: usize,
        id: ActionId,
        out_key: *mut KeyChord,
        out_pad: *mut PadChord,
    ) -> bool,
    pub format_binding:
        unsafe extern "C" fn(ctx: usize, id: ActionId, buf: *mut u8, cap: usize) -> usize,
}

pub type ConfigId = u32;
pub type ConfigBoolFn = unsafe extern "C" fn(user: usize, id: ConfigId, value: bool);
pub type ConfigIntFn = unsafe extern "C" fn(user: usize, id: ConfigId, value: i64);
pub type ConfigFloatFn = unsafe extern "C" fn(user: usize, id: ConfigId, value: f64);
pub type ConfigChoiceFn = unsafe extern "C" fn(user: usize, id: ConfigId, index: u32);
pub type ConfigButtonFn = unsafe extern "C" fn(user: usize, id: ConfigId);

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ConfigApi {
    pub ctx: usize,
    pub register_bool: unsafe extern "C" fn(
        ctx: usize,
        key: Utf8,
        label: Utf8,
        description: Utf8,
        default_val: bool,
        on_change: Option<ConfigBoolFn>,
        user: usize,
    ) -> ConfigId,
    pub register_int: unsafe extern "C" fn(
        ctx: usize,
        key: Utf8,
        label: Utf8,
        description: Utf8,
        default_val: i64,
        min: i64,
        max: i64,
        step: i64,
        on_change: Option<ConfigIntFn>,
        user: usize,
    ) -> ConfigId,
    pub register_float: unsafe extern "C" fn(
        ctx: usize,
        key: Utf8,
        label: Utf8,
        description: Utf8,
        default_val: f64,
        min: f64,
        max: f64,
        step: f64,
        on_change: Option<ConfigFloatFn>,
        user: usize,
    ) -> ConfigId,
    pub register_choice: unsafe extern "C" fn(
        ctx: usize,
        key: Utf8,
        label: Utf8,
        description: Utf8,
        options: *const Utf8,
        option_count: usize,
        default_index: u32,
        on_change: Option<ConfigChoiceFn>,
        user: usize,
    ) -> ConfigId,
    pub register_button: unsafe extern "C" fn(
        ctx: usize,
        key: Utf8,
        label: Utf8,
        description: Utf8,
        on_press: Option<ConfigButtonFn>,
        user: usize,
    ) -> ConfigId,
    pub get_bool: extern "C" fn(ctx: usize, id: ConfigId) -> bool,
    pub set_bool: extern "C" fn(ctx: usize, id: ConfigId, value: bool) -> bool,
    pub get_int: extern "C" fn(ctx: usize, id: ConfigId) -> i64,
    pub set_int: extern "C" fn(ctx: usize, id: ConfigId, value: i64) -> bool,
    pub get_float: extern "C" fn(ctx: usize, id: ConfigId) -> f64,
    pub set_float: extern "C" fn(ctx: usize, id: ConfigId, value: f64) -> bool,
    pub get_choice: extern "C" fn(ctx: usize, id: ConfigId) -> u32,
    pub set_choice: extern "C" fn(ctx: usize, id: ConfigId, index: u32) -> bool,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct NativesApi {
    pub resolve: unsafe extern "C" fn(name: Utf8) -> u64,
    pub exists: extern "C" fn(hash: u64) -> bool,
    pub invoke: unsafe extern "C" fn(
        hash: u64,
        args: *const u64,
        arg_count: usize,
        results: *mut u64,
        result_cap: usize,
    ) -> bool,
    pub on_script_thread: extern "C" fn() -> bool,
    pub script_thread: extern "C" fn() -> usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct MemoryApi {
    pub read: unsafe extern "C" fn(addr: usize, out: *mut u8, len: usize) -> bool,
    pub write: unsafe extern "C" fn(addr: usize, data: *const u8, len: usize) -> bool,
    pub is_readable: extern "C" fn(addr: usize, len: usize) -> bool,
    pub find_pattern: unsafe extern "C" fn(start: usize, len: usize, pattern: Utf8) -> usize,
    pub call_win64: unsafe extern "C" fn(
        func: usize,
        args: *const u64,
        arg_count: usize,
        out_rax: *mut u64,
        out_signal: *mut u32,
    ) -> bool,
    pub title_tls_block: extern "C" fn() -> usize,
    pub win32_tid: extern "C" fn() -> u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct MemoryExtApi {
    pub ctx: usize,
    pub run_guarded: unsafe extern "C" fn(
        ctx: usize,
        func: unsafe extern "C" fn(usize),
        arg: usize,
        out_signal: *mut u32,
        out_addr: *mut usize,
    ) -> bool,
    pub current_script_thread: unsafe extern "C" fn(ctx: usize) -> usize,
    pub register_script_observer: unsafe extern "C" fn(
        ctx: usize,
        cb: Option<unsafe extern "C" fn(usize, usize, u32) -> bool>,
        user: usize,
    ) -> u64,
    pub unregister_script_observer: unsafe extern "C" fn(ctx: usize, handle: u64) -> bool,
    pub patch_live: unsafe extern "C" fn(
        ctx: usize,
        addr: usize,
        expected: *const u8,
        new_bytes: *const u8,
        len: usize,
    ) -> bool,
    pub output_size: unsafe extern "C" fn(ctx: usize, out_w: *mut u32, out_h: *mut u32),
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct HooksApi {
    pub ctx: usize,
    pub stage_patch: unsafe extern "C" fn(
        ctx: usize,
        addr: usize,
        expected: *const u8,
        new_bytes: *const u8,
        len: usize,
    ) -> bool,
    pub stage_entry: unsafe extern "C" fn(
        ctx: usize,
        addr: usize,
        expected: *const u8,
        expected_len: usize,
        before: Option<unsafe extern "C" fn(usize, *mut u8)>,
        after: Option<unsafe extern "C" fn(usize, *mut u8)>,
        user: usize,
        gate: *const u64,
    ) -> bool,
    pub stage_call: unsafe extern "C" fn(
        ctx: usize,
        site: usize,
        target: usize,
        before: Option<unsafe extern "C" fn(usize, *mut u8)>,
        after: Option<unsafe extern "C" fn(usize, *mut u8)>,
        user: usize,
        gate: *const u64,
        skippable: bool,
    ) -> bool,
    pub install_detour: unsafe extern "C" fn(
        ctx: usize,
        target: usize,
        expected: *const u8,
        expected_len: usize,
        detour: usize,
        out_trampoline: *mut usize,
    ) -> bool,
    pub remove_detour: unsafe extern "C" fn(ctx: usize, target: usize) -> bool,
    pub trampoline_for: extern "C" fn(addr: usize) -> usize,
    pub alloc_near_stub: unsafe extern "C" fn(code: *const u8, len: usize) -> usize,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pad {
    pub buttons: u32,
    pub left_trigger: f32,
    pub right_trigger: f32,
    pub left_x: f32,
    pub left_y: f32,
    pub right_x: f32,
    pub right_y: f32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct InputApi {
    pub ctx: usize,
    pub focus: extern "C" fn(ctx: usize, active: bool) -> bool,
    pub block_title: extern "C" fn(ctx: usize, mask: u32),
    pub is_key_down: extern "C" fn(vk: u8) -> bool,
    pub pad_state: unsafe extern "C" fn(slot: u32, out: *mut Pad) -> bool,
    pub pad_vendor: extern "C" fn(slot: u32) -> u8,
    pub pointer_pos: unsafe extern "C" fn(out_x: *mut f32, out_y: *mut f32) -> bool,
    pub set_cursor_visible: extern "C" fn(ctx: usize, visible: bool),
    pub window_focused: extern "C" fn() -> bool,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct InputMoreApi {
    pub ctx: usize,
    pub mouse_buttons: Option<unsafe extern "C" fn(ctx: usize) -> u32>,
    pub remaining: OpaqueTable<3>,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MemoryRegion {
    pub size: u32,
    pub owner: u32,
    pub base: usize,
    pub allocation_base: usize,
    pub region_size: u64,
    pub state: u32,
    pub protect: u32,
    pub allocation_protect: u32,
    pub kind: u32,
}

impl MemoryRegion {
    pub const SIZE_V1_6: u32 = 48;
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct RegionsApi {
    pub ctx: usize,
    pub query: unsafe extern "C" fn(ctx: usize, addr: usize, out: *mut MemoryRegion) -> bool,
}

impl RegionsApi {
    pub fn unsupported(ctx: usize) -> Self {
        unsafe extern "C" fn query(_: usize, _: usize, _: *mut MemoryRegion) -> bool {
            false
        }
        Self { ctx, query }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct HostApi {
    pub abi_version: u32,
    pub size: u32,
    pub title_base: usize,
    pub title_image_size: u32,
    pub title_timestamp: u32,
    pub mod_id: Utf8,
    pub data_dir: Utf8,
    pub ctx: usize,
    pub log: unsafe extern "C" fn(ctx: usize, level: u8, msg: Utf8),
    pub toast: unsafe extern "C" fn(ctx: usize, msg: Utf8, duration_ms: u32),
    pub actions: ActionsApi,
    pub config: ConfigApi,
    pub natives: NativesApi,
    pub memory: MemoryApi,
    pub hooks: HooksApi,
    pub input: InputApi,
    pub audio: OpaqueTable<22>,
    pub events: OpaqueTable<4>,
    pub world: OpaqueTable<7>,
    pub mod_dir: Utf8,
    pub actions_ext: ActionsExtApi,
    pub memory_ext: MemoryExtApi,
    pub gpu_ext: OpaqueTable<16>,
    // ABI v1.2
    pub fibers: OpaqueTable<4>,
    pub draw2d: OpaqueTable<10>,
    pub input_ext: OpaqueTable<7>,
    pub natives_ext: OpaqueTable<4>,
    // ABI v1.3
    pub texture_layers: OpaqueTable<4>,
    // ABI v1.4
    pub screens: OpaqueTable<4>,
    pub programs: OpaqueTable<2>,
    // ABI v1.5
    pub register_command: Option<unsafe extern "C" fn(ctx: usize, desc: *const u8) -> bool>,
    // ABI v1.6
    pub title_dir: Utf8,
    pub session: OpaqueTable<5>,
    pub regions: RegionsApi,
    pub detours: OpaqueTable<5>,
    pub code: OpaqueTable<7>,
    pub input_more: InputMoreApi,
    pub pause_menu: OpaqueTable<3>,
    pub native_watch: OpaqueTable<3>,
    pub keyboard: OpaqueTable<4>,
    pub net: OpaqueTable<2>,
    pub saves: OpaqueTable<4>,
    pub detours_more: OpaqueTable<2>,
    pub window: OpaqueTable<3>,
    pub http: OpaqueTable<3>,
    // ABI v1.7
    pub phone: OpaqueTable<10>,
    // ABI v1.8
    pub files: OpaqueTable<3>,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ModCallbacks {
    pub size: u32,
    pub user: usize,
    pub tick: Option<unsafe extern "C" fn(user: usize, frame: u32, dt: f64, player_ready: bool)>,
    pub overlay: Option<unsafe extern "C" fn(user: usize, surface: *const Overlay)>,
    pub on_key: Option<
        unsafe extern "C" fn(user: usize, vk: u8, down: bool, repeats: u16, modifiers: u8) -> bool,
    >,
    pub on_mouse: Option<
        unsafe extern "C" fn(user: usize, buttons: u8, dx: i32, dy: i32, wheel: i32) -> bool,
    >,
    pub on_gamepad:
        Option<unsafe extern "C" fn(user: usize, slot: u32, connected: bool, pad: *mut Pad) -> u32>,
    pub shutdown: Option<unsafe extern "C" fn(user: usize)>,
}

impl Default for ModCallbacks {
    fn default() -> Self {
        Self {
            size: size_of::<Self>() as u32,
            user: 0,
            tick: None,
            overlay: None,
            on_key: None,
            on_mouse: None,
            on_gamepad: None,
            shutdown: None,
        }
    }
}

pub type ShapeFn = unsafe extern "C" fn(usize, f32, f32, f32, f32, f32, f32, f32, f32, f32);
pub type OutlineFn = unsafe extern "C" fn(usize, f32, f32, f32, f32, f32, f32, f32, f32, f32, f32);

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MeshVertex {
    pub x: f32,
    pub y: f32,
    pub u: f32,
    pub v: f32,
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

#[repr(C)]
pub struct Overlay {
    pub size: u32,
    pub ctx: usize,
    pub width: f32,
    pub height: f32,
    pub rect: ShapeFn,
    pub outline: OutlineFn,
    pub line: ShapeFn,
    pub text: unsafe extern "C" fn(usize, f32, f32, Utf8, f32, f32, f32, f32, f32, i32),
    pub measure: unsafe extern "C" fn(usize, Utf8, f32, *mut f32, *mut f32),
    pub image: unsafe extern "C" fn(usize, Utf8, f32, f32, f32, f32, f32, f32, f32, f32) -> i32,
    pub push_clip: unsafe extern "C" fn(usize, f32, f32, f32, f32),
    pub pop_clip: unsafe extern "C" fn(usize),
    pub canvas_create: unsafe extern "C" fn(usize, u32, u32) -> u32,
    pub canvas_update: unsafe extern "C" fn(usize, u32, *const u8, usize, u32) -> i32,
    pub canvas_draw:
        unsafe extern "C" fn(usize, u32, f32, f32, f32, f32, f32, f32, f32, f32) -> i32,
    pub canvas_destroy: unsafe extern "C" fn(usize, u32),
    pub image_add: unsafe extern "C" fn(usize, Utf8, f32, f32, f32, f32, f32, f32, f32, f32) -> i32,
    pub image_release: unsafe extern "C" fn(usize, Utf8) -> i32,
    pub image_load_memory:
        unsafe extern "C" fn(usize, u64, *const u8, usize, *mut u32, *mut u32) -> i32,
    pub image_draw_memory:
        unsafe extern "C" fn(usize, u64, f32, f32, f32, f32, f32, f32, f32, f32, i32) -> i32,
    pub image_release_memory: unsafe extern "C" fn(usize, u64) -> i32,
    pub canvas_update_rect:
        unsafe extern "C" fn(usize, u32, u32, u32, u32, u32, *const u8, usize, u32) -> i32,
    pub canvas_draw_add:
        unsafe extern "C" fn(usize, u32, f32, f32, f32, f32, f32, f32, f32, f32) -> i32,
    pub circle: unsafe extern "C" fn(usize, f32, f32, f32, f32, f32, f32, f32, f32),
    pub triangle: unsafe extern "C" fn(usize, f32, f32, f32, f32, f32, f32, f32, f32, f32, f32),
    pub rect_gradient: unsafe extern "C" fn(usize, f32, f32, f32, f32, *const [f32; 4]),
    pub draw_mesh: unsafe extern "C" fn(usize, u32, *const MeshVertex, usize, *const u32, usize),
}

impl Overlay {
    pub fn rect(&self, x: f32, y: f32, w: f32, h: f32, color: [f32; 4], radius: f32) {
        unsafe {
            (self.rect)(
                self.ctx, x, y, w, h, color[0], color[1], color[2], color[3], radius,
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn outline(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        color: [f32; 4],
        radius: f32,
        thickness: f32,
    ) {
        unsafe {
            (self.outline)(
                self.ctx, x, y, w, h, color[0], color[1], color[2], color[3], radius, thickness,
            );
        }
    }

    pub fn line(&self, x1: f32, y1: f32, x2: f32, y2: f32, color: [f32; 4], thickness: f32) {
        unsafe {
            (self.line)(
                self.ctx, x1, y1, x2, y2, color[0], color[1], color[2], color[3], thickness,
            );
        }
    }

    pub fn circle(&self, cx: f32, cy: f32, radius: f32, color: [f32; 4], thickness: f32) {
        unsafe {
            (self.circle)(
                self.ctx, cx, cy, radius, color[0], color[1], color[2], color[3], thickness,
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn triangle(&self, x0: f32, y0: f32, x1: f32, y1: f32, x2: f32, y2: f32, color: [f32; 4]) {
        unsafe {
            (self.triangle)(
                self.ctx, x0, y0, x1, y1, x2, y2, color[0], color[1], color[2], color[3],
            );
        }
    }

    pub fn canvas_create(&self, width: u32, height: u32) -> Option<u32> {
        let id = unsafe { (self.canvas_create)(self.ctx, width, height) };
        (id != 0).then_some(id)
    }

    pub fn canvas_update(&self, id: u32, rgba: &[u8], stride_bytes: u32) -> bool {
        unsafe { (self.canvas_update)(self.ctx, id, rgba.as_ptr(), rgba.len(), stride_bytes) != 0 }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn canvas_draw(&self, id: u32, x: f32, y: f32, w: f32, h: f32, tint: [f32; 4]) -> bool {
        unsafe {
            (self.canvas_draw)(self.ctx, id, x, y, w, h, tint[0], tint[1], tint[2], tint[3]) != 0
        }
    }

    pub fn canvas_destroy(&self, id: u32) {
        unsafe { (self.canvas_destroy)(self.ctx, id) };
    }
}

/// Safe handle wrapping a host-pinned `HostApi` pointer.
#[derive(Clone, Copy)]
pub struct HostHandle {
    raw: *const HostApi,
    host_size: usize,
}

unsafe impl Send for HostHandle {}
unsafe impl Sync for HostHandle {}

impl HostHandle {
    /// # Safety
    /// `api` must be non-null, properly aligned, and valid for `api.size` bytes until after
    /// `ModCallbacks::shutdown` returns.
    pub unsafe fn from_raw(api: *const HostApi) -> Option<Self> {
        if api.is_null() {
            return None;
        }
        let abi_version = ptr::addr_of!((*api).abi_version).read();
        let size = ptr::addr_of!((*api).size).read() as usize;
        if abi_version != ABI_VERSION || size < size_of::<HostApi>() {
            return None;
        }
        Some(Self {
            raw: api,
            host_size: size,
        })
    }

    pub fn raw(&self) -> &HostApi {
        unsafe { &*self.raw }
    }

    pub fn has_regions(&self) -> bool {
        self.host_size >= offset_of!(HostApi, regions) + size_of::<RegionsApi>()
    }

    pub fn title_base(&self) -> usize {
        self.raw().title_base
    }

    pub fn title_timestamp(&self) -> u32 {
        self.raw().title_timestamp
    }

    pub fn data_dir(&self) -> &str {
        unsafe { self.raw().data_dir.text(4096) }.unwrap_or("")
    }

    pub fn mod_dir(&self) -> &str {
        unsafe { self.raw().mod_dir.text(4096) }.unwrap_or("")
    }

    pub fn log(&self, level: LogLevel, msg: &str) {
        let raw = self.raw();
        unsafe {
            (raw.log)(raw.ctx, level as u8, Utf8::new(msg));
        }
    }

    pub fn toast(&self, msg: &str, duration_ms: u32) {
        let raw = self.raw();
        unsafe {
            (raw.toast)(raw.ctx, Utf8::new(msg), duration_ms);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_api_v1_8_layout_matches_pengvin_0_3_2() {
        assert_eq!(size_of::<Utf8>(), 16);
        assert_eq!(size_of::<MemoryRegion>(), 48);
        assert_eq!(size_of::<MemoryRegion>() as u32, MemoryRegion::SIZE_V1_6);
        assert_eq!(size_of::<ActionsApi>(), 16);
        assert_eq!(size_of::<ConfigApi>(), 112);
        assert_eq!(size_of::<NativesApi>(), 40);
        assert_eq!(size_of::<MemoryApi>(), 56);
        assert_eq!(size_of::<HooksApi>(), 64);
        assert_eq!(size_of::<InputApi>(), 72);
        assert_eq!(size_of::<InputMoreApi>(), 40);
        assert_eq!(offset_of!(InputMoreApi, mouse_buttons), 8);
        assert_eq!(offset_of!(HostApi, input_more), 1392);
        assert_eq!(size_of::<RegionsApi>(), 16);

        assert_eq!(offset_of!(HostApi, abi_version), 0);
        assert_eq!(offset_of!(HostApi, size), 4);
        assert_eq!(offset_of!(HostApi, title_base), 8);
        assert_eq!(offset_of!(HostApi, title_image_size), 16);
        assert_eq!(offset_of!(HostApi, title_timestamp), 20);
        assert_eq!(offset_of!(HostApi, mod_id), 24);
        assert_eq!(offset_of!(HostApi, data_dir), 40);
        assert_eq!(offset_of!(HostApi, ctx), 56);
        assert_eq!(offset_of!(HostApi, log), 64);
        assert_eq!(offset_of!(HostApi, toast), 72);
        assert_eq!(offset_of!(HostApi, actions), 80);
        assert_eq!(offset_of!(HostApi, config), 96);
        assert_eq!(offset_of!(HostApi, natives), 208);
        assert_eq!(offset_of!(HostApi, memory), 248);
        assert_eq!(offset_of!(HostApi, hooks), 304);
        assert_eq!(offset_of!(HostApi, input), 368);
        assert_eq!(offset_of!(HostApi, mod_dir), 704);
        assert_eq!(offset_of!(HostApi, actions_ext), 720);
        assert_eq!(offset_of!(HostApi, memory_ext), 752);
        assert_eq!(offset_of!(HostApi, texture_layers), 1136);
        assert_eq!(offset_of!(HostApi, screens), 1168);
        assert_eq!(offset_of!(HostApi, register_command), 1216);
        assert_eq!(offset_of!(HostApi, title_dir), 1224);
        assert_eq!(offset_of!(HostApi, regions), 1280);
        assert_eq!(offset_of!(HostApi, phone), 1624);
        assert_eq!(offset_of!(HostApi, files), 1704);
        assert_eq!(size_of::<HostApi>(), 1728);
    }

    #[test]
    fn callbacks_and_overlay_layout() {
        assert_eq!(offset_of!(ModCallbacks, size), 0);
        assert_eq!(offset_of!(ModCallbacks, user), 8);
        assert_eq!(offset_of!(ModCallbacks, tick), 16);
        assert_eq!(offset_of!(ModCallbacks, overlay), 24);
        assert_eq!(offset_of!(ModCallbacks, on_key), 32);
        assert_eq!(offset_of!(ModCallbacks, on_mouse), 40);
        assert_eq!(offset_of!(ModCallbacks, on_gamepad), 48);
        assert_eq!(offset_of!(ModCallbacks, shutdown), 56);
        assert_eq!(size_of::<ModCallbacks>(), 64);

        assert_eq!(offset_of!(Overlay, size), 0);
        assert_eq!(offset_of!(Overlay, ctx), 8);
        assert_eq!(offset_of!(Overlay, width), 16);
        assert_eq!(offset_of!(Overlay, height), 20);
        assert_eq!(offset_of!(Overlay, rect), 24);
    }

    #[test]
    fn host_handle_rejects_undersized_abi_struct() {
        #[repr(C)]
        struct TruncatedHeader {
            abi_version: u32,
            size: u32,
        }
        let header = TruncatedHeader {
            abi_version: ABI_VERSION,
            size: offset_of!(HostApi, texture_layers) as u32,
        };
        let ptr = (&header as *const TruncatedHeader).cast::<HostApi>();
        assert!(unsafe { HostHandle::from_raw(ptr) }.is_none());
    }
}
