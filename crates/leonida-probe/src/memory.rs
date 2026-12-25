//! Cross-platform safe read-only memory inspection, PE64 bounds parsing, and wildcard AOB scanning.

use crate::host::RuntimeHost;
use core::cell::RefCell;
use core::mem::size_of;
use std::time::Instant;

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
pub const MIN_USER_ADDR: usize = 0x1_0000;
pub const MAX_USER_ADDR: usize = 0x7FFF_FFFF_0000;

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

/// 2048-slot 4-way set-associative readable-region cache with 64-entry MRU and negative page cache.
pub struct ReadableRegionCache {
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

impl Default for ReadableRegionCache {
    fn default() -> Self {
        Self::new()
    }
}

impl ReadableRegionCache {
    pub fn new() -> Self {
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
    pub fn refresh_clock(&mut self) -> u64 {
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

    pub fn take_stats(&mut self) -> (u64, u64, u64) {
        let stats = (self.vq_calls, self.vq_total_us, self.vq_max_us);
        self.vq_calls = 0;
        self.vq_total_us = 0;
        self.vq_max_us = 0;
        stats
    }

    pub fn clear(&mut self) {
        self.mru = [CachedRegion::default(); MRU_REGION_SLOTS];
        self.mru_next = 0;
        self.entries = [CachedRegion::default(); REGION_CACHE_SLOTS];
        self.neg_pages = [NegPage::default(); NEG_CACHE_SLOTS];
    }

    pub fn is_readable(&mut self, host: &dyn RuntimeHost, addr: usize, len: usize) -> bool {
        if !(MIN_USER_ADDR..MAX_USER_ADDR).contains(&addr) || len == 0 {
            return false;
        }
        let Some(end) = addr.checked_add(len) else {
            return false;
        };
        if end > MAX_USER_ADDR {
            return false;
        }

        if let Some(hit) = self.lookup(addr, end) {
            return hit;
        }

        let mut cur = addr;
        while cur < end {
            let t0 = Instant::now();
            let region = host.query_readable_region(cur);
            let elapsed_us = t0.elapsed().as_micros() as u64;
            self.record_vq(elapsed_us);

            let Some((region_base, region_end)) = region else {
                self.insert_negative(cur);
                return false;
            };
            if region_end <= cur || region_base > cur {
                self.insert_negative(cur);
                return false;
            }
            self.insert_positive(cur, region_base, region_end);
            cur = region_end;
        }
        true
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

/// Clear the thread-local region cache (useful in tests switching between mock hosts).
pub fn clear_region_cache() {
    REGION_CACHE.with(|c| {
        c.borrow_mut().clear();
    });
}

/// Read and reset the thread-local region-query counter for profiling.
pub fn take_virtual_query_count() -> u64 {
    take_virtual_query_stats().0
}

/// Read and reset `(calls, total_us, max_us)` for region queries on this thread.
pub fn take_virtual_query_stats() -> (u64, u64, u64) {
    REGION_CACHE.with(|c| c.borrow_mut().take_stats())
}

/// Check whether `[addr, addr + len)` is committed and readable according to `host`,
/// accelerated by the thread-local 2048-slot 4-way region cache.
pub fn is_readable(host: &dyn RuntimeHost, addr: usize, len: usize) -> bool {
    REGION_CACHE.with(|c| c.borrow_mut().is_readable(host, addr, len))
}

/// Safely copy a `Copy` value from `addr` after region validation.
pub fn read_copy<T: Copy>(host: &dyn RuntimeHost, addr: usize) -> Option<T> {
    let len = size_of::<T>();
    if !is_readable(host, addr, len) {
        return None;
    }
    let mut val = core::mem::MaybeUninit::<T>::uninit();
    let dst = unsafe { core::slice::from_raw_parts_mut(val.as_mut_ptr().cast::<u8>(), len) };
    if unsafe { host.read_bytes_raw(addr, dst) } {
        Some(unsafe { val.assume_init() })
    } else {
        None
    }
}

/// Safely read a pointer-sized integer from `addr`.
#[inline]
pub fn read_ptr(host: &dyn RuntimeHost, addr: usize) -> Option<usize> {
    read_copy::<usize>(host, addr)
}

/// Safely copy bytes from `addr` into `buf`.
pub fn read_bytes(host: &dyn RuntimeHost, addr: usize, buf: &mut [u8]) -> bool {
    if buf.is_empty() {
        return true;
    }
    if !is_readable(host, addr, buf.len()) {
        return false;
    }
    unsafe { host.read_bytes_raw(addr, buf) }
}

/// Safely read a NUL-terminated C string up to `max_len` bytes.
pub fn read_cstr(host: &dyn RuntimeHost, addr: usize, max_len: usize) -> Option<String> {
    if addr == 0 || max_len == 0 {
        return None;
    }
    let mut bytes = Vec::with_capacity(max_len.min(256));
    for i in 0..max_len {
        let b = read_copy::<u8>(host, addr + i)?;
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
    /// Parse PE32+ headers from a mapped module base address via `host`.
    pub fn from_base(host: &dyn RuntimeHost, base: usize) -> Option<Self> {
        let dos_magic = read_copy::<u16>(host, base)?;
        if dos_magic != 0x5A4D {
            return None;
        }
        let e_lfanew = read_copy::<i32>(host, base + 0x3C)?;
        if e_lfanew <= 0 {
            return None;
        }
        let nt = base.checked_add(e_lfanew as usize)?;
        let nt_sig = read_copy::<u32>(host, nt)?;
        if nt_sig != 0x0000_4550 {
            return None;
        }

        let num_sections = read_copy::<u16>(host, nt + 6)? as usize;
        let opt_size = read_copy::<u16>(host, nt + 20)? as usize;
        let opt_magic = read_copy::<u16>(host, nt + 24)?;
        if opt_magic != 0x020B {
            return None;
        }
        let image_size = read_copy::<u32>(host, nt + 24 + 56)? as usize;
        let sec_table = nt + 24 + opt_size;

        let mut text_start = base;
        let mut text_size = image_size;
        for i in 0..num_sections {
            let sec = sec_table + i * 40;
            let mut name = [0u8; 8];
            if !read_bytes(host, sec, &mut name) {
                break;
            }
            if &name[..5] == b".text" {
                let vsize = read_copy::<u32>(host, sec + 8)? as usize;
                let rva = read_copy::<u32>(host, sec + 12)? as usize;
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

    /// Return a byte slice over `.text` if the entire section is readable in the current address space.
    ///
    /// # Safety
    /// Caller must ensure the target module remains mapped for `'a`.
    pub unsafe fn text_slice<'a>(&self, host: &dyn RuntimeHost) -> Option<&'a [u8]> {
        if !is_readable(host, self.text_start, self.text_size) {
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
pub fn resolve_rip_rel32(
    host: &dyn RuntimeHost,
    instr_addr: usize,
    disp_offset: usize,
    instr_len: usize,
) -> Option<usize> {
    let disp = read_copy::<i32>(host, instr_addr.checked_add(disp_offset)?)?;
    let next_ip = instr_addr.checked_add(instr_len)?;
    next_ip.checked_add_signed(disp as isize)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::mock::LocalTestHost;

    #[test]
    fn null_and_invalid_memory_never_crash() {
        let host = LocalTestHost::default();
        assert!(!is_readable(&host, 0, 4));
        assert!(!is_readable(&host, 0x1000, 4));
        assert!(!is_readable(&host, 0xFFFF_8000_0000_0000, 8));
        assert!(!is_readable(&host, MAX_USER_ADDR - 4, 8));
        assert!(read_copy::<u64>(&host, 0).is_none());
        assert!(read_ptr(&host, 0).is_none());
        assert!(read_cstr(&host, 0, 32).is_none());
    }

    #[test]
    fn local_memory_and_cstr_read() {
        let host = LocalTestHost::default();
        let val: u64 = 0xDEAD_BEEF_CAFE_BABE;
        let addr = &val as *const u64 as usize;
        assert!(is_readable(&host, addr, size_of::<u64>()));
        assert_eq!(read_copy::<u64>(&host, addr), Some(val));

        let s = b"LeonidaSub\0";
        assert_eq!(
            read_cstr(&host, s.as_ptr() as usize, 32).as_deref(),
            Some("LeonidaSub")
        );
    }

    #[test]
    fn pattern_matching_and_rip_rel32() {
        let host = LocalTestHost::default();
        let buf = [0x90u8, 0x48, 0x8B, 0x05, 0x10, 0x00, 0x00, 0x00, 0xC3];
        let off = find_pattern(&buf, "48 8B 05 ? ? ? ?").expect("pattern match");
        assert_eq!(off, 1);

        let instr_addr = buf.as_ptr() as usize + off;
        let resolved = resolve_rip_rel32(&host, instr_addr, 3, 7).expect("rip rel32");
        assert_eq!(resolved, instr_addr + 7 + 0x10);
    }

    #[test]
    fn region_cache_eliminates_repeated_queries() {
        let host = LocalTestHost::default();
        let val: u64 = 0x1234_5678_9ABC_DEF0;
        let addr = &val as *const u64 as usize;
        clear_region_cache();
        begin_frame();
        let _ = take_virtual_query_stats();

        assert!(is_readable(&host, addr, size_of::<u64>()));
        let (first_calls, _, _) = take_virtual_query_stats();
        assert_eq!(first_calls, 1);

        for _ in 0..100 {
            assert!(is_readable(&host, addr, size_of::<u64>()));
        }
        let (cached_calls, _, _) = take_virtual_query_stats();
        assert_eq!(cached_calls, 0);
    }
}
