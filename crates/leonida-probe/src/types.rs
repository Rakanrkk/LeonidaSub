//! RAGE Script VM & ViceHook ABI value types.
//!
//! Matches `0x000NULL/vicehook` `sdk/inc/types.h` and RAGE `scrVector3` layout.

use core::mem::{offset_of, size_of};

/// One raw 64-bit script VM cell.
pub type Any = u64;

/// 32-bit JOAAT-style hash.
pub type Hash = u32;

/// Win32 / Script VM boolean (`int` in C, `1` = TRUE, `0` = FALSE).
pub type Bool = i32;

/// 16-byte opaque script entity reference (ped, vehicle, object, ...).
/// All zero means "none" / invalid.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub struct Entity {
    pub a: u64,
    pub b: u64,
}

impl Entity {
    pub const NONE: Self = Self { a: 0, b: 0 };

    #[inline]
    pub const fn is_valid(self) -> bool {
        self.a != 0 || self.b != 0
    }
}

pub type Ped = Entity;
pub type Vehicle = Entity;
pub type Object = Entity;

/// 16-byte packed vector used by ViceHook C++ SDK (`Vector3` in `types.h`).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Vector3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub _w: f32,
}

impl Vector3 {
    #[inline]
    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z, _w: 0.0 }
    }
}

/// 24-byte RAGE `scrVector3` where each float lane occupies an 8-byte aligned slot
/// (4-byte float + 4-byte padding).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ScrVector3 {
    pub x: f32,
    pub _pad0: u32,
    pub y: f32,
    pub _pad1: u32,
    pub z: f32,
    pub _pad2: u32,
}

impl ScrVector3 {
    #[inline]
    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self {
            x,
            _pad0: 0,
            y,
            _pad1: 0,
            z,
            _pad2: 0,
        }
    }

    #[inline]
    pub const fn to_vec3(self) -> Vector3 {
        Vector3::new(self.x, self.y, self.z)
    }
}

impl From<Vector3> for ScrVector3 {
    #[inline]
    fn from(v: Vector3) -> Self {
        Self::new(v.x, v.y, v.z)
    }
}

impl From<ScrVector3> for Vector3 {
    #[inline]
    fn from(v: ScrVector3) -> Self {
        v.to_vec3()
    }
}

/// Merged controller state returned by `getPadState` (since ViceHook 0.6.0).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VhPad {
    pub buttons: u16,
    pub left_trigger: u8,
    pub right_trigger: u8,
    pub thumb_lx: i16,
    pub thumb_ly: i16,
    pub thumb_rx: i16,
    pub thumb_ry: i16,
}

const _: () = {
    assert!(size_of::<Entity>() == 16);
    assert!(size_of::<Vector3>() == 16);
    assert!(size_of::<ScrVector3>() == 24);
    assert!(offset_of!(ScrVector3, x) == 0);
    assert!(offset_of!(ScrVector3, y) == 8);
    assert!(offset_of!(ScrVector3, z) == 16);
    assert!(size_of::<VhPad>() == 12);
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_assertions() {
        assert_eq!(size_of::<Entity>(), 16);
        assert_eq!(size_of::<Vector3>(), 16);
        assert_eq!(size_of::<ScrVector3>(), 24);
        assert_eq!(offset_of!(ScrVector3, x), 0);
        assert_eq!(offset_of!(ScrVector3, y), 8);
        assert_eq!(offset_of!(ScrVector3, z), 16);
        assert_eq!(size_of::<VhPad>(), 12);
    }

    #[test]
    fn entity_validity() {
        assert!(!Entity::NONE.is_valid());
        assert!(Entity { a: 1, b: 0 }.is_valid());
        assert!(Entity { a: 0, b: 1 }.is_valid());
    }
}
