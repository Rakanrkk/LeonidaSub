use crate::{
    fetch::{locate_central_directory, parse_central_directory, write_decoded_entry},
    program::sha256_hex,
    request_error, TempFileGuard,
};
use anyhow::{bail, ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{self, Read, Seek, SeekFrom},
    path::{Component, Path, PathBuf},
    time::Duration,
};

pub const UPSTREAM_INDEX_URL: &str =
    "https://github.com/liusihang/GTAVI-LocalizationPlus-Translations/releases/latest/download/index.json";

const FALLBACK_INDEX_JSON: &str = include_str!("../translations-index.v1.3.0.json");
const MAX_CD_SIZE: u64 = 16 * 1024 * 1024;
const MAX_PACK_ENTRIES: usize = 256;
const MAX_ENTRY_UNCOMP_SIZE: u64 = 768 * 1024 * 1024;
const MAX_TOTAL_UNCOMP_SIZE: u64 = 1536 * 1024 * 1024;
const MAX_BUNDLE_DOWNLOAD_BYTES: u64 = 256 * 1024 * 1024;

struct TempDirGuard(PathBuf);

impl TempDirGuard {
    fn create_in(parent: &Path) -> Result<Self> {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = parent.join(format!(".leonida-extract-{}-{nanos}", std::process::id()));
        fs::create_dir_all(&dir)?;
        Ok(Self(dir))
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct TranslationsIndex {
    pub schema_version: u32,
    pub release_tag: String,
    #[serde(default)]
    pub locales: BTreeMap<String, String>,
    #[serde(default)]
    pub locale_fallbacks: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    pub packs: Vec<PackEntry>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct PackEntry {
    pub locale: String,
    #[serde(default)]
    pub native_name: String,
    pub resource_id: String,
    #[serde(default)]
    pub audio_revision: String,
    #[serde(default)]
    pub subtitle_revision: String,
    #[serde(default)]
    pub tier: String,
    #[serde(default)]
    pub coverage: Coverage,
    pub bundle_zip: Option<BundleZip>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct Coverage {
    pub approved: u64,
    pub draft: u64,
    pub outdated: u64,
    pub untranslated: u64,
    pub total: u64,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct BundleZip {
    pub filename: String,
    pub url: String,
    pub sha256: String,
    pub bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct InstalledPackSummary {
    pub locale: String,
    pub source: String,
    pub files: Vec<String>,
}

pub fn load_fallback_index() -> Result<TranslationsIndex> {
    serde_json::from_str(FALLBACK_INDEX_JSON).context("parsing bundled translations index")
}

pub fn fetch_index() -> Result<(TranslationsIndex, bool)> {
    let agent = ureq::AgentBuilder::new()
        .https_only(true)
        .timeout(Duration::from_secs(10))
        .build();
    match agent
        .get(UPSTREAM_INDEX_URL)
        .set(
            "User-Agent",
            concat!("LeonidaSub/", env!("CARGO_PKG_VERSION")),
        )
        .call()
    {
        Ok(resp) => {
            let text = resp.into_string().context("reading upstream index.json")?;
            let index: TranslationsIndex =
                serde_json::from_str(&text).context("parsing upstream index.json")?;
            Ok((index, true))
        }
        Err(_) => Ok((load_fallback_index()?, false)),
    }
}

pub fn find_bundle_for_locale<'a>(
    index: &'a TranslationsIndex,
    locale: &str,
) -> Option<&'a BundleZip> {
    index
        .packs
        .iter()
        .find(|p| p.locale.eq_ignore_ascii_case(locale))
        .and_then(|p| p.bundle_zip.as_ref())
}

fn find_local_zip(filename: &str, search_dirs: &[PathBuf]) -> Option<PathBuf> {
    for dir in search_dirs {
        let candidate = dir.join(filename);
        if candidate.is_file() {
            return Some(candidate);
        }
        if let Some(parent) = dir.parent() {
            let parent_cand = parent.join(filename);
            if parent_cand.is_file() {
                return Some(parent_cand);
            }
        }
    }
    None
}

fn safe_rel_path(name: &str) -> Result<PathBuf> {
    ensure!(!name.contains('\0'), "NUL byte in zip archive path");
    ensure!(
        !name.starts_with('/') && !name.starts_with('\\'),
        "absolute path inside zip archive: {name}"
    );
    let normalized = name.replace('\\', "/");
    let mut out = PathBuf::new();
    let mut first = true;
    for comp in Path::new(&normalized).components() {
        match comp {
            Component::Normal(part) => {
                if first && part.to_string_lossy().contains(':') {
                    bail!("drive prefix inside zip archive: {name}");
                }
                first = false;
                out.push(part);
            }
            Component::CurDir => {}
            _ => bail!("unsafe path inside zip archive: {name}"),
        }
    }
    ensure!(!out.as_os_str().is_empty(), "empty path in zip archive");
    Ok(out)
}

pub fn extract_pack_zip(zip_path: &Path, languages_dir: &Path) -> Result<Vec<String>> {
    fs::create_dir_all(languages_dir)?;
    let mut file = File::open(zip_path)
        .with_context(|| format!("opening language pack {}", zip_path.display()))?;
    let file_len = file.metadata()?.len();
    let tail_len = file_len.min(128 * 1024);
    file.seek(SeekFrom::Start(file_len - tail_len))?;
    let mut tail = vec![0u8; tail_len as usize];
    file.read_exact(&mut tail)?;

    let (cd_off, cd_size) = locate_central_directory(&tail)?;
    ensure!(
        cd_size <= MAX_CD_SIZE,
        "ZIP central directory exceeds size limit ({cd_size} bytes)"
    );
    ensure!(
        cd_off
            .checked_add(cd_size)
            .is_some_and(|end| end <= file_len),
        "ZIP central directory out of bounds"
    );
    file.seek(SeekFrom::Start(cd_off))?;
    let mut cd = vec![0u8; cd_size as usize];
    file.read_exact(&mut cd)?;
    let entries = parse_central_directory(&cd)?;
    ensure!(
        entries.len() <= MAX_PACK_ENTRIES,
        "ZIP archive contains too many entries ({})",
        entries.len()
    );

    let stage = TempDirGuard::create_in(languages_dir)?;
    let mut staged: Vec<(PathBuf, PathBuf, String)> = Vec::new();
    let mut total_uncomp: u64 = 0;

    for entry in &entries {
        if entry.name.ends_with('/') || entry.name.ends_with('\\') {
            continue;
        }
        let rel = safe_rel_path(&entry.name)?;
        let rel = rel.strip_prefix("languages").unwrap_or(&rel).to_path_buf();
        ensure!(
            !rel.as_os_str().is_empty(),
            "empty relative path after stripping prefix: {}",
            entry.name
        );
        ensure!(
            entry.uncomp_size <= MAX_ENTRY_UNCOMP_SIZE,
            "ZIP entry {} exceeds max uncompressed size ({})",
            entry.name,
            entry.uncomp_size
        );
        total_uncomp = total_uncomp
            .checked_add(entry.uncomp_size)
            .context("ZIP total uncompressed size overflow")?;
        ensure!(
            total_uncomp <= MAX_TOTAL_UNCOMP_SIZE,
            "ZIP archive exceeds max total uncompressed size ({total_uncomp})"
        );

        file.seek(SeekFrom::Start(entry.lfh_offset))?;
        let mut lfh = [0u8; 30];
        file.read_exact(&mut lfh)?;
        ensure!(&lfh[0..4] == b"PK\x03\x04", "invalid ZIP local file header");
        let fn_len = u16::from_le_bytes([lfh[26], lfh[27]]) as u64;
        let ex_len = u16::from_le_bytes([lfh[28], lfh[29]]) as u64;
        let data_off = entry
            .lfh_offset
            .checked_add(30 + fn_len + ex_len)
            .context("ZIP data offset overflow")?;
        ensure!(
            data_off
                .checked_add(entry.comp_size)
                .is_some_and(|end| end <= file_len),
            "ZIP entry {} data out of bounds",
            entry.name
        );
        ensure!(
            entry.comp_size <= MAX_ENTRY_UNCOMP_SIZE,
            "ZIP entry {} compressed size exceeds limit",
            entry.name
        );
        file.seek(SeekFrom::Start(data_off))?;
        let mut comp = vec![0u8; entry.comp_size as usize];
        file.read_exact(&mut comp)?;

        let stage_dst = stage.0.join(&rel);
        if let Some(parent) = stage_dst.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut out_file = File::create(&stage_dst)?;
        write_decoded_entry(comp.as_slice(), entry, false, &mut out_file)
            .with_context(|| format!("extracting {}", entry.name))?;
        drop(out_file);

        let final_dst = languages_dir.join(&rel);
        let display = rel.to_string_lossy().replace('\\', "/");
        staged.push((stage_dst, final_dst, display));
    }

    let mut extracted = Vec::with_capacity(staged.len());
    for (stage_dst, final_dst, display) in staged {
        if let Some(parent) = final_dst.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::rename(&stage_dst, &final_dst)?;
        extracted.push(display);
    }
    Ok(extracted)
}

pub fn load_local_index(search_dirs: &[PathBuf]) -> Option<TranslationsIndex> {
    for dir in search_dirs {
        let candidate = dir.join("index.json");
        if candidate.is_file() {
            if let Ok(text) = fs::read_to_string(&candidate) {
                if let Ok(index) = serde_json::from_str::<TranslationsIndex>(&text) {
                    return Some(index);
                }
            }
        }
        if let Some(parent) = dir.parent() {
            let parent_cand = parent.join("index.json");
            if parent_cand.is_file() {
                if let Ok(text) = fs::read_to_string(&parent_cand) {
                    if let Ok(index) = serde_json::from_str::<TranslationsIndex>(&text) {
                        return Some(index);
                    }
                }
            }
        }
    }
    None
}

pub fn fetch_index_with_search(search_dirs: &[PathBuf]) -> Result<(TranslationsIndex, bool)> {
    let (index, online) = fetch_index()?;
    if online {
        return Ok((index, true));
    }
    if let Some(local) = load_local_index(search_dirs) {
        return Ok((local, false));
    }
    Ok((index, false))
}

pub fn fetch_language_packs(
    dst_db_dir: &Path,
    locales: &[String],
    local_search_dirs: &[PathBuf],
    force: bool,
) -> Result<Vec<InstalledPackSummary>> {
    if locales.is_empty() {
        return Ok(Vec::new());
    }
    let mut search = vec![dst_db_dir.to_path_buf()];
    search.extend(local_search_dirs.iter().cloned());
    if let Ok(cwd) = std::env::current_dir() {
        search.push(cwd);
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            search.push(parent.to_path_buf());
        }
    }
    let (index, _) = fetch_index_with_search(&search)?;
    fetch_language_packs_with_index(dst_db_dir, locales, &search, force, &index)
}

pub fn fetch_language_packs_with_index(
    dst_db_dir: &Path,
    locales: &[String],
    search: &[PathBuf],
    force: bool,
    index: &TranslationsIndex,
) -> Result<Vec<InstalledPackSummary>> {
    if locales.is_empty() {
        return Ok(Vec::new());
    }
    let languages_dir = dst_db_dir.join("languages");
    let mut results = Vec::new();

    for raw_locale in locales {
        let locale = raw_locale.trim();
        if locale.is_empty() || locale.eq_ignore_ascii_case("en") {
            continue;
        }
        let target_locale_dir = languages_dir.join(locale);
        if !force
            && target_locale_dir.is_dir()
            && fs::read_dir(&target_locale_dir)
                .into_iter()
                .flatten()
                .flatten()
                .any(|e| {
                    e.path()
                        .extension()
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("sqlite"))
                })
        {
            results.push(InstalledPackSummary {
                locale: locale.to_string(),
                source: "already-installed".to_string(),
                files: Vec::new(),
            });
            continue;
        }

        let Some(bundle) = find_bundle_for_locale(index, locale) else {
            if locale.eq_ignore_ascii_case("zh-Hans") {
                continue;
            }
            bail!(
                "no language pack available for '{locale}' in upstream index ({})",
                index.release_tag
            );
        };

        let (zip_path, source, _temp_guard) =
            if let Some(local) = find_local_zip(&bundle.filename, search) {
                let bytes = fs::read(&local)?;
                let digest = sha256_hex(&bytes);
                if digest.eq_ignore_ascii_case(&bundle.sha256) {
                    (local, "local-zip".to_string(), None)
                } else {
                    download_bundle(bundle, dst_db_dir)?
                }
            } else {
                download_bundle(bundle, dst_db_dir)?
            };

        let files = extract_pack_zip(&zip_path, &languages_dir)?;
        results.push(InstalledPackSummary {
            locale: locale.to_string(),
            source,
            files,
        });
    }
    Ok(results)
}

fn download_bundle(
    bundle: &BundleZip,
    dst_db_dir: &Path,
) -> Result<(PathBuf, String, Option<TempFileGuard>)> {
    fs::create_dir_all(dst_db_dir)?;
    let dst = dst_db_dir.join(&bundle.filename);
    let (guard, mut file) = TempFileGuard::create(&dst)?;
    let agent = ureq::AgentBuilder::new()
        .https_only(true)
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(60))
        .build();
    let resp = agent
        .get(&bundle.url)
        .set(
            "User-Agent",
            concat!("LeonidaSub/", env!("CARGO_PKG_VERSION")),
        )
        .call()
        .map_err(request_error)
        .with_context(|| format!("downloading {}", bundle.filename))?;
    let mut reader = resp.into_reader().take(MAX_BUNDLE_DOWNLOAD_BYTES + 1);
    let mut buf = Vec::new();
    reader.read_to_end(&mut buf)?;
    ensure!(
        (buf.len() as u64) <= MAX_BUNDLE_DOWNLOAD_BYTES,
        "downloaded bundle {} exceeds maximum allowed size ({MAX_BUNDLE_DOWNLOAD_BYTES} bytes)",
        bundle.filename
    );
    let digest = sha256_hex(&buf);
    ensure!(
        digest.eq_ignore_ascii_case(&bundle.sha256),
        "SHA-256 mismatch for {}: expected {}, got {}",
        bundle.filename,
        bundle.sha256,
        digest
    );
    io::Write::write_all(&mut file, &buf)?;
    drop(file);
    let path = guard.0.clone();
    Ok((path, "downloaded".to_string(), Some(guard)))
}

#[derive(Debug, Serialize)]
struct LangsReport {
    release_tag: String,
    online: bool,
    installed: Vec<String>,
    upstream: Vec<UpstreamLangSummary>,
}

#[derive(Debug, Serialize)]
struct UpstreamLangSummary {
    locale: String,
    native_name: String,
    channels: Vec<ChannelCoverage>,
}

#[derive(Debug, Serialize)]
struct ChannelCoverage {
    resource_id: String,
    approved: u64,
    total: u64,
}

pub fn cmd_langs(db_dir: Option<&Path>, json_out: bool) -> Result<()> {
    let (index, online) = fetch_index()?;
    let installed = db_dir
        .filter(|d| d.is_dir())
        .map(leonida_db::discover_languages)
        .unwrap_or_default();

    let mut grouped: BTreeMap<String, (String, Vec<ChannelCoverage>)> = BTreeMap::new();
    for pack in &index.packs {
        let entry = grouped
            .entry(pack.locale.clone())
            .or_insert_with(|| (pack.native_name.clone(), Vec::new()));
        entry.1.push(ChannelCoverage {
            resource_id: pack.resource_id.clone(),
            approved: pack.coverage.approved,
            total: pack.coverage.total,
        });
    }
    let upstream: Vec<UpstreamLangSummary> = grouped
        .into_iter()
        .map(|(locale, (native_name, channels))| UpstreamLangSummary {
            locale,
            native_name,
            channels,
        })
        .collect();

    if json_out {
        let report = LangsReport {
            release_tag: index.release_tag,
            online,
            installed,
            upstream,
        };
        println!("{}", serde_json::to_string_pretty(&report)?);
        return Ok(());
    }

    println!(
        "Upstream translations index: {} ({})",
        index.release_tag,
        if online { "online" } else { "offline snapshot" }
    );
    if !installed.is_empty() {
        println!("Installed locally: {}", installed.join(", "));
    }
    for lang in &upstream {
        let channels = lang
            .channels
            .iter()
            .map(|c| format!("{}={}/{}", c.resource_id, c.approved, c.total))
            .collect::<Vec<_>>()
            .join(", ");
        println!("  {:8} ({}) -> {}", lang.locale, lang.native_name, channels);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_translations_index_parses_and_has_known_locales() {
        let index = load_fallback_index().unwrap();
        assert_eq!(index.schema_version, 1);
        assert_eq!(index.release_tag, "v1.3.0");
        assert!(find_bundle_for_locale(&index, "ko").is_some());
        assert!(find_bundle_for_locale(&index, "ru").is_some());
        assert!(find_bundle_for_locale(&index, "zh-Hant").is_some());
    }

    #[test]
    fn safe_rel_path_rejects_zip_slip() {
        assert!(safe_rel_path("../evil.sqlite").is_err());
        assert!(safe_rel_path("/etc/passwd").is_err());
        assert!(safe_rel_path("\\windows\\system32").is_err());
        assert!(safe_rel_path("C:/evil.sqlite").is_err());
        assert!(safe_rel_path("ko/bad\0.sqlite").is_err());
        assert_eq!(
            safe_rel_path("ko/radio.sqlite").unwrap(),
            PathBuf::from("ko/radio.sqlite")
        );
    }

    fn make_stored_zip(entry_name: &str, data: &[u8]) -> Vec<u8> {
        let mut crc = 0xFFFF_FFFFu32;
        for &b in data {
            crc ^= u32::from(b);
            for _ in 0..8 {
                crc = if crc & 1 != 0 {
                    (crc >> 1) ^ 0xEDB8_8320
                } else {
                    crc >> 1
                };
            }
        }
        let crc = !crc;
        let name = entry_name.as_bytes();
        let mut out = Vec::new();
        out.extend_from_slice(b"PK\x03\x04");
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(name.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(name);
        out.extend_from_slice(data);

        let cd_offset = out.len() as u32;
        out.extend_from_slice(b"PK\x01\x02");
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(name.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(name);
        let cd_size = out.len() as u32 - cd_offset;

        out.extend_from_slice(b"PK\x05\x06");
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&cd_size.to_le_bytes());
        out.extend_from_slice(&cd_offset.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out
    }

    #[test]
    fn offline_fetch_language_packs_uses_local_index_and_zip() {
        let dir = tempfile::tempdir().unwrap();
        let db_dir = dir.path().join("db");
        let zip_bytes = make_stored_zip("ko/radio.sqlite", b"sqlite-stub");
        let digest = sha256_hex(&zip_bytes);
        fs::write(dir.path().join("pack.ko.zip"), &zip_bytes).unwrap();

        let index = TranslationsIndex {
            schema_version: 1,
            release_tag: "v-test".to_string(),
            locales: BTreeMap::new(),
            locale_fallbacks: BTreeMap::new(),
            packs: vec![PackEntry {
                locale: "ko".to_string(),
                native_name: "한국어".to_string(),
                resource_id: "radio".to_string(),
                audio_revision: String::new(),
                subtitle_revision: String::new(),
                tier: String::new(),
                coverage: Coverage::default(),
                bundle_zip: Some(BundleZip {
                    filename: "pack.ko.zip".to_string(),
                    url: "https://example.invalid/pack.ko.zip".to_string(),
                    sha256: digest,
                    bytes: zip_bytes.len() as u64,
                }),
            }],
        };
        fs::write(
            dir.path().join("index.json"),
            serde_json::to_string(&index).unwrap(),
        )
        .unwrap();

        let loaded = load_local_index(&[dir.path().to_path_buf()]).unwrap();
        let installed = fetch_language_packs_with_index(
            &db_dir,
            &["ko".to_string()],
            &[dir.path().to_path_buf()],
            false,
            &loaded,
        )
        .unwrap();
        assert_eq!(installed.len(), 1);
        assert_eq!(installed[0].source, "local-zip");
        assert!(db_dir.join("languages/ko/radio.sqlite").is_file());
    }
}
