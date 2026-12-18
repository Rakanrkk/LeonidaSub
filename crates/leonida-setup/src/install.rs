use crate::{
    discovery::{self, Installation},
    library::{self, Plan, BUNDLE, CONFIG},
};
use anyhow::{bail, ensure, Context, Result};
use lzma_rust2::XzReader;
use std::{
    fs::{self, File, OpenOptions},
    io::{self, BufRead, BufReader, Cursor, Read},
    os::windows::{
        fs::{MetadataExt, OpenOptionsExt},
        process::CommandExt,
    },
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{SystemTime, UNIX_EPOCH},
};
use windows::Win32::{
    Storage::FileSystem::{FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_DELETE_ON_CLOSE},
    System::Threading::CREATE_NO_WINDOW,
};

const PROGRAM: &[u8] = include_bytes!(env!("LEONIDA_PROGRAM"));
const FILES: &str = include_str!("../program.txt");
pub const DATABASE: &str = include_str!("../library.txt");

fn extract(bytes: &[u8], names: &str, destination: &Path) -> Result<()> {
    ensure!(!bytes.is_empty(), "请使用包含插件的完整安装程序");
    let mut reader = XzReader::new(Cursor::new(bytes), false);
    for name in names.lines() {
        let mut size = [0; 8];
        reader.read_exact(&mut size)?;
        let size = u64::from_le_bytes(size);
        let path = destination.join(name);
        fs::create_dir_all(path.parent().unwrap())?;
        let mut file = File::create_new(path)?;
        ensure!(
            size > 0 && io::copy(&mut reader.by_ref().take(size), &mut file)? == size,
            "安装包损坏：{name}"
        );
    }
    ensure!(reader.read(&mut [0])? == 0, "安装包内容不匹配");
    Ok(())
}

fn path_exists(path: &Path, directory: bool) -> Result<bool> {
    match fs::symlink_metadata(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.into()),
        Ok(meta) => {
            ensure!(
                meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 == 0
                    && if directory {
                        meta.is_dir()
                    } else {
                        meta.is_file()
                    },
                "路径冲突或存在目录链接：{}",
                path.display()
            );
            Ok(true)
        }
    }
}

pub fn preflight(target: &Installation) -> Result<()> {
    let mods = &target.mods;
    discovery::validate(mods)?;
    path_exists(&mods.join("LeonidaSub"), true)?;
    for name in FILES.lines().chain([CONFIG]) {
        path_exists(&mods.join(name), false)?;
    }
    Ok(())
}

fn fetch(stage: &Path, to: &Path, progress: impl Fn(&str)) -> Result<Vec<String>> {
    let exe = std::env::current_exe()?;
    let mut child = Command::new(stage.join("leonidasub-pack.exe"))
        .current_dir(stage)
        .args(["fetch"])
        .arg(to)
        .env(
            "LEONIDASUB_ARCHIVES",
            exe.parent().context("安装程序目录无效")?,
        )
        .env("LEONIDASUB_SETUP", "1")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW.0)
        .spawn()
        .context("无法启动字幕下载工具")?;
    let reader = BufReader::new(child.stdout.take().unwrap());
    let mut hashes = Vec::new();
    let result = std::thread::scope(|scope| -> Result<_> {
        let wait = scope.spawn(move || child.wait_with_output());
        for line in reader.lines() {
            let line = line?;
            if let Some(hash) = line.strip_prefix("[cache] ") {
                if hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()) {
                    hashes.push(hash.to_owned());
                }
            } else {
                progress(&line);
            }
        }
        Ok(wait.join().ok().context("等待下载工具时发生错误")??)
    })?;
    ensure!(
        result.status.success(),
        "字幕安装失败。请检查网络和磁盘空间后重试，已校验的缓存可继续使用。也可把 LocalizationPlus 2026.12.7 原版 ZIP 放在安装程序旁。\n{}",
        String::from_utf8_lossy(&result.stderr).trim()
    );
    Ok(hashes)
}

struct Change {
    to: PathBuf,
    previous: Option<PathBuf>,
    from: PathBuf,
}

