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
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

struct TempFileGuard(PathBuf);

impl Drop for TempFileGuard {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

const LATEST_RELEASE_API: &str =
    "https://api.github.com/repos/Rakanrkk/LeonidaSub/releases/latest";
const LATEST_RELEASE_WEB: &str =
    "https://github.com/Rakanrkk/LeonidaSub/releases/latest";
const RELEASE_DOWNLOAD_BASE: &str =
    "https://github.com/Rakanrkk/LeonidaSub/releases/download";
const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

struct LatestReleaseInfo {
    tag: String,
    zip_url: String,
    sums_url: String,
}

fn resolve_latest_release(agent: &ureq::Agent) -> Result<LatestReleaseInfo> {
    let mut req = agent
        .get(LATEST_RELEASE_API)
        .set("Accept", "application/vnd.github+json");
    if let Ok(token) = std::env::var("GITHUB_TOKEN").or_else(|_| std::env::var("GH_TOKEN")) {
        let token = token.trim();
        if !token.is_empty() {
            req = req.set("Authorization", &format!("Bearer {token}"));
        }
    }

    if let Ok(resp) = req.call() {
        if let Ok(body) = resp.into_string() {
            if let Ok(rel) = serde_json::from_str::<Value>(&body) {
                if let (Some(tag), Some(assets)) = (
                    rel.get("tag_name").and_then(|v| v.as_str()),
                    rel.get("assets").and_then(|v| v.as_array()),
                ) {
                    let zip_url = assets
                        .iter()
                        .find(|a| {
                            a.get("name").and_then(|n| n.as_str())
                                == Some("LeonidaSub-windows-x64.zip")
                        })
                        .and_then(|a| a.get("browser_download_url").and_then(|u| u.as_str()))
                        .context("LeonidaSub-windows-x64.zip not found in latest release")?;
                    let sums_url = assets
                        .iter()
                        .find(|a| a.get("name").and_then(|n| n.as_str()) == Some("SHA256SUMS.txt"))
                        .and_then(|a| a.get("browser_download_url").and_then(|u| u.as_str()))
                        .context(
                            "SHA256SUMS.txt not found in latest release; refusing unverified update",
                        )?;
                    return Ok(LatestReleaseInfo {
                        tag: tag.to_string(),
                        zip_url: zip_url.to_string(),
                        sums_url: sums_url.to_string(),
                    });
                }
            }
        }
    }

    // Fallback: follow github.com/releases/latest redirect (zero GitHub API rate limit)
    let web_resp = agent
        .get(LATEST_RELEASE_WEB)
        .call()
        .context("failed to query GitHub latest release (API & web redirect both failed)")?;
    let final_url = web_resp.get_url().to_string();
    let tag = extract_tag_from_release_url(&final_url)
        .with_context(|| format!("could not extract release tag from redirect URL: {final_url}"))?;
    Ok(LatestReleaseInfo {
        zip_url: format!("{RELEASE_DOWNLOAD_BASE}/{tag}/LeonidaSub-windows-x64.zip"),
        sums_url: format!("{RELEASE_DOWNLOAD_BASE}/{tag}/SHA256SUMS.txt"),
        tag,
    })
}

fn extract_tag_from_release_url(url: &str) -> Option<String> {
    let base = url.split(['?', '#']).next()?.trim_end_matches('/');
    let (_, tag) = base.rsplit_once("/releases/tag/")?;
    let tag = tag.trim();
    if tag.is_empty() || tag.contains('/') {
        return None;
    }
    Some(tag.to_string())
}

pub fn cmd_update(mods_dir: &Path, check_only: bool) -> Result<()> {
    println!("=== LeonidaSub Updater ===");
    println!("Installed version: v{CURRENT_VERSION}");
    println!("Target mods dir:   {}", mods_dir.display());

    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(120))
        .user_agent(&format!("LeonidaSub-Pack/{CURRENT_VERSION}"))
        .build();

    let rel = resolve_latest_release(&agent)?;
    let tag = rel.tag.as_str();
    let latest_ver = tag.trim_start_matches(['v', 'V']);
    println!("Latest release:    {tag}");

    if is_up_to_date(CURRENT_VERSION, latest_ver) {
        println!("Already up to date (v{CURRENT_VERSION}).");
        return Ok(());
    }

    if check_only {
        println!("Update available: v{CURRENT_VERSION} -> {tag}");
        println!("Run `leonidasub-pack update` or double-click `update-leonidasub.bat` to install.");
        return Ok(());
    }

    let zip_url = rel.zip_url.as_str();
    let sums_url = rel.sums_url.as_str();

    println!("Downloading LeonidaSub-windows-x64.zip...");
    let mut zip_bytes = Vec::new();
    agent
        .get(zip_url)
        .call()
        .context("failed to download LeonidaSub-windows-x64.zip")?
        .into_reader()
        .read_to_end(&mut zip_bytes)?;

    let actual_sha = sha256_hex(&zip_bytes);
    let sums_txt = agent
        .get(sums_url)
        .call()
        .context("failed to download SHA256SUMS.txt")?
        .into_string()?;
    let expected_sha = parse_sha256_for(&sums_txt, "LeonidaSub-windows-x64.zip")
        .context("SHA256SUMS.txt does not contain a valid SHA-256 entry for LeonidaSub-windows-x64.zip")?;
    if !expected_sha.eq_ignore_ascii_case(&actual_sha) {
        bail!("SHA-256 mismatch! expected={expected_sha}, got={actual_sha}");
    }
    println!("SHA-256 verified:  {actual_sha}");

