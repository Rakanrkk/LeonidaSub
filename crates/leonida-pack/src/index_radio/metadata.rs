//! Read three metadata tables from the supported build. Never scan or decode audio.
use crate::update::sha256_hex;
use anyhow::{ensure, Context, Result};
use flate2::bufread::ZlibDecoder;
use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::ops::Range;
use std::path::Path;

pub(super) struct Source {
    pub entry_hash: u32,
    pub duration_ms: u32,
    pub bank: u32,
    pub bank_size: u32,
    pub wave: u32,
}

// The ranges are layout-specific. Verify their combined SHA-256 before interpreting
// offsets, so a different archive cannot silently produce a plausible-looking map.
pub(super) fn read(path: &Path) -> Result<Vec<Source>> {
    const BANKS: Range<usize> = 0x8000..0x2d770;
    const ENTRIES: Range<usize> = 0x74e000..0xaaa250;
    const SOUNDS: Range<usize> = 0xb02000..0x1088180;
    const SHA256: &str = "24e205912092a7bd16757ea9db8fa4363dc04e2900ab363fb18a465a305cf996";
    let mut file = File::open(path).context("open audio.rpf")?;
    let mut bytes = Vec::new();
    for range in [BANKS, ENTRIES, SOUNDS] {
        file.seek(SeekFrom::Start(range.start as u64))?;
        let start = bytes.len();
        bytes.resize(start + range.len(), 0);
        file.read_exact(&mut bytes[start..])
            .context("truncated radio metadata")?;
    }
    ensure!(
        sha256_hex(&bytes) == SHA256,
        "unsupported audio.rpf metadata (expected build 1.0.2.1)"
    );
    let (banks, rest) = bytes.split_at(BANKS.len());
    let (entries, sounds) = rest.split_at(ENTRIES.len());
    let mut bank_data = Vec::new();
    let mut entry_data = Vec::new();
    let mut sound_data = Vec::new();
    unpack(banks, &mut bank_data)?;
    unpack(entries, &mut entry_data)?;
    // Three uncompressed 64 KiB blocks interrupt the compressed sound table.
    let (head, rest) = sounds.split_at(0xcf68e0 - SOUNDS.start);
    let (raw, tail) = rest.split_at(3 * 65536);
    unpack(head, &mut sound_data)?;
    sound_data.extend_from_slice(raw);
    unpack(tail, &mut sound_data)?;
    sources(&bank_data, &entry_data, &sound_data).context("invalid radio catalog")
}

fn unpack(mut input: &[u8], out: &mut Vec<u8>) -> Result<()> {
    while !input.is_empty() {
        let mut decoder = ZlibDecoder::new(input);
        let n = decoder.by_ref().take(65537).read_to_end(out)?;
        let used = decoder.total_in() as usize;
        ensure!(used > 0 && n <= 65536, "invalid radio block");
        input = input
            .get(used.next_multiple_of(16)..)
            .context("truncated radio block")?;
    }
    Ok(())
}

fn word(bytes: &[u8], offset: usize) -> Option<u32> {
    Some(u32::from_le_bytes(*bytes.get(offset..)?.first_chunk()?))
}

// Tables store the element count followed by a fixed-width array.
fn array<'a>(bytes: &mut &'a [u8], width: usize) -> Option<&'a [u8]> {
    let size = (word(bytes, 0)? as usize).checked_mul(width)?;
    let (items, rest) = bytes[4..].split_at_checked(size)?;
    *bytes = rest;
    Some(items)
}

struct Catalog<'a> {
    records: HashMap<u32, &'a [u8]>,
    references: &'a [u8],
}

impl<'a> Catalog<'a> {
    fn parse(bytes: &'a [u8], kind: u32) -> Option<Self> {
        if word(bytes, 0)? != kind {
            return None;
        }
        let mut rest = &bytes[4..];
        let payload = array(&mut rest, 1)?;
        array(&mut rest, 1)?; // names
        array(&mut rest, 1)?; // name offsets
        let mut offsets = Vec::new();
        for row in array(&mut rest, 8)?.as_chunks::<8>().0 {
            offsets.push((word(row, 4)? as usize, word(row, 0)?));
        }
        offsets.sort_unstable();
        offsets.push((payload.len(), 0));
        let mut records = HashMap::with_capacity(offsets.len());
        for pair in offsets.windows(2) {
            let (start, hash) = pair[0];
            records.insert(hash, payload.get(start..pair[1].0)?);
        }
        for _ in 0..3 {
            array(&mut rest, 4)?;
        }
        Some(Self {
            records,
            references: array(&mut rest, 8)?,
        })
    }

    fn follow(&self, record: &[u8], offset: usize) -> Option<u32> {
        let index = word(record, offset)? as usize;
        word(self.references, index.checked_mul(8)?)
    }
}

fn sources(banks: &[u8], entries: &[u8], sounds: &[u8]) -> Option<Vec<Source>> {
    let banks = Catalog::parse(banks, 26)?;
    let table = banks.records.values().find(|b| b.first() == Some(&27))?;
    let mut bank_rows = table.get(8..)?;
    let mut sizes = HashMap::new();
    for row in array(&mut bank_rows, 24)?.as_chunks::<24>().0 {
        sizes.insert(word(row, 0)?, word(row, 4)?);
    }
    let entries = Catalog::parse(entries, 86)?;
    let sounds = Catalog::parse(sounds, 166)?;
    // Only standalone recordings with a single sound and a single wave.
    let mut result = Vec::new();
    for (&entry_hash, entry) in &entries.records {
        if entry.len() != 20 || entry[0] != 15 || word(entry, 8)? != entry_hash {
            continue;
        }
        let Some(sound) = entries
            .follow(entry, 12)
            .and_then(|h| sounds.records.get(&h))
        else {
            continue;
        };
        if sound.len() != 25 || sound[0] != 8 || sound[20] != 1 {
            continue;
        }
        let Some(wave) = sounds
            .follow(sound, 21)
            .and_then(|h| sounds.records.get(&h))
        else {
            continue;
        };
        let offset = match (wave.first(), wave.len()) {
            (Some(12), 13 | 21) => 2,
            (Some(12), 16) => 5,
            _ => continue,
        };
        let bank = word(wave, offset)?;
        if let Some(&bank_size) = sizes.get(&bank) {
            result.push(Source {
                entry_hash,
                bank,
                bank_size,
                wave: word(wave, offset + 4)?,
                duration_ms: word(sound, 15)?,
            });
        }
    }
    Some(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn radio_catalog_follows_reference_indices_and_bounds_checks_lengths() {
        // IDs and payload offsets are deliberately in different orders.
        let words: [u32; 17] = [42, 8, 110, 220, 0, 0, 2, 22, 4, 11, 0, 0, 0, 0, 1, 77, 0];
        let bytes = words
            .into_iter()
            .flat_map(u32::to_le_bytes)
            .collect::<Vec<_>>();
        let catalog = Catalog::parse(&bytes, 42).unwrap();
        assert_eq!(word(catalog.records[&11], 0), Some(110));
        assert_eq!(word(catalog.records[&22], 0), Some(220));
        assert_eq!(catalog.follow(&0u32.to_le_bytes(), 0), Some(77));
        assert_eq!(catalog.follow(&1u32.to_le_bytes(), 0), None);
        assert!(Catalog::parse(&bytes, 99).is_none());
        for n in 0..bytes.len() {
            assert!(Catalog::parse(&bytes[..n], 42).is_none());
        }
    }
}
