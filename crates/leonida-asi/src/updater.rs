use leonida_core::config::AutoUpdateMode;
use leonida_core::updater_protocol::{parse_update_output, ParsedUpdate};
use std::ffi::c_void;
use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{CloseHandle, FreeLibrary, HANDLE, HMODULE, WAIT_OBJECT_0};
use windows::Win32::System::LibraryLoader::FreeLibraryAndExitThread;
use windows::Win32::System::Threading::{
    CreateThread, WaitForSingleObject, INFINITE, THREAD_CREATION_FLAGS,
};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const STARTUP_DELAY: Duration = Duration::from_secs(3);
const UPDATE_TIMEOUT: Duration = Duration::from_secs(120);
const POLL_INTERVAL: Duration = Duration::from_millis(50);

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

impl UpdaterEvent {
    fn with_manual(self, manual: bool) -> Self {
        match self {
            Self::Updated { latest, .. } => Self::Updated { latest, manual },
            Self::UpdateAvailable { latest, .. } => Self::UpdateAvailable { latest, manual },
            Self::UpToDate { .. } => Self::UpToDate { manual },
            Self::Unavailable { .. } => Self::Unavailable { manual },
            Self::Failed { error, .. } => Self::Failed { error, manual },
        }
    }
}

struct ThreadHandle(HANDLE);

unsafe impl Send for ThreadHandle {}

impl ThreadHandle {
    fn is_finished(&self) -> bool {
        unsafe { WaitForSingleObject(self.0, 0) == WAIT_OBJECT_0 }
    }

    fn join(self) {
        unsafe {
            let _ = WaitForSingleObject(self.0, INFINITE);
        }
    }
}

impl Drop for ThreadHandle {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

struct PinnedWork {
    module_raw: usize,
    job: Box<dyn FnOnce() + Send + 'static>,
}

unsafe extern "system" fn pinned_thread_proc(param: *mut c_void) -> u32 {
    let module_raw = {
        let work = Box::from_raw(param.cast::<PinnedWork>());
        let module_raw = work.module_raw;
        (work.job)();
        module_raw
    };
    if module_raw != 0 {
        FreeLibraryAndExitThread(HMODULE(module_raw as *mut _), 0);
    }
    0
}

fn spawn_pinned<F: FnOnce() + Send + 'static>(job: F) -> Option<ThreadHandle> {
    let module_raw = crate::lifetime::retain_module()
        .ok()
        .map_or(0usize, |m| m.0 as usize);
    let work = Box::into_raw(Box::new(PinnedWork {
        module_raw,
        job: Box::new(job),
    }));
    match unsafe {
        CreateThread(
            None,
            0,
            Some(pinned_thread_proc),
            Some(work.cast::<c_void>()),
            THREAD_CREATION_FLAGS(0),
            None,
        )
    } {
        Ok(h) => Some(ThreadHandle(h)),
        Err(_) => {
            unsafe {
                drop(Box::from_raw(work));
                if module_raw != 0 {
                    let _ = FreeLibrary(HMODULE(module_raw as *mut _));
                }
            }
            None
        }
    }
}

struct TempOutputFile {
    path: PathBuf,
}

impl TempOutputFile {
    fn create(label: &str) -> std::io::Result<(Self, File)> {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "leonidasub-updater-{}-{}-{label}.tmp",
            std::process::id(),
            id
        ));
        let file = OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .read(true)
            .open(&path)?;
        Ok((Self { path }, file))
    }
}

impl Drop for TempOutputFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

pub struct Updater {
    stop: Arc<(Mutex<bool>, Condvar)>,
    in_flight: Arc<AtomicBool>,
    manual_requested: Arc<AtomicBool>,
    handles: Mutex<Vec<ThreadHandle>>,
    tx: Sender<UpdaterEvent>,
    rx: Receiver<UpdaterEvent>,
}

