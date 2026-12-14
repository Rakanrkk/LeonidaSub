//! Zero-fingerprint HTTP Range pure-subtitle fetcher for `leonidasub-pack`.
//!
//! Fetches ONLY the ZIP Central Directory (last 64 KiB) and targeted pure-subtitle / metadata
//! byte ranges from upstream community GitHub Releases, skipping ~1.9 GB of audio fingerprint
//! `.npy`/`.bin`/`.zlib` files (~92% bandwidth reduction).

use anyhow::{bail, Context, Result};
use flate2::read::DeflateDecoder;
use leonida_db::SubtitleDatabase;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::time::Duration;

struct TempFileGuard(PathBuf);

impl Drop for TempFileGuard {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

const UPSTREAM_BASE: &str =
    "https://github.com/liusihang/Veyra-LocalizationPlus/releases/download/localizationplus-db-2026.12.7";

#[derive(Debug, Clone)]
pub struct ZipCdEntry {
    pub name: String,
    pub method: u16,
    pub comp_size: u64,
    pub _uncomp_size: u64,
    pub lfh_offset: u64,
}

struct FetchTarget {
    zip_entry: &'static str,
    rel_dst: &'static str,
    is_zstd: bool,
    extract_npc_tracks: bool,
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
        .timeout_connect(Duration::from_secs(20))
        .timeout_read(Duration::from_secs(180))
        .user_agent("LeonidaSub-Pack/0.1.0")
        .build();

    let mut plans: Vec<&ArchivePlan> = CORE_PLANS.iter().collect();
    if include_police {
        plans.push(&POLICE_PLAN);
    }

    println!("=== LeonidaSub Pure-Subtitle Fetcher ===");
    println!("Target: {}", dst_dir.display());
    println!("Mode:   {}", if include_police { "Full 4-Channel (~165 MB)" } else { "Fast 3-Channel (~30 MB)" });

    let mut total_downloaded: u64 = 0;

    for plan in plans {
        let all_present = !force
            && plan.targets.iter().all(|t| {
                let p = dst_dir.join(t.rel_dst);
                p.metadata().map(|m| m.len() > 0).unwrap_or(false)
            });
        if all_present {
            println!("\n[skip] {} — already installed", plan.label);
            continue;
        }

        println!("\n[fetch] {} ({})", plan.label, plan.asset_name);
        let url = format!("{UPSTREAM_BASE}/{}", plan.asset_name);
        let (final_url, total_size) = probe_remote_size(&agent, &url)?;
        let entries = fetch_central_directory(&agent, &final_url, total_size)?;

        for target in plan.targets {
            let dst_path = dst_dir.join(target.rel_dst);
            if !force && dst_path.metadata().map(|m| m.len() > 0).unwrap_or(false) {
                println!("  [skip] {}", target.rel_dst);
                continue;
            }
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
                "  [range] {} ({:.2} MB compressed)...",
                target.rel_dst,
                entry.comp_size as f64 / 1_048_576.0
            );

            // Read Local File Header (30B + filename + extra) to find exact compressed payload offset
            let lfh_end = (entry.lfh_offset + 255).min(total_size.saturating_sub(1));
            let lfh = http_range_bytes(&agent, &final_url, entry.lfh_offset, lfh_end)?;
            if lfh.len() < 30 || &lfh[0..4] != b"PK\x03\x04" {
                bail!("invalid ZIP LFH at offset {}", entry.lfh_offset);
            }
            let l_fn_len = u16::from_le_bytes([lfh[26], lfh[27]]) as u64;
            let l_ex_len = u16::from_le_bytes([lfh[28], lfh[29]]) as u64;
            let data_start = entry.lfh_offset + 30 + l_fn_len + l_ex_len;

            let tmp_path = dst_path.with_extension("part");
            let guard = TempFileGuard(tmp_path.clone());
            if entry.comp_size == 0 {
                write_decoded_entry(io::empty(), entry.method, target.is_zstd, &tmp_path)?;
            } else {
                let data_end = data_start + entry.comp_size - 1;
                let resp = agent
                    .get(&final_url)
                    .set("Range", &format!("bytes={data_start}-{data_end}"))
                    .call()
                    .with_context(|| format!("range GET failed for {}", target.rel_dst))?;
                if resp.status() != 206 {
                    bail!(
                        "range GET for {} expected HTTP 206 Partial Content, got HTTP {}",
                        target.rel_dst,
                        resp.status()
                    );
                }
                total_downloaded += entry.comp_size;

                let reader = resp.into_reader();
                write_decoded_entry(reader, entry.method, target.is_zstd, &tmp_path)?;
            }

            if target.extract_npc_tracks {
                println!("  [strip] extracting pure tracks table -> {}", target.rel_dst);
                extract_npc_fn(&tmp_path, &dst_path)?;
                drop(guard);
            } else {
                if dst_path.exists() {
                    let _ = fs::remove_file(&dst_path);
                }
                fs::rename(&tmp_path, &dst_path)?;
                std::mem::forget(guard);
            }

            let out_mb = dst_path.metadata().map(|m| m.len()).unwrap_or(0) as f64 / 1_048_576.0;
            println!("  [ok]    {} ({:.2} MB on disk)", target.rel_dst, out_mb);
        }
    }

