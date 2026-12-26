use crate::{
    discovery::{self, Installation},
    library::{self, Plan, BUNDLE, CONFIG},
};
use anyhow::{bail, ensure, Context, Result};
use leonida_pack::program::{self, exists as path_exists, Snapshot, FILES, RECEIPT};
use lzma_rust2::XzReader;
use serde_json::{json, Value};
use std::{
    fs::{self, File},
    io::{self, BufRead, BufReader, Cursor, Read},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{SystemTime, UNIX_EPOCH},
};

#[cfg(windows)]
fn apply_no_window(cmd: &mut Command) -> &mut Command {
    use std::os::windows::process::CommandExt;
    use windows::Win32::System::Threading::CREATE_NO_WINDOW;
    cmd.creation_flags(CREATE_NO_WINDOW.0)
}

#[cfg(not(windows))]
fn apply_no_window(cmd: &mut Command) -> &mut Command {
    cmd
}

#[cfg(windows)]
pub fn export_diagnostic(target: &Installation) -> Result<PathBuf> {
    let report = leonida_pack::agent_cli::build_diagnostic_text(Some(target));
    let dest = target.mods.join("LeonidaSub.diag.txt");
    fs::write(&dest, report).with_context(|| format!("无法写入诊断文件 {}", dest.display()))?;
    Ok(dest)
}

const PROGRAM: &[u8] = include_bytes!(env!("LEONIDA_PROGRAM"));

pub const DATABASE: &str = include_str!("../library.txt");

fn extract(bytes: &[u8], names: &str, destination: &Path) -> Result<()> {
    ensure!(!bytes.is_empty(), "请使用包含插件的完整安装程序");
    let mut reader = XzReader::new(Cursor::new(bytes), false);
    for name in names.lines() {
        let mut size = [0; 8];
        reader.read_exact(&mut size)?;
        let size = u64::from_le_bytes(size);
        let path = destination.join(name);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut file = File::create_new(path)?;
        ensure!(
            size > 0 && io::copy(&mut reader.by_ref().take(size), &mut file)? == size,
            "安装包损坏：{name}"
        );
    }
    ensure!(reader.read(&mut [0])? == 0, "安装包内容不匹配");
    Ok(())
}

fn program_file_dest(mods: &Path, name: &str) -> PathBuf {
    if name == "LeonidaSub.asi" {
        program::plugin_dest_for_mods(mods)
    } else {
        mods.join(name)
    }
}

pub fn preflight(target: &Installation) -> Result<()> {
    let mods = &target.mods;
    discovery::validate(mods)?;
    path_exists(&mods.join("LeonidaSub"), true)?;
    for name in FILES.lines().chain([CONFIG, RECEIPT]) {
        path_exists(&program_file_dest(mods, name), false)?;
    }
    Ok(())
}

