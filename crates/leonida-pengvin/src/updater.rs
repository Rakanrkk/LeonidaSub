//! Background auto-update runner and leftover cleanup for the Linux PengVIn plugin.

use leonida_core::config::AutoUpdateMode;
use leonida_core::updater_protocol::{parse_update_output, ParsedUpdate};
use std::fs;
use std::io::Read;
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
        if name.contains(".old_")
            && fs::symlink_metadata(&path).is_ok_and(|m| m.file_type().is_file())
        {
            let _ = fs::remove_file(&path);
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

    let stdout_reader = child.stdout.take().map(|mut pipe| {
        thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = pipe.read_to_end(&mut buf);
            buf
        })
    });

    let deadline = Instant::now() + UPDATE_TIMEOUT;
    let status = loop {
        if stop_flag.load(Ordering::Acquire) {
            let _ = child.kill();
            let _ = child.wait();
            if let Some(h) = stdout_reader {
                let _ = h.join();
            }
            return UpdateOutcome::Failed("shutdown".to_owned());
        }
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    if let Some(h) = stdout_reader {
                        let _ = h.join();
                    }
                    return UpdateOutcome::Failed("timeout".to_owned());
                }
                thread::sleep(POLL_INTERVAL);
            }
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                if let Some(h) = stdout_reader {
                    let _ = h.join();
                }
                return UpdateOutcome::Failed(e.to_string());
            }
        }
    };

    let stdout_bytes = stdout_reader
        .and_then(|h| h.join().ok())
        .unwrap_or_default();
    let stdout = String::from_utf8_lossy(&stdout_bytes);
    parse_update_json(&stdout, status.success())
}

pub fn parse_update_json(raw: &str, exit_ok: bool) -> UpdateOutcome {
    match parse_update_output(raw, exit_ok) {
        ParsedUpdate::Updated { latest } => UpdateOutcome::Updated { latest },
        ParsedUpdate::UpdateAvailable { latest } => UpdateOutcome::UpdateAvailable { latest },
        ParsedUpdate::UpToDate => UpdateOutcome::UpToDate,
        ParsedUpdate::Failed(err) => UpdateOutcome::Failed(err),
    }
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
            parse_update_json(r#"{"status":"throttled"}"#, true),
            UpdateOutcome::UpToDate
        );
        assert_eq!(
            parse_update_json(r#"{"status":"skipped"}"#, true),
            UpdateOutcome::UpToDate
        );
        assert_eq!(
            parse_update_json(r#"{"status":"error"}"#, false),
            UpdateOutcome::Failed("unexpected updater status: error".to_owned())
        );
    }

    #[test]
    fn cleanup_removes_only_old_marker_files() {
        let dir = std::env::temp_dir().join("leonidasub_pengvin_cleanup_test");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let old_file = dir.join("libleonidasub_pengvin.so.old_123");
        let keep_file = dir.join("libleonidasub_pengvin.so");
        let old_dir = dir.join("backup.old_dir");
        fs::write(&old_file, b"old").unwrap();
        fs::write(&keep_file, b"keep").unwrap();
        fs::create_dir_all(&old_dir).unwrap();

        cleanup_old_in_dir(&dir);
        assert!(!old_file.exists());
        assert!(keep_file.exists());
        assert!(old_dir.is_dir());
        let _ = fs::remove_dir_all(&dir);
    }
}