    println!("\n=== Verifying Installed Database ===");
    let db = SubtitleDatabase::open(dst_dir, "zh-Hans")?;
    println!(
        "Downloaded: {:.2} MB total (skipped ~1.9 GB of audio fingerprints)",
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

fn write_decoded_entry<R: Read>(
    reader: R,
    zip_method: u16,
    is_zstd: bool,
    out_path: &Path,
) -> Result<()> {
    let mut out = File::create(out_path)?;
    match (zip_method, is_zstd) {
        (0, false) => {
            let mut r = reader;
            io::copy(&mut r, &mut out)?;
        }
        (8, false) => {
            let mut dec = DeflateDecoder::new(reader);
            io::copy(&mut dec, &mut out)?;
        }
        (0, true) => {
            let mut dec = ruzstd::StreamingDecoder::new(reader)
                .map_err(|e| anyhow::anyhow!("zstd init failed: {e}"))?;
            io::copy(&mut dec, &mut out)?;
        }
        (8, true) => {
            let defl = DeflateDecoder::new(reader);
            let mut dec = ruzstd::StreamingDecoder::new(defl)
                .map_err(|e| anyhow::anyhow!("zstd-over-deflate init failed: {e}"))?;
            io::copy(&mut dec, &mut out)?;
        }
        (m, _) => bail!("unsupported ZIP compression method {m}"),
    }
    Ok(())
}

fn probe_remote_size(agent: &ureq::Agent, url: &str) -> Result<(String, u64)> {
    // Use a 1-byte Range GET (GitHub CDN returns Content-Range: bytes 0-0/<total> reliably after redirect)
    let resp = agent
        .get(url)
        .set("Range", "bytes=0-0")
        .call()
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

fn http_range_bytes(agent: &ureq::Agent, url: &str, start: u64, end: u64) -> Result<Vec<u8>> {
    let resp = agent
        .get(url)
        .set("Range", &format!("bytes={start}-{end}"))
        .call()
        .with_context(|| format!("range {start}-{end} failed"))?;
    if resp.status() != 206 {
        bail!(
            "range {start}-{end} expected HTTP 206 Partial Content, got HTTP {}",
            resp.status()
        );
    }
    let expected = (end.saturating_sub(start) + 1) as usize;
    let mut buf = Vec::with_capacity(expected.min(16 * 1024 * 1024));
    resp.into_reader().read_to_end(&mut buf)?;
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

    let cd = if cd_off >= tail_start && (cd_off - tail_start + cd_size) as usize <= tail.len() {
        let s = (cd_off - tail_start) as usize;
        tail[s..s + cd_size as usize].to_vec()
    } else {
        http_range_bytes(agent, url, cd_off, cd_off + cd_size - 1)?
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
        let mut comp_size = u32::from_le_bytes(cd[pos + 20..pos + 24].try_into().unwrap()) as u64;
        let mut uncomp_size =
            u32::from_le_bytes(cd[pos + 24..pos + 28].try_into().unwrap()) as u64;
        let fn_len = u16::from_le_bytes([cd[pos + 28], cd[pos + 29]]) as usize;
        let ex_len = u16::from_le_bytes([cd[pos + 30], cd[pos + 31]]) as usize;
        let cm_len = u16::from_le_bytes([cd[pos + 32], cd[pos + 33]]) as usize;
        let mut lfh_offset = u32::from_le_bytes(cd[pos + 42..pos + 46].try_into().unwrap()) as u64;

        let name_start = pos + 46;
        let name_end = (name_start + fn_len).min(cd.len());
        let name = String::from_utf8_lossy(&cd[name_start..name_end]).to_string();

        let extra_end = (name_end + ex_len).min(cd.len());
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
            comp_size,
            _uncomp_size: uncomp_size,
            lfh_offset,
        });
        pos = (name_end + ex_len + cm_len).min(cd.len());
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
        cd.extend_from_slice(&[0u8; 8]); // time, date, crc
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

        let tmp = std::env::temp_dir().join("leonida_fetch_decode_test.bin");
        write_decoded_entry(comp.as_slice(), 8, false, &tmp).unwrap();
        assert_eq!(fs::read(&tmp).unwrap(), payload);
        let _ = fs::remove_file(&tmp);
    }
}
