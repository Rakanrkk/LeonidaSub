//! Safe read-only memory inspection, PE header bounds parsing, and wildcard AOB scanning
//! backed by `leonida_probe::memory` and Win32 `VirtualQuery` / `ReadProcessMemory`.

use crate::host::{query_readable_region_win32, read_bytes_raw_win32};
use leonida_probe::{call_win64_direct, RuntimeHost};

pub use leonida_probe::memory::{
    begin_frame, find_pattern, parse_pattern, take_virtual_query_count, take_virtual_query_stats,
    PeImageBounds,
};

struct Win32MemoryHost;

impl RuntimeHost for Win32MemoryHost {
    fn game_base(&self) -> usize {
        0
    }

    fn game_version(&self) -> u32 {
        0
    }

    fn query_readable_region(&self, addr: usize) -> Option<(usize, usize)> {
        query_readable_region_win32(addr)
    }

    unsafe fn read_bytes_raw(&self, addr: usize, dst: &mut [u8]) -> bool {
        read_bytes_raw_win32(addr, dst)
    }

    unsafe fn invoke_native(&self, _hash: u64, _args: &[u64], _results: &mut [u64]) -> usize {
        0
    }

    unsafe fn call_win64(&self, func_va: usize, args: &[u64]) -> Option<u64> {
        call_win64_direct(func_va, args)
    }
}

pub fn is_readable(addr: usize, len: usize) -> bool {
    leonida_probe::memory::is_readable(&Win32MemoryHost, addr, len)
}

pub fn read_copy<T: Copy>(addr: usize) -> Option<T> {
    leonida_probe::memory::read_copy(&Win32MemoryHost, addr)
}

#[inline]
pub fn read_ptr(addr: usize) -> Option<usize> {
    leonida_probe::memory::read_ptr(&Win32MemoryHost, addr)
}

pub fn read_bytes(addr: usize, buf: &mut [u8]) -> bool {
    leonida_probe::memory::read_bytes(&Win32MemoryHost, addr, buf)
}

pub fn read_cstr(addr: usize, max_len: usize) -> Option<String> {
    leonida_probe::memory::read_cstr(&Win32MemoryHost, addr, max_len)
}

#[inline]
pub fn resolve_rip_rel32(instr_addr: usize, disp_offset: usize, instr_len: usize) -> Option<usize> {
    leonida_probe::memory::resolve_rip_rel32(&Win32MemoryHost, instr_addr, disp_offset, instr_len)
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::mem::size_of;
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;

    #[test]
    fn null_and_invalid_memory_never_crash() {
        assert!(!is_readable(0, 4));
        assert!(!is_readable(0x1000, 4));
        assert!(!is_readable(0xFFFF_8000_0000_0000, 8));
        assert!(read_copy::<u64>(0).is_none());
        assert!(read_ptr(0).is_none());
        assert!(read_cstr(0, 32).is_none());
    }

    #[test]
    fn local_memory_and_cstr_read() {
        let val: u64 = 0xDEAD_BEEF_CAFE_BABE;
        let addr = &val as *const u64 as usize;
        assert!(is_readable(addr, size_of::<u64>()));
        assert_eq!(read_copy::<u64>(addr), Some(val));

        let s = b"LeonidaSub\0";
        assert_eq!(
            read_cstr(s.as_ptr() as usize, 32).as_deref(),
            Some("LeonidaSub")
        );
    }

    #[test]
    fn pe_bounds_self_module() {
        let hmod = unsafe { GetModuleHandleW(None).expect("current exe module") };
        let bounds =
            PeImageBounds::from_base(&Win32MemoryHost, hmod.0 as usize).expect("PE32+ bounds");
        assert_eq!(bounds.image_base, hmod.0 as usize);
        assert!(bounds.image_size > 0);
        assert!(bounds.text_size > 0);
    }
}
