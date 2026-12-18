use anyhow::{ensure, Context, Result};
use object::{read::pe::PeFile64, Architecture, Object, ObjectKind};
use std::{
    collections::BTreeMap,
    env,
    ffi::OsString,
    fs,
    os::windows::{ffi::OsStringExt, fs::MetadataExt},
    path::{absolute, Path, PathBuf},
};
use windows::{
    core::{w, PCWSTR, PWSTR},
    Win32::{
        Foundation::{CloseHandle, ERROR_SUCCESS},
        Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives, FILE_ATTRIBUTE_REPARSE_POINT},
        System::{
            Diagnostics::ToolHelp::*,
            Registry::*,
            Threading::{
                OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_FORMAT,
                PROCESS_QUERY_LIMITED_INFORMATION,
            },
        },
    },
};

const GAME: &str = "game_scarlett_master.exe";
const HOOK: &str = "ViceHook.dll";
const LAYERS: &[&str] = &["larp.exe", "vodka.exe", "victory.exe", "darner.exe"];
const REQUIRED: &[&str] = &[
    "scriptRegister",
    "scriptUnregister",
    "scriptWait",
    "nativeInit",
    "nativePush64",
    "nativeCall",
    "nativeExists",
    "keyboardHandlerRegister",
    "keyboardHandlerUnregister",
    "blockGameInput",
    "drawRect",
    "drawText",
    "createTexture",
    "drawImage",
    "showNotification",
    "getGameVersion",
    "getHookVersion",
    "logLine",
    "getGameBase",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installation {
    pub game: Option<PathBuf>,
    pub mods: PathBuf,
}

fn regular(path: &Path, directory: bool) -> bool {
    fs::symlink_metadata(path).is_ok_and(|meta| {
        meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 == 0
            && if directory {
                meta.is_dir()
            } else {
                meta.is_file()
            }
    })
}

pub fn validate(mods: &Path) -> Result<()> {
    ensure!(
        regular(mods, true),
        "无效的插件目录或目录链接：{}",
        mods.display()
    );
    let hook = mods.join(HOOK);
    ensure!(regular(&hook, false), "找不到有效的 {}", hook.display());
    let bytes = fs::read(&hook).with_context(|| format!("无法读取 {}", hook.display()))?;
    let pe = PeFile64::parse(&*bytes).context("ViceHook.dll 不是有效的 64 位 PE 文件")?;
    ensure!(
        pe.architecture() == Architecture::X86_64 && pe.kind() == ObjectKind::Dynamic,
        "需要 Windows x64 版 ViceHook.dll"
    );
    let mut missing = REQUIRED.to_vec();
    for export in pe.exports()? {
        if let Some(name) = export?.name().name() {
            missing.retain(|item| item.as_bytes() != name);
        }
    }
    ensure!(
        missing.is_empty(),
        "ViceHook.dll 缺少接口 {}",
        missing.join(", ")
    );
    Ok(())
}

fn game_dir(path: &Path) -> Option<PathBuf> {
    let root = if path.file_name()?.eq_ignore_ascii_case(GAME) {
        path.parent()?
    } else {
        path
    };
    regular(&root.join(GAME), false).then(|| root.to_owned())
}

fn associated_game(mods: &Path) -> Option<PathBuf> {
    for root in mods.ancestors().take(3) {
        if let Some(game) = game_dir(root) {
            return Some(game);
        }
        if let Ok(line) = fs::read_to_string(root.join("game-dir.txt")) {
            let path = Path::new(line.trim_start_matches('\u{feff}').trim().trim_matches('"'));
            if let Some(game) = game_dir(&root.join(path)) {
                return Some(game);
            }
        }
    }
    None
}

fn backup(path: &Path) -> bool {
    path.iter().any(|part| {
        let name = part.to_string_lossy().to_ascii_lowercase();
        name.contains("backup")
            || name.contains("备份")
            || name.ends_with(".bak")
            || name == "$recycle.bin"
    })
}

#[derive(Default)]
struct Search {
    mods: BTreeMap<PathBuf, PathBuf>,
    games: BTreeMap<PathBuf, PathBuf>,
}

impl Search {
    fn probe(&mut self, root: &Path) {
        if let Some(game) = game_dir(root) {
            if let Ok(id) = game.canonicalize() {
                self.games.insert(id, game);
            }
        }
        for path in [root.to_owned(), root.join("mods"), root.join("bin/mods")] {
            if regular(&path.join(HOOK), false) {
                if let Ok(id) = path.canonicalize() {
                    self.mods.entry(id).or_insert(path);
                }
            }
        }
    }

    fn children(&mut self, parent: &Path) {
        for entry in fs::read_dir(parent).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            if ![
                "gta",
                "grand theft auto",
                "侠盗",
                "larp",
                "vodka",
                "victory",
                "darner",
            ]
            .iter()
            .any(|tag| name.contains(tag))
            {
                continue;
            }
            let root = entry.path();
            if regular(&root, true) && !backup(&root) {
                self.probe(&root);
                for layer in ["larp", "vodka", "victory", "darner"] {
                    let child = root.join(layer);
                    if regular(&child, true) {
                        self.probe(&child);
                    }
                }
            }
        }
    }

    fn system(&mut self) {
        if let Some(app) = env::var_os("LOCALAPPDATA").map(PathBuf::from) {
            for layer in ["victory", "larp", "vodka", "darner"] {
                if layer != "darner" || env::var_os("DARNER_HOME").is_none() {
                    self.probe(&app.join(layer));
                }
            }
        }
        for var in ["LARP_MODS_DIR", "DARNER_HOME", "GTA6_EXE_PATH"] {
            if let Some(path) = env::var_os(var)
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
            {
                self.probe(if path.is_file() {
                    path.parent().unwrap_or(&path)
                } else {
                    &path
                });
            }
        }
        for dir in [
            env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(PathBuf::from)),
            env::current_dir().ok(),
        ]
        .into_iter()
        .flatten()
        {
            if !backup(&dir) {
                self.probe(&dir);
                self.children(&dir);
            }
        }
        for root in launcher_dirs() {
            if !backup(&root) {
                self.probe(&root);
                if root
                    .file_name()
                    .is_some_and(|name| name.eq_ignore_ascii_case("bin"))
                {
                    if let Some(parent) = root.parent() {
                        self.probe(parent);
                    }
                }
            }
        }
        if let Some(user) = env::var_os("USERPROFILE").map(PathBuf::from) {
            for dir in ["", "Desktop", "Downloads", "Documents", "Games"] {
                self.children(&user.join(dir));
            }
        }
        let drives = unsafe { GetLogicalDrives() };
        for letter in b'A'..=b'Z' {
            let name = [letter as u16, b':' as u16, b'\\' as u16, 0];
            if drives & (1 << (letter - b'A')) == 0
                || unsafe { GetDriveTypeW(PCWSTR(name.as_ptr())) } != 3
            {
                continue;
            }
            let drive = PathBuf::from(OsString::from_wide(&name[..3]));
            for dir in [
                "",
                "Game",
                "Games",
                "XboxGames",
                "游戏",
                "游戏库",
                "SteamLibrary/steamapps/common",
            ] {
                self.children(&drive.join(dir));
            }
        }
    }

    fn finish(self, explicit: bool) -> Result<Vec<Installation>> {
        let mut targets = Vec::new();
        let mut invalid = None;
        for mods in self.mods.into_values() {
            if let Err(err) = validate(&mods) {
                invalid = Some(err.context(format!("无法使用 {}", mods.display())));
                continue;
            }
            let game = associated_game(&mods).or_else(|| {
                (self.games.len() == 1)
                    .then(|| self.games.values().next().cloned())
                    .flatten()
            });
            targets.push(Installation { game, mods });
        }
        if targets.is_empty() {
            if let Some(err) = invalid {
                return Err(err);
            }
            ensure!(
                !explicit,
                "该目录内没有 ViceHook.dll，请选择已安装 ViceHook 的插件目录"
            );
        }
        Ok(targets)
    }
}

