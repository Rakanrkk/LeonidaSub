//! Background auto-update runner and leftover cleanup for the Linux PengVIn plugin.

use leonida_core::config::AutoUpdateMode;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

const UPDATE_TIMEOUT: Duration = Duration::from_secs(120);
const POLL_INTERVAL: Duration = Duration::from_millis(50);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateOutcome {
    Updated { latest: Option<String> },
    UpdateAvailable { latest: Option<String> },
    UpToDate,
    Unavailable,
    Failed(String),
}

pub struct UpdaterTask {
    rx: Receiver<UpdateOutcome>,
    handle: Option<JoinHandle<()>>,
    manual: bool,
}

impl UpdaterTask {
    pub fn is_manual(&self) -> bool {
        self.manual
    }

    pub fn try_recv(&self) -> Option<UpdateOutcome> {
        self.rx.try_recv().ok()
    }

    pub fn join(mut self) {
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

pub fn spawn_cleanup_old_files(plugin_dir: PathBuf, mods_dir: PathBuf) -> JoinHandle<()> {
    thread::spawn(move || {
        cleanup_old_in_dir(&plugin_dir);
        if mods_dir != plugin_dir {
            cleanup_old_in_dir(&mods_dir);
        }
    })
}

fn cleanup_old_in_dir(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if name.contains(".old_") {
            if path.is_file() {
                let _ = fs::remove_file(&path);
            } else if path.is_dir() {
                let _ = fs::remove_dir_all(&path);
            }
        }
    }
}

pub fn resolve_mods_dir(plugin_dir: &Path) -> PathBuf {
    if let Some(parent) = plugin_dir.parent() {
        if !parent.as_os_str().is_empty() {
            return parent.to_path_buf();
        }
    }
    plugin_dir.to_path_buf()
}

pub fn find_updater_binary(plugin_dir: &Path, mods_dir: &Path) -> Option<PathBuf> {
    let candidates = [
        plugin_dir.join("leonidasub-pack"),
        mods_dir.join("leonidasub-pack"),
    ];
    for candidate in candidates {
        if candidate.is_file() {
            return Some(candidate);
        }
    }

    if let Some(home) = std::env::var_os("HOME") {
        let local_bin = PathBuf::from(home)
            .join(".local")
            .join("bin")
            .join("leonidasub-pack");
        if local_bin.is_file() {
            return Some(local_bin);
        }
    }

    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join("leonidasub-pack");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    None
}

pub fn spawn_update(
    plugin_dir: PathBuf,
    mods_dir: PathBuf,
    mode: AutoUpdateMode,
    manual: bool,
    stop_flag: Arc<AtomicBool>,
) -> UpdaterTask {
    let (tx, rx) = mpsc::channel();
    let handle = thread::spawn(move || {
        if stop_flag.load(Ordering::Acquire) {
            return;
        }
        let Some(bin) = find_updater_binary(&plugin_dir, &mods_dir) else {
            let _ = tx.send(UpdateOutcome::Unavailable);
            return;
        };

        let outcome = run_update_command(&bin, &mods_dir, mode, manual, &stop_flag);
        if !stop_flag.load(Ordering::Acquire) {
            let _ = tx.send(outcome);
        }
    });

    UpdaterTask {
        rx,
        handle: Some(handle),
        manual,
    }
}

fn run_update_command(
    bin: &Path,
    mods_dir: &Path,
    mode: AutoUpdateMode,
    manual: bool,
    stop_flag: &AtomicBool,
) -> UpdateOutcome {
    let mut cmd = Command::new(bin);
    cmd.arg("update").arg(mods_dir);
    if mode == AutoUpdateMode::NotifyOnly {
        cmd.arg("--check");
    }
    if manual {
        cmd.arg("--force");
    } else {
        cmd.arg("--auto");
    }
    cmd.arg("--json")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => return UpdateOutcome::Failed(e.to_string()),
    };

