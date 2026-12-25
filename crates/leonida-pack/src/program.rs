use anyhow::{ensure, Context, Result};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{self, Read},
    path::Path,
};

pub const FILES: &str = include_str!("../../leonida-setup/program.txt");
pub const RECEIPT: &str = "LeonidaSub.install.json";
pub type Files = BTreeMap<String, String>;

pub fn parse_semver(ver: &str) -> Option<(u64, u64, u64)> {
    let mut parts = ver.strip_prefix(['v', 'V']).unwrap_or(ver).split('.');
    let mut component = || {
        let part = parts.next()?;
        if !part.bytes().all(|b| b.is_ascii_digit()) || (part.len() > 1 && part.starts_with('0')) {
            return None;
        }
        part.parse().ok()
    };
    let version = (component()?, component()?, component()?);
    parts.next().is_none().then_some(version)
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(&mut out, "{byte:02x}").unwrap();
    }
    out
}

pub fn sha256_hex(data: &[u8]) -> String {
    hex(&Sha256::digest(data))
}

pub fn digest(path: &Path) -> Result<String> {
    let mut f = File::open(path)
        .with_context(|| format!("无法读取 {}，请关闭游戏和更新器后重试", path.display()))?;
    let mut h = Sha256::new();
    let mut buffer = [0u8; 32768];
    loop {
        let n = f.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        h.update(&buffer[..n]);
    }
    Ok(hex(&h.finalize()))
}

pub fn exists(path: &Path, directory: bool) -> Result<bool> {
    match fs::symlink_metadata(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.into()),
        Ok(meta) => {
            #[cfg(windows)]
            let link = {
                use std::os::windows::fs::MetadataExt;
                meta.file_attributes() & 0x400 != 0
            };
            #[cfg(not(windows))]
            let link = meta.is_symlink();
            ensure!(
                !link
                    && if directory {
                        meta.is_dir()
                    } else {
                        meta.is_file()
                    },
                "路径冲突或为链接，请移走后重试：{}",
                path.display()
            );
            Ok(true)
        }
    }
}

pub fn receipt(version: &str, files: &Files) -> Result<Vec<u8>> {
    Ok(serde_json::to_vec_pretty(
        &json!({"product":"LeonidaSub","schema":1,"version":version.trim_start_matches(['v','V']),"sha256":files}),
    )?)
}

pub struct Lock {
    _file: File,
    #[cfg(not(windows))]
    path: std::path::PathBuf,
}
#[cfg(not(windows))]
impl Drop for Lock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

pub fn lock(mods: &Path) -> Result<Lock> {
    let path = mods.join(".LeonidaSub-install.lock");
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        const DELETE_ON_CLOSE: u32 = 0x04000000;
        let mut options = File::options();
        options
            .create_new(true)
            .write(true)
            .share_mode(0)
            .custom_flags(DELETE_ON_CLOSE);
        Ok(Lock {
            _file: options
                .open(&path)
                .context("请关闭其他安装器或更新器，并确认插件目录可写")?,
        })
    }
    #[cfg(unix)]
    {
        use std::os::raw::c_int;
        use std::os::unix::io::AsRawFd;

        extern "C" {
            fn flock(fd: c_int, operation: c_int) -> c_int;
        }
        const LOCK_EX: c_int = 2;
        const LOCK_NB: c_int = 4;

        let file = File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&path)
            .context("请关闭其他安装器或更新器，并确认插件目录可写")?;
        if unsafe { flock(file.as_raw_fd(), LOCK_EX | LOCK_NB) } != 0 {
            anyhow::bail!("请关闭其他安装器或更新器，并确认插件目录可写");
        }
        Ok(Lock { _file: file, path })
    }
    #[cfg(not(any(windows, unix)))]
    {
        let mut options = File::options();
        options.create_new(true).write(true);
        Ok(Lock {
            _file: options
                .open(&path)
                .context("请关闭其他安装器或更新器，并确认插件目录可写")?,
            path,
        })
    }
}