impl Updater {
    pub fn spawn_startup(asi_dir: PathBuf, mode: AutoUpdateMode) -> Self {
        let stop = Arc::new((Mutex::new(false), Condvar::new()));
        let in_flight = Arc::new(AtomicBool::new(false));
        let manual_requested = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel();
        let mut handles = Vec::new();

        let stop_bg = Arc::clone(&stop);
        let in_flight_bg = Arc::clone(&in_flight);
        let manual_req_bg = Arc::clone(&manual_requested);
        let tx_bg = tx.clone();

        if let Some(handle) = spawn_pinned(move || {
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
            let event = run_pack_update(&exe, &asi_dir, mode, false, &stop_bg);
            let promoted = manual_req_bg.swap(false, Ordering::AcqRel);
            in_flight_bg.store(false, Ordering::Release);
            if !is_stopped(&stop_bg) {
                let _ = tx_bg.send(if promoted {
                    event.with_manual(true)
                } else {
                    event
                });
            }
        }) {
            handles.push(handle);
        }

        Self {
            stop,
            in_flight,
            manual_requested,
            handles: Mutex::new(handles),
            tx,
            rx,
        }
    }

    pub fn trigger_manual(&self, asi_dir: PathBuf, mode: AutoUpdateMode) -> bool {
        if is_stopped(&self.stop) {
            return false;
        }
        if self
            .in_flight
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            self.manual_requested.store(true, Ordering::Release);
            return false;
        }
        self.manual_requested.store(false, Ordering::Release);
        let stop = Arc::clone(&self.stop);
        let in_flight = Arc::clone(&self.in_flight);
        let manual_req = Arc::clone(&self.manual_requested);
        let tx = self.tx.clone();
        match spawn_pinned(move || {
            let event = match find_pack_exe(&asi_dir, true) {
                Some(exe) => run_pack_update(&exe, &asi_dir, mode, true, &stop),
                None => UpdaterEvent::Unavailable { manual: true },
            };
            manual_req.store(false, Ordering::Release);
            in_flight.store(false, Ordering::Release);
            if !is_stopped(&stop) {
                let _ = tx.send(event);
            }
        }) {
            Some(handle) => {
                if let Ok(mut list) = self.handles.lock() {
                    list.retain(|h| !h.is_finished());
                    list.push(handle);
                }
                true
            }
            None => {
                self.in_flight.store(false, Ordering::Release);
                false
            }
        }
    }

    pub fn poll(&self) -> Vec<UpdaterEvent> {
        let mut out = Vec::new();
        while let Ok(ev) = self.rx.try_recv() {
            out.push(ev);
        }
        out
    }

    /// Non-blocking stop signal safe to invoke inside `DllMain(DLL_PROCESS_DETACH)`.
    /// Detaches thread handles without joining; pinned threads call `FreeLibraryAndExitThread`.
    pub fn signal_stop_nonblocking(&self) {
        let (lock, cvar) = &*self.stop;
        if let Ok(mut stopped) = lock.lock() {
            *stopped = true;
            cvar.notify_all();
        }
        if let Ok(mut list) = self.handles.lock() {
            list.clear();
        }
    }

    pub fn shutdown(&self) {
        let (lock, cvar) = &*self.stop;
        if let Ok(mut stopped) = lock.lock() {
            *stopped = true;
            cvar.notify_all();
        }
        if !crate::SHUTDOWN_FLAG.load(Ordering::Acquire) {
            let handles = self
                .handles
                .lock()
                .map(|mut list| std::mem::take(&mut *list))
                .unwrap_or_default();
            for handle in handles {
                handle.join();
            }
        } else if let Ok(mut list) = self.handles.lock() {
            list.clear();
        }
    }
}

