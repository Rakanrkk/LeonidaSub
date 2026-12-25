use leonida_core::config::AutoUpdateMode;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const STARTUP_DELAY: Duration = Duration::from_secs(3);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdaterEvent {
    Updated {
        latest: Option<String>,
        manual: bool,
    },
    UpdateAvailable {
        latest: Option<String>,
        manual: bool,
    },
    UpToDate {
        manual: bool,
    },
    Unavailable {
        manual: bool,
    },
    Failed {
        error: String,
        manual: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateJson {
    pub status: String,
    pub latest: Option<String>,
}

pub struct Updater {
    stop: Arc<(Mutex<bool>, Condvar)>,
    in_flight: Arc<AtomicBool>,
    tx: Sender<UpdaterEvent>,
    rx: Receiver<UpdaterEvent>,
}

impl Updater {
    pub fn spawn_startup(asi_dir: PathBuf, mode: AutoUpdateMode) -> Self {
        let stop = Arc::new((Mutex::new(false), Condvar::new()));
        let in_flight = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel();

        let stop_bg = Arc::clone(&stop);
        let in_flight_bg = Arc::clone(&in_flight);
        let tx_bg = tx.clone();

        let _ = std::thread::Builder::new()
            .name("leonida-updater".to_string())
            .spawn(move || {
                cleanup_old_backups(&asi_dir);

                if mode == AutoUpdateMode::Off {
                    return;
                }
                if std::env::var_os("LEONIDASUB_DISABLE_AUTO_UPDATE").is_some_and(|v| v == "1") {
                    return;
                }

                let (lock, cvar) = &*stop_bg;
                let guard = lock.lock().unwrap_or_else(|e| e.into_inner());
                let (guard, _) = cvar
                    .wait_timeout_while(guard, STARTUP_DELAY, |stopped| !*stopped)
                    .unwrap_or_else(|e| e.into_inner());
                if *guard {
                    return;
                }
                drop(guard);

                let Some(exe) = find_pack_exe(&asi_dir, false) else {
                    return;
                };
                if in_flight_bg
                    .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
                    .is_err()
                {
                    return;
                }
                let event = run_pack_update(&exe, &asi_dir, mode, false);
                in_flight_bg.store(false, Ordering::Release);
                let _ = tx_bg.send(event);
            });

        Self {
            stop,
            in_flight,
            tx,
            rx,
        }
    }

    pub fn trigger_manual(&self, asi_dir: PathBuf, mode: AutoUpdateMode) -> bool {
        if self
            .in_flight
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return false;
        }
        let in_flight = Arc::clone(&self.in_flight);
        let tx = self.tx.clone();
        let spawned = std::thread::Builder::new()
            .name("leonida-updater-manual".to_string())
            .spawn(move || {
                let event = match find_pack_exe(&asi_dir, true) {
                    Some(exe) => run_pack_update(&exe, &asi_dir, mode, true),
                    None => UpdaterEvent::Unavailable { manual: true },
                };
                in_flight.store(false, Ordering::Release);
                let _ = tx.send(event);
            })
            .is_ok();
        if !spawned {
            self.in_flight.store(false, Ordering::Release);
        }
        spawned
    }

    pub fn poll(&self) -> Vec<UpdaterEvent> {
        let mut out = Vec::new();
        while let Ok(ev) = self.rx.try_recv() {
            out.push(ev);
        }
        out
    }

    pub fn shutdown(&self) {
        let (lock, cvar) = &*self.stop;
        if let Ok(mut stopped) = lock.lock() {
            *stopped = true;
            cvar.notify_all();
        }
    }
}

impl Drop for Updater {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn cleanup_old_backups(asi_dir: &Path) {
    remove_old_in_dir(asi_dir);
    let is_plugins_dir = asi_dir
        .file_name()
        .is_some_and(|n| n.eq_ignore_ascii_case("plugins"));
    if is_plugins_dir {
        if let Some(parent) = asi_dir.parent() {
            remove_old_in_dir(parent);
        }
    }
}

fn remove_old_in_dir(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.contains(".old_") {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

fn find_pack_exe(asi_dir: &Path, allow_path: bool) -> Option<PathBuf> {
    let local = asi_dir.join("leonidasub-pack.exe");
    if local.is_file() {
        return Some(local);
    }
    if let Some(parent) = asi_dir.parent() {
        let sibling = parent.join("leonidasub-pack.exe");
        if sibling.is_file() {
            return Some(sibling);
        }
    }
    if allow_path {
        if let Some(paths) = std::env::var_os("PATH") {
            for dir in std::env::split_paths(&paths) {
                let candidate = dir.join("leonidasub-pack.exe");
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }
    None
}

fn build_update_args(mods_dir: &Path, mode: AutoUpdateMode, manual: bool) -> Vec<String> {
    let mut args = vec![
        "update".to_string(),
        mods_dir.to_string_lossy().into_owned(),
    ];
    if manual {
        if mode == AutoUpdateMode::NotifyOnly {
            args.push("--check".to_string());
        }
        args.push("--force".to_string());
    } else {
        if mode == AutoUpdateMode::NotifyOnly {
            args.push("--check".to_string());
        }
        args.push("--auto".to_string());
    }
    args.push("--json".to_string());
    args
}

fn run_pack_update(
    exe: &Path,
    mods_dir: &Path,
    mode: AutoUpdateMode,
    manual: bool,
) -> UpdaterEvent {
    let args = build_update_args(mods_dir, mode, manual);
    let mut cmd = Command::new(exe);
    cmd.args(&args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let output = match cmd.output() {
        Ok(out) => out,
        Err(err) => {
            return UpdaterEvent::Failed {
                error: err.to_string(),
                manual,
            };
        }
    };
    let stdout = String::from_utf8_lossy(&output.stdout);
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let detail = if !stderr.trim().is_empty() {
            stderr.trim().to_string()
        } else {
            format!("exit {}", output.status)
        };
        return UpdaterEvent::Failed {
            error: detail,
            manual,
        };
    }
    let Some(parsed) = parse_update_json(&stdout) else {
        return UpdaterEvent::Failed {
            error: "invalid updater json output".to_string(),
            manual,
        };
    };
    match parsed.status.as_str() {
        "updated" => UpdaterEvent::Updated {
            latest: parsed.latest,
            manual,
        },
        "update_available" => UpdaterEvent::UpdateAvailable {
            latest: parsed.latest,
            manual,
        },
        "up_to_date" => UpdaterEvent::UpToDate { manual },
        other => UpdaterEvent::Failed {
            error: format!("unexpected updater status: {other}"),
            manual,
        },
    }
}

fn parse_update_json(raw: &str) -> Option<UpdateJson> {
    let status = extract_json_string(raw, "status")?;
    let latest = extract_json_string(raw, "latest");
    Some(UpdateJson { status, latest })
}

fn extract_json_string(raw: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\"");
    let mut rest = raw;
    while let Some(pos) = rest.find(&needle) {
        rest = &rest[pos + needle.len()..];
        let after_ws = rest.trim_start();
        let Some(after_colon) = after_ws.strip_prefix(':') else {
            continue;
        };
        let value = after_colon.trim_start();
        let mut chars = value.strip_prefix('"').map(str::chars)?;
        let mut out = String::new();
        while let Some(ch) = chars.next() {
            match ch {
                '\\' => {
                    let esc = chars.next()?;
                    match esc {
                        '"' => out.push('"'),
                        '\\' => out.push('\\'),
                        'n' => out.push('\n'),
                        'r' => out.push('\r'),
                        't' => out.push('\t'),
                        other => out.push(other),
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
    fn parse_update_json_handles_all_statuses() {
        let updated = parse_update_json(r#"{"status":"updated","latest":"0.9.5"}"#).unwrap();
        assert_eq!(updated.status, "updated");
        assert_eq!(updated.latest.as_deref(), Some("0.9.5"));

        let available =
            parse_update_json(r#"{ "status" : "update_available", "latest" : "1.0.0" }"#).unwrap();
        assert_eq!(available.status, "update_available");
        assert_eq!(available.latest.as_deref(), Some("1.0.0"));

        let up_to_date = parse_update_json(r#"{"status":"up_to_date","latest":null}"#).unwrap();
        assert_eq!(up_to_date.status, "up_to_date");
        assert_eq!(up_to_date.latest, None);
    }

    #[test]
    fn build_update_args_matches_mode_and_trigger() {
        let dir = Path::new("C:/Games/Mods");
        assert_eq!(
            build_update_args(dir, AutoUpdateMode::Auto, false),
            vec!["update", "C:/Games/Mods", "--auto", "--json"]
        );
        assert_eq!(
            build_update_args(dir, AutoUpdateMode::NotifyOnly, false),
            vec!["update", "C:/Games/Mods", "--check", "--auto", "--json"]
        );
        assert_eq!(
            build_update_args(dir, AutoUpdateMode::NotifyOnly, true),
            vec!["update", "C:/Games/Mods", "--check", "--force", "--json"]
        );
        assert_eq!(
            build_update_args(dir, AutoUpdateMode::Auto, true),
            vec!["update", "C:/Games/Mods", "--force", "--json"]
        );
        assert_eq!(
            build_update_args(dir, AutoUpdateMode::Off, true),
            vec!["update", "C:/Games/Mods", "--force", "--json"]
        );
    }

    #[test]
    fn cleanup_old_backups_removes_matching_files_only() {
        let dir = std::env::temp_dir().join(format!("leonida_updater_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let old_file = dir.join("LeonidaSub.asi.old_123");
        let keep_file = dir.join("LeonidaSub.asi");
        std::fs::write(&old_file, b"old").unwrap();
        std::fs::write(&keep_file, b"new").unwrap();

        cleanup_old_backups(&dir);

        assert!(!old_file.exists());
        assert!(keep_file.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