fn commit(mods: &Path, stage: tempfile::TempDir, plan: &Plan, config: bool) -> Result<()> {
    let owned = mods.join("LeonidaSub");
    let created = !path_exists(&owned, true)?;
    if created {
        fs::create_dir(&owned)?;
    }
    let mut changes: Vec<Change> = Vec::new();
    let mut replace = |from: PathBuf, to: PathBuf, file: bool| -> Result<()> {
        let previous = if !file {
            ensure!(!to.try_exists()?, "目标字幕库已存在");
            None
        } else if path_exists(&to, false)? {
            let old = stage.path().join(format!("saved-{}", changes.len()));
            fs::rename(&to, &old)
                .with_context(|| format!("无法备份 {}，请先关闭游戏和更新器", to.display()))?;
            Some(old)
        } else {
            None
        };
        changes.push(Change { to, previous, from });
        let change = changes.last().unwrap();
        fs::rename(&change.from, &change.to)
            .with_context(|| format!("无法安装 {}", change.to.display()))
    };
    let result = (|| -> Result<()> {
        if plan.tracks.is_none() {
            replace(stage.path().join("db"), plan.db.clone(), false)?;
        }
        if config {
            if plan.original.is_some() {
                let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
                let backup = owned.join(format!("backup-{stamp}"));
                fs::create_dir(&backup)?;
                fs::copy(mods.join(CONFIG), backup.join(CONFIG))?;
            }
            replace(stage.path().join(CONFIG), mods.join(CONFIG), true)?;
        }
        for name in FILES.lines().rev() {
            replace(stage.path().join(name), mods.join(name), true)?;
        }
        Ok(())
    })();
    if let Err(error) = result {
        let mut failed = false;
        for change in changes.into_iter().rev() {
            if !change.from.exists() && fs::rename(&change.to, &change.from).is_err() {
                failed = true;
                continue;
            }
            if let Some(old) = change.previous {
                failed |= fs::rename(old, &change.to).is_err();
            }
        }
        if created {
            let _ = fs::remove_dir(owned);
        }
        if failed {
            bail!(
                "{error:#}\n回滚受阻，原文件保存在 {}",
                stage.keep().display()
            );
        }
        return Err(error);
    }
    Ok(())
}

pub fn install(target: &Installation, plan: &Plan, progress: impl Fn(&str)) -> Result<[usize; 4]> {
    let mods = &target.mods;
    preflight(target)?;
    ensure!(!discovery::running(target), "请先退出游戏再安装");
    let _lock = OpenOptions::new()
        .create_new(true)
        .write(true)
        .share_mode(0)
        .custom_flags(FILE_FLAG_DELETE_ON_CLOSE.0)
        .open(mods.join(".LeonidaSub-install.lock"))
        .context("插件目录不可写或已有安装程序在运行")?;
    let stage = tempfile::Builder::new()
        .prefix(".LeonidaSub-")
        .tempdir_in(mods)?;
    let root = stage.path();
    extract(PROGRAM, FILES, root).context("解压插件失败")?;
    let config = plan.config(&root.join("LeonidaSub.example.toml"))?;
    if let Some(text) = &config {
        let path = root.join(CONFIG);
        fs::write(&path, text)?;
        leonida_core::config::LeonidaConfig::load_or_default(&path)?;
    }
    let mut hashes = Vec::new();
    let tracks = if plan.tracks.is_some() {
        library::inspect(&plan.db, &plan.language)?
    } else {
        let db = root.join("db");
        if BUNDLE.is_empty() {
            hashes = fetch(root, &db, progress)?;
        } else {
            extract(BUNDLE, DATABASE, &db).context("解压字幕库失败，请检查可用磁盘空间")?;
        }
        library::inspect(&db, &plan.language).context("四路字幕库校验失败")?
    };
    preflight(target)?;
    ensure!(
        !discovery::running(target),
        "检测到游戏已启动，请退出后重试"
    );
    let current = mods.join(CONFIG);
    let unchanged = match &plan.original {
        Some(text) => fs::read_to_string(current)? == *text,
        None => !current.try_exists()?,
    };
    ensure!(unchanged, "配置在安装期间被修改，请重新运行安装器");
    commit(mods, stage, plan, config.is_some())?;
    if !hashes.is_empty() {
        if let Some(base) = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
        {
            let cache = base.join("LeonidaSub").join("downloads");
            for hash in hashes {
                let _ = fs::remove_file(cache.join(hash));
            }
            let _ = fs::remove_dir(cache);
        }
    }
    Ok(tracks)
}
