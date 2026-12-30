use super::Installation;
#[cfg(windows)]
use super::{GAME, HOOK, VISE_CORE};
#[cfg(windows)]
use std::path::{Path, PathBuf};

const LAYERS: &[&str] = &[
    "larp.exe",
    "larp-nerr.exe",
    "vodka.exe",
    "vodka-rdna.exe",
    "victory.exe",
    "revictory.exe",
    "victory-amd.exe",
    "victory-nvidia.exe",
    "victory-intel.exe",
    "americaslauncher.exe",
    "vilauncher.exe",
    "vise.exe",
    "darner.exe",
    "darner-native.exe",
    "cointosser.exe",
    "lmb.exe",
    "larpsandwich.exe",
    "kelvaroq-engine.exe",
    "coroq.exe",
    "tequila.exe",
    "anachronic.exe",
    "kovak.exe",
    "minixs.exe",
    "leonida.exe",
    "winmac.exe",
];

#[cfg(windows)]
pub(super) fn launcher_dirs() -> Vec<PathBuf> {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use windows::{
        core::{w, PWSTR},
        Win32::{Foundation::ERROR_SUCCESS, System::Registry::*},
    };

    let mut dirs = Vec::new();
    unsafe {
        let mut key = HKEY::default();
        let cache =
            w!("Software\\Classes\\Local Settings\\Software\\Microsoft\\Windows\\Shell\\MuiCache");
        if RegOpenKeyExW(HKEY_CURRENT_USER, cache, 0, KEY_QUERY_VALUE, &mut key) != ERROR_SUCCESS {
            return dirs;
        }
        let mut buf = vec![0u16; 16384];
        for i in 0.. {
            let mut len = buf.len() as u32;
            if RegEnumValueW(
                key,
                i,
                PWSTR(buf.as_mut_ptr()),
                &mut len,
                None,
                None,
                None,
                None,
            ) != ERROR_SUCCESS
            {
                break;
            }
            let value = OsString::from_wide(&buf[..len as usize]);
            let path = Path::new(&value);
            let Some(exe) = path.file_stem() else {
                continue;
            };
            if path.is_absolute()
                && (exe.eq_ignore_ascii_case(GAME)
                    || LAYERS.iter().any(|file| exe.eq_ignore_ascii_case(file)))
            {
                let file = path.with_file_name(exe);
                if file.is_file() {
                    if let Some(dir) = path.parent() {
                        dirs.push(dir.to_owned());
                    }
                }
            }
        }
        let _ = RegCloseKey(key);
    }
    dirs
}

#[cfg(windows)]
fn wide_path(buf: &[u16]) -> PathBuf {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    PathBuf::from(OsString::from_wide(
        &buf[..buf.iter().position(|&c| c == 0).unwrap_or(buf.len())],
    ))
}

#[cfg(windows)]
fn process_image(pid: u32) -> Option<PathBuf> {
    use windows::{
        core::PWSTR,
        Win32::{
            Foundation::CloseHandle,
            System::Threading::{
                OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_FORMAT,
                PROCESS_QUERY_LIMITED_INFORMATION,
            },
        },
    };
    let mut buf = vec![0u16; 32768];
    let mut len = buf.len() as u32;
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let result = QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_FORMAT(0),
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        );
        let _ = CloseHandle(process);
        result.ok()?;
    }
    Some(wide_path(&buf[..len as usize]))
}

#[cfg(windows)]
pub fn running(target: &Installation) -> bool {
    use windows::Win32::{Foundation::CloseHandle, System::Diagnostics::ToolHelp::*};

    let game = target.game.as_ref().map(|dir| dir.join(GAME));
    let hook = target.mods.join(HOOK);
    let vise_core = target.mods.parent().map(|p| p.join(VISE_CORE));
    let plugin_asi = crate::program::plugin_dest_for_mods(&target.mods);
    let plugin_name = plugin_asi.file_name();
    let same = |a: &Path, b: &Path| {
        a == b
            || matches!((a.canonicalize(), b.canonicalize()), (Ok(x), Ok(y)) if x.as_os_str().eq_ignore_ascii_case(y.as_os_str()))
    };
    unsafe {
        let Ok(processes) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return false;
        };
        let mut proc = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut next = Process32FirstW(processes, &mut proc);
        let mut found = false;
        while !found && next.is_ok() {
            let name = wide_path(&proc.szExeFile);
            let is_game = name.as_os_str().eq_ignore_ascii_case(GAME);
            if is_game
                && game.as_ref().is_some_and(|exe| {
                    process_image(proc.th32ProcessID).is_none_or(|path| same(&path, exe))
                })
            {
                found = true;
                break;
            }
            if is_game
                || LAYERS
                    .iter()
                    .any(|exe| name.as_os_str().eq_ignore_ascii_case(exe))
            {
                if let Ok(modules) = CreateToolhelp32Snapshot(TH32CS_SNAPMODULE, proc.th32ProcessID)
                {
                    let mut module = MODULEENTRY32W {
                        dwSize: size_of::<MODULEENTRY32W>() as u32,
                        ..Default::default()
                    };
                    let mut more = Module32FirstW(modules, &mut module);
                    while !found && more.is_ok() {
                        let path = wide_path(&module.szExePath);
                        if let Some(file) = path.file_name() {
                            found = (file.eq_ignore_ascii_case(HOOK) && same(&path, &hook))
                                || (file.eq_ignore_ascii_case(VISE_CORE)
                                    && vise_core.as_ref().is_some_and(|p| same(&path, p)))
                                || (plugin_name.is_some_and(|n| file.eq_ignore_ascii_case(n))
                                    && same(&path, &plugin_asi))
                                || (file.eq_ignore_ascii_case(GAME)
                                    && game.as_ref().is_some_and(|p| same(&path, p)));
                        }
                        more = Module32NextW(modules, &mut module);
                    }
                    let _ = CloseHandle(modules);
                }
            }
            next = Process32NextW(processes, &mut proc);
        }
        let _ = CloseHandle(processes);
        found
    }
}

#[cfg(not(windows))]
pub fn running(_target: &Installation) -> bool {
    let _ = LAYERS;
    false
}
