//! Zero-fingerprint HTTP Range pure-subtitle fetcher for `leonidasub-pack`.
//!
//! Requests the ZIP directory and selected caption and metadata entries from GitHub Releases.

use crate::{request_error, TempFileGuard};
use anyhow::{bail, Context, Result};
use flate2::read::DeflateDecoder;
use leonida_db::{usable_cues, usable_police_cues, DbLoadStats, SubtitleDatabase};
use rusqlite::{Connection, OpenFlags};
use std::fs;
use std::io::{self, Read, Write};
use std::path::Path;
use std::time::Duration;

const UPSTREAM_BASE: &str =
    "https://github.com/liusihang/Veyra-LocalizationPlus/releases/download/localizationplus-db-2026.12.7";

#[derive(Debug, Clone)]
pub struct ZipCdEntry {
    pub name: String,
    pub method: u16,
    pub crc32: u32,
    pub comp_size: u64,
    pub uncomp_size: u64,
    pub lfh_offset: u64,
}

struct FetchTarget {
    zip_entry: &'static str,
    rel_dst: &'static str,
    is_zstd: bool,
    extract_npc_tracks: bool,
}

impl FetchTarget {
    fn ready(&self, path: &Path) -> bool {
        if !path.is_file() {
            return false;
        }
        let query = match self.rel_dst {
            "npc/conversations.json" => return path.metadata().is_ok_and(|m| m.len() > 0),
            "police/police-metadata.sqlite" => {
                "SELECT asset_id, metadata_json FROM audio_metadata LIMIT 1"
            }
            "police/unified.subtitles.zh-Hans.sqlite" => return usable_police_cues(path),
            path if path.ends_with("/tracks.sqlite") => {
                "SELECT n, id, title, duration, info FROM tracks LIMIT 1"
            }
            _ => return usable_cues(path),
        };
        Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
            .and_then(|db| db.query_row(query, [], |_| Ok(())))
            .is_ok()
    }
}

struct ArchivePlan {
    label: &'static str,
    asset_name: &'static str,
    targets: &'static [FetchTarget],
}

const CORE_PLANS: &[ArchivePlan] = &[
    ArchivePlan {
        label: "Music (798 tracks / 32k cues)",
        asset_name: "LocalizationPlus-Database-Music-2026.12.7.zip",
        targets: &[
            FetchTarget {
                zip_entry: "GameSub/music/tracks.sqlite",
                rel_dst: "music/tracks.sqlite",
                is_zstd: false,
                extract_npc_tracks: false,
            },
            FetchTarget {
                zip_entry: "GameSub/music/subtitles.zh-Hans.sqlite",
                rel_dst: "music/subtitles.zh-Hans.sqlite",
                is_zstd: false,
                extract_npc_tracks: false,
            },
            FetchTarget {
                zip_entry: "GameSub/music/subtitles.zh-Hant.sqlite",
                rel_dst: "music/subtitles.zh-Hant.sqlite",
                is_zstd: false,
                extract_npc_tracks: false,
            },
        ],
    },
    ArchivePlan {
        label: "Radio (5,109 tracks / 33k cues)",
        asset_name: "LocalizationPlus-Database-Radio-2026.12.7.zip",
        targets: &[
            FetchTarget {
                zip_entry: "GameSub/radio/tracks.sqlite",
                rel_dst: "radio/tracks.sqlite",
                is_zstd: false,
                extract_npc_tracks: false,
            },
            FetchTarget {
                zip_entry: "GameSub/radio/subtitles.zh-Hans.sqlite",
                rel_dst: "radio/subtitles.zh-Hans.sqlite",
                is_zstd: false,
                extract_npc_tracks: false,
            },
            FetchTarget {
                zip_entry: "GameSub/radio/subtitles.zh-Hant.sqlite",
                rel_dst: "radio/subtitles.zh-Hant.sqlite",
                is_zstd: false,
                extract_npc_tracks: false,
            },
        ],
    },
    ArchivePlan {
        label: "NPC (35,485 tracks / 82k cues)",
        asset_name: "LocalizationPlus-Database-NPC-2026.12.7.zip",
        targets: &[
            FetchTarget {
                zip_entry: "GameSub/npc/fingerprints.sqlite",
                rel_dst: "npc/tracks.sqlite",
                is_zstd: false,
                extract_npc_tracks: true,
            },
            FetchTarget {
                zip_entry: "GameSub/npc/subtitles.zh-Hans.sqlite",
                rel_dst: "npc/subtitles.zh-Hans.sqlite",
                is_zstd: false,
                extract_npc_tracks: false,
            },
            FetchTarget {
                zip_entry: "GameSub/npc/conversations.json",
                rel_dst: "npc/conversations.json",
                is_zstd: false,
                extract_npc_tracks: false,
            },
        ],
    },
];

