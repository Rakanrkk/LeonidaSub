//! Safe read-only memory inspection, PE header bounds parsing, and wildcard AOB scanning.

use core::cell::RefCell;
use core::ffi::c_void;
use core::mem::{size_of, zeroed};
use std::time::Instant;

use windows::Win32::System::Memory::{
    VirtualQuery, MEMORY_BASIC_INFORMATION, MEM_COMMIT, PAGE_EXECUTE_READ, PAGE_EXECUTE_READWRITE,
    PAGE_EXECUTE_WRITECOPY, PAGE_GUARD, PAGE_NOACCESS, PAGE_READONLY, PAGE_READWRITE,
    PAGE_WRITECOPY,
};

const READABLE_PROTECT_MASK: u32 = PAGE_READONLY.0
    | PAGE_READWRITE.0
    | PAGE_WRITECOPY.0
    | PAGE_EXECUTE_READ.0
    | PAGE_EXECUTE_READWRITE.0
    | PAGE_EXECUTE_WRITECOPY.0;

const MRU_REGION_SLOTS: usize = 64;
const REGION_CACHE_SLOTS: usize = 2048;
const REGION_CACHE_MASK: usize = REGION_CACHE_SLOTS - 1;
const NEG_CACHE_SLOTS: usize = 64;
const NEG_CACHE_MASK: usize = NEG_CACHE_SLOTS - 1;
const LARGE_REGION_BYTES: usize = 256 * 1024;
const LARGE_REGION_TTL_MS: u64 = 300_000;
const SMALL_REGION_TTL_MS: u64 = 30_000;
const NEG_CACHE_TTL_MS: u64 = 2_000;
const CLOCK_REFRESH_OPS: u32 = 1024;
const MIN_USER_ADDR: usize = 0x1_0000;
const MAX_USER_ADDR: usize = 0x7FFF_FFFF_0000;

#[derive(Clone, Copy, Default)]
struct CachedRegion {
    base: usize,
    limit: usize,
    expires_ms: u64,
}

#[derive(Clone, Copy, Default)]
struct NegPage {
    page: usize,
    expires_ms: u64,
}

struct ReadableRegionCache {
    epoch: Instant,
    now_ms: u64,
    ops_since_clock: u32,
    mru: [CachedRegion; MRU_REGION_SLOTS],
    mru_next: usize,
    entries: [CachedRegion; REGION_CACHE_SLOTS],
    neg_pages: [NegPage; NEG_CACHE_SLOTS],
    vq_calls: u64,
    vq_total_us: u64,
    vq_max_us: u64,
}

impl ReadableRegionCache {
    fn new() -> Self {
        Self {
            epoch: Instant::now(),
            now_ms: 0,
            ops_since_clock: 0,
            mru: [CachedRegion::default(); MRU_REGION_SLOTS],
            mru_next: 0,
            entries: [CachedRegion::default(); REGION_CACHE_SLOTS],
            neg_pages: [NegPage::default(); NEG_CACHE_SLOTS],
            vq_calls: 0,
            vq_total_us: 0,
            vq_max_us: 0,
        }
    }

    #[inline]
    fn refresh_clock(&mut self) -> u64 {
        self.now_ms = self.epoch.elapsed().as_millis() as u64;
        self.ops_since_clock = 0;
        self.now_ms
    }

    #[inline]
    fn current_ms(&mut self) -> u64 {
        self.ops_since_clock = self.ops_since_clock.wrapping_add(1);
        if self.ops_since_clock >= CLOCK_REFRESH_OPS {
            self.refresh_clock()
        } else {
            self.now_ms
        }
    }

    #[inline]
    fn slot_idx(addr: usize) -> usize {
        ((addr >> 16) ^ (addr >> 24) ^ (addr >> 32)) & REGION_CACHE_MASK
    }

    #[inline]
    fn neg_idx(page: usize) -> usize {
        ((page >> 12) ^ (page >> 20)) & NEG_CACHE_MASK
    }

    #[inline]
    fn lookup(&mut self, addr: usize, end: usize) -> Option<bool> {
        let now = self.current_ms();
        for entry in &self.mru {
            if entry.base != 0 && addr >= entry.base && end <= entry.limit && now < entry.expires_ms
            {
                return Some(true);
            }
        }
        let idx = Self::slot_idx(addr);
        for probe in 0..4 {
            let entry = self.entries[(idx + probe) & REGION_CACHE_MASK];
            if entry.base != 0 && addr >= entry.base && end <= entry.limit && now < entry.expires_ms
            {
                return Some(true);
            }
        }
        let page = addr & !0xFFF;
        let neg = self.neg_pages[Self::neg_idx(page)];
        if neg.page == page && now < neg.expires_ms {
            return Some(false);
        }
        None
    }

