//! Cross-platform runtime host abstraction for memory inspection, native calls, and Win64 `.text` calls.

/// Host environment bridge implemented by Windows `ViceHookHost`, Linux `PengvinHost`, and test mocks.
pub trait RuntimeHost {
    /// Base virtual address of the loaded game executable.
    fn game_base(&self) -> usize;

    /// Game build/version identifier.
    fn game_version(&self) -> u32;

    /// Query whether `addr` belongs to a committed readable memory region.
    /// Returns `Some((region_base, region_end))` when readable, or `None` otherwise.
    fn query_readable_region(&self, addr: usize) -> Option<(usize, usize)>;

    /// Copy `dst.len()` bytes starting at `addr` into `dst`, returning `true` if all bytes were read.
    ///
    /// # Safety
    /// Implementations must guard against unmapped or concurrently freed memory when reading
    /// volatile game structures.
    unsafe fn read_bytes_raw(&self, addr: usize, dst: &mut [u8]) -> bool;

    /// Return whether a RAGE native `hash` is supported by this host.
    fn native_exists(&self, hash: u64) -> bool {
        let _ = hash;
        true
    }

    /// Invoke a RAGE native by `hash` with `args`, writing return slots into `results`.
    /// Returns the number of `u64` result slots written (`0` if unavailable or failed).
    ///
    /// # Safety
    /// Must be called on the game script thread with valid native arguments.
    unsafe fn invoke_native(&self, hash: u64, args: &[u64], results: &mut [u64]) -> usize;

    /// Call a Win64 ABI game `.text` function at `func_va` with 0..=4 integer/pointer arguments.
    ///
    /// # Safety
    /// `func_va` must point to a valid Win64 function matching the supplied argument count and types.
    unsafe fn call_win64(&self, func_va: usize, args: &[u64]) -> Option<u64>;
}

/// Dispatch a direct in-process Win64 ABI call for 0..=4 integer/pointer arguments.
///
/// # Safety
/// `func_va` must be a valid callable Win64 function pointer in the current address space.
#[cfg(target_arch = "x86_64")]
pub unsafe fn call_win64_direct(func_va: usize, args: &[u64]) -> Option<u64> {
    if func_va == 0 {
        return None;
    }
    match args {
        [] => {
            let f: unsafe extern "win64" fn() -> u64 = core::mem::transmute(func_va);
            Some(f())
        }
        [a0] => {
            let f: unsafe extern "win64" fn(u64) -> u64 = core::mem::transmute(func_va);
            Some(f(*a0))
        }
        [a0, a1] => {
            let f: unsafe extern "win64" fn(u64, u64) -> u64 = core::mem::transmute(func_va);
            Some(f(*a0, *a1))
        }
        [a0, a1, a2] => {
            let f: unsafe extern "win64" fn(u64, u64, u64) -> u64 = core::mem::transmute(func_va);
            Some(f(*a0, *a1, *a2))
        }
        [a0, a1, a2, a3] => {
            let f: unsafe extern "win64" fn(u64, u64, u64, u64) -> u64 =
                core::mem::transmute(func_va);
            Some(f(*a0, *a1, *a2, *a3))
        }
        _ => None,
    }
}

/// Stub on non-x86_64 targets where the Win64 ABI is unavailable; always returns `None`.
///
/// # Safety
/// Matches the `x86_64` signature for cross-platform compilation; does not dereference `func_va`.
#[cfg(not(target_arch = "x86_64"))]
pub unsafe fn call_win64_direct(_func_va: usize, _args: &[u64]) -> Option<u64> {
    None
}

#[cfg(test)]
pub(crate) mod mock {
    use super::RuntimeHost;

    /// Dispatch an in-process `extern "C"` test mock function with 0..=4 integer/pointer arguments.
    pub(crate) unsafe fn call_test_fn(func_va: usize, args: &[u64]) -> Option<u64> {
        if func_va == 0 {
            return None;
        }
        match args {
            [] => {
                let f: unsafe extern "C" fn() -> u64 = core::mem::transmute(func_va);
                Some(f())
            }
            [a0] => {
                let f: unsafe extern "C" fn(u64) -> u64 = core::mem::transmute(func_va);
                Some(f(*a0))
            }
            [a0, a1] => {
                let f: unsafe extern "C" fn(u64, u64) -> u64 = core::mem::transmute(func_va);
                Some(f(*a0, *a1))
            }
            [a0, a1, a2] => {
                let f: unsafe extern "C" fn(u64, u64, u64) -> u64 = core::mem::transmute(func_va);
                Some(f(*a0, *a1, *a2))
            }
            [a0, a1, a2, a3] => {
                let f: unsafe extern "C" fn(u64, u64, u64, u64) -> u64 =
                    core::mem::transmute(func_va);
                Some(f(*a0, *a1, *a2, *a3))
            }
            _ => None,
        }
    }

    /// Permissive in-process host for unit tests operating on local Rust buffers.
    pub struct LocalTestHost {
        pub game_base: usize,
        pub game_version: u32,
        pub live_world_cam: bool,
    }

    impl Default for LocalTestHost {
        fn default() -> Self {
            Self {
                game_base: 0,
                game_version: 0,
                live_world_cam: true,
            }
        }
    }

    impl RuntimeHost for LocalTestHost {
        fn game_base(&self) -> usize {
            self.game_base
        }

        fn game_version(&self) -> u32 {
            self.game_version
        }

        fn query_readable_region(&self, addr: usize) -> Option<(usize, usize)> {
            if !(0x1_0000..0x7FFF_FFFF_0000).contains(&addr) {
                return None;
            }
            let page = addr & !0xFFF;
            Some((page, page.saturating_add(0x1000)))
        }

        unsafe fn read_bytes_raw(&self, addr: usize, dst: &mut [u8]) -> bool {
            if dst.is_empty() {
                return true;
            }
            if !(0x1_0000..0x7FFF_FFFF_0000).contains(&addr) {
                return false;
            }
            core::ptr::copy_nonoverlapping(addr as *const u8, dst.as_mut_ptr(), dst.len());
            true
        }

        unsafe fn invoke_native(&self, hash: u64, _args: &[u64], results: &mut [u64]) -> usize {
            if hash == crate::natives::HASH_IS_GAMEPLAY_CAM_RENDERING && !results.is_empty() {
                results[0] = u64::from(self.live_world_cam);
                return 1;
            }
            0
        }

        unsafe fn call_win64(&self, func_va: usize, args: &[u64]) -> Option<u64> {
            call_test_fn(func_va, args)
        }
    }

    #[test]
    fn call_win64_direct_handles_null_and_arch_contract() {
        assert_eq!(unsafe { super::call_win64_direct(0, &[]) }, None);
        #[cfg(target_arch = "x86_64")]
        {
            extern "win64" fn add2(a: u64, b: u64) -> u64 {
                a + b
            }
            let got = unsafe { super::call_win64_direct(add2 as *const () as usize, &[19, 23]) };
            assert_eq!(got, Some(42));
        }
        #[cfg(not(target_arch = "x86_64"))]
        {
            assert_eq!(unsafe { super::call_win64_direct(0x1000, &[1, 2]) }, None);
        }
    }
}