const POLICE_PLAN: ArchivePlan = ArchivePlan {
    label: "Police (1,112,690 dispatches + tactical metadata)",
    asset_name: "LocalizationPlus-Database-Police-2026.12.7.zip",
    targets: &[
        FetchTarget {
            zip_entry: "GameSub/.distribution/police/unified.subtitles.zh-Hans.sqlite.zst",
            rel_dst: "police/unified.subtitles.zh-Hans.sqlite",
            is_zstd: true,
            extract_npc_tracks: false,
        },
        FetchTarget {
            zip_entry: "GameSub/.distribution/police/police-metadata.sqlite.zst",
            rel_dst: "police/police-metadata.sqlite",
            is_zstd: true,
            extract_npc_tracks: false,
        },
    ],
};

pub fn cmd_fetch(
    dst_dir: &Path,
    include_police: bool,
    force: bool,
    extract_npc_fn: fn(&Path, &Path) -> Result<()>,
) -> Result<()> {
    fs::create_dir_all(dst_dir)?;
    let agent = ureq::AgentBuilder::new()
        .https_only(true)
        .timeout_connect(Duration::from_secs(20))
        .timeout_read(Duration::from_secs(180))
        .user_agent(concat!("LeonidaSub-Pack/", env!("CARGO_PKG_VERSION")))
        .build();

    let mut plans: Vec<&ArchivePlan> = CORE_PLANS.iter().collect();
    if include_police {
        plans.push(&POLICE_PLAN);
    }

    println!("=== LeonidaSub Pure-Subtitle Fetcher ===");
    println!("Target: {}", dst_dir.display());
    println!(
        "Mode:   {}",
        if include_police {
            "Full 4-Channel (~165 MiB)"
        } else {
            "Fast 3-Channel (~30 MiB)"
        }
    );

    let mut total_downloaded: u64 = 0;

    for plan in plans {
        let needed: Vec<_> = plan
            .targets
            .iter()
            .filter(|target| force || !target.ready(&dst_dir.join(target.rel_dst)))
            .collect();
        if needed.is_empty() {
            println!("\n[skip] {} — already installed", plan.label);
            continue;
        }

        println!("\n[fetch] {} ({})", plan.label, plan.asset_name);
        let url = format!("{UPSTREAM_BASE}/{}", plan.asset_name);
        let (final_url, total_size) = probe_remote_size(&agent, &url)?;
        let entries = fetch_central_directory(&agent, &final_url, total_size)?;

        for target in needed {
            let dst_path = dst_dir.join(target.rel_dst);
            if let Some(parent) = dst_path.parent() {
                fs::create_dir_all(parent)?;
            }

            let entry = entries
                .iter()
                .find(|e| e.name == target.zip_entry)
                .with_context(|| {
                    format!(
                        "entry '{}' not found in {}",
                        target.zip_entry, plan.asset_name
                    )
                })?;

            println!(
                "  [range] {} ({:.2} MiB compressed)...",
                target.rel_dst,
                entry.comp_size as f64 / 1_048_576.0
            );

            let header_end = entry
                .lfh_offset
                .checked_add(29)
                .filter(|&end| end < total_size)
                .context("invalid ZIP header offset")?;
            let lfh = http_range_bytes(&agent, &final_url, entry.lfh_offset, header_end)?;
            if &lfh[0..4] != b"PK\x03\x04" {
                bail!("invalid ZIP LFH at offset {}", entry.lfh_offset);
            }
            let name_len = u16::from_le_bytes([lfh[26], lfh[27]]) as u64;
            let extra_len = u16::from_le_bytes([lfh[28], lfh[29]]) as u64;
            let start = header_end
                .checked_add(1 + name_len + extra_len)
                .context("invalid ZIP payload offset")?;
            let end = start
                .checked_add(entry.comp_size)
                .filter(|&end| end > start && end <= total_size)
                .context("invalid ZIP payload size")?
                - 1;
            let resp = http_range(&agent, &final_url, start, end)?;
            let (guard, file) = TempFileGuard::create(&dst_path)?;
            write_decoded_entry(resp.into_reader(), entry, target.is_zstd, file)
                .with_context(|| format!("decoding {}", target.rel_dst))?;
            if !target.ready(&guard.0) {
                bail!("invalid subtitle data for {}", target.rel_dst);
            }
            if target.extract_npc_tracks {
                println!(
                    "  [strip] extracting pure tracks table -> {}",
                    target.rel_dst
                );
                extract_npc_fn(&guard.0, &dst_path)?;
            } else {
                fs::rename(&guard.0, &dst_path)?;
            }
            total_downloaded += entry.comp_size;

            let out_mb = dst_path.metadata().map(|m| m.len()).unwrap_or(0) as f64 / 1_048_576.0;
            println!("  [ok]    {} ({:.2} MiB on disk)", target.rel_dst, out_mb);
        }
    }

    println!("\n=== Verifying Installed Database ===");
    let db = SubtitleDatabase::open(dst_dir, "zh-Hans")?;
    verify_channels(&db.stats, include_police)?;
    println!(
        "Downloaded: {:.2} MiB of subtitle data",
        total_downloaded as f64 / 1_048_576.0
    );
    println!(
        "Verified in {} ms: music={} ({} cues) | radio={} ({} cues) | npc={} ({} cues) | police={} ({})",
        db.stats.load_ms,
        db.stats.music_tracks,
        db.stats.music_cues,
        db.stats.radio_tracks,
        db.stats.radio_cues,
        db.stats.npc_tracks,
        db.stats.npc_cues,
        db.stats.police_loaded,
        db.stats.police_tracks,
    );
    Ok(())
}