pub fn plugin_dest_for_mods(mods_dir: &Path) -> std::path::PathBuf {
    let parent_vise = crate::discovery::regular(&mods_dir.join(crate::discovery::VISE_CORE), false)
        && !crate::discovery::regular(&mods_dir.join(crate::discovery::HOOK), false)
        && mods_dir.join("plugins").is_dir();
    if parent_vise {
        crate::discovery::resolve_plugin_dest(&mods_dir.join("plugins"), "LeonidaSub.asi")
    } else {
        crate::discovery::resolve_plugin_dest(mods_dir, "LeonidaSub.asi")
    }
}

fn is_allowed_receipt_key(name: &str) -> bool {
    FILES.lines().any(|item| item == name)
        || matches!(
            name,
            "leonidasub-pack"
                | "libleonidasub_pengvin.so"
                | "leonidasub/libleonidasub_pengvin.so"
                | "leonidasub/leonidasub-pack"
                | "leonidasub/mod.toml"
                | "plugins/LeonidaSub.asi"
        )
}

#[derive(Debug, PartialEq)]
pub struct Snapshot {
    pub files: Files,
    pub recorded: Files,
    pub version: Option<String>,
    pub legacy: Files,
}

impl Snapshot {
    pub fn read(dir: &Path) -> Result<Self> {
        ensure!(exists(dir, true)?, "插件目录不存在：{}", dir.display());
        exists(&dir.join("LeonidaSub"), true)?;
        let path = dir.join(RECEIPT);
        let (recorded, version) = if exists(&path, false)? {
            let value: Value = serde_json::from_slice(&fs::read(&path)?).with_context(|| {
                format!("请将损坏的安装记录 {} 移出插件目录后重试", path.display())
            })?;
            let files: Files = serde_json::from_value(value["sha256"].clone()).context(
                "安装记录缺少文件校验值，请将 LeonidaSub.install.json 移出插件目录后重试",
            )?;
            ensure!(
                value["product"] == "LeonidaSub"
                    && value["schema"] == 1
                    && !files.is_empty()
                    && files.iter().all(|(name, h)| is_allowed_receipt_key(name)
                        && h.len() == 64
                        && h.bytes().all(|b| b.is_ascii_hexdigit())),
                "无法识别 {}，请使用原安装程序或先将该文件移出插件目录",
                path.display()
            );
            (
                files,
                Some(
                    value["version"]
                        .as_str()
                        .context("安装记录缺少版本，请检查 LeonidaSub.install.json")?
                        .to_owned(),
                ),
            )
        } else {
            (Files::new(), None)
        };
        let mut files = Files::new();
        for name in FILES.lines() {
            let p = if name == "LeonidaSub.asi" {
                plugin_dest_for_mods(dir)
            } else {
                dir.join(name)
            };
            if exists(&p, false)? {
                files.insert(name.to_owned(), digest(&p)?);
            }
        }
        let known: BTreeMap<String, Files> =
            serde_json::from_str(include_str!("legacy-files.json"))?;
        let legacy = files
            .iter()
            .filter(|(name, h)| known.values().any(|release| release.get(*name) == Some(*h)))
            .map(|(n, h)| (n.clone(), h.clone()))
            .collect();
        Ok(Self {
            files,
            recorded,
            version,
            legacy,
        })
    }

    pub fn changed(&self, name: &str, new: Option<&String>) -> bool {
        self.files.get(name).is_some_and(|hash| {
            Some(hash) != new
                && self.recorded.get(name) != Some(hash)
                && self.legacy.get(name) != Some(hash)
        })
    }

    pub fn recheck(&self, dir: &Path) -> Result<()> {
        ensure!(
            *self == Self::read(dir)?,
            "程序文件在操作期间发生变化，请重新运行安装程序"
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn historical_hashes_only_name_program_files() {
        let versions: BTreeMap<String, Files> =
            serde_json::from_str(include_str!("legacy-files.json")).unwrap();
        for files in versions.values() {
            assert!(files.contains_key("LeonidaSub.asi"));
            for (name, hash) in files {
                assert!(FILES.lines().any(|n| n == name));
                assert!(hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()));
            }
        }
    }
}
