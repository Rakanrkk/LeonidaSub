//! Cross-platform GTA VI 4-channel audio probe engine, AOB anchor resolver, and runtime host abstraction.

pub mod anchors;
pub mod engine;
pub mod host;
pub mod memory;
pub mod natives;
pub mod types;

pub use anchors::{FourChannelHealth, ProbeChannelHealth, ResolvedAnchors};
pub use engine::{LiveProbeEngine, ProbeLogger};
pub use host::{call_win64_direct, RuntimeHost};
pub use memory::{
    begin_frame, find_pattern, is_readable, parse_pattern, read_bytes, read_copy, read_cstr,
    read_ptr, resolve_rip_rel32, take_virtual_query_count, take_virtual_query_stats, PeImageBounds,
    ReadableRegionCache,
};
pub use types::{Any, Bool, Entity, Hash, Object, Ped, ScrVector3, Vector3, Vehicle, VhPad};