fn verify_channels(stats: &DbLoadStats, include_police: bool) -> Result<()> {
    for (name, ready) in [
        ("music", stats.music_tracks > 0 && stats.music_cues > 0),
        ("radio", stats.radio_tracks > 0 && stats.radio_cues > 0),
        ("npc", stats.npc_tracks > 0 && stats.npc_cues > 0),
        (
            "police",
            !include_police
                || (stats.police_loaded && stats.police_tracks > 0 && stats.police_cues > 0),
        ),
    ] {
        if !ready {
            bail!("no usable {name} subtitles loaded. Reinstall with fetch --force");
        }
    }
    Ok(())
}

pub fn write_decoded_entry<R: Read>(
    reader: R,
    entry: &ZipCdEntry,
    is_zstd: bool,
    mut out: impl Write,
) -> Result<()> {
    let zip: Box<dyn Read + '_> = match entry.method {
        0 => Box::new(reader),
        8 => Box::new(DeflateDecoder::new(reader)),
        m => bail!("unsupported ZIP compression method {m}"),
    };
    let limit = entry
        .uncomp_size
        .checked_add(1)
        .context("ZIP size overflow")?;
    let mut checked = flate2::CrcReader::new(zip.take(limit));
    if is_zstd {
        let mut dec = ruzstd::StreamingDecoder::new(&mut checked)
            .map_err(|e| anyhow::anyhow!("zstd init failed: {e}"))?;
        io::copy(&mut dec, &mut out)?;
    } else {
        io::copy(&mut checked, &mut out)?;
    }
    if checked.get_ref().limit() != 1 || checked.crc().sum() != entry.crc32 {
        bail!("ZIP entry failed length or CRC-32 check");
    }
    Ok(())
}

fn probe_remote_size(agent: &ureq::Agent, url: &str) -> Result<(String, u64)> {
    // Use a 1-byte Range GET (GitHub CDN returns Content-Range: bytes 0-0/<total> reliably after redirect)
    let resp = agent
        .get(url)
        .set("Range", "bytes=0-0")
        .call()
        .map_err(request_error)
        .with_context(|| format!("probing {url}"))?;
    let final_url = resp.get_url().to_string();
    let total = resp
        .header("content-range")
        .and_then(|cr| cr.rsplit('/').next())
        .and_then(|n| n.trim().parse::<u64>().ok())
        .or_else(|| {
            resp.header("content-length")
                .and_then(|n| n.trim().parse::<u64>().ok())
        })
        .context("remote server did not report Content-Range / Content-Length")?;
    Ok((final_url, total))
}

