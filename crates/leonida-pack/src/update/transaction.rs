use crate::{program, TempFileGuard};
use anyhow::{bail, Context, Result};
use std::fs;
#[cfg(windows)]
use std::fs::File;
use std::io;
#[cfg(windows)]
use std::path::Path;
use std::path::PathBuf;
#[cfg(windows)]
use std::process::Command;
#[cfg(windows)]
use std::time::Duration;
use std::time::{SystemTime, UNIX_EPOCH};

pub(super) const UPDATER: &str = "leonidasub-pack.exe";

pub(super) fn transaction_id() -> Result<String> {
    Ok(format!(
        "{}_{}",
        std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()
    ))
}

pub(super) fn is_in_use_error(err: &io::Error) -> bool {
    err.kind() == io::ErrorKind::PermissionDenied || matches!(err.raw_os_error(), Some(5 | 32))
}

#[cfg_attr(not(test), allow(dead_code))]
pub(super) fn replace_staged(
    staged: Vec<(PathBuf, TempFileGuard)>,
    id: &str,
    expected_updater: Option<&str>,
) -> Result<()> {
    replace_staged_inner(staged, id, expected_updater, false).map(|_| ())
}

pub(super) fn replace_staged_inner(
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
            let name = dst
                .file_name()
                .context("destination has no file name")?
                .to_string_lossy();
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
pub(super) fn open_running_updater(exe: &Path) -> io::Result<File> {
    use std::os::windows::fs::OpenOptionsExt;

    const DELETE: u32 = 0x10000;
    const FILE_READ_ATTRIBUTES: u32 = 0x80;
    File::options()
        .access_mode(DELETE | FILE_READ_ATTRIBUTES)
        .open(exe)
}

#[cfg(windows)]
pub(super) const CLEANUP_ID: &str = "LEONIDASUB_UPDATE_ID";

#[cfg(windows)]
pub(super) fn defer_cleanup(
    exe: &Path,
    previous: File,
    id: &str,
    expected: Option<&str>,
) -> Result<()> {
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
    let args = super::tests::self_update::helper_args(args);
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
