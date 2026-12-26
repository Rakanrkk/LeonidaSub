use crate::discovery::Installation;
use anyhow::{ensure, Context, Result};
use leonida_core::config::LeonidaConfig;
use leonida_db::SubtitleDatabase;
use leonida_pack::discovery::{bogdy_previous_mods, regular};
use rusqlite::{Connection, OpenFlags};
use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
use toml_edit::{value, DocumentMut};

pub const CONFIG: &str = "LeonidaSub.toml";
pub const BUNDLE: &[u8] = include_bytes!(env!("LEONIDA_LIBRARY"));

pub struct Plan {
    pub db: PathBuf,
    pub migrate_from: Option<PathBuf>,
    pub tracks: Option<[usize; 4]>,
    pub language: String,
    pub original: Option<String>,
    pub redirect: bool,
}

impl Plan {
    pub fn action(&self) -> &'static str {
        if self.migrate_from.is_some() {
            "migrate"
        } else if self.tracks.is_some() {
            "reuse"
        } else if BUNDLE.is_empty() {
            "fetch"
        } else {
            "extract"
        }
    }

    pub fn config(&self, default: &Path) -> Result<Option<String>> {
        if !self.redirect {
            return if self.original.is_some() {
                Ok(None)
            } else {
                Ok(Some(fs::read_to_string(default)?))
            };
        }
        let mut doc = match &self.original {
            Some(input) => input.clone(),
            None => fs::read_to_string(default)?,
        }
        .parse::<DocumentMut>()?;
        let new = self.db.to_str().context("字幕库路径无法写入 UTF-8 配置")?;
        doc["general"]["db_dir"] = value(new);
        Ok(Some(doc.to_string()))
    }
}

fn library_files(db: &Path) -> Result<Vec<PathBuf>> {
    ensure!(regular(db, true), "无效的字幕库目录");
    let mut dirs = ["music", "radio", "npc", "police"]
        .map(PathBuf::from)
        .to_vec();
    let languages = db.join("languages");
    if languages.try_exists()? {
        ensure!(regular(&languages, true), "无效的语言目录");
        for entry in fs::read_dir(&languages)? {
            let entry = entry?;
            if regular(&entry.path(), true) {
                dirs.push(Path::new("languages").join(entry.file_name()));
            }
        }
    }
    let mut files = Vec::new();
    for dir in dirs {
        let source = db.join(&dir);
        ensure!(regular(&source, true), "无效的字幕频道目录");
        for entry in fs::read_dir(&source)? {
            let entry = entry?;
            let path = entry.path();
            if matches!(
                path.extension().and_then(|s| s.to_str()),
                Some("sqlite" | "json")
            ) {
                ensure!(regular(&path, false), "无效的字幕文件");
                files.push(dir.join(entry.file_name()));
            }
        }
    }
    Ok(files)
}

pub fn migrate(source: &Path, destination: &Path) -> Result<()> {
    fs::create_dir(destination)?;
    for rel in library_files(source)? {
        let dest = destination.join(&rel);
        fs::create_dir_all(dest.parent().unwrap())?;
        fs::copy(source.join(rel), &dest)
            .context("复制已有字幕库失败，请检查磁盘空间和文件权限")?;
    }
    Ok(())
}

pub fn inspect(path: &Path, language: &str) -> Result<[usize; 4]> {
    for channel in ["music", "radio", "npc", "police"] {
        ensure!(path.join(channel).is_dir(), "缺少 {channel} 字幕库");
    }
    let db = SubtitleDatabase::open(path, language)?;
    ensure!(
        db.music.tracks.iter().any(|t| !t.cues.is_empty()),
        "没有可用歌词"
    );
    ensure!(
        db.radio.tracks.iter().any(|t| !t.cues.is_empty()),
        "没有可用电台字幕"
    );
    ensure!(
        db.npc.tracks.iter().any(|t| t.cue_len > 0),
        "没有可用路人字幕"
    );
    ensure!(
        db.police.loaded && db.police.track_count() > 0 && db.police.cue_count > 0,
        "没有可用警频字幕"
    );
    if db.police.indexed_sources > 0 {
        let dir = path.join("police");
        let lang = db
            .stats
            .channel_languages
            .get("police")
            .context("警频字幕缺失")?;
        let sub = Connection::open_with_flags(
            dir.join(format!("unified.subtitles.{lang}.sqlite")),
            OpenFlags::SQLITE_OPEN_READ_ONLY,
        )?;
        sub.query_row("SELECT 1 FROM subtitle_cue c JOIN subtitle_sources s ON s.canonical_source_id=c.audio_id WHERE c.b>c.a AND (length(c.src)>0 OR length(c.zh)>0) LIMIT 1", [], |_| Ok(())).context("警频索引与字幕不匹配")?;
        let meta = Connection::open_with_flags(
            dir.join("police-metadata.sqlite"),
            OpenFlags::SQLITE_OPEN_READ_ONLY,
        )?;
        meta.query_row("SELECT 1 FROM audio_metadata WHERE length(asset_id)>0 AND json_valid(metadata_json) LIMIT 1", [], |_| Ok(())).context("缺少警情数据")?;
    }
    Ok([
        db.stats.music_tracks,
        db.stats.radio_tracks,
        db.stats.npc_tracks,
        db.stats.police_tracks,
    ])
}

