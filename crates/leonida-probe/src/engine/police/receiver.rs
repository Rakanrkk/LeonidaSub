use super::{read_copy, read_ptr, Receiver};
use crate::anchors::ResolvedAnchors;
use crate::engine::audio::{SoundSlot, BUCKET_BYTES, MAX_SOUNDS, REQUEST_SLOTS, SOUND_SLOTS};
use crate::host::RuntimeHost;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Reception {
    pub receiver: Receiver,
    pub fe: u32,
    pub pos: u32,
    pub reason: &'static str,
    pub ped_fe: u32,
    pub local_fe: u32,
    pub car_fe: u32,
    pub ped_pos: u32,
    pub car_pos: u32,
    pub stopped: u32,
    pub stale: u32,
    pub muted: u32,
    raw_local_fe: u32,
    other_car: u32,
    far: u32,
    no_listener: u32,
    vehicle: &'static str,
    sample: Option<Sample>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Sample {
    path: &'static str,
    db: u32,
    metres: Option<u32>,
    range: u32,
    flags: Option<u8>,
}

impl Default for Reception {
    fn default() -> Self {
        Self {
            receiver: Receiver::Unavailable,
            reason: "mixer",
            fe: 0,
            pos: 0,
            ped_fe: 0,
            local_fe: 0,
            car_fe: 0,
            ped_pos: 0,
            car_pos: 0,
            stopped: 0,
            stale: 0,
            muted: 0,
            raw_local_fe: 0,
            other_car: 0,
            far: 0,
            no_listener: 0,
            vehicle: "unchecked",
            sample: None,
        }
    }
}

// Audio storage may disappear between region checks and the next instruction.
fn copy(host: &dyn RuntimeHost, address: usize, buf: &mut [u8]) -> Option<()> {
    if !(crate::memory::MIN_USER_ADDR..crate::memory::MAX_USER_ADDR).contains(&address)
        || address
            .checked_add(buf.len())
            .is_none_or(|end| end > crate::memory::MAX_USER_ADDR)
    {
        return None;
    }
    unsafe { host.read_bytes_raw(address, buf) }.then_some(())
}

struct Block<const N: usize>([u8; N]);

impl<const N: usize> Block<N> {
    fn read(host: &dyn RuntimeHost, address: usize) -> Option<Self> {
        let mut bytes = [0; N];
        copy(host, address, &mut bytes)?;
        Some(Self(bytes))
    }
    fn word(&self, offset: usize) -> u16 {
        self.0
            .get(offset..)
            .and_then(|s| s.first_chunk::<2>())
            .copied()
            .map(u16::from_le_bytes)
            .unwrap_or(0)
    }
    fn dword(&self, offset: usize) -> u32 {
        self.0
            .get(offset..)
            .and_then(|s| s.first_chunk::<4>())
            .copied()
            .map(u32::from_le_bytes)
            .unwrap_or(0)
    }
    fn ptr(&self, offset: usize) -> usize {
        self.0
            .get(offset..)
            .and_then(|s| s.first_chunk::<8>())
            .copied()
            .map(usize::from_le_bytes)
            .unwrap_or(0)
    }
}

fn bindings(host: &dyn RuntimeHost, a: &ResolvedAnchors) -> Option<(u32, u32)> {
    let slot = a.g_radio_clock_mgr_slot?;
    let manager = read_ptr(host, slot)?;
    let fe = read_copy::<u16>(host, a.g_scanner_fe?)? as usize;
    let pos = read_copy::<u16>(host, a.g_scanner_pos?)? as usize;
    if manager == 0 || fe == pos || fe.max(pos) > i8::MAX as usize {
        return None;
    }
    let header = Block::<12>::read(host, manager.checked_add(0x14)?)?;
    let table = header.ptr(4);
    if table == 0 || fe.max(pos) >= header.dword(0) as usize {
        return None;
    }
    let bound = |index: usize| {
        let record = Block::<16>::read(host, table.checked_add(index * 0x820 + 0x7d4)?)?;
        let refs = record.dword(12);
        (record.dword(0) as usize == index && refs as usize <= MAX_SOUNDS).then_some(refs)
    };
    let counts = (bound(fe)?, bound(pos)?);
    (read_ptr(host, slot)? == manager).then_some(counts)
}

fn request_flags(host: &dyn RuntimeHost, a: &ResolvedAnchors, handle: SoundSlot) -> Option<u8> {
    let [stride, req_stride, count] = read_copy::<[u32; 3]>(host, a.g_sound_slot_stride?)?;
    let buckets = read_ptr(host, a.g_sound_pool_buckets_slot?)?;
    if buckets == 0 || handle.bucket_id >= count as usize || stride < 0xd6 || req_stride <= 0x63a {
        return None;
    }
    let bucket = buckets.checked_add(handle.bucket_id * BUCKET_BYTES)?;
    let meta = Block::<32>::read(host, bucket.checked_add(0x8aa8)?)?;
    let capacity = meta.word(0) as usize;
    let base = meta.ptr(16);
    if handle.slot >= capacity || capacity > SOUND_SLOTS || base == 0 {
        return None;
    }
    let generation = bucket.checked_add(handle.generation_offset)?;
    let valid = || Some(Block::<4>::read(host, generation)?.dword(0) == handle.generation);
    if !valid()? {
        return None;
    }
    let sound = Block::<0xd6>::read(host, base.checked_add(handle.slot * stride as usize)?)?;
    let index = sound.word(0xd4) as usize;
    let requests = meta.ptr(24);
    let count = meta.word(6) as usize;
    if sound.0[0x7e] as usize != handle.bucket_id
        || requests == 0
        || index >= count
        || count > REQUEST_SLOTS
    {
        return None;
    }
    let flags = Block::<1>::read(
        host,
        requests.checked_add(index * req_stride as usize + 0x63a)?,
    )?
    .0[0];
    valid()?.then_some(flags)
}

fn vehicle(host: &dyn RuntimeHost, a: &ResolvedAnchors, player: usize) -> Option<usize> {
    let tables = a.g_ped_components?;
    let id = Block::<4>::read(host, player.checked_add(0x9c)?)?.dword(0);
    if id & 0x3e0000 != 0x60000 {
        return None;
    }
    let stride = read_copy::<u32>(host, tables)? as usize;
    let indices = read_ptr(host, tables + 0xc)?;
    let data = read_ptr(host, tables + 0x1c)?;
    if indices == 0 || data == 0 || stride <= 0x47 {
        return None;
    }
    let offset = ((id as usize & 0x1ffff) * stride + 0x47) * 2;
    let index = Block::<2>::read(host, indices.checked_add(offset)?)?.word(0);
    if index == u16::MAX {
        return Some(0);
    }
    let component = Block::<16>::read(host, data.checked_add(0x470)?)?;
    let step = component.ptr(8);
    if component.ptr(0) == 0 || step < 0x8a0 {
        return None;
    }
    let entry = component
        .ptr(0)
        .checked_add((index as usize).checked_mul(step)?)?;
    if Block::<1>::read(host, entry.checked_add(0x10)?)?.0[0] & 0x20 == 0 {
        return Some(0);
    }
    Some(Block::<8>::read(host, entry.checked_add(0x898)?)?.ptr(0))
}

fn listener_distance_sq(host: &dyn RuntimeHost, a: &ResolvedAnchors, owner: usize) -> Option<f32> {
    let table = a.g_scanner_listeners?;
    let p = Block::<16>::read(host, owner.checked_add(0x70)?)?;
    let xyz = [
        f32::from_bits(p.dword(0)) + 32.0 * p.word(12) as i16 as f32,
        f32::from_bits(p.dword(4)) + 32.0 * p.word(14) as i16 as f32,
        f32::from_bits(p.dword(8)),
    ];
    let mut best = f32::INFINITY;
    for i in 0..2 {
        let base = table.checked_add(0x30 + i * 0x10b0)?;
        let weight = read_copy::<f32>(host, base.checked_add(0x1080)?)?;
        if !weight.is_finite() || weight <= 1e-5 {
            continue;
        }
        let count = read_copy::<u32>(host, base + 0x280)? as usize;
        if count > (0x280 - 0x160) / 0x90 {
            return None;
        }
        for n in 0..count {
            let point = read_copy::<[f32; 3]>(host, base + 0x1a0 + n * 0x90)?;
            best = best.min((0..3).map(|j| (point[j] - xyz[j]).powi(2)).sum());
        }
    }
    best.is_finite().then_some(best)
}

struct Listener {
    player: usize,
    vehicle: Option<usize>,
}

impl Reception {
    pub(super) fn diagnostics(&self) -> String {
        let mut s = format!(
            "[M3_RX] fe={} pos={} reason={} vehicle={} car_fe={} other_car={} ped_fe={} local_fe={} raw_local_fe={} car_pos={} ped_pos={} stale={} stopped={} inactive={} far={} no_listener={}",
            self.fe, self.pos, self.reason, self.vehicle, self.car_fe, self.other_car,
            self.ped_fe, self.local_fe, self.raw_local_fe, self.car_pos, self.ped_pos,
            self.stale, self.stopped, self.muted, self.far, self.no_listener
        );
        if let Some(sample) = self.sample {
            use std::fmt::Write;
            let metres = sample.metres.map_or_else(|| "?".into(), |d| d.to_string());
            let flags = sample
                .flags
                .map_or_else(|| "?".into(), |f| format!("{f:02X}"));
            let _ = write!(
                s,
                " path={} db={:.1} listener_m={metres} max_m={:.1} request={flags}",
                sample.path,
                f32::from_bits(sample.db),
                f32::from_bits(sample.range)
            );
        }
        s
    }

    fn member(
        &mut self,
        host: &dyn RuntimeHost,
        a: &ResolvedAnchors,
        address: usize,
        car: bool,
        listener: &Listener,
    ) -> Option<()> {
        let entry = Block::<0x90>::read(host, address)?;
        let owner = entry.ptr(0x70);
        let settings = entry.ptr(0x88);
        let control = entry.ptr(0x48);
        for (front, count, offset) in [(true, self.fe, 0x80), (false, self.pos, 0x78)] {
            if count == 0 {
                continue;
            }
            let Some(handle) = SoundSlot::decode(entry.ptr(offset) as u64) else {
                continue;
            };
            let local = owner != 0 && owner == listener.player;
            self.raw_local_fe += u32::from(!car && front && local);
            if owner == 0
                || entry.ptr(0x40) == 0
                || control == 0
                || settings == 0
                || Block::<1>::read(host, control.checked_add(0x1e)?)?.0[0] & 8 == 0
            {
                self.muted += 1;
                continue;
            }
            let params = Block::<0x18>::read(host, settings)?;
            let db = f32::from_bits(params.dword(4));
            let flags = request_flags(host, a, handle);
            let path = match (car, front) {
                (true, true) => "vehicle_fe",
                (true, false) => "vehicle_pos",
                (false, true) => "ped_fe",
                (false, false) => "ped_pos",
            };
            let distance_sq = listener_distance_sq(host, a, owner);
            let range = f32::from_bits(params.dword(0x14));
            if self.sample.is_none() || !front {
                self.sample = Some(Sample {
                    path,
                    db: db.to_bits(),
                    flags,
                    metres: distance_sq.map(|sq| sq.sqrt().round() as u32),
                    range: params.dword(0x14),
                });
            }
            if !(db > -300.0 && db <= 24.0) {
                self.muted += 1;
                continue;
            }
            let Some(flags) = flags else {
                self.stale += 1;
                continue;
            };
            if flags & 0x25 != 1 {
                self.stopped += 1;
                continue;
            }
            if !front {
                let Some(distance) = distance_sq else {
                    self.no_listener += 1;
                    continue;
                };
                if !range.is_finite() || range <= 0.0 || distance > range * range {
                    self.far += 1;
                    continue;
                }
            }
            match (car, front) {
                (true, true) if listener.vehicle == Some(owner) => self.car_fe += 1,
                (true, true) => self.other_car += 1,
                (true, false) => self.car_pos += 1,
                (false, true) => {
                    self.ped_fe += 1;
                    self.local_fe += u32::from(local);
                }
                (false, false) if !local => self.ped_pos += 1,
                _ => self.muted += 1,
            }
        }
        Some(())
    }

    fn pool(
        &mut self,
        host: &dyn RuntimeHost,
        a: &ResolvedAnchors,
        slot: usize,
        car: bool,
        listener: &Listener,
    ) -> Option<()> {
        let pool = read_ptr(host, slot)?;
        let header = Block::<0x34>::read(host, pool)?;
        let base = header.ptr(0);
        let flags = header.ptr(0x28);
        let capacity = header.dword(0xc) as usize;
        let mut live = header.dword(0x10) as usize;
        let mask = header.dword(0x30);
        if header.dword(8) != 0xa8
            || mask != 0xffffff
            || live > capacity
            || capacity > mask as usize
        {
            return None;
        }
        if live == 0 {
            return Some(());
        }
        if base == 0 || flags == 0 {
            return None;
        }
        let mut batch = [0; 256];
        for first in (0..capacity).step_by(batch.len() / 4) {
            let bytes = ((capacity - first) * 4).min(batch.len());
            copy(host, flags.checked_add(first * 4)?, &mut batch[..bytes])?;
            for (n, item) in batch[..bytes].as_chunks::<4>().0.iter().enumerate() {
                let bits = u32::from_le_bytes(*item);
                if bits & mask != mask {
                    continue;
                }
                let index = first + n;
                self.member(host, a, base.checked_add(index * 0xa8)?, car, listener)?;
                live -= 1;
                if live == 0 {
                    return (read_ptr(host, slot)? == pool).then_some(());
                }
            }
        }
        None
    }
}

pub(super) fn scanner_receiver(
    host: &dyn RuntimeHost,
    a: &ResolvedAnchors,
    player: usize,
) -> Reception {
    let Some((fe, pos)) = bindings(host, a) else {
        return Reception::default();
    };
    let mut r = Reception {
        fe,
        pos,
        ..Default::default()
    };
    if fe != 0 || pos != 0 {
        let (Some(ped), Some(car)) = (a.g_scanner_ped_pool_slot, a.g_scanner_vehicle_pool_slot)
        else {
            r.reason = "pool_anchor";
            return r;
        };
        let vehicle = if fe == 0 || player == 0 {
            None
        } else {
            vehicle(host, a, player)
        };
        let listener = Listener { player, vehicle };
        r.vehicle = match vehicle {
            Some(0) => "on_foot",
            Some(_) => "occupied",
            None if player == 0 => "no_player",
            None if fe == 0 => "unchecked",
            None => "unavailable",
        };
        if ped == car
            || r.pool(host, a, car, true, &listener).is_none()
            || r.pool(host, a, ped, false, &listener).is_none()
        {
            r.reason = "pool_read";
            return r;
        }
    }
    // A pedestrian frontend or a submix reference alone does not establish a listener.
    (r.receiver, r.reason) = if r.car_fe > 0 {
        (Receiver::Frontend, "vehicle_fe")
    } else if r.car_pos > 0 {
        (Receiver::Positional, "vehicle_pos")
    } else if r.ped_pos > 0 {
        (Receiver::Positional, "ped_pos")
    } else {
        let reason = if fe == 0 && pos == 0 {
            "unbound"
        } else if r.no_listener > 0 {
            "no_listener"
        } else if r.far > 0 {
            "out_of_range"
        } else if r.other_car > 0 && player == 0 {
            "no_player"
        } else if r.other_car > 0 && r.vehicle == "unavailable" {
            "vehicle_unavailable"
        } else if r.other_car > 0 {
            "other_vehicle"
        } else if r.ped_fe > 0 {
            "ped_fe_only"
        } else if r.stopped > 0 {
            "stopping"
        } else if r.stale > 0 {
            "stale"
        } else if r.muted > 0 {
            "inactive"
        } else {
            "no_emitter"
        };
        (Receiver::Silent, reason)
    };
    r
}