pub fn orphan(path: &Path) -> Result<Option<Installation>> {
    let mods = absolute(path)?;
    if regular(&mods, true)
        && regular(&mods.join(crate::program::RECEIPT), false)
        && !mods.join(HOOK).exists()
    {
        return Ok(Some(Installation {
            game: associated_game(&mods),
            mods,
        }));
    }
    Ok(None)
}

pub fn discover(explicit: Option<&Path>) -> Result<Vec<Installation>> {
    let mut search = Search::default();
    if let Some(path) = explicit {
        let root = absolute(path)?;
        ensure!(
            regular(&root, true),
            "目录不存在或为链接：{}",
            path.display()
        );
        search.probe(&root);
        if !root.join(HOOK).exists() {
            search.children(&root);
        }
    } else {
        search.system();
    }
    search.finish(explicit.is_some())
}

fn launcher_dirs() -> Vec<PathBuf> {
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

fn wide_path(buf: &[u16]) -> PathBuf {
    PathBuf::from(OsString::from_wide(
        &buf[..buf.iter().position(|&c| c == 0).unwrap_or(buf.len())],
    ))
}

fn process_image(pid: u32) -> Option<PathBuf> {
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

pub fn running(target: &Installation) -> bool {
    let game = target.game.as_ref().map(|dir| dir.join(GAME));
    let hook = target.mods.join(HOOK);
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    #[test]
    fn identifies_current_executable_without_a_module_snapshot() -> Result<()> {
        let path = process_image(std::process::id()).context("No process image")?;
        assert_eq!(path.canonicalize()?, env::current_exe()?.canonicalize()?);
        Ok(())
    }

    #[test]
    fn rejects_missing_damaged_and_unrelated_dlls() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let dir = temp.path();
        assert!(discover(Some(dir)).is_err());
        fs::write(dir.join(HOOK), b"MZ truncated")?;
        assert!(format!("{:#}", discover(Some(dir)).unwrap_err()).contains("PE"));
        fs::copy(env::current_exe()?, dir.join(HOOK))?;
        assert!(discover(Some(dir)).is_err());
        fs::copy(
            PathBuf::from(env::var_os("SystemRoot").unwrap()).join("System32/version.dll"),
            dir.join(HOOK),
        )?;
        assert!(format!("{:#}", discover(Some(dir)).unwrap_err()).contains("scriptRegister"));
        Ok(())
    }

    #[test]
    fn finds_distinct_layers_and_respects_explicit_target() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let dir = temp.path();
        let game = dir.join("游戏 GTA VI");
        fs::create_dir(&game)?;
        fs::write(game.join(GAME), b"game")?;
        let mods = dir.join("Larp/mods");
        fs::create_dir_all(&mods)?;
        fs::write(
            dir.join("Larp/game-dir.txt"),
            format!("\u{feff}\"{}\"\r\n", game.display()),
        )?;
        let fixture =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/fixtures/vicehook.rs");
        let status = Command::new("rustc")
            .args(["--edition=2021", "--crate-type=cdylib"])
            .arg(fixture)
            .arg("-o")
            .arg(HOOK)
            .current_dir(&mods)
            .status()?;
        assert!(status.success());
        let expected = Installation {
            game: Some(game.clone()),
            mods: mods.clone(),
        };
        assert_eq!(discover(Some(dir))?, std::slice::from_ref(&expected));
        let other = game.join("mods");
        let backup = dir.join("larp-backup/mods");
        for copy in [&other, &backup] {
            fs::create_dir_all(copy)?;
            fs::copy(mods.join(HOOK), copy.join(HOOK))?;
        }
        let found = discover(Some(dir))?;
        assert_eq!(found.len(), 2);
        assert!(found.contains(&expected));
        assert!(found.contains(&Installation {
            game: Some(game.clone()),
            mods: other.clone()
        }));
        assert_eq!(discover(Some(&mods))?, std::slice::from_ref(&expected));
        assert!(!running(&expected));
        let mut search = Search::default();
        search.probe(&game);
        search.probe(&other);
        assert_eq!(search.finish(false)?.len(), 1);
        Ok(())
    }
}
