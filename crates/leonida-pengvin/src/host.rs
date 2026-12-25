//! `leonida_probe::RuntimeHost` implementation backed by PengVIn ABI v1.8 `HostApi`.

use crate::abi::{
    HostHandle, MemoryRegion, MEM_COMMIT, PAGE_GUARD, PAGE_NOACCESS, PAGE_READABLE_MASK,
};
use leonida_probe::RuntimeHost;

#[derive(Clone, Copy)]
pub struct PengvinHost {
    handle: HostHandle,
}

impl PengvinHost {
    pub fn new(handle: HostHandle) -> Self {
        Self { handle }
    }

    pub fn handle(&self) -> HostHandle {
        self.handle
    }
}

impl RuntimeHost for PengvinHost {
    fn game_base(&self) -> usize {
        self.handle.title_base()
    }

    fn game_version(&self) -> u32 {
        self.handle.title_timestamp()
    }

    fn query_readable_region(&self, addr: usize) -> Option<(usize, usize)> {
        if addr < 0x1_0000 {
            return None;
        }
        let raw = self.handle.raw();
        if self.handle.has_regions() {
            let mut region = MemoryRegion {
                size: MemoryRegion::SIZE_V1_6,
                ..Default::default()
            };
            let ok = unsafe { (raw.regions.query)(raw.regions.ctx, addr, &mut region) };
            if !ok {
                return None;
            }
            let committed = (region.state & MEM_COMMIT) != 0;
            let guarded = (region.protect & (PAGE_GUARD | PAGE_NOACCESS)) != 0;
            let readable = (region.protect & PAGE_READABLE_MASK) != 0;
            if !committed || guarded || !readable || region.region_size == 0 {
                return None;
            }
            let end = region.base.saturating_add(region.region_size as usize);
            if addr < region.base || addr >= end {
                return None;
            }
            return Some((region.base, end));
        }

        if (raw.memory.is_readable)(addr, 1) {
            let page = addr & !0xFFF;
            return Some((page, page.saturating_add(0x1000)));
        }
        None
    }

    unsafe fn read_bytes_raw(&self, addr: usize, dst: &mut [u8]) -> bool {
        if dst.is_empty() {
            return true;
        }
        let raw = self.handle.raw();
        (raw.memory.read)(addr, dst.as_mut_ptr(), dst.len())
    }

    fn native_exists(&self, hash: u64) -> bool {
        let raw = self.handle.raw();
        (raw.natives.exists)(hash)
    }

    unsafe fn invoke_native(&self, hash: u64, args: &[u64], results: &mut [u64]) -> usize {
        let raw = self.handle.raw();
        if !(raw.natives.on_script_thread)() {
            return 0;
        }
        let ok = (raw.natives.invoke)(
            hash,
            args.as_ptr(),
            args.len(),
            results.as_mut_ptr(),
            results.len(),
        );
        if ok {
            results.len().max(1)
        } else {
            0
        }
    }

    unsafe fn call_win64(&self, func_va: usize, args: &[u64]) -> Option<u64> {
        if func_va == 0 || args.len() > 8 {
            return None;
        }
        let raw = self.handle.raw();
        let mut rax = 0u64;
        let mut signal = 0u32;
        let ok = (raw.memory.call_win64)(func_va, args.as_ptr(), args.len(), &mut rax, &mut signal);
        ok.then_some(rax)
    }
}