fn paths(target: &Installation) -> Vec<PathBuf> {
    let mut dirs = LeonidaConfig::db_search_paths(&target.mods).collect::<Vec<_>>();
    for base in [
        target.game.as_deref(),
        target.mods.parent(),
        target.mods.parent().and_then(Path::parent),
    ]
    .into_iter()
    .flatten()
    {
        for sub in [
            "tools/GameSubOverlay/db/GameSub",
            "GameSubOverlay/db/GameSub",
            "db/GameSub",
            "LeonidaSub/db",
        ] {
            let path = base.join(sub);
            if !dirs.contains(&path) {
                dirs.push(path);
            }
        }
    }
    dirs
}

pub fn plan(target: &Installation, manual: Option<&Path>) -> Result<Plan> {
    let config = target.mods.join(CONFIG);
    let cfg = LeonidaConfig::load_or_default(&config)
        .context("无法读取 LeonidaSub.toml，请先检查配置内容")?;
    let original = if config.try_exists()? {
        Some(fs::read_to_string(&config)?)
    } else {
        None
    };
    let language = cfg.general.language;
    let configured = cfg.general.db_dir;
    let default = target.mods.join("LeonidaSub/db");
    let mut candidates = paths(target);
    if let Some(dir) = &configured {
        candidates.insert(0, target.mods.join(dir));
    }
    if let Some(dir) = manual {
        candidates = vec![std::path::absolute(dir)?];
    }
    let mut checked = Vec::new();
    let implicit = LeonidaConfig::db_search_paths(&target.mods)
        .find(|dir| dir.is_dir() && !leonida_db::discover_languages(dir).is_empty());
    for dir in candidates {
        if checked.contains(&dir) {
            continue;
        }
        let tracks = match inspect(&dir, &language) {
            Ok(tracks) => tracks,
            Err(e) if manual.is_some() => return Err(e).context("请选择包含四路字幕的库目录"),
            Err(_) => {
                checked.push(dir);
                continue;
            }
        };
        let redirect = configured
            .as_ref()
            .map(|p| target.mods.join(p))
            .as_ref()
            .or(implicit.as_ref())
            != Some(&dir);
        return Ok(Plan {
            db: dir,
            migrate_from: None,
            tracks: Some(tracks),
            language,
            original,
            redirect,
        });
    }

    let db = if default.try_exists()? {
        let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
        target.mods.join(format!("LeonidaSub/db-{now}"))
    } else {
        default.clone()
    };
    let redirect = db != default || configured.as_ref().is_some_and(|p| p != &db);
    let migrate_from = bogdy_previous_mods(&target.mods)
        .into_iter()
        .map(|mods| mods.join("LeonidaSub/db"))
        .find(|dir| library_files(dir).is_ok() && inspect(dir, &language).is_ok());
    Ok(Plan {
        db,
        migrate_from,
        tracks: None,
        language,
        original,
        redirect,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bogdy_migration_validates_the_copy_and_keeps_both_existing_libraries() {
        let temp = tempfile::tempdir().unwrap();
        let base = temp.path().join("VIctoryBogdy");
        let version = base.join("launcher/versions/v3.1.1");
        let mods = version.join("mods");
        let partial = mods.join("LeonidaSub/db/music");
        fs::create_dir_all(&partial).unwrap();
        fs::write(partial.join("tracks.sqlite"), b"broken").unwrap();
        fs::write(version.join("victory-amd.exe"), []).unwrap();
        let target = Installation {
            mods,
            game: None,
            kind: crate::discovery::RuntimeKind::ViceHook,
            launcher: None,
            hints: Vec::new(),
        };
        let source = base.join("mods/menu-bogdy/LeonidaSub/db");
        let create = |path: PathBuf, sql: &str| {
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            Connection::open(path).unwrap().execute_batch(sql).unwrap();
        };
        let cues = "CREATE TABLE subtitle_cue(audio_id TEXT,a REAL,b REAL,src TEXT,zh TEXT,speaker TEXT);
                    INSERT INTO subtitle_cue VALUES('audio_68c21000_0978ff02',0,3,'Hi','你好',NULL);";
        for name in ["music", "radio", "npc"] {
            create(
                source.join(name).join("tracks.sqlite"),
                "CREATE TABLE tracks(n INTEGER,id TEXT,title TEXT,duration REAL,info TEXT);
                 INSERT INTO tracks VALUES(1,'audio_68c21000_0978ff02','Example',3,'{}');",
            );
            create(source.join(name).join("subtitles.zh-Hans.sqlite"), cues);
        }
        create(
            source.join("police/unified.subtitles.zh-Hans.sqlite"),
            &format!(
                "{cues} CREATE TABLE subtitle_sources(canonical_source_id TEXT PRIMARY KEY);
                      INSERT INTO subtitle_sources VALUES('audio_68c21000_0978ff02');"
            ),
        );
        assert!(plan(&target, None).unwrap().migrate_from.is_none());
        create(
            source.join("police/police-metadata.sqlite"),
            "CREATE TABLE audio_metadata(asset_id TEXT PRIMARY KEY,metadata_json TEXT);
             INSERT INTO audio_metadata VALUES('audio_68c21000_0978ff02','{}');",
        );
        fs::write(source.join("music/extra.exe"), b"unrelated").unwrap();
        let original = inspect(&source, "zh-Hans").unwrap();
        let migration = plan(&target, None).unwrap();
        assert_eq!(migration.migrate_from.as_ref(), Some(&source));
        assert!(migration.redirect);
        migrate(&source, &migration.db).unwrap();
        assert_eq!(inspect(&migration.db, "zh-Hans").unwrap(), original);
        assert!(!migration.db.join("music/extra.exe").exists());
        assert_eq!(fs::read(partial.join("tracks.sqlite")).unwrap(), b"broken");
        assert!(migrate(&source, &migration.db).is_err());
    }
}
