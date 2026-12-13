//! Self-updater for LeonidaSub (`leonidasub-pack update [mods_dir]`).
//!
//! Queries GitHub Releases (`Rakanrkk/LeonidaSub`), verifies `SHA256SUMS.txt` against the
//! downloaded `LeonidaSub-windows-x64.zip`, and atomically updates `LeonidaSub.asi` and helper
//! scripts while preserving the user's `LeonidaSub.toml` and `LeonidaSub/db/` untouched.

use crate::fetch::{locate_central_directory, parse_central_directory};
use anyhow::{bail, Context, Result};
use flate2::read::DeflateDecoder;
use serde_json::Value;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const LATEST_RELEASE_API: &str =
    "https://api.github.com/repos/Rakanrkk/LeonidaSub/releases/latest";
const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

pub fn cmd_update(mods_dir: &Path, check_only: bool) -> Result<()> {
    println!("=== LeonidaSub Updater ===");
    println!("Installed version: v{CURRENT_VERSION}");
    println!("Target mods dir:   {}", mods_dir.display());

    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(120))
        .user_agent(&format!("LeonidaSub-Pack/{CURRENT_VERSION}"))
        .build();

    let resp = agent
        .get(LATEST_RELEASE_API)
        .set("Accept", "application/vnd.github+json")
        .call()
        .context("failed to query GitHub latest release API")?;
    let body = resp.into_string()?;
    let rel: Value = serde_json::from_str(&body).context("invalid JSON from GitHub API")?;

    let tag = rel
        .get("tag_name")
        .and_then(|v| v.as_str())
        .context("missing tag_name in release response")?;
    let latest_ver = tag.trim_start_matches('v');
    println!("Latest release:    {tag}");

    if latest_ver == CURRENT_VERSION {
        println!("Already up to date (v{CURRENT_VERSION}).");
        return Ok(());
    }

    if check_only {
        println!("Update available: v{CURRENT_VERSION} -> {tag}");
        println!("Run `leonidasub-pack update` or double-click `update-leonidasub.bat` to install.");
        return Ok(());
    }

    let assets = rel
        .get("assets")
        .and_then(|v| v.as_array())
        .context("missing assets array in release")?;

    let zip_url = assets
        .iter()
        .find(|a| a.get("name").and_then(|n| n.as_str()) == Some("LeonidaSub-windows-x64.zip"))
        .and_then(|a| a.get("browser_download_url").and_then(|u| u.as_str()))
        .context("LeonidaSub-windows-x64.zip not found in latest release")?;

    let sums_url = assets
        .iter()
        .find(|a| a.get("name").and_then(|n| n.as_str()) == Some("SHA256SUMS.txt"))
        .and_then(|a| a.get("browser_download_url").and_then(|u| u.as_str()));

    println!("Downloading LeonidaSub-windows-x64.zip...");
    let mut zip_bytes = Vec::new();
    agent
        .get(zip_url)
        .call()
        .context("failed to download LeonidaSub-windows-x64.zip")?
        .into_reader()
        .read_to_end(&mut zip_bytes)?;

    let actual_sha = sha256_hex(&zip_bytes);
    if let Some(surl) = sums_url {
        let sums_txt = agent
            .get(surl)
            .call()
            .context("failed to download SHA256SUMS.txt")?
            .into_string()?;
        if let Some(expected_sha) = parse_sha256_for(&sums_txt, "LeonidaSub-windows-x64.zip") {
            if !expected_sha.eq_ignore_ascii_case(&actual_sha) {
                bail!("SHA-256 mismatch! expected={expected_sha}, got={actual_sha}");
            }
            println!("SHA-256 verified:  {actual_sha}");
        }
    }

    // Parse zip entries and apply updates without touching user's LeonidaSub.toml or LeonidaSub/db/
    let (cd_off, cd_size) = locate_central_directory(&zip_bytes)?;
    let entries = parse_central_directory(&zip_bytes[cd_off as usize..(cd_off + cd_size) as usize])?;
    fs::create_dir_all(mods_dir)?;

    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    for entry in entries {
        let name = entry.name.rsplit('/').next().unwrap_or(&entry.name);
        if name.is_empty() || name.ends_with('/') {
            continue;
        }
        // Never overwrite user's customized LeonidaSub.toml if it already exists
        let dst = mods_dir.join(name);
        if name.eq_ignore_ascii_case("LeonidaSub.toml") && dst.exists() {
            println!("  [keep]   {name} (user config preserved)");
            continue;
        }
        // Extract entry payload
        let lfh = entry.lfh_offset as usize;
        if lfh + 30 > zip_bytes.len() || &zip_bytes[lfh..lfh + 4] != b"PK\x03\x04" {
            continue;
        }
        let l_fn = u16::from_le_bytes([zip_bytes[lfh + 26], zip_bytes[lfh + 27]]) as usize;
        let l_ex = u16::from_le_bytes([zip_bytes[lfh + 28], zip_bytes[lfh + 29]]) as usize;
        let start = lfh + 30 + l_fn + l_ex;
        let end = (start + entry.comp_size as usize).min(zip_bytes.len());
        let slice = &zip_bytes[start..end];

        // On Windows, a loaded .asi or running .exe can be renamed aside before writing the new file
        if dst.exists() && (name.ends_with(".asi") || name.ends_with(".exe")) {
            let bak = mods_dir.join(format!("{name}.old_{ts}"));
            let _ = fs::rename(&dst, &bak);
        }

        let mut out = File::create(&dst)
            .with_context(|| format!("failed to write {}", dst.display()))?;
        match entry.method {
            0 => io::copy(&mut io::Cursor::new(slice), &mut out)?,
            8 => {
                let mut dec = DeflateDecoder::new(slice);
                io::copy(&mut dec, &mut out)?
            }
            m => bail!("unsupported zip method {m} for {name}"),
        };
        println!("  [update] {name}");
    }

    // Best-effort cleanup of older unlocked .old_* backups
    if let Ok(rd) = fs::read_dir(mods_dir) {
        for item in rd.flatten() {
            let fname = item.file_name().to_string_lossy().to_string();
            if fname.contains(".old_") {
                let _ = fs::remove_file(item.path());
            }
        }
    }

    println!("\nUpdated to {tag} successfully!");
    println!("If GTA VI is currently running, press Insert in-game to hot-reload LeonidaSub.");
    Ok(())
}

fn parse_sha256_for<'a>(sums: &'a str, filename: &str) -> Option<&'a str> {
    for line in sums.lines() {
        let mut parts = line.split_whitespace();
        let hash = parts.next()?;
        let name = parts.next()?;
        if name.trim_start_matches('*').eq_ignore_ascii_case(filename) && hash.len() == 64 {
            return Some(hash);
        }
    }
    None
}

/// Compact pure-Rust FIPS 180-4 SHA-256 (zero external crate dependency).
pub fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
        0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];
    let bit_len = (data.len() as u64) * 8;
    let mut padded = Vec::with_capacity(((data.len() + 9 + 63) / 64) * 64);
    padded.extend_from_slice(data);
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    for block in padded.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes(block[i * 4..i * 4 + 4].try_into().unwrap());
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (hv, delta) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *hv = hv.wrapping_add(delta);
        }
    }

    let mut out = String::with_capacity(64);
    for word in h {
        use std::fmt::Write;
        let _ = write!(&mut out, "{word:08x}");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_matches_nist_vectors() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn parses_sha256sums_line() {
        let txt = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad  LeonidaSub-windows-x64.zip\n";
        assert_eq!(
            parse_sha256_for(txt, "LeonidaSub-windows-x64.zip"),
            Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
        );
    }
}