fn fetch(stage: &Path, to: &Path, progress: impl Fn(&str)) -> Result<Vec<String>> {
    let exe = std::env::current_exe()?;
    let mut cmd = Command::new(stage.join("leonidasub-pack.exe"));
    cmd.current_dir(stage)
        .args(["fetch"])
        .arg(to)
        .env(
            "LEONIDASUB_ARCHIVES",
            exe.parent().context("安装程序目录无效")?,
        )
        .env("LEONIDASUB_SETUP", "1")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    apply_no_window(&mut cmd);
    let mut child = cmd.spawn().context("无法启动字幕下载工具")?;
    let stdout = child.stdout.take().context("无法捕获下载工具输出")?;
    let reader = BufReader::new(stdout);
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

struct Program {
    before: Snapshot,
    updated: Vec<String>,
    custom: Vec<String>,
    hashes: program::Files,
}

impl Program {
    fn prepare(mods: &Path, root: &Path) -> Result<Self> {
        let before = Snapshot::read(mods)?;
        extract(PROGRAM, FILES, root).context("解压插件失败，请重新下载完整安装程序")?;
        let hashes = Snapshot::read(root)?.files;
        let mut updated = Vec::new();
        let mut custom = Vec::new();
        for (name, hash) in &hashes {
            if before.files.get(name) != Some(hash) {
                if before.changed(name, Some(hash)) {
                    custom.push(name.clone());
                }
                updated.push(name.clone());
            }
        }
        fs::write(
            root.join(RECEIPT),
            program::receipt(crate::VERSION, &hashes)?,
        )?;
        Ok(Self {
            before,
            updated,
            custom,
            hashes,
        })
    }

    fn permit(&self, save: bool) -> Result<()> {
        if let Some(version) = &self.before.version {
            ensure!(
                program::parse_semver(version)
                    .context("无效的已安装版本，请检查 LeonidaSub.install.json")?
                    <= program::parse_semver(crate::VERSION).context("安装程序版本无效")?,
                "已安装 {version}。请下载同版本或更高版本的安装程序。"
            );
        }
        ensure!(
            self.custom.is_empty() || save,
            "这些程序文件存在本地改动，已保留：{}。请将其移出插件目录，或选择“保留改动并修复”（--repair --save-changes）后重试。",
            self.custom.join("、")
        );
        Ok(())
    }
}

pub fn detected(mods: &Path) -> bool {
    mods.join(RECEIPT).is_file()
        || mods.join("LeonidaSub.asi").is_file()
        || mods.join("leonidasub-pack.exe").is_file()
}

fn commit(
    mods: &Path,
    stage: tempfile::TempDir,
    install: Option<(&Plan, bool)>,
    program: &Program,
) -> Result<Option<PathBuf>> {
    let owned = mods.join("LeonidaSub");
    let created = !path_exists(&owned, true)?;
    if created {
        fs::create_dir(&owned)?;
    }
    let mut changes: Vec<Change> = Vec::new();
    let mut recovered = None;
    let mut backup = None;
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
        let res = fs::rename(&from, &to).with_context(|| format!("无法安装 {}", to.display()));
        changes.push(Change { to, previous, from });
        res
    };
    let result = (|| -> Result<()> {
        if let Some((plan, config)) = install {
            if plan.tracks.is_none() {
                replace(stage.path().join("db"), plan.db.clone(), false)?;
            }
            if config {
                if plan.original.is_some() {
                    let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
                    let dir = owned.join(format!("backup-{stamp}"));
                    fs::create_dir(&dir)?;
                    backup = Some(dir.clone());
                    fs::copy(mods.join(CONFIG), dir.join(CONFIG))?;
                }
                replace(stage.path().join(CONFIG), mods.join(CONFIG), true)?;
            }
        }
        if !program.custom.is_empty() {
            let temp = stage.path().join("recovered");
            for name in &program.custom {
                let copy = temp.join(name);
                if let Some(parent) = copy.parent() {
                    fs::create_dir_all(parent)?;
                }
                fs::copy(program_file_dest(mods, name), &copy)?;
                let digest = program::digest(&copy)?;
                ensure!(
                    program.before.files.get(name).map(String::as_str) == Some(digest.as_str()),
                    "文件已改变，请重试：{name}"
                );
            }
            let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
            let dir = owned.join(format!("recovered-{stamp}"));
            replace(temp, dir.clone(), false)?;
            recovered = Some(dir);
        }
        for name in FILES
            .lines()
            .rev()
            .filter(|n| program.updated.iter().any(|item| item == n))
            .chain([RECEIPT])
        {
            replace(stage.path().join(name), program_file_dest(mods, name), true)?;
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
        if !failed {
            if let Some(dir) = backup {
                let _ = fs::remove_file(dir.join(CONFIG));
                let _ = fs::remove_dir(dir);
            }
            if created {
                let _ = fs::remove_dir(owned);
            }
        }
        if failed {
            bail!(
                "{error:#}\n回滚受阻，原文件保存在 {}",
                stage.keep().display()
            );
        }
        return Err(error);
    }
    Ok(recovered)
}

fn find_audio_rpf(target: &Installation) -> Option<PathBuf> {
    if let Some(game) = &target.game {
        let candidate = game.join("audio.rpf");
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    leonida_pack::index_radio::find_audio_rpf_for_mods(&target.mods)
}

fn index_radio_best_effort(
    pack_exe: &Path,
    target: &Installation,
    db: &Path,
    progress: &impl Fn(&str),
) -> bool {
    let radio_dir = db.join("radio");
    if radio_dir.join("recordings.v1.json").is_file()
        || !radio_dir.join("tracks.sqlite").is_file()
        || !pack_exe.is_file()
    {
        return false;
    }
    let Some(archive) = find_audio_rpf(target) else {
        return false;
    };
    progress("正在索引本地电台节目...");
    let mut cmd = Command::new(pack_exe);
    cmd.args(["index-radio"])
        .arg(&archive)
        .arg(db)
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    apply_no_window(&mut cmd);
    cmd.status().is_ok_and(|status| status.success())
}

pub fn install(target: &Installation, plan: &Plan, progress: impl Fn(&str)) -> Result<[usize; 4]> {
    let mods = &target.mods;
    preflight(target)?;
    ensure!(!discovery::running(target), "请先退出游戏再安装");
    let _lock = program::lock(mods)?;
    let stage = tempfile::Builder::new()
        .prefix(".LeonidaSub-")
        .tempdir_in(mods)?;
    let root = stage.path();
    let program = Program::prepare(mods, root)?;
    program.permit(false)?;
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
        if let Some(source) = &plan.migrate_from {
            library::migrate(source, &db)?;
        } else if BUNDLE.is_empty() {
            hashes = fetch(root, &db, &progress)?;
        } else {
            extract(BUNDLE, DATABASE, &db).context("解压字幕库失败，请检查可用磁盘空间")?;
        }
        index_radio_best_effort(&root.join("leonidasub-pack.exe"), target, &db, &progress);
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
    program.before.recheck(mods)?;
    commit(mods, stage, Some((plan, config.is_some())), &program)?;
    if plan.tracks.is_some() {
        index_radio_best_effort(
            &mods.join("leonidasub-pack.exe"),
            target,
            &plan.db,
            &progress,
        );
    }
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

fn uninstall(mods: &Path, stage: tempfile::TempDir, remove: &[String]) -> Result<()> {
    let mut done = Vec::new();
    for name in remove {
        let from = program_file_dest(mods, name);
        let to = stage.path().join(done.len().to_string());
        if let Err(err) = fs::rename(&from, &to) {
            let mut failed = false;
            for (saved, original) in done.into_iter().rev() {
                failed |= fs::rename(saved, original).is_err();
            }
            if failed {
                bail!("卸载回滚受阻，请从 {} 恢复文件", stage.keep().display());
            }
            return Err(err)
                .with_context(|| format!("请关闭游戏和更新器再重试卸载 {}", from.display()));
        }
        done.push((to, from));
    }
    Ok(())
}

#[derive(PartialEq, Eq, Copy, Clone)]
pub enum Maintenance {
    Repair,
    Uninstall,
}

pub fn maintain(target: &Installation, op: Maintenance, check: bool, save: bool) -> Result<Value> {
    let mods = &target.mods;
    let repair = op == Maintenance::Repair;
    ensure!(
        !repair || detected(mods),
        "未找到已安装的程序，请先选择一键安装。"
    );
    let _lock = if check {
        None
    } else {
        ensure!(!discovery::running(target), "请先退出游戏再重试");
        Some(program::lock(mods)?)
    };
    let stage = if check {
        tempfile::tempdir()?
    } else {
        tempfile::Builder::new()
            .prefix(".LeonidaSub-")
            .tempdir_in(mods)?
    };
    let program = Program::prepare(mods, stage.path())?;
    let mut list = if repair {
        program.updated.clone()
    } else {
        program
            .before
            .files
            .keys()
            .filter(|n| !program.custom.contains(n))
            .cloned()
            .collect::<Vec<_>>()
    };
    if !repair && program.before.version.is_some() {
        list.push(RECEIPT.to_owned());
    }
    let mut recovered = None;
    if !check {
        program.before.recheck(mods)?;
        ensure!(
            !discovery::running(target),
            "检测到游戏已启动，请退出后重试"
        );
        if repair {
            program.permit(save)?;
            recovered = commit(mods, stage, None, &program)?;
            if let Some(db) = [mods.join("LeonidaSub/db"), mods.join("db")]
                .into_iter()
                .find(|d| d.is_dir())
            {
                index_radio_best_effort(&mods.join("leonidasub-pack.exe"), target, &db, &|_| {});
            }
        } else {
            uninstall(mods, stage, &list)?;
        }
    }
    let action = if repair { "repair" } else { "uninstall" };
    Ok(json!({
        "ok":true,"action":action,"version":crate::VERSION,"previous_version":program.before.version,
        "game":target.game,"mods":mods,"check":check,"files":list,"custom":program.custom,"saved":recovered,
        "previous_plugin_sha256":program.before.files.get("LeonidaSub.asi"),
        "package_plugin_sha256":program.hashes["LeonidaSub.asi"],
        "program_sha256":program::sha256_hex(PROGRAM)
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn find_audio_rpf_prefers_target_game_and_falls_back_to_game_dir_txt() {
        let dir = tempfile::tempdir().unwrap();
        let mods = dir.path().join("Larp").join("mods");
        let game = dir.path().join("Game");
        fs::create_dir_all(&mods).unwrap();
        fs::create_dir_all(&game).unwrap();

        let no_audio = Installation {
            game: Some(game.clone()),
            mods: mods.clone(),
            kind: discovery::RuntimeKind::ViceHook,
            launcher: None,
            hints: Vec::new(),
        };
        assert_eq!(find_audio_rpf(&no_audio), None);

        let rpf = game.join("audio.rpf");
        fs::write(&rpf, b"stub").unwrap();
        assert_eq!(find_audio_rpf(&no_audio), Some(rpf.clone()));

        let via_txt = Installation {
            game: None,
            mods: mods.clone(),
            kind: discovery::RuntimeKind::ViceHook,
            launcher: None,
            hints: Vec::new(),
        };
        assert_eq!(find_audio_rpf(&via_txt), None);
        fs::write(
            dir.path().join("Larp").join("game-dir.txt"),
            format!("\u{feff}\"{}\"\r\n", game.display()),
        )
        .unwrap();
        assert_eq!(find_audio_rpf(&via_txt), Some(rpf));
    }

    #[test]
    fn index_radio_best_effort_skips_cleanly_when_prerequisites_are_missing() {
        let dir = tempfile::tempdir().unwrap();
        let target = Installation {
            game: None,
            mods: dir.path().join("mods"),
            kind: discovery::RuntimeKind::ViceHook,
            launcher: None,
            hints: Vec::new(),
        };
        let db = dir.path().join("db");
        fs::create_dir_all(db.join("radio")).unwrap();
        assert!(!index_radio_best_effort(
            &dir.path().join("missing-pack.exe"),
            &target,
            &db,
            &|_| {}
        ));
    }
}