    let deadline = Instant::now() + UPDATE_TIMEOUT;
    loop {
        if stop_flag.load(Ordering::Acquire) {
            let _ = child.kill();
            let _ = child.wait();
            return UpdateOutcome::Failed("shutdown".to_owned());
        }
        match child.try_wait() {
            Ok(Some(_status)) => break,
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return UpdateOutcome::Failed("timeout".to_owned());
                }
                thread::sleep(POLL_INTERVAL);
            }
            Err(e) => return UpdateOutcome::Failed(e.to_string()),
        }
    }

    let output = match child.wait_with_output() {
        Ok(o) => o,
        Err(e) => return UpdateOutcome::Failed(e.to_string()),
    };
    let stdout = String::from_utf8_lossy(&output.stdout);
    parse_update_json(&stdout, output.status.success())
}

pub fn parse_update_json(raw: &str, exit_ok: bool) -> UpdateOutcome {
    let trimmed = raw.trim();
    let status = extract_json_string(trimmed, "status");
    let latest = extract_json_string(trimmed, "latest");

    match status.as_deref() {
        Some("updated") => UpdateOutcome::Updated { latest },
        Some("update_available") => UpdateOutcome::UpdateAvailable { latest },
        Some("up_to_date") => UpdateOutcome::UpToDate,
        Some(other) => UpdateOutcome::Failed(other.to_owned()),
        None if exit_ok => UpdateOutcome::UpToDate,
        None => UpdateOutcome::Failed("invalid response".to_owned()),
    }
}

fn extract_json_string(json: &str, key: &str) -> Option<String> {
    let pattern = format!("\"{key}\"");
    let mut search = json;
    while let Some(pos) = search.find(&pattern) {
        let after_key = &search[pos + pattern.len()..];
        let after_ws = after_key.trim_start();
        let Some(after_colon) = after_ws.strip_prefix(':') else {
            search = after_key;
            continue;
        };
        let value = after_colon.trim_start();
        let rest = value.strip_prefix('"')?;
        let mut out = String::new();
        let mut chars = rest.chars();
        while let Some(c) = chars.next() {
            match c {
                '\\' => {
                    if let Some(escaped) = chars.next() {
                        match escaped {
                            '"' => out.push('"'),
                            '\\' => out.push('\\'),
                            '/' => out.push('/'),
                            'n' => out.push('\n'),
                            'r' => out.push('\r'),
                            't' => out.push('\t'),
                            other => out.push(other),
                        }
                    }
                }
                '"' => return Some(out),
                other => out.push(other),
            }
        }
        return None;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_update_json_statuses() {
        assert_eq!(
            parse_update_json(r#"{"status":"updated","latest":"v1.2.3"}"#, true),
            UpdateOutcome::Updated {
                latest: Some("v1.2.3".to_owned())
            }
        );
        assert_eq!(
            parse_update_json(
                r#"{"status": "update_available", "latest": "v2.0.0"}"#,
                true
            ),
            UpdateOutcome::UpdateAvailable {
                latest: Some("v2.0.0".to_owned())
            }
        );
        assert_eq!(
            parse_update_json(r#"{"status":"up_to_date"}"#, true),
            UpdateOutcome::UpToDate
        );
        assert_eq!(
            parse_update_json(r#"{"status":"error"}"#, false),
            UpdateOutcome::Failed("error".to_owned())
        );
    }

    #[test]
    fn cleanup_removes_only_old_marker_files() {
        let dir = std::env::temp_dir().join("leonidasub_pengvin_cleanup_test");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let old_file = dir.join("libleonidasub_pengvin.so.old_123");
        let keep_file = dir.join("libleonidasub_pengvin.so");
        fs::write(&old_file, b"old").unwrap();
        fs::write(&keep_file, b"keep").unwrap();

        cleanup_old_in_dir(&dir);
        assert!(!old_file.exists());
        assert!(keep_file.exists());
        let _ = fs::remove_dir_all(&dir);
    }
}
