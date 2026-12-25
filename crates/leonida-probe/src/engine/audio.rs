use super::{is_readable, read_copy, read_ptr, LiveProbeEngine};
use crate::anchors::ResolvedAnchors;
use crate::host::RuntimeHost;

pub(super) const BUCKET_BYTES: usize = 0x8AD0;
const GENERATIONS: usize = 0x6208;
const LIVE_GENERATIONS: usize = 0x7608;
pub(super) const SOUND_SLOTS: usize = (LIVE_GENERATIONS - GENERATIONS) / 4;
pub(super) const MAX_SOUNDS: usize = SOUND_SLOTS * 0xF;
pub(super) const REQUEST_SLOTS: usize = (GENERATIONS - 0x60A0) / 2;

pub(super) struct SoundSlot {
    pub bucket_id: usize,
    pub slot: usize,
    pub generation: u32,
    pub generation_offset: usize,
}

impl SoundSlot {
    pub(super) fn decode(handle: u64) -> Option<Self> {
        let generation = handle as u32;
        let slot = (handle >> 32) as usize & 0x7FF;
        let bucket_id = (handle >> 48) as usize & 0xF;
        let table = if handle & (1 << 52) != 0 {
            LIVE_GENERATIONS
        } else {
            GENERATIONS
        };
        (generation != 0 && slot < SOUND_SLOTS && bucket_id != 0xF).then_some(Self {
            bucket_id,
            slot,
            generation,
            generation_offset: table + slot * 4,
        })
    }
}

pub(super) struct SpeechSound {
    pub handle: u64,
    pub address: usize,
    pub wave: u32,
    pub container: u32,
    pub elapsed_ms: u32,
    pub duration_ms: u32,
}

impl LiveProbeEngine {
    pub(super) fn speech_sounds<'a>(
        &'a self,
        host: &'a dyn RuntimeHost,
        player: usize,
    ) -> impl Iterator<Item = (usize, SpeechSound)> + 'a {
        [0x1C8, 0x08, 0x10].into_iter().filter_map(move |offset| {
            let slot = player.checked_add(offset)?;
            let handle = read_copy::<u64>(host, slot)?;
            Some((
                slot,
                Self::resolve_speech_handle(host, &self.anchors, handle)?,
            ))
        })
    }

    pub(super) fn resolve_speech_handle(
        host: &dyn RuntimeHost,
        anchors: &ResolvedAnchors,
        handle: u64,
    ) -> Option<SpeechSound> {
        let SoundSlot {
            generation,
            slot,
            bucket_id,
            generation_offset,
        } = SoundSlot::decode(handle)?;

        let stride_addr = anchors.g_sound_slot_stride?;
        let [stride, request_stride, count] = read_copy::<[u32; 3]>(host, stride_addr)?;
        let buckets = read_ptr(host, anchors.g_sound_pool_buckets_slot?)?;
        if buckets == 0 || bucket_id >= count as usize || stride < 0x130 {
            return None;
        }
        let bucket = buckets.checked_add(bucket_id * BUCKET_BYTES)?;
        if !is_readable(host, bucket, BUCKET_BYTES) {
            return None;
        }
        let capacity = read_copy::<u16>(host, bucket + 0x8AA8)? as usize;
        if slot >= capacity || capacity > SOUND_SLOTS {
            return None;
        }

        let generation_addr = bucket + generation_offset;
        if read_copy::<u32>(host, generation_addr)? != generation {
            return None;
        }
        let base = read_ptr(host, bucket + 0x8AB8)?;
        let address = base.checked_add(slot * stride as usize)?;
        if base == 0
            || !is_readable(host, address, 0x130)
            || read_ptr(host, address)? != anchors.vt_speech_sound?
            || read_copy::<u8>(host, address + 0xFE)? & 3 != 2
        {
            return None;
        }

        let request = read_copy::<u16>(host, address + 0x128)? as usize;
        let request_count = read_copy::<u16>(host, bucket + 0x8AAE)? as usize;
        let requests = read_ptr(host, bucket + 0x8AC0)?;
        let (wave, container) = if requests != 0
            && request < request_count
            && request_count <= REQUEST_SLOTS
            && request_stride >= 12
        {
            let payload = requests.checked_add(request * request_stride as usize)?;
            let [wave, _, container] = read_copy::<[u32; 3]>(host, payload)?;
            (wave, container)
        } else {
            (0, 0)
        };
        let [elapsed_ms, duration_ms] = read_copy::<[u32; 2]>(host, address + 0x114)?;
        (read_copy::<u32>(host, generation_addr)? == generation).then_some(SpeechSound {
            handle,
            address,
            wave,
            container,
            elapsed_ms,
            duration_ms,
        })
    }
}