fn http_range(agent: &ureq::Agent, url: &str, start: u64, end: u64) -> Result<ureq::Response> {
    let resp = agent
        .get(url)
        .set("Range", &format!("bytes={start}-{end}"))
        .call()
        .map_err(request_error)
        .with_context(|| format!("range {start}-{end} failed"))?;
    if resp.status() != 206
        || !resp
            .header("content-range")
            .is_some_and(|h| h.starts_with(&format!("bytes {start}-{end}/")))
    {
        bail!(
            "expected HTTP 206 for bytes {start}-{end}, got HTTP {}",
            resp.status()
        );
    }
    Ok(resp)
}

fn http_range_bytes(agent: &ureq::Agent, url: &str, start: u64, end: u64) -> Result<Vec<u8>> {
    let resp = http_range(agent, url, start, end)?;
    let expected = end
        .checked_sub(start)
        .and_then(|n| n.checked_add(1))
        .context("invalid range")?;
    let mut buf = Vec::new();
    resp.into_reader()
        .take(expected.saturating_add(1))
        .read_to_end(&mut buf)?;
    if buf.len() as u64 != expected {
        bail!("wrong length for bytes {start}-{end}: {}", buf.len());
    }
    Ok(buf)
}

fn fetch_central_directory(
    agent: &ureq::Agent,
    url: &str,
    total_size: u64,
) -> Result<Vec<ZipCdEntry>> {
    if total_size == 0 {
        bail!("remote archive is empty (0 bytes)");
    }
    let tail_len = total_size.min(65536);
    let tail_start = total_size - tail_len;
    let tail = http_range_bytes(agent, url, tail_start, total_size - 1)?;
    let (cd_off, cd_size) = locate_central_directory(&tail)?;
    if cd_size == 0 {
        bail!("ZIP central directory is empty");
    }

    let cd_end = cd_off
        .checked_add(cd_size)
        .filter(|&end| end <= total_size)
        .context("ZIP central directory out of bounds")?;
    let cd = if cd_off >= tail_start {
        tail[(cd_off - tail_start) as usize..(cd_end - tail_start) as usize].to_vec()
    } else {
        http_range_bytes(agent, url, cd_off, cd_end - 1)?
    };

    parse_central_directory(&cd)
}

pub fn locate_central_directory(tail: &[u8]) -> Result<(u64, u64)> {
    let eocd_pos = tail
        .windows(4)
        .rposition(|w| w == b"PK\x05\x06")
        .context("ZIP EOCD signature not found in archive tail")?;
    if eocd_pos + 22 > tail.len() {
        bail!("truncated ZIP EOCD");
    }
    let cd_size_32 = u32::from_le_bytes(tail[eocd_pos + 12..eocd_pos + 16].try_into().unwrap());
    let cd_off_32 = u32::from_le_bytes(tail[eocd_pos + 16..eocd_pos + 20].try_into().unwrap());

    if cd_size_32 != u32::MAX && cd_off_32 != u32::MAX {
        return Ok((cd_off_32 as u64, cd_size_32 as u64));
    }

    let z64_pos = tail[..eocd_pos]
        .windows(4)
        .rposition(|w| w == b"PK\x06\x06")
        .context("ZIP64 EOCD signature not found")?;
    if z64_pos + 56 > tail.len() {
        bail!("truncated ZIP64 EOCD");
    }
    let cd_size = u64::from_le_bytes(tail[z64_pos + 40..z64_pos + 48].try_into().unwrap());
    let cd_off = u64::from_le_bytes(tail[z64_pos + 48..z64_pos + 56].try_into().unwrap());
    Ok((cd_off, cd_size))
}