    #[inline]
    fn insert_positive(&mut self, addr: usize, base: usize, limit: usize) {
        if base == 0 || limit <= base {
            return;
        }
        let now = self.refresh_clock();
        let ttl = if limit - base >= LARGE_REGION_BYTES {
            LARGE_REGION_TTL_MS
        } else {
            SMALL_REGION_TTL_MS
        };
        let rec = CachedRegion {
            base,
            limit,
            expires_ms: now.saturating_add(ttl),
        };
        let idx = Self::slot_idx(addr);
        let mut target = idx;
        for probe in 0..4 {
            let slot = (idx + probe) & REGION_CACHE_MASK;
            let cur = self.entries[slot];
            if cur.base == 0 || cur.base == base || now >= cur.expires_ms {
                target = slot;
                break;
            }
        }
        self.entries[target] = rec;
        for entry in &mut self.mru {
            if entry.base == base && entry.limit == limit {
                entry.expires_ms = rec.expires_ms;
                return;
            }
        }
        self.mru[self.mru_next] = rec;
        self.mru_next = (self.mru_next + 1) % MRU_REGION_SLOTS;
    }

    #[inline]
    fn insert_negative(&mut self, addr: usize) {
        let now = self.refresh_clock();
        let page = addr & !0xFFF;
        self.neg_pages[Self::neg_idx(page)] = NegPage {
            page,
            expires_ms: now.saturating_add(NEG_CACHE_TTL_MS),
        };
    }

    #[inline]
    fn record_vq(&mut self, elapsed_us: u64) {
        self.vq_calls += 1;
        self.vq_total_us += elapsed_us;
        if elapsed_us > self.vq_max_us {
            self.vq_max_us = elapsed_us;
        }
    }
}

thread_local! {
    static REGION_CACHE: RefCell<ReadableRegionCache> = RefCell::new(ReadableRegionCache::new());
}

/// Update the thread-local cache timestamp once per frame so hot `is_readable` calls avoid `Instant::now()`.
pub fn begin_frame() {
    REGION_CACHE.with(|c| {
        c.borrow_mut().refresh_clock();
    });
}

/// Read and reset the thread-local `VirtualQuery` kernel syscall counter for profiling.
pub fn take_virtual_query_count() -> u64 {
    take_virtual_query_stats().0
}

/// Read and reset `(calls, total_us, max_us)` for `VirtualQuery` syscalls on this thread.
pub fn take_virtual_query_stats() -> (u64, u64, u64) {
    REGION_CACHE.with(|c| {
        let mut cache = c.borrow_mut();
        let stats = (cache.vq_calls, cache.vq_total_us, cache.vq_max_us);
        cache.vq_calls = 0;
        cache.vq_total_us = 0;
        cache.vq_max_us = 0;
        stats
    })
}

/// Check whether `[addr, addr + len)` is committed and readable according to `VirtualQuery`,
/// accelerated by a per-slot expiring thread-local region cache so hot loops avoid Windows's
/// per-process VAD lock on 100+ GB virtual-memory processes.
pub fn is_readable(addr: usize, len: usize) -> bool {
    if !(MIN_USER_ADDR..MAX_USER_ADDR).contains(&addr) || len == 0 {
        return false;
    }
    let Some(end) = addr.checked_add(len) else {
        return false;
    };
    if end > MAX_USER_ADDR {
        return false;
    }

    if let Some(hit) = REGION_CACHE.with(|c| c.borrow_mut().lookup(addr, end)) {
        return hit;
    }

    let mut cur = addr;
    while cur < end {
        let mut mbi: MEMORY_BASIC_INFORMATION = unsafe { zeroed() };
        let t0 = Instant::now();
        let queried = unsafe {
            VirtualQuery(
                Some(cur as *const c_void),
                &mut mbi,
                size_of::<MEMORY_BASIC_INFORMATION>(),
            )
        };
        let elapsed_us = t0.elapsed().as_micros() as u64;
        REGION_CACHE.with(|c| c.borrow_mut().record_vq(elapsed_us));
        if queried == 0 {
            REGION_CACHE.with(|c| c.borrow_mut().insert_negative(cur));
            return false;
        }
        if mbi.State != MEM_COMMIT {
            REGION_CACHE.with(|c| c.borrow_mut().insert_negative(cur));
            return false;
        }
        let prot = mbi.Protect.0;
        if (prot & PAGE_NOACCESS.0) != 0 || (prot & PAGE_GUARD.0) != 0 {
            REGION_CACHE.with(|c| c.borrow_mut().insert_negative(cur));
            return false;
        }
        if (prot & READABLE_PROTECT_MASK) == 0 {
            REGION_CACHE.with(|c| c.borrow_mut().insert_negative(cur));
            return false;
        }

        let region_base = mbi.BaseAddress as usize;
        let region_end = region_base.saturating_add(mbi.RegionSize);
        if region_end <= cur {
            REGION_CACHE.with(|c| c.borrow_mut().insert_negative(cur));
            return false;
        }
        REGION_CACHE.with(|c| c.borrow_mut().insert_positive(cur, region_base, region_end));
        cur = region_end;
    }
    true
}