    // Parse zip entries and apply updates without touching user's LeonidaSub.toml or LeonidaSub/db/
    let (cd_off, cd_size) = locate_central_directory(&zip_bytes)?;
    let cd_start = usize::try_from(cd_off).context("ZIP central directory offset overflow")?;
    let cd_len = usize::try_from(cd_size).context("ZIP central directory size overflow")?;
    let cd_end = cd_start
        .checked_add(cd_len)
        .context("ZIP central directory end overflow")?;
    let cd_slice = zip_bytes
        .get(cd_start..cd_end)
        .context("ZIP central directory out of bounds")?;
    let entries = parse_central_directory(cd_slice)?;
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
        // Extract entry payload with checked bounds
        let lfh = usize::try_from(entry.lfh_offset).context("ZIP LFH offset overflow")?;
        let Some(lfh_hdr) = zip_bytes.get(lfh..lfh.saturating_add(30)) else {
            continue;
        };
        if lfh_hdr.len() < 30 || &lfh_hdr[0..4] != b"PK\x03\x04" {
            continue;
        }
        let l_fn = u16::from_le_bytes([lfh_hdr[26], lfh_hdr[27]]) as usize;
        let l_ex = u16::from_le_bytes([lfh_hdr[28], lfh_hdr[29]]) as usize;
        let start = lfh
            .checked_add(30)
            .and_then(|v| v.checked_add(l_fn))
            .and_then(|v| v.checked_add(l_ex))
            .context("ZIP entry payload start overflow")?;
        let comp_len = usize::try_from(entry.comp_size).context("ZIP entry size overflow")?;
        let end = start
            .checked_add(comp_len)
            .context("ZIP entry payload end overflow")?;
        let slice = zip_bytes
            .get(start..end)
            .with_context(|| format!("ZIP entry '{name}' payload out of bounds"))?;

        // Write to temporary .part file first so interrupted extraction never corrupts target
        let part_path = mods_dir.join(format!("{name}.part_{ts}"));
        let guard = TempFileGuard(part_path.clone());
        {
            let mut out = File::create(&part_path)
                .with_context(|| format!("failed to create {}", part_path.display()))?;
            match entry.method {
                0 => io::copy(&mut io::Cursor::new(slice), &mut out)?,
                8 => {
                    let mut dec = DeflateDecoder::new(slice);
                    io::copy(&mut dec, &mut out)?
                }
                m => bail!("unsupported zip method {m} for {name}"),
            };
        }

        // On Windows, a loaded .asi or running .exe can be renamed aside before moving the new file in
        let lower = name.to_ascii_lowercase();
        if dst.exists() {
            if lower.ends_with(".asi") || lower.ends_with(".exe") {
                let bak = mods_dir.join(format!("{name}.old_{ts}"));
                fs::rename(&dst, &bak)
                    .with_context(|| format!("failed to move in-use file {} aside", dst.display()))?;
            } else {
                fs::remove_file(&dst)
                    .with_context(|| format!("failed to remove old {}", dst.display()))?;
            }
        }

        fs::rename(&part_path, &dst)
            .with_context(|| format!("failed to install {}", dst.display()))?;
        std::mem::forget(guard);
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

fn parse_semver(ver: &str) -> Option<(u64, u64, u64)> {
    let core = ver
        .trim()
        .trim_start_matches(['v', 'V'])
        .split(['-', '+'])
        .next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    Some((major, minor, patch))
}

fn is_up_to_date(current: &str, latest: &str) -> bool {
    match (parse_semver(current), parse_semver(latest)) {
        (Some(cur), Some(lat)) => lat <= cur,
        _ => latest.eq_ignore_ascii_case(current),
    }
}

fn parse_sha256_for<'a>(sums: &'a str, filename: &str) -> Option<&'a str> {
    for raw_line in sums.lines() {
        let line = raw_line.trim_start_matches('\u{feff}').trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.split_whitespace();
        let (Some(hash), Some(name)) = (parts.next(), parts.next()) else {
            continue;
        };
        if name.trim_start_matches('*').eq_ignore_ascii_case(filename)
            && hash.len() == 64
            && hash.bytes().all(|b| b.is_ascii_hexdigit())
        {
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

    #[test]
    fn parses_sha256sums_with_bom_and_blank_lines() {
        let txt = "\u{feff}\n# release checksums\n\nba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad *LeonidaSub-windows-x64.zip\n";
        assert_eq!(
            parse_sha256_for(txt, "LeonidaSub-windows-x64.zip"),
            Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
        );
    }

    #[test]
    fn semver_comparison_prevents_downgrade() {
        assert!(is_up_to_date("0.2.0", "0.1.9"));
        assert!(is_up_to_date("0.1.0", "v0.1.0"));
        assert!(!is_up_to_date("0.1.0", "v0.1.1"));
        assert!(!is_up_to_date("0.1.9", "0.2.0"));
    }

    #[test]
    fn extracts_tag_from_github_redirect_url() {
        assert_eq!(
            extract_tag_from_release_url("https://github.com/Rakanrkk/LeonidaSub/releases/tag/v0.1.2"),
            Some("v0.1.2".to_string())
        );
        assert_eq!(
            extract_tag_from_release_url(
                "https://github.com/Rakanrkk/LeonidaSub/releases/tag/v0.2.0/?ref=latest#assets"
            ),
            Some("v0.2.0".to_string())
        );
        assert_eq!(
            extract_tag_from_release_url("https://github.com/Rakanrkk/LeonidaSub/releases"),
            None
        );
    }
}
