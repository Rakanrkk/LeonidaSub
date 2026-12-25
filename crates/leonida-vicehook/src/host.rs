//! Windows `RuntimeHost` implementation backed by `ViceHook`, `VirtualQuery`, and `ReadProcessMemory`.

use crate::abi::ViceHook;
use core::ffi::c_void;
use core::mem::{size_of, zeroed};
use leonida_probe::{call_win64_direct, RuntimeHost};
use windows::Win32::System::Diagnostics::Debug::ReadProcessMemory;
use windows::Win32::System::Memory::{
    VirtualQuery, MEMORY_BASIC_INFORMATION, MEM_COMMIT, PAGE_EXECUTE_READ, PAGE_EXECUTE_READWRITE,
    PAGE_EXECUTE_WRITECOPY, PAGE_GUARD, PAGE_NOACCESS, PAGE_READONLY, PAGE_READWRITE,
    PAGE_WRITECOPY,
};
use windows::Win32::System::Threading::GetCurrentProcess;

const READABLE_PROTECT_MASK: u32 = PAGE_READONLY.0
    | PAGE_READWRITE.0
    | PAGE_WRITECOPY.0
    | PAGE_EXECUTE_READ.0
    | PAGE_EXECUTE_READWRITE.0
    | PAGE_EXECUTE_WRITECOPY.0;

pub(crate) fn query_readable_region_win32(addr: usize) -> Option<(usize, usize)> {
    let mut mbi: MEMORY_BASIC_INFORMATION = unsafe { zeroed() };
    let queried = unsafe {
        VirtualQuery(
            Some(addr as *const c_void),
            &mut mbi,
            size_of::<MEMORY_BASIC_INFORMATION>(),
        )
    };
    if queried == 0 || mbi.State != MEM_COMMIT {
        return None;
    }
    let prot = mbi.Protect.0;
    if (prot & PAGE_NOACCESS.0) != 0
        || (prot & PAGE_GUARD.0) != 0
        || (prot & READABLE_PROTECT_MASK) == 0
    {
        return None;
    }
    let base = mbi.BaseAddress as usize;
    let end = base.saturating_add(mbi.RegionSize);
    (end > addr).then_some((base, end))
}

pub(crate) unsafe fn read_bytes_raw_win32(addr: usize, dst: &mut [u8]) -> bool {
    if dst.is_empty() {
        return true;
    }
    let mut copied = 0;
    ReadProcessMemory(
        GetCurrentProcess(),
        addr as *const c_void,
        dst.as_mut_ptr().cast(),
        dst.len(),
        Some(&mut copied),
    )
    .is_ok()
        && copied == dst.len()
}

/// Windows `RuntimeHost` bridging `leonida-probe` to a live `ViceHook` instance.
pub struct ViceHookHost<'a>(pub &'a ViceHook);

impl<'a> ViceHookHost<'a> {
    pub fn new(vh: &'a ViceHook) -> Self {
        Self(vh)
    }
}

impl RuntimeHost for ViceHookHost<'_> {
    fn game_base(&self) -> usize {
        self.0.game_base()
    }

    fn game_version(&self) -> u32 {
        self.0.game_version()
    }

    fn query_readable_region(&self, addr: usize) -> Option<(usize, usize)> {
        query_readable_region_win32(addr)
    }

    unsafe fn read_bytes_raw(&self, addr: usize, dst: &mut [u8]) -> bool {
        read_bytes_raw_win32(addr, dst)
    }

    fn native_exists(&self, hash: u64) -> bool {
        self.0.native_exists(hash)
    }

    unsafe fn invoke_native(&self, hash: u64, args: &[u64], results: &mut [u64]) -> usize {
        let res = self.0.invoke_native_raw(hash, args);
        if res.is_null() {
            return 0;
        }
        let count = results.len().min(3);
        for (i, slot) in results.iter_mut().take(count).enumerate() {
            *slot = *res.add(i);
        }
        count
    }

    unsafe fn call_win64(&self, func_va: usize, args: &[u64]) -> Option<u64> {
        call_win64_direct(func_va, args)
    }
}
