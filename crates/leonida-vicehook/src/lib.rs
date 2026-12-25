//! Dynamic ViceHook ABI bindings (0.3.x core + optional 0.9.0+), 1.0.2.1 natives & safe memory helpers.

pub mod abi;
pub mod host;
pub mod memory;
pub mod natives;
pub mod types;

pub use abi::{ViceHook, ViceHookApi, ViceHookError};
pub use host::ViceHookHost;
pub use memory::{
    find_pattern, is_readable, read_bytes, read_copy, read_cstr, read_ptr, resolve_rip_rel32,
    PeImageBounds,
};
pub use types::{Any, Bool, Entity, Hash, Object, Ped, ScrVector3, Vector3, Vehicle, VhPad};