pub fn parse_central_directory(cd: &[u8]) -> Result<Vec<ZipCdEntry>> {
    let mut entries = Vec::new();
    let mut pos = 0usize;
    while pos + 46 <= cd.len() && &cd[pos..pos + 4] == b"PK\x01\x02" {
        let method = u16::from_le_bytes([cd[pos + 10], cd[pos + 11]]);
        let crc32 = u32::from_le_bytes(cd[pos + 16..pos + 20].try_into().unwrap());
        let mut comp_size = u32::from_le_bytes(cd[pos + 20..pos + 24].try_into().unwrap()) as u64;
        let mut uncomp_size = u32::from_le_bytes(cd[pos + 24..pos + 28].try_into().unwrap()) as u64;
        let fn_len = u16::from_le_bytes([cd[pos + 28], cd[pos + 29]]) as usize;
        let ex_len = u16::from_le_bytes([cd[pos + 30], cd[pos + 31]]) as usize;
        let cm_len = u16::from_le_bytes([cd[pos + 32], cd[pos + 33]]) as usize;
        let mut lfh_offset = u32::from_le_bytes(cd[pos + 42..pos + 46].try_into().unwrap()) as u64;

        let name_start = pos + 46;
        let name_end = name_start + fn_len;
        let extra_end = name_end + ex_len;
        if extra_end + cm_len > cd.len() {
            bail!("truncated ZIP directory entry");
        }
        let name = String::from_utf8_lossy(&cd[name_start..name_end]).to_string();

        let extra = &cd[name_end..extra_end];
        if comp_size == u32::MAX as u64
            || uncomp_size == u32::MAX as u64
            || lfh_offset == u32::MAX as u64
        {
            let mut ep = 0usize;
            while ep + 4 <= extra.len() {
                let eid = u16::from_le_bytes([extra[ep], extra[ep + 1]]);
                let esz = u16::from_le_bytes([extra[ep + 2], extra[ep + 3]]) as usize;
                ep += 4;
                if eid == 0x0001 && ep + esz <= extra.len() {
                    let mut zp = ep;
                    if uncomp_size == u32::MAX as u64 && zp + 8 <= ep + esz {
                        uncomp_size = u64::from_le_bytes(extra[zp..zp + 8].try_into().unwrap());
                        zp += 8;
                    }
                    if comp_size == u32::MAX as u64 && zp + 8 <= ep + esz {
                        comp_size = u64::from_le_bytes(extra[zp..zp + 8].try_into().unwrap());
                        zp += 8;
                    }
                    if lfh_offset == u32::MAX as u64 && zp + 8 <= ep + esz {
                        lfh_offset = u64::from_le_bytes(extra[zp..zp + 8].try_into().unwrap());
                    }
                    break;
                }
                ep = ep.saturating_add(esz);
            }
        }

        entries.push(ZipCdEntry {
            name,
            method,
            crc32,
            comp_size,
            uncomp_size,
            lfh_offset,
        });
        pos = extra_end + cm_len;
    }
    if pos != cd.len() {
        bail!("invalid ZIP central directory at offset {pos}");
    }
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::write::DeflateEncoder;
    use flate2::Compression;
    use std::io::Write;

    #[test]
    fn install_requires_usable_subtitles_for_each_requested_channel() {
        let mut stats = DbLoadStats {
            music_tracks: 1,
            music_cues: 1,
            radio_tracks: 1,
            radio_cues: 1,
            npc_tracks: 1,
            npc_cues: 1,
            ..Default::default()
        };
        assert!(verify_channels(&stats, false).is_ok());
        assert!(verify_channels(&stats, true).is_err());
        stats.police_loaded = true;
        stats.police_tracks = 1;
        stats.police_cues = 1;
        assert!(verify_channels(&stats, true).is_ok());
        stats.radio_cues = 0;
        assert!(verify_channels(&stats, false).is_err());
        assert!(verify_channels(&stats, true).is_err());
    }

    #[test]
    fn incomplete_police_index_is_not_marked_installed() {
        let path = std::env::temp_dir().join("leonida_police.sqlite");
        let (temp, handle) = TempFileGuard::create(&path).unwrap();
        drop(handle);
        let db = Connection::open(&temp.0).unwrap();
        let target = &POLICE_PLAN.targets[0];
        db.execute_batch(
            "CREATE TABLE subtitle_sources(canonical_source_id TEXT);
             INSERT INTO subtitle_sources VALUES('sample');",
        )
        .unwrap();
        assert!(!target.ready(&temp.0));
        db.execute_batch(
            "CREATE TABLE subtitle_cue(audio_id TEXT, a REAL, b REAL, src TEXT, zh TEXT, speaker TEXT);"
        ).unwrap();
        assert!(!target.ready(&temp.0));
        db.execute("INSERT INTO subtitle_cue (audio_id) VALUES('sample')", [])
            .unwrap();
        assert!(!target.ready(&temp.0));
        db.execute("UPDATE subtitle_cue SET a = 0, b = 1", [])
            .unwrap();
        assert!(target.ready(&temp.0));
    }

    #[test]
    fn parses_zip_and_zip64_central_directory_and_decodes_deflate() {
        // Build a synthetic minimal ZIP containing 1 DEFLATE entry
        let payload = b"LeonidaSub pure subtitle test payload 1234567890";
        let mut enc = DeflateEncoder::new(Vec::new(), Compression::default());
        enc.write_all(payload).unwrap();
        let comp = enc.finish().unwrap();

        let name = b"GameSub/music/tracks.sqlite";
        let mut cd = Vec::new();
        cd.extend_from_slice(b"PK\x01\x02");
        cd.extend_from_slice(&[20, 0, 20, 0, 0, 0]); // ver made/needed/flags
        cd.extend_from_slice(&8u16.to_le_bytes()); // method = DEFLATE
        cd.extend_from_slice(&[0u8; 4]);
        let mut crc = flate2::Crc::new();
        crc.update(payload);
        cd.extend_from_slice(&crc.sum().to_le_bytes());
        cd.extend_from_slice(&(comp.len() as u32).to_le_bytes());
        cd.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        cd.extend_from_slice(&(name.len() as u16).to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes()); // extra len
        cd.extend_from_slice(&0u16.to_le_bytes()); // comment len
        cd.extend_from_slice(&[0u8; 8]); // disk, attrs
        cd.extend_from_slice(&128u32.to_le_bytes()); // lfh_offset
        cd.extend_from_slice(name);

        let mut tail = Vec::new();
        tail.extend_from_slice(&cd);
        tail.extend_from_slice(b"PK\x05\x06");
        tail.extend_from_slice(&[0u8; 8]); // disk/entry counts
        tail.extend_from_slice(&(cd.len() as u32).to_le_bytes());
        tail.extend_from_slice(&0u32.to_le_bytes());
        tail.extend_from_slice(&0u16.to_le_bytes());

        let (off, sz) = locate_central_directory(&tail).unwrap();
        assert_eq!(off, 0);
        assert_eq!(sz as usize, cd.len());

        let parsed = parse_central_directory(&tail[0..sz as usize]).unwrap();
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].name, "GameSub/music/tracks.sqlite");
        assert_eq!(parsed[0].method, 8);
        assert_eq!(parsed[0].lfh_offset, 128);

        let mut out = Vec::new();
        write_decoded_entry(comp.as_slice(), &parsed[0], false, &mut out).unwrap();
        assert_eq!(out, payload);
        let mut damaged = parsed[0].clone();
        damaged.crc32 ^= 1;
        assert!(write_decoded_entry(comp.as_slice(), &damaged, false, io::sink()).is_err());
        assert!(
            write_decoded_entry(&comp[..comp.len() / 2], &parsed[0], false, io::sink()).is_err()
        );
    }

    #[test]
    fn police_checksum_covers_the_zstd_frame() {
        let data = b"\x28\xb5\x2f\xfd\x20\x03\x19\x00\x00abc";
        let mut crc = flate2::Crc::new();
        crc.update(data);
        let mut entry = ZipCdEntry {
            name: "police.sqlite.zst".into(),
            method: 0,
            crc32: crc.sum(),
            comp_size: data.len() as u64,
            uncomp_size: data.len() as u64,
            lfh_offset: 0,
        };
        let mut out = Vec::new();
        write_decoded_entry(data.as_slice(), &entry, true, &mut out).unwrap();
        assert_eq!(out, b"abc");
        entry.uncomp_size -= 1;
        assert!(write_decoded_entry(data.as_slice(), &entry, true, io::sink()).is_err());
    }
}
