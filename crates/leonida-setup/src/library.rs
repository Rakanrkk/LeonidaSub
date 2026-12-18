use crate::discovery::Installation;
use anyhow::{ensure, Context, Result};
use leonida_core::config::LeonidaConfig;
use leonida_db::SubtitleDatabase;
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
    pub tracks: Option<[usize; 4]>,
    pub language: String,
    pub original: Option<String>,
    pub redirect: bool,
}

impl Plan {
    pub fn action(&self) -> &'static str {
        if self.tracks.is_some() {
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
    Ok(Plan {
        db,
        tracks: None,
        language,
        original,
        redirect,
    })
}
