//! Self-updater for LeonidaSub (`leonidasub-pack update [mods_dir] [--check] [--auto] [--force] [--json]`).
//!
//! Queries GitHub Releases (`Rakanrkk/LeonidaSub`), verifies `SHA256SUMS.txt` against the
//! platform release archive, and atomically updates the plugin and helper binaries while
//! preserving the user's `LeonidaSub.toml` and `LeonidaSub/db/` untouched.

use crate::discovery;
use crate::fetch::{
    locate_central_directory, parse_central_directory, write_decoded_entry, ZipCdEntry,
};
pub use crate::program::sha256_hex;
use crate::{
    program::{self, parse_semver, Snapshot, RECEIPT},
    request_error, TempFileGuard,
};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const LATEST_RELEASE_API: &str = "https://api.github.com/repos/Rakanrkk/LeonidaSub/releases/latest";
const LATEST_RELEASE_WEB: &str = "https://github.com/Rakanrkk/LeonidaSub/releases/latest";
const RELEASE_DOWNLOAD_BASE: &str = "https://github.com/Rakanrkk/LeonidaSub/releases/download";
const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
const UPDATER: &str = "leonidasub-pack.exe";
const AUTO_THROTTLE_SECS: u64 = 6 * 3600;

#[derive(Debug, Clone, Copy, Default)]
pub struct UpdateOptions {
    pub check_only: bool,
    pub auto: bool,
    pub force: bool,
    pub json: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UpdateReport {
    pub ok: bool,
    pub status: String,
    pub current: String,
    pub latest: String,
    pub restart_required: bool,
    pub languages_updated: Vec<String>,
    pub detail: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct UpdateState {
    last_checked_unix: u64,
    last_status: String,
    current: String,
    latest: String,
    #[serde(default)]
    lang_sha256: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
enum TargetPlatform {
    WindowsX64,
    LinuxX64,
    MacosArm64,
}

impl TargetPlatform {
    fn asset_name(self) -> &'static str {
        match self {
            Self::WindowsX64 => "LeonidaSub-windows-x64.zip",
            Self::LinuxX64 => "LeonidaSub-linux-x64.tar.gz",
            Self::MacosArm64 => "LeonidaSub-macos-arm64.zip",
        }
    }
}

struct LatestReleaseInfo {
    tag: String,
    asset_url: String,
    sums_url: String,
}

enum InstallOutcome {
    Updated { restart_required: bool },
    Skipped { detail: String },
}

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn detect_target_platform(mods_dir: &Path) -> TargetPlatform {
    let has_pengvin = mods_dir.join(discovery::PENGVIN_LIBRARY).is_file()
        || mods_dir
            .join(discovery::PENGVIN_MOD_ID)
            .join(discovery::PENGVIN_LIBRARY)
            .is_file()
        || mods_dir
            .file_name()
            .is_some_and(|n| n.eq_ignore_ascii_case(discovery::PENGVIN_MOD_ID));
    if has_pengvin {
        return TargetPlatform::LinuxX64;
    }
    let has_windows_layout = mods_dir.join(discovery::HOOK).is_file()
        || mods_dir.join("LeonidaSub.asi").is_file()
        || mods_dir.join(discovery::VISE_CORE).is_file()
        || discovery::is_pure_vise_dir(mods_dir);
    if has_windows_layout {
        return TargetPlatform::WindowsX64;
    }
    #[cfg(target_os = "macos")]
    {
        TargetPlatform::MacosArm64
    }
    #[cfg(target_os = "linux")]
    {
        TargetPlatform::LinuxX64
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        TargetPlatform::WindowsX64
    }
}

fn plugin_dest_for_mods(mods_dir: &Path) -> PathBuf {
    let parent_vise = discovery::regular(&mods_dir.join(discovery::VISE_CORE), false)
        && !discovery::regular(&mods_dir.join(discovery::HOOK), false)
        && mods_dir.join("plugins").is_dir();
    if parent_vise {
        discovery::resolve_plugin_dest(&mods_dir.join("plugins"), "LeonidaSub.asi")
    } else {
        discovery::resolve_plugin_dest(mods_dir, "LeonidaSub.asi")
    }
}

/// Remove stale `*.old_*` backup files left behind by previous in-use hot updates.
/// Silently ignores files that are still locked by a running process.
pub fn cleanup_old_files(dir: &Path) -> usize {
    let mut removed = 0usize;
    let candidates = [
        dir.to_path_buf(),
        dir.join("plugins"),
        dir.join("leonidasub"),
        dir.join("LeonidaSub"),
    ];
    let mut visited = Vec::new();
    for subdir in candidates {
        if !subdir.is_dir() {
            continue;
        }
        let canon = subdir.canonicalize().unwrap_or_else(|_| subdir.clone());
        if visited.contains(&canon) {
            continue;
        }
        visited.push(canon);
        let Ok(entries) = fs::read_dir(&subdir) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(ft) = entry.file_type() else {
                continue;
            };
            if !ft.is_file() {
                continue;
            }
            let name = entry.file_name();
            if name.to_string_lossy().contains(".old_") && fs::remove_file(entry.path()).is_ok() {
                removed += 1;
            }
        }
    }
    removed
}

fn update_state_path(mods_dir: &Path) -> PathBuf {
    let sub = mods_dir.join("LeonidaSub");
    if sub.is_dir() {
        sub.join(".update-state.json")
    } else {
        mods_dir.join(".LeonidaSub-update-state.json")
    }
}

fn read_update_state(mods_dir: &Path) -> Option<UpdateState> {
    let path = update_state_path(mods_dir);
    let text = fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

fn write_update_state(mods_dir: &Path, state: &UpdateState) {
    let path = update_state_path(mods_dir);
    if let Ok(bytes) = serde_json::to_vec_pretty(state) {
        let _ = fs::write(path, bytes);
    }
}

fn check_throttle(mods_dir: &Path, current: &str, now: u64) -> Option<UpdateReport> {
    let state = read_update_state(mods_dir)?;
    let elapsed = now.saturating_sub(state.last_checked_unix);
    if elapsed < AUTO_THROTTLE_SECS {
        let remaining = AUTO_THROTTLE_SECS - elapsed;
        let latest = if state.latest.is_empty() {
            current.to_string()
        } else {
            state.latest
        };
        return Some(UpdateReport {
            ok: true,
            status: "throttled".to_string(),
            current: current.to_string(),
            latest,
            restart_required: false,
            languages_updated: Vec::new(),
            detail: format!("Checked {elapsed}s ago; next auto-check in {remaining}s"),
        });
    }
    None
}

fn resolve_latest_release(agent: &ureq::Agent, asset_name: &str) -> Result<LatestReleaseInfo> {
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
                    let asset_url = assets
                        .iter()
                        .find(|a| a.get("name").and_then(|n| n.as_str()) == Some(asset_name))
                        .and_then(|a| a.get("browser_download_url").and_then(|u| u.as_str()))
                        .with_context(|| format!("{asset_name} not found in latest release"))?;
                    let sums_url = assets
                        .iter()
                        .find(|a| a.get("name").and_then(|n| n.as_str()) == Some("SHA256SUMS.txt"))
                        .and_then(|a| a.get("browser_download_url").and_then(|u| u.as_str()))
                        .context(
                            "SHA256SUMS.txt not found in latest release; refusing unverified update",
                        )?;
                    return Ok(LatestReleaseInfo {
                        tag: tag.to_string(),
                        asset_url: asset_url.to_string(),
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
        .map_err(request_error)
        .context("failed to query GitHub latest release (API & web redirect both failed)")?;
    let final_url = web_resp.get_url().to_string();
    let tag = extract_tag_from_release_url(&final_url)
        .context("could not extract a release tag from the GitHub redirect")?;
    Ok(LatestReleaseInfo {
        asset_url: format!("{RELEASE_DOWNLOAD_BASE}/{tag}/{asset_name}"),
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

fn installed_version(dir: &Path) -> Result<String> {
    let snapshot = Snapshot::read(dir)?;
    let plugin = "LeonidaSub.asi";
    if let Some(hash) = snapshot.files.get(plugin) {
        if snapshot.recorded.get(plugin) == Some(hash) {
            if let Some(version) = snapshot.version {
                return Ok(version);
            }
        }
        let previous: BTreeMap<String, program::Files> =
            serde_json::from_str(include_str!("legacy-files.json"))?;
        if let Some((version, _)) = previous
            .into_iter()
            .find(|(_, files)| files.get(plugin) == Some(hash))
        {
            return Ok(version);
        }
    }
    Ok(CURRENT_VERSION.to_owned())
}

fn find_db_dir_with_languages(mods_dir: &Path) -> Option<PathBuf> {
    [mods_dir.join("LeonidaSub").join("db"), mods_dir.join("db")]
        .into_iter()
        .find(|db| db.join("languages").is_dir())
}

fn installed_community_locales(db_dir: &Path) -> Vec<String> {
    let langs_dir = db_dir.join("languages");
    let Ok(entries) = fs::read_dir(langs_dir) else {
        return Vec::new();
    };
    let mut locales = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let has_sqlite = fs::read_dir(&path)
            .into_iter()
            .flatten()
            .flatten()
            .any(|e| {
                e.path()
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("sqlite"))
            });
        if has_sqlite {
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                locales.push(name.to_string());
            }
        }
    }
    locales.sort();
    locales
}

fn sync_installed_languages_best_effort(mods_dir: &Path, state: &mut UpdateState) -> Vec<String> {
    let Some(db_dir) = find_db_dir_with_languages(mods_dir) else {
        return Vec::new();
    };
    let locales = installed_community_locales(&db_dir);
    if locales.is_empty() {
        return Vec::new();
    }
    let Ok((index, online)) = crate::langs::fetch_index() else {
        return Vec::new();
    };
    if !online {
        return Vec::new();
    }

    let mut updated = Vec::new();
    for locale in locales {
        let Some(bundle) = crate::langs::find_bundle_for_locale(&index, &locale) else {
            continue;
        };
        if state
            .lang_sha256
            .get(&locale)
            .is_some_and(|prev| prev.eq_ignore_ascii_case(&bundle.sha256))
        {
            continue;
        }
        if crate::langs::fetch_language_packs_with_index(
            &db_dir,
            std::slice::from_ref(&locale),
            &[],
            true,
            &index,
        )
        .is_ok()
        {
            state
                .lang_sha256
                .insert(locale.clone(), bundle.sha256.clone());
            updated.push(locale);
        }
    }
    updated
}

pub fn cmd_update(mods_dir: &Path, check_only: bool) -> Result<()> {
    cmd_update_with_options(
        mods_dir,
        UpdateOptions {
            check_only,
            auto: false,
            force: false,
            json: false,
        },
    )
}

fn emit_report(report: &UpdateReport, opts: UpdateOptions) -> Result<()> {
    if opts.json {
        println!("{}", serde_json::to_string(report)?);
    }
    Ok(())
}

pub fn cmd_update_with_options(mods_dir: &Path, opts: UpdateOptions) -> Result<()> {
    cleanup_old_files(mods_dir);

    if !opts.json {
        println!("=== LeonidaSub Updater ===");
        println!("Updater version:   v{CURRENT_VERSION}");
        println!("Target mods dir:   {}", mods_dir.display());
    }
    let installed = installed_version(mods_dir)?;
    let now = now_unix_secs();

    if opts.auto && !opts.force {
        if let Some(report) = check_throttle(mods_dir, &installed, now) {
            if !opts.json {
                println!("{}", report.detail);
            }
            return emit_report(&report, opts);
        }
    }

    let platform = detect_target_platform(mods_dir);
    let asset_name = platform.asset_name();

    let agent = ureq::AgentBuilder::new()
        .https_only(true)
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(120))
        .user_agent(&format!("LeonidaSub-Pack/{CURRENT_VERSION}"))
        .build();

    let rel = resolve_latest_release(&agent, asset_name)?;
    let tag = rel.tag.as_str();
    let latest_clean = tag.trim_start_matches(['v', 'V']).to_string();
    if !opts.json {
        println!("Latest release:    {tag}");
    }

    let mut state = read_update_state(mods_dir).unwrap_or_default();
    state.last_checked_unix = now;
    state.current = installed.clone();
    state.latest = latest_clean.clone();

    if is_up_to_date(&installed, tag)? {
        let languages_updated = if !opts.check_only {
            sync_installed_languages_best_effort(mods_dir, &mut state)
        } else {
            Vec::new()
        };
        state.last_status = "up_to_date".to_string();
        write_update_state(mods_dir, &state);
        if !opts.json {
            println!(
                "No newer release than v{installed}. Use Setup to repair missing or edited files."
            );
        }
        let report = UpdateReport {
            ok: true,
            status: "up_to_date".to_string(),
            current: installed,
            latest: latest_clean,
            restart_required: false,
            languages_updated,
            detail: "Already up to date".to_string(),
        };
        return emit_report(&report, opts);
    }

    if opts.check_only {
        state.last_status = "update_available".to_string();
        write_update_state(mods_dir, &state);
        if !opts.json {
            println!("Update available: v{installed} -> {tag}");
            println!(
                "Run `leonidasub-pack update` or double-click `update-leonidasub.bat` to install."
            );
        }
        let report = UpdateReport {
            ok: true,
            status: "update_available".to_string(),
            current: installed.clone(),
            latest: latest_clean,
            restart_required: false,
            languages_updated: Vec::new(),
            detail: format!("Update available: v{installed} -> {tag}"),
        };
        return emit_report(&report, opts);
    }

    let asset_url = rel.asset_url.as_str();
    let sums_url = rel.sums_url.as_str();

    if !opts.json {
        println!("Downloading {asset_name}...");
    }
    let mut archive_bytes = Vec::new();
    agent
        .get(asset_url)
        .call()
        .map_err(request_error)
        .with_context(|| format!("failed to download {asset_name}"))?
        .into_reader()
        .read_to_end(&mut archive_bytes)?;

    let actual_sha = sha256_hex(&archive_bytes);
    let sums_txt = agent
        .get(sums_url)
        .call()
        .map_err(request_error)
        .context("failed to download SHA256SUMS.txt")?
        .into_string()?;
    let expected_sha = parse_sha256_for(&sums_txt, asset_name).with_context(|| {
        format!("SHA256SUMS.txt does not contain a valid SHA-256 entry for {asset_name}")
    })?;
    if !expected_sha.eq_ignore_ascii_case(&actual_sha) {
        bail!("SHA-256 mismatch! expected={expected_sha}, got={actual_sha}");
    }
    if !opts.json {
        println!("SHA-256 verified:  {actual_sha}");
    }

    let outcome = match platform {
        TargetPlatform::WindowsX64 => {
            install_windows_archive(mods_dir, &archive_bytes, tag, opts.auto, opts.json)?
        }
        TargetPlatform::MacosArm64 => install_macos_archive(mods_dir, &archive_bytes, opts.json)?,
        TargetPlatform::LinuxX64 => install_linux_tar_gz(mods_dir, &archive_bytes, opts.json)?,
    };

    match outcome {
        InstallOutcome::Skipped { detail } => {
            state.last_status = "skipped".to_string();
            write_update_state(mods_dir, &state);
            if !opts.json {
                println!("Skipped update: {detail}");
            }
            let report = UpdateReport {
                ok: true,
                status: "skipped".to_string(),
                current: installed,
                latest: latest_clean,
                restart_required: false,
                languages_updated: Vec::new(),
                detail,
            };
            emit_report(&report, opts)
        }
        InstallOutcome::Updated { restart_required } => {
            let _ = index_radio_best_effort(mods_dir);
            let languages_updated = sync_installed_languages_best_effort(mods_dir, &mut state);
            state.current = latest_clean.clone();
            state.last_status = "updated".to_string();
            write_update_state(mods_dir, &state);
            if !opts.json {
                println!("\nUpdated to {tag} successfully!");
                println!(
                    "Start the game to load the updated plugin. Your settings and library were kept."
                );
            }
            let report = UpdateReport {
                ok: true,
                status: "updated".to_string(),
                current: latest_clean.clone(),
                latest: latest_clean,
                restart_required,
                languages_updated,
                detail: format!("Updated to {tag}"),
            };
            emit_report(&report, opts)
        }
    }
}

fn find_audio_rpf_for_mods(mods_dir: &Path) -> Option<PathBuf> {
    for root in mods_dir.ancestors().take(3) {
        let candidate = root.join("audio.rpf");
        if candidate.is_file() {
            return Some(candidate);
        }
        if let Ok(line) = fs::read_to_string(root.join("game-dir.txt")) {
            let path = Path::new(line.trim_start_matches('\u{feff}').trim().trim_matches('"'));
            let candidate = root.join(path).join("audio.rpf");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

fn index_radio_best_effort(mods_dir: &Path) -> bool {
    let db_dir = [mods_dir.join("db"), mods_dir.join("LeonidaSub").join("db")]
        .into_iter()
        .find(|db| {
            let radio_dir = db.join("radio");
            radio_dir.join("tracks.sqlite").is_file()
                && !radio_dir.join("recordings.v1.json").is_file()
        });
    let Some(db_dir) = db_dir else {
        return false;
    };
    let Some(archive) = find_audio_rpf_for_mods(mods_dir) else {
        return false;
    };
    crate::index_radio::run(&archive, &db_dir).is_ok()
}

fn transaction_id() -> Result<String> {
    Ok(format!(
        "{}_{}",
        std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()
    ))
}

#[cfg_attr(not(test), allow(dead_code))]
fn install_archive(mods_dir: &Path, zip_bytes: &[u8], version: &str) -> Result<()> {
    match install_windows_archive(mods_dir, zip_bytes, version, false, false)? {
        InstallOutcome::Updated { .. } => Ok(()),
        InstallOutcome::Skipped { detail } => bail!("{detail}"),
    }
}

fn install_windows_archive(
    mods_dir: &Path,
    zip_bytes: &[u8],
    version: &str,
    auto_mode: bool,
    quiet: bool,
) -> Result<InstallOutcome> {
    let (cd_off, cd_size) = locate_central_directory(zip_bytes)?;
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
    let _lock = program::lock(mods_dir)?;
    let before = Snapshot::read(mods_dir)?;
    let mut next = before.recorded.clone();
    if let Some(installed) = &before.version {
        if parse_semver(installed).context("Invalid version in LeonidaSub.install.json")?
            > parse_semver(version).context("Invalid update version")?
        {
            bail!("Installed version {installed} is newer than {version}. Download the latest installer.");
        }
    }

    let id = transaction_id()?;
    let mut staged = Vec::new();
    for name in [
        "LeonidaSub.asi",
        UPDATER,
        "install-subtitles.bat",
        "update-leonidasub.bat",
        "LeonidaSub.example.toml",
        "LeonidaSub.toml",
    ] {
        let mut matches = entries.iter().filter(|entry| entry.name == name);
        let entry = matches.next().with_context(|| format!("missing {name}"))?;
        if matches.next().is_some() {
            bail!("duplicate entry for {name}");
        }
        let dst = if name == "LeonidaSub.asi" {
            plugin_dest_for_mods(mods_dir)
        } else {
            mods_dir.join(name)
        };
        if program::exists(&dst, false)? && name == "LeonidaSub.toml" {
            if !quiet {
                println!("  [keep]   {name} (user config preserved)");
            }
            continue;
        }
        let stage_dir = dst.parent().unwrap_or(mods_dir);
        let stage_name = dst.file_name().and_then(|n| n.to_str()).unwrap_or(name);
        let part = stage_dir.join(format!("{stage_name}.part_{id}"));
        let file = File::create_new(&part)?;
        let guard = TempFileGuard(part);
        extract_entry(zip_bytes, entry, file).with_context(|| format!("extracting {name}"))?;
        if name != "LeonidaSub.toml" {
            let hash = program::digest(&guard.0)?;
            if before.changed(name, Some(&hash)) {
                let detail = format!(
                    "Local changes in {name}. Move the file out of the mods folder or run Setup --repair --save-changes before updating."
                );
                if auto_mode {
                    return Ok(InstallOutcome::Skipped { detail });
                }
                bail!("{detail}");
            }
            next.insert(name.to_owned(), hash.clone());
            if before.files.get(name) == Some(&hash) {
                continue;
            }
        }
        staged.push((dst, guard));
    }
    let part = mods_dir.join(format!("{RECEIPT}.part_{id}"));
    let mut receipt = File::create_new(&part)?;
    let guard = TempFileGuard(part);
    std::io::Write::write_all(&mut receipt, &program::receipt(version, &next)?)?;
    drop(receipt);
    staged.push((mods_dir.join(RECEIPT), guard));
    before.recheck(mods_dir)?;
    let restart_required =
        replace_staged_inner(staged, &id, next.get(UPDATER).map(String::as_str), quiet)
            .context("Close the game and any other installers, then retry the update")?;
    Ok(InstallOutcome::Updated { restart_required })
}

fn install_macos_archive(mods_dir: &Path, zip_bytes: &[u8], quiet: bool) -> Result<InstallOutcome> {
    let (cd_off, cd_size) = locate_central_directory(zip_bytes)?;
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
    let _lock = program::lock(mods_dir)?;

    let id = transaction_id()?;
    let mut staged = Vec::new();
    for entry in &entries {
        if entry.name.ends_with('/') || entry.name.ends_with('\\') || entry.name.contains('/') {
            continue;
        }
        let name = entry.name.as_str();
        if !matches!(
            name,
            "LeonidaSub.asi" | "leonidasub-pack" | "LeonidaSub.example.toml" | "LeonidaSub.toml"
        ) {
            continue;
        }
        let dst = if name == "LeonidaSub.asi" {
            plugin_dest_for_mods(mods_dir)
        } else {
            mods_dir.join(name)
        };
        if program::exists(&dst, false)? && name == "LeonidaSub.toml" {
            if !quiet {
                println!("  [keep]   {name} (user config preserved)");
            }
            continue;
        }
        let stage_dir = dst.parent().unwrap_or(mods_dir);
        let stage_name = dst.file_name().and_then(|n| n.to_str()).unwrap_or(name);
        let part = stage_dir.join(format!("{stage_name}.part_{id}"));
        let file = File::create_new(&part)?;
        let guard = TempFileGuard(part);
        extract_entry(zip_bytes, entry, file).with_context(|| format!("extracting {name}"))?;
        staged.push((dst, guard));
    }
    let restart_required = replace_staged_inner(staged, &id, None, quiet)?;
    Ok(InstallOutcome::Updated { restart_required })
}

fn install_linux_tar_gz(mods_dir: &Path, tar_bytes: &[u8], quiet: bool) -> Result<InstallOutcome> {
    fs::create_dir_all(mods_dir)?;
    let _lock = program::lock(mods_dir)?;
    let id = transaction_id()?;

    let archive_path = mods_dir.join(format!(".leonidasub-update-{id}.tar.gz"));
    let _archive_guard = TempFileGuard(archive_path.clone());
    fs::write(&archive_path, tar_bytes)?;

    let extract_dir = mods_dir.join(format!(".leonidasub-extract-{id}"));
    fs::create_dir_all(&extract_dir)?;
    struct DirCleanup(PathBuf);
    impl Drop for DirCleanup {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    let _extract_guard = DirCleanup(extract_dir.clone());

    let status = Command::new("tar")
        .arg("-xzf")
        .arg(&archive_path)
        .arg("-C")
        .arg(&extract_dir)
        .status()
        .context("failed to invoke system `tar` to extract Linux release archive")?;
    if !status.success() {
        bail!("system `tar -xzf` exited with {status}");
    }

    let pengvin_dir = if mods_dir.join(discovery::PENGVIN_MOD_ID).is_dir() {
        mods_dir.join(discovery::PENGVIN_MOD_ID)
    } else {
        mods_dir.to_path_buf()
    };

    let mut staged = Vec::new();
    for entry in fs::read_dir(&extract_dir)?.flatten() {
        let src = entry.path();
        if !src.is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        let dst = match name.as_str() {
            n if n == discovery::PENGVIN_LIBRARY => pengvin_dir.join(n),
            "leonidasub-pack" | "LeonidaSub.example.toml" | "LeonidaSub.toml" => {
                mods_dir.join(&name)
            }
            _ => continue,
        };
        if program::exists(&dst, false)? && name == "LeonidaSub.toml" {
            if !quiet {
                println!("  [keep]   {name} (user config preserved)");
            }
            continue;
        }
        let stage_dir = dst.parent().unwrap_or(mods_dir);
        fs::create_dir_all(stage_dir)?;
        let part = stage_dir.join(format!("{name}.part_{id}"));
        fs::copy(&src, &part)?;
        staged.push((dst, TempFileGuard(part)));
    }

    let restart_required = replace_staged_inner(staged, &id, None, quiet)?;
    Ok(InstallOutcome::Updated { restart_required })
}

fn extract_entry(zip: &[u8], entry: &ZipCdEntry, file: File) -> Result<()> {
    let lfh = usize::try_from(entry.lfh_offset)?;
    let header = zip
        .get(lfh..lfh.saturating_add(30))
        .context("truncated ZIP header")?;
    if &header[..4] != b"PK\x03\x04" || entry.uncomp_size == 0 {
        bail!("invalid ZIP entry");
    }
    let name_len = u16::from_le_bytes([header[26], header[27]]) as usize;
    let extra_len = u16::from_le_bytes([header[28], header[29]]) as usize;
    let name_start = lfh.checked_add(30).context("ZIP header offset overflow")?;
    let name_end = name_start
        .checked_add(name_len)
        .context("ZIP filename offset overflow")?;
    if zip.get(name_start..name_end) != Some(entry.name.as_bytes()) {
        bail!("ZIP filename mismatch");
    }
    let start = name_end
        .checked_add(extra_len)
        .context("ZIP data offset overflow")?;
    let end = start
        .checked_add(usize::try_from(entry.comp_size)?)
        .context("ZIP size overflow")?;
    let compressed = zip.get(start..end).context("truncated ZIP entry")?;
    write_decoded_entry(compressed, entry, false, file)
}

fn is_in_use_error(err: &io::Error) -> bool {
    err.kind() == io::ErrorKind::PermissionDenied || matches!(err.raw_os_error(), Some(5 | 32))
}

#[cfg_attr(not(test), allow(dead_code))]
fn replace_staged(
    staged: Vec<(PathBuf, TempFileGuard)>,
    id: &str,
    expected_updater: Option<&str>,
) -> Result<()> {
    replace_staged_inner(staged, id, expected_updater, false).map(|_| ())
}

fn replace_staged_inner(
    staged: Vec<(PathBuf, TempFileGuard)>,
    id: &str,
    expected_updater: Option<&str>,
    quiet: bool,
) -> Result<bool> {
    let mut installed = Vec::new();
    let mut restart_required = false;
    #[cfg(not(windows))]
    let _ = expected_updater;
    #[cfg(windows)]
    let mut running = None;
    let result: Result<()> = (|| {
        for (dst, part) in &staged {
            let name = dst.file_name().unwrap().to_string_lossy();
            let old = if dst.try_exists()? {
                if name == "LeonidaSub.toml" {
                    continue;
                }
                let backup = dst.with_file_name(format!("{name}.old_{id}"));
                if program::exists(&backup, false)? {
                    bail!("backup already exists: {}", backup.display());
                }
                #[cfg(windows)]
                if name == UPDATER
                    && dst.canonicalize()? == std::env::current_exe()?.canonicalize()?
                {
                    running = Some(open_running_updater(dst)?);
                }
                fs::rename(dst, &backup)
                    .with_context(|| format!("failed to move {} aside", dst.display()))?;
                Some(backup)
            } else {
                None
            };
            installed.push((dst, old));
            fs::rename(&part.0, dst)
                .with_context(|| format!("failed to install {}", dst.display()))?;
            if !quiet {
                println!("  [update] {name}");
            }
        }
        Ok(())
    })();

    if let Err(err) = result {
        let mut failures = Vec::new();
        for (dst, old) in installed.iter().rev() {
            let restore = match old {
                Some(backup) => fs::rename(backup, dst),
                None => fs::remove_file(dst),
            };
            if let Err(e) = restore {
                if old.is_some() || e.kind() != io::ErrorKind::NotFound {
                    failures.push(format!("{} ({e})", dst.display()));
                }
            }
        }
        if !failures.is_empty() {
            return Err(err.context(format!(
                "could not roll back {} (backup suffix .old_{id})",
                failures.join(", ")
            )));
        }
        return Err(err);
    }

    for (dst, backup) in installed {
        let Some(path) = backup else { continue };
        #[cfg(windows)]
        if dst.file_name().is_some_and(|n| n == UPDATER) {
            if let Some(file) = running.take() {
                if let Err(e) = defer_cleanup(dst, file, id, expected_updater) {
                    if !quiet {
                        eprintln!(
                            "Update installed, but could not schedule cleanup of {}: {e:#}",
                            path.display()
                        );
                    }
                }
                continue;
            }
        }
        if let Err(e) = fs::remove_file(&path) {
            if is_in_use_error(&e) {
                restart_required = true;
            } else if !quiet {
                eprintln!(
                    "Updated {}, but could not remove {}: {e}",
                    dst.display(),
                    path.display()
                );
            }
        }
    }
    Ok(restart_required)
}

#[cfg(windows)]
fn open_running_updater(exe: &Path) -> io::Result<File> {
    use std::os::windows::fs::OpenOptionsExt;

    const DELETE: u32 = 0x10000;
    const FILE_READ_ATTRIBUTES: u32 = 0x80;
    File::options()
        .access_mode(DELETE | FILE_READ_ATTRIBUTES)
        .open(exe)
}

#[cfg(windows)]
const CLEANUP_ID: &str = "LEONIDASUB_UPDATE_ID";

#[cfg(windows)]
fn defer_cleanup(exe: &Path, previous: File, id: &str, expected: Option<&str>) -> Result<()> {
    use std::os::windows::fs::OpenOptionsExt;
    use std::process::Stdio;

    const FILE_SHARE_READ: u32 = 1;
    let _pin = File::options()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(exe)?;
    if !program::exists(exe, false)? || expected != Some(program::digest(exe)?.as_str()) {
        bail!("installed updater does not match the verified archive");
    }
    let args: &[&str] = &["--finish-update"];
    #[cfg(test)]
    let args = tests::self_update::helper_args(args);
    let child = Command::new(exe.canonicalize()?)
        .args(args)
        .env(CLEANUP_ID, id)
        .stdin(previous)
        .stdout(Stdio::null())
        .spawn()?;
    drop(child);
    Ok(())
}

#[cfg(windows)]
pub fn finish_update() -> Result<()> {
    use std::ffi::c_void;
    use std::os::windows::{ffi::OsStrExt, io::AsRawHandle};
    use std::time::Instant;

    #[link(name = "kernel32")]
    extern "system" {
        fn GetFinalPathNameByHandleW(
            file: *mut c_void,
            path: *mut u16,
            len: u32,
            flags: u32,
        ) -> u32;
        fn SetFileInformationByHandle(
            file: *mut c_void,
            class: i32,
            info: *const u8,
            size: u32,
        ) -> i32;
    }

    let id = std::env::var(CLEANUP_ID).context("missing update transaction")?;
    if !id
        .split_once('_')
        .is_some_and(|(pid, stamp)| pid.parse::<u32>().is_ok() && stamp.parse::<u128>().is_ok())
    {
        bail!("invalid update transaction");
    }
    let exe = std::env::current_exe()?.canonicalize()?;
    let backup = exe.with_file_name(format!("{UPDATER}.old_{id}"));
    let expected: Vec<_> = backup.as_os_str().encode_wide().collect();
    let mut path = vec![0; expected.len() + 1];
    // The inherited stdin refers to the original file opened before the rename.
    let file = io::stdin().as_raw_handle();
    let len = unsafe { GetFinalPathNameByHandleW(file, path.as_mut_ptr(), path.len() as u32, 0) };
    if len as usize != expected.len() || path[..expected.len()] != expected {
        bail!("unexpected update backup handle");
    }

    const FILE_DISPOSITION_INFO: i32 = 4;
    let start = Instant::now();
    loop {
        // Windows releases the old executable image shortly after the updater exits.
        if unsafe { SetFileInformationByHandle(file, FILE_DISPOSITION_INFO, &1, 1) } != 0 {
            return Ok(());
        }
        let err = io::Error::last_os_error();
        if !matches!(err.raw_os_error(), Some(5 | 32)) || start.elapsed() >= Duration::from_secs(5)
        {
            return Err(err).with_context(|| format!("could not remove {}", backup.display()));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn is_up_to_date(current: &str, latest: &str) -> Result<bool> {
    let installed = parse_semver(current).context("invalid installed version")?;
    let available = parse_semver(latest).context("expected a stable vMAJOR.MINOR.PATCH release")?;
    Ok(available <= installed)
}

fn parse_sha256_for<'a>(sums: &'a str, filename: &str) -> Option<&'a str> {
    let mut expected = None;
    for raw_line in sums.lines() {
        let line = raw_line.trim_start_matches('\u{feff}').trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.split_whitespace();
        let (Some(hash), Some(name)) = (parts.next(), parts.next()) else {
            continue;
        };
        if name
            .strip_prefix('*')
            .unwrap_or(name)
            .eq_ignore_ascii_case(filename)
        {
            if expected.is_some()
                || parts.next().is_some()
                || hash.len() != 64
                || !hash.bytes().all(|b| b.is_ascii_hexdigit())
            {
                return None;
            }
            expected = Some(hash);
        }
    }
    expected
}

#[cfg(test)]
mod tests {
    use super::*;

    mod install;
    #[cfg(windows)]
    pub(super) mod self_update;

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
        assert!(is_up_to_date("0.2.0", "0.1.9").unwrap());
        assert!(is_up_to_date("0.1.0", "v0.1.0").unwrap());
        assert!(!is_up_to_date("0.1.0", "v0.1.1").unwrap());
        assert!(!is_up_to_date("0.1.9", "0.2.0").unwrap());
    }

    #[test]
    fn malformed_tags_and_ambiguous_checksums_are_rejected() {
        for tag in [
            "latest",
            "v1",
            "1.2",
            "1.2.3.4",
            "v1.2.3-rc1",
            "vv1.2.3",
            "v1.02.3",
        ] {
            assert!(is_up_to_date("0.1.2", tag).is_err(), "{tag}");
        }
        let hash = "a".repeat(64);
        for sums in [
            format!("{hash}  release.zip\n{hash} *release.zip"),
            format!("{hash}  release.zip another.zip"),
            format!("{hash}  **release.zip"),
        ] {
            assert_eq!(parse_sha256_for(&sums, "release.zip"), None, "{sums}");
        }
    }

    #[test]
    fn extracts_tag_from_github_redirect_url() {
        assert_eq!(
            extract_tag_from_release_url(
                "https://github.com/Rakanrkk/LeonidaSub/releases/tag/v0.1.2"
            ),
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

    #[test]
    fn find_audio_rpf_for_mods_checks_ancestors_and_game_dir_txt() {
        let id = transaction_id().unwrap();
        let root = std::env::temp_dir().join(format!("leonida_rpf_probe_{id}"));
        let mods = root.join("Larp").join("mods");
        let game = root.join("Game");
        fs::create_dir_all(&mods).unwrap();
        fs::create_dir_all(&game).unwrap();

        assert_eq!(find_audio_rpf_for_mods(&mods), None);

        let rpf = game.join("audio.rpf");
        fs::write(&rpf, b"stub").unwrap();
        fs::write(
            root.join("Larp").join("game-dir.txt"),
            format!("\u{feff}\"{}\"\r\n", game.display()),
        )
        .unwrap();
        assert_eq!(find_audio_rpf_for_mods(&mods), Some(rpf));

        let direct_rpf = root.join("Larp").join("audio.rpf");
        fs::write(&direct_rpf, b"stub").unwrap();
        assert_eq!(find_audio_rpf_for_mods(&mods), Some(direct_rpf));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn index_radio_best_effort_skips_when_db_or_rpf_missing_or_already_indexed() {
        let id = transaction_id().unwrap();
        let root = std::env::temp_dir().join(format!("leonida_rpf_skip_{id}"));
        let mods = root.join("mods");
        let radio = mods.join("db").join("radio");
        fs::create_dir_all(&radio).unwrap();

        assert!(!index_radio_best_effort(&mods));

        fs::write(radio.join("tracks.sqlite"), b"not-a-db").unwrap();
        assert!(!index_radio_best_effort(&mods));

        fs::write(root.join("audio.rpf"), b"not-an-rpf").unwrap();
        assert!(!index_radio_best_effort(&mods));

        fs::write(radio.join("recordings.v1.json"), b"{}").unwrap();
        assert!(!index_radio_best_effort(&mods));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn cleanup_old_files_removes_stale_backups_in_mods_plugins_and_leonidasub() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join("plugins")).unwrap();
        fs::create_dir_all(root.join("leonidasub")).unwrap();

        fs::write(root.join("LeonidaSub.asi.old_1_2"), b"stale1").unwrap();
        fs::write(root.join("plugins/LeonidaSub.asi.old_3_4"), b"stale2").unwrap();
        fs::write(
            root.join("leonidasub/libleonidasub_pengvin.so.old_5_6"),
            b"stale3",
        )
        .unwrap();
        fs::write(root.join("LeonidaSub.asi"), b"active").unwrap();
        fs::write(root.join("LeonidaSub.toml"), b"cfg").unwrap();

        let removed = cleanup_old_files(root);
        assert_eq!(removed, 3);
        assert!(!root.join("LeonidaSub.asi.old_1_2").exists());
        assert!(!root.join("plugins/LeonidaSub.asi.old_3_4").exists());
        assert!(!root
            .join("leonidasub/libleonidasub_pengvin.so.old_5_6")
            .exists());
        assert!(root.join("LeonidaSub.asi").is_file());
        assert!(root.join("LeonidaSub.toml").is_file());
    }

    #[test]
    fn auto_update_throttles_within_six_hours_and_respects_expiry() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join("LeonidaSub")).unwrap();

        let now = 1_700_000_000u64;
        let state = UpdateState {
            last_checked_unix: now - 3600,
            last_status: "up_to_date".to_string(),
            current: "1.0.0".to_string(),
            latest: "1.0.0".to_string(),
            lang_sha256: BTreeMap::new(),
        };
        write_update_state(root, &state);
        assert!(root.join("LeonidaSub/.update-state.json").is_file());

        let throttled = check_throttle(root, "1.0.0", now).expect("should throttle within 6h");
        assert!(throttled.ok);
        assert_eq!(throttled.status, "throttled");
        assert_eq!(throttled.current, "1.0.0");
        assert_eq!(throttled.latest, "1.0.0");
        assert!(!throttled.restart_required);

        // After 6 hours, throttle expires.
        assert!(check_throttle(root, "1.0.0", now + AUTO_THROTTLE_SECS).is_none());
    }

    #[test]
    fn update_report_json_contract_matches_schema() {
        let report = UpdateReport {
            ok: true,
            status: "update_available".to_string(),
            current: "1.0.0".to_string(),
            latest: "1.1.0".to_string(),
            restart_required: false,
            languages_updated: vec!["ko".to_string()],
            detail: "Update available: v1.0.0 -> v1.1.0".to_string(),
        };
        let raw = serde_json::to_string(&report).unwrap();
        let parsed: Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(parsed["ok"], Value::Bool(true));
        assert_eq!(parsed["status"], "update_available");
        assert_eq!(parsed["current"], "1.0.0");
        assert_eq!(parsed["latest"], "1.1.0");
        assert_eq!(parsed["restart_required"], Value::Bool(false));
        assert_eq!(parsed["languages_updated"], serde_json::json!(["ko"]));
        assert_eq!(parsed["detail"], "Update available: v1.0.0 -> v1.1.0");
    }

    #[test]
    fn in_use_error_detection_recognizes_permission_denied_and_sharing_violation() {
        assert!(is_in_use_error(&io::Error::new(
            io::ErrorKind::PermissionDenied,
            "in use"
        )));
        assert!(is_in_use_error(&io::Error::from_raw_os_error(5)));
        assert!(is_in_use_error(&io::Error::from_raw_os_error(32)));
        assert!(!is_in_use_error(&io::Error::new(
            io::ErrorKind::NotFound,
            "missing"
        )));
    }

    #[test]
    fn plugin_dest_uses_vise_plugins_dir_when_pure_vise() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::write(root.join(discovery::VISE_CORE), b"vise").unwrap();
        fs::create_dir_all(root.join("plugins")).unwrap();
        assert_eq!(
            plugin_dest_for_mods(root),
            root.join("plugins").join("LeonidaSub.asi")
        );
    }
}