/// Safely copy a `Copy` value from `addr` after `VirtualQuery` validation.
pub fn read_copy<T: Copy>(addr: usize) -> Option<T> {
    let len = size_of::<T>();
    if !is_readable(addr, len) {
        return None;
    }
    Some(unsafe { core::ptr::read_unaligned(addr as *const T) })
}

/// Safely read a pointer-sized integer from `addr`.
#[inline]
pub fn read_ptr(addr: usize) -> Option<usize> {
    read_copy::<usize>(addr)
}

/// Safely copy bytes from `addr` into `buf`.
pub fn read_bytes(addr: usize, buf: &mut [u8]) -> bool {
    if buf.is_empty() {
        return true;
    }
    if !is_readable(addr, buf.len()) {
        return false;
    }
    unsafe {
        core::ptr::copy_nonoverlapping(addr as *const u8, buf.as_mut_ptr(), buf.len());
    }
    true
}

/// Safely read a NUL-terminated C string up to `max_len` bytes.
pub fn read_cstr(addr: usize, max_len: usize) -> Option<String> {
    if addr == 0 || max_len == 0 {
        return None;
    }
    let mut bytes = Vec::with_capacity(max_len.min(256));
    for i in 0..max_len {
        let b = read_copy::<u8>(addr + i)?;
        if b == 0 {
            return Some(String::from_utf8_lossy(&bytes).into_owned());
        }
        bytes.push(b);
    }
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

/// Parsed PE64 image and `.text` section bounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PeImageBounds {
    pub image_base: usize,
    pub image_size: usize,
    pub text_start: usize,
    pub text_size: usize,
}

impl PeImageBounds {
    /// Parse PE32+ headers from a mapped module base address.
    pub fn from_base(base: usize) -> Option<Self> {
        let dos_magic = read_copy::<u16>(base)?;
        if dos_magic != 0x5A4D {
            return None;
        }
        let e_lfanew = read_copy::<i32>(base + 0x3C)?;
        if e_lfanew <= 0 {
            return None;
        }
        let nt = base.checked_add(e_lfanew as usize)?;
        let nt_sig = read_copy::<u32>(nt)?;
        if nt_sig != 0x0000_4550 {
            return None;
        }

        let num_sections = read_copy::<u16>(nt + 6)? as usize;
        let opt_size = read_copy::<u16>(nt + 20)? as usize;
        let opt_magic = read_copy::<u16>(nt + 24)?;
        if opt_magic != 0x020B {
            // Require PE32+ (64-bit).
            return None;
        }
        let image_size = read_copy::<u32>(nt + 24 + 56)? as usize;
        let sec_table = nt + 24 + opt_size;

        let mut text_start = base;
        let mut text_size = image_size;
        for i in 0..num_sections {
            let sec = sec_table + i * 40;
            let mut name = [0u8; 8];
            if !read_bytes(sec, &mut name) {
                break;
            }
            if &name[..5] == b".text" {
                let vsize = read_copy::<u32>(sec + 8)? as usize;
                let rva = read_copy::<u32>(sec + 12)? as usize;
                text_start = base + rva;
                text_size = vsize;
                break;
            }
        }

        Some(Self {
            image_base: base,
            image_size,
            text_start,
            text_size,
        })
    }