fn is_stopped(stop: &(Mutex<bool>, Condvar)) -> bool {
    *stop.0.lock().unwrap_or_else(|e| e.into_inner())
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
    stop: &(Mutex<bool>, Condvar),
) -> UpdaterEvent {
    let (out_tmp, out_file) = match TempOutputFile::create("stdout") {
        Ok(v) => v,
        Err(err) => {
            return UpdaterEvent::Failed {
                error: err.to_string(),
                manual,
            };
        }
    };
    let (err_tmp, err_file) = match TempOutputFile::create("stderr") {
        Ok(v) => v,
        Err(err) => {
            return UpdaterEvent::Failed {
                error: err.to_string(),
                manual,
            };
        }
    };

    let args = build_update_args(mods_dir, mode, manual);
    let mut cmd = Command::new(exe);
    cmd.args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::from(out_file))
        .stderr(Stdio::from(err_file));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(err) => {
            return UpdaterEvent::Failed {
                error: err.to_string(),
                manual,
            };
        }
    };

    let deadline = Instant::now() + UPDATE_TIMEOUT;
    let (lock, cvar) = stop;
    let status = loop {
        if is_stopped(stop) {
            let _ = child.kill();
            let _ = child.wait();
            return UpdaterEvent::Failed {
                error: "shutdown".to_string(),
                manual,
            };
        }
        match child.try_wait() {
            Ok(Some(st)) => break st,
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return UpdaterEvent::Failed {
                        error: "timeout".to_string(),
                        manual,
                    };
                }
                let guard = lock.lock().unwrap_or_else(|e| e.into_inner());
                let _ = cvar
                    .wait_timeout_while(guard, POLL_INTERVAL, |stopped| !*stopped)
                    .unwrap_or_else(|e| e.into_inner());
            }
            Err(err) => {
                let _ = child.kill();
                let _ = child.wait();
                return UpdaterEvent::Failed {
                    error: err.to_string(),
                    manual,
                };
            }
        }
    };

    let stdout_bytes = std::fs::read(&out_tmp.path).unwrap_or_default();
    let stderr_bytes = std::fs::read(&err_tmp.path).unwrap_or_default();

    if !status.success() {
        let stderr = String::from_utf8_lossy(&stderr_bytes);
        let detail = if !stderr.trim().is_empty() {
            stderr.trim().to_string()
        } else {
            format!("exit {status}")
        };
        return UpdaterEvent::Failed {
            error: detail,
            manual,
        };
    }

    let stdout = String::from_utf8_lossy(&stdout_bytes);
    parse_update_event(&stdout, manual)
}

fn parse_update_event(stdout: &str, manual: bool) -> UpdaterEvent {
    match parse_update_output(stdout, false) {
        ParsedUpdate::Updated { latest } => UpdaterEvent::Updated { latest, manual },
        ParsedUpdate::UpdateAvailable { latest } => {
            UpdaterEvent::UpdateAvailable { latest, manual }
        }
        ParsedUpdate::UpToDate => UpdaterEvent::UpToDate { manual },
        ParsedUpdate::Failed(error) => UpdaterEvent::Failed { error, manual },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_update_json_handles_all_statuses() {
        assert_eq!(
            parse_update_event(r#"{"status":"updated","latest":"0.9.5"}"#, false),
            UpdaterEvent::Updated {
                latest: Some("0.9.5".to_string()),
                manual: false,
            }
        );
        assert_eq!(
            parse_update_event(
                r#"{ "status" : "update_available", "latest" : "1.0.0" }"#,
                true
            ),
            UpdaterEvent::UpdateAvailable {
                latest: Some("1.0.0".to_string()),
                manual: true,
            }
        );
        assert_eq!(
            parse_update_event(r#"{"status":"up_to_date","latest":null}"#, true),
            UpdaterEvent::UpToDate { manual: true }
        );
        assert_eq!(
            parse_update_event(r#"{"status":"throttled"}"#, false),
            UpdaterEvent::UpToDate { manual: false }
        );
        assert_eq!(
            parse_update_event(r#"{"status":"skipped"}"#, false),
            UpdaterEvent::UpToDate { manual: false }
        );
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