    /// Return a byte slice over `.text` if the entire section is readable.
    ///
    /// # Safety
    /// Caller must ensure the target module remains mapped for `'a`.
    pub unsafe fn text_slice<'a>(&self) -> Option<&'a [u8]> {
        if !is_readable(self.text_start, self.text_size) {
            return None;
        }
        Some(core::slice::from_raw_parts(
            self.text_start as *const u8,
            self.text_size,
        ))
    }
}

/// Parse an IDA-style wildcard pattern like `"48 8B 05 ? ? ? ?"`.
pub fn parse_pattern(pattern: &str) -> Option<Vec<Option<u8>>> {
    let mut out = Vec::new();
    for tok in pattern.split_whitespace() {
        if tok == "?" || tok == "??" {
            out.push(None);
        } else {
            let byte = u8::from_str_radix(tok, 16).ok()?;
            out.push(Some(byte));
        }
    }
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

/// Find the first offset in `haystack` matching `pattern` (e.g. `"48 8B 05 ? ? ? ?"`).
pub fn find_pattern(haystack: &[u8], pattern: &str) -> Option<usize> {
    let pat = parse_pattern(pattern)?;
    if pat.len() > haystack.len() {
        return None;
    }
    haystack.windows(pat.len()).position(|w| {
        w.iter()
            .zip(pat.iter())
            .all(|(&b, &p)| p.is_none_or(|v| b == v))
    })
}

/// Resolve an x86-64 RIP-relative `rel32` displacement.
///
/// `target = instr_addr + instr_len + *(i32*)(instr_addr + disp_offset)`
#[inline]
pub fn resolve_rip_rel32(instr_addr: usize, disp_offset: usize, instr_len: usize) -> Option<usize> {
    let disp = read_copy::<i32>(instr_addr.checked_add(disp_offset)?)?;
    let next_ip = instr_addr.checked_add(instr_len)?;
    next_ip.checked_add_signed(disp as isize)
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;

    #[test]
    fn null_and_invalid_memory_never_crash() {
        assert!(!is_readable(0, 4));
        assert!(!is_readable(0x1000, 4));
        assert!(!is_readable(0xFFFF_8000_0000_0000, 8));
        assert!(!is_readable(MAX_USER_ADDR - 4, 8));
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
    fn pattern_matching_and_rip_rel32() {
        let buf = [0x90u8, 0x48, 0x8B, 0x05, 0x10, 0x00, 0x00, 0x00, 0xC3];
        let off = find_pattern(&buf, "48 8B 05 ? ? ? ?").expect("pattern match");
        assert_eq!(off, 1);

        let instr_addr = buf.as_ptr() as usize + off;
        let resolved = resolve_rip_rel32(instr_addr, 3, 7).expect("rip rel32");
        assert_eq!(resolved, instr_addr + 7 + 0x10);
    }

    #[test]
    fn region_cache_eliminates_repeated_virtual_queries_and_caches_negatives() {
        let val: u64 = 0x1234_5678_9ABC_DEF0;
        let addr = &val as *const u64 as usize;
        begin_frame();
        let _ = take_virtual_query_stats();

        assert!(is_readable(addr, size_of::<u64>()));
        let (first_calls, _, _) = take_virtual_query_stats();
        assert!(first_calls <= 1);

        for _ in 0..100 {
            assert!(is_readable(addr, size_of::<u64>()));
        }
        let (cached_calls, _, _) = take_virtual_query_stats();
        assert_eq!(cached_calls, 0);

        // High unmapped user-space address should hit negative cache on repeat queries.
        let unmapped = 0x7000_1234_5000usize;
        assert!(!is_readable(unmapped, 8));
        let _ = take_virtual_query_stats();
        for _ in 0..100 {
            assert!(!is_readable(unmapped, 8));
        }
        let (neg_calls, _, _) = take_virtual_query_stats();
        assert_eq!(neg_calls, 0);
    }

    #[test]
    fn pe_bounds_self_module() {
        let hmod = unsafe { GetModuleHandleW(None).expect("current exe module") };
        let bounds = PeImageBounds::from_base(hmod.0 as usize).expect("PE32+ bounds");
        assert_eq!(bounds.image_base, hmod.0 as usize);
        assert!(bounds.image_size > 0);
        assert!(bounds.text_size > 0);
    }
}
