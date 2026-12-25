pub mod agent_cli;
pub mod discovery;
pub mod fetch;
pub mod index_radio;
pub mod langs;
pub mod program;
pub mod update;
pub mod verify_pack;

use anyhow::{bail, Context, Result};
use leonida_db::{discover_languages, SubtitleDatabase};
use rusqlite::{Connection, OpenFlags};
use std::env;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug)]
pub struct JsonReportedError(pub String);

impl std::fmt::Display for JsonReportedError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for JsonReportedError {}

pub(crate) fn request_error(err: ureq::Error) -> anyhow::Error {
    // Redirects to GitHub's release CDN include short-lived signatures.
    match err {
        ureq::Error::Status(code, _) => anyhow::anyhow!("HTTP {code}"),
        ureq::Error::Transport(transport) => anyhow::anyhow!("{}", transport.kind()),
    }
}

pub(crate) struct TempFileGuard(pub(crate) PathBuf);

impl TempFileGuard {
    pub(crate) fn create(dst: &Path) -> Result<(Self, File)> {
        let timestamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
        let path = dst.with_extension(format!("part_{}_{timestamp}", std::process::id()));
        let file = File::create_new(&path)?;
        Ok((Self(path), file))
    }
}

impl Drop for TempFileGuard {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

pub fn run(args: &[String]) -> Result<()> {
    if args.first().is_none_or(|s| s == "help")
        || args.iter().any(|a| matches!(a.as_str(), "--help" | "-h"))
    {
        print_usage();
        return Ok(());
    }
    let mut args = args.iter().map(String::as_str);
    let Some(command) = args.next() else {
        print_usage();
        return Ok(());
    };
    let mut paths = Vec::new();
    let mut check_only = false;
    let mut auto_mode = false;
    let mut include_police = true;
    let mut force = false;
    let mut json_out = false;
    let mut yes = false;
    let mut req_langs: Vec<String> = Vec::new();
    let mut out_path: Option<PathBuf> = None;

    while let Some(arg) = args.next() {
        match (command, arg) {
            ("fetch" | "install", "--no-police") => include_police = false,
            ("fetch" | "update", "--force") => force = true,
            ("fetch" | "install", "--lang") => {
                let val = args.next().context("--lang requires a locale list")?;
                req_langs.extend(
                    val.split(',')
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty()),
                );
            }
            ("install", "--yes" | "-y") => yes = true,
            ("langs" | "verify-pack" | "discover" | "install" | "doctor" | "update", "--json") => {
                json_out = true
            }
            ("diag", "--out") => {
                let val = args.next().context("--out requires a file path")?;
                out_path = Some(PathBuf::from(val));
            }
            ("update", "--check") => check_only = true,
            ("update", "--auto") => auto_mode = true,
            (_, option) if option.starts_with('-') => bail!("unknown option for {command}: {arg}"),
            _ => paths.push(Path::new(arg)),
        }
    }
    match (command, paths.as_slice()) {
        ("--version" | "-V", []) => {
            println!("leonidasub-pack {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        ("inspect", [db]) => cmd_inspect(db),
        ("index-radio", [archive, db]) => index_radio::run(archive, db),
        ("strip", [src, dst]) => cmd_strip(src, dst),
        ("fetch", [dst]) => {
            fetch::cmd_fetch(dst, include_police, force, extract_npc_tracks_sqlite)?;
            if !req_langs.is_empty() {
                langs::fetch_language_packs(dst, &req_langs, &[], force)?;
            }
            Ok(())
        }
        ("langs", []) => langs::cmd_langs(None, json_out),
        ("langs", [db]) => langs::cmd_langs(Some(db), json_out),
        ("verify-pack", [path]) => verify_pack::cmd_verify_pack(path, json_out),
        ("discover", []) => agent_cli::cmd_discover(json_out),
        ("install", []) => agent_cli::cmd_install(
            None,
            yes,
            &req_langs,
            include_police,
            json_out,
            extract_npc_tracks_sqlite,
        ),
        ("install", [target]) => agent_cli::cmd_install(
            Some(target),
            yes,
            &req_langs,
            include_police,
            json_out,
            extract_npc_tracks_sqlite,
        ),
        ("doctor", []) => agent_cli::cmd_doctor(None, json_out),
        ("doctor", [target]) => agent_cli::cmd_doctor(Some(target), json_out),
        ("diag", []) => agent_cli::cmd_diag(None, out_path.as_deref()),
        ("diag", [target]) => agent_cli::cmd_diag(Some(target), out_path.as_deref()),
        ("update", [dst]) => update::cmd_update_with_options(
            dst,
            update::UpdateOptions {
                check_only,
                auto: auto_mode,
                force,
                json: json_out,
            },
        ),
        #[cfg(windows)]
        ("--finish-update", []) => update::finish_update(),
        ("update", []) => {
            let exe = env::current_exe()?;
            let dir = exe.parent().context("no parent directory for updater")?;
            update::cmd_update_with_options(
                dir,
                update::UpdateOptions {
                    check_only,
                    auto: auto_mode,
                    force,
                    json: json_out,
                },
            )
        }
        _ => {
            if !json_out {
                print_usage();
            }
            bail!("invalid command or arguments for {command}")
        }
    }
}

pub fn format_error_json(err: &anyhow::Error) -> String {
    serde_json::json!({
        "ok": false,
        "error": err.to_string(),
    })
    .to_string()
}

fn print_usage() {
    println!("leonidasub-pack <command> | --version");
    println!(
        "  discover [--json]                                       Detect launchers, prefixes and PengVIn"
    );
    println!("  install [target] [--yes] [--lang <l,...>] [--no-police] [--json]");
    println!(
        "                                                          Idempotent headless install / upgrade"
    );
    println!(
        "  doctor [target] [--json]                                Verify installation & subtitle database"
    );
    println!(
        "  diag [target] [--out <path>]                            Export sanitized diagnostic report"
    );
    println!("  fetch <dst_db_dir> [--lang <l,...>] [--no-police] [--force]");
    println!(
        "                                                          Download pure SQLite subtitles & language packs"
    );
    println!(
        "  langs [db_dir] [--json]                                 List installed and upstream language packs"
    );
    println!(
        "  verify-pack <path> [--json]                             Validate .sqlite, locale dir, or pack.<locale>.zip"
    );
    println!(
        "  update [mods_dir] [--check] [--auto] [--force] [--json] Check or self-update LeonidaSub from GitHub Releases"
    );
    println!(
        "  inspect <db_dir>                                        Inspect subtitle vs fingerprint sizes & key coverage"
    );
    println!(
        "  index-radio <audio.rpf> <db_dir>                        Match local radio programs to recording IDs offline"
    );
    println!(
        "  strip <src_db_dir> <dst_db_dir>                         Strip fingerprints & .npy into pure-subtitle package"
    );
}

#[derive(Default)]
struct SizeBreakdown {
    total_bytes: u64,
    subtitle_bytes: u64,
    fingerprint_bytes: u64,
}

fn measure_dir(dir: &Path) -> Result<SizeBreakdown> {
    let mut out = SizeBreakdown::default();
    if !dir.is_dir() {
        return Ok(out);
    }
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if entry.file_type()?.is_symlink() {
            continue;
        }
        let path = entry.path();
        if path.is_dir() {
            let sub = measure_dir(&path)?;
            out.total_bytes += sub.total_bytes;
            out.subtitle_bytes += sub.subtitle_bytes;
            out.fingerprint_bytes += sub.fingerprint_bytes;
        } else if let Ok(meta) = entry.metadata() {
            let len = meta.len();
            out.total_bytes += len;
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            if name.ends_with(".npy")
                || name.starts_with("postings.")
                || name.starts_with("npc.postings.")
                || name == "fingerprints.sqlite"
                || name == "engine.json"
            {
                out.fingerprint_bytes += len;
            } else {
                out.subtitle_bytes += len;
            }
        }
    }
    Ok(out)
}

pub fn cmd_inspect(db_dir: &Path) -> Result<()> {
    if !db_dir.is_dir() {
        bail!("directory not found: {}", db_dir.display());
    }
    let sizes = measure_dir(db_dir)?;
    let langs = discover_languages(db_dir);
    let preferred = langs.first().map(|s| s.as_str()).unwrap_or("zh-Hans");
    let db = SubtitleDatabase::open(db_dir, preferred)?;

    println!("=== LeonidaSub DB Inspect: {} ===", db_dir.display());
    println!(
        "Total: {:.2} MiB | Pure-Subtitle: {:.2} MiB | Fingerprint/Redundant: {:.2} MiB",
        sizes.total_bytes as f64 / 1_048_576.0,
        sizes.subtitle_bytes as f64 / 1_048_576.0,
        sizes.fingerprint_bytes as f64 / 1_048_576.0,
    );
    println!("Available languages: {:?}", db.stats.available_languages);
    println!(
        "Load time ({}): {} ms",
        db.stats.active_language, db.stats.load_ms
    );
    println!(
        "Music: {} tracks, {} cues | gr_hash={} sound_hash={} bank_stream={} container_wave={}",
        db.music.tracks.len(),
        db.music.cue_count,
        db.music.by_game_recording_hash.len(),
        db.music.by_sound_hash.len(),
        db.music.by_bank_stream.len(),
        db.music.by_container_wave.len(),
    );
    println!(
        "Radio: {} tracks, {} cues | bank_stream={} trackid={} wave_hash={} wave_name={} recordings={}",
        db.radio.tracks.len(),
        db.radio.cue_count,
        db.radio.by_bank_stream.len(),
        db.radio.by_trackid.len(),
        db.radio.by_wave_hash.len(),
        db.radio.by_wave_name_joaat.len(),
        db.radio.by_recording.len(),
    );
    println!(
        "NPC:   {} tracks, {} cues | bank_stream={} container={} context={} voice_ctx={} name_joaat={}",
        db.npc.tracks.len(),
        db.npc.cues_pool.len(),
        db.npc.by_bank_stream.len(),
        db.npc.by_container_hash.len(),
        db.npc.by_context_hash.len(),
        db.npc.by_voice_context.len(),
        db.npc.by_name_joaat.len(),
    );
    println!(
        "Police: loaded={}, {} tracks, {} cues",
        db.police.loaded,
        db.police.track_count(),
        db.police.cue_count,
    );
    Ok(())
}

pub fn cmd_strip(src_dir: &Path, dst_dir: &Path) -> Result<()> {
    if !src_dir.is_dir() {
        bail!("source directory not found: {}", src_dir.display());
    }
    fs::create_dir_all(dst_dir)?;
    if src_dir.canonicalize()? == dst_dir.canonicalize()? {
        bail!("choose a separate destination for the stripped database");
    }
    let before = measure_dir(src_dir)?;

    for module in ["music", "radio", "npc", "police"] {
        let src_mod = src_dir.join(module);
        if !src_mod.is_dir() {
            continue;
        }
        let dst_mod = dst_dir.join(module);
        fs::create_dir_all(&dst_mod)?;
        if src_mod.canonicalize()? == dst_mod.canonicalize()? {
            bail!("source and destination share the {module} directory");
        }

        for entry in fs::read_dir(&src_mod)? {
            let entry = entry?;
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            let lower = name.to_ascii_lowercase();

            if lower.ends_with(".npy")
                || lower.starts_with("postings.")
                || lower.starts_with("npc.postings.")
                || lower == "engine.json"
            {
                continue;
            }

            if module == "npc" && lower == "fingerprints.sqlite" {
                if !src_mod.join("tracks.sqlite").is_file() {
                    extract_npc_tracks_sqlite(&path, &dst_mod.join("tracks.sqlite"))?;
                }
                continue;
            }

            if lower.ends_with(".sqlite") || lower == "conversations.json" {
                let dst = dst_mod.join(name);
                let (stage, mut file) = TempFileGuard::create(&dst)?;
                std::io::copy(&mut File::open(&path)?, &mut file)
                    .with_context(|| format!("copying {}", path.display()))?;
                drop(file);
                fs::rename(&stage.0, dst)?;
            }
        }
    }

    let after = measure_dir(dst_dir)?;
    println!("=== LeonidaSub Strip Complete ===");
    println!(
        "Source:      {} ({:.2} MiB)",
        src_dir.display(),
        before.total_bytes as f64 / 1_048_576.0
    );
    println!(
        "Destination: {} ({:.2} MiB)",
        dst_dir.display(),
        after.total_bytes as f64 / 1_048_576.0
    );
    if before.total_bytes > 0 {
        let saved_pct = (1.0 - (after.total_bytes as f64 / before.total_bytes as f64)) * 100.0;
        println!("Reduced by:  {:.1}%", saved_pct);
    }
    Ok(())
}

pub fn extract_npc_tracks_sqlite(src_fp: &Path, dst_tracks: &Path) -> Result<()> {
    let src_conn = Connection::open_with_flags(src_fp, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let (stage, file) = TempFileGuard::create(dst_tracks)?;
    drop(file);
    let mut dst_conn = Connection::open(&stage.0)?;

    dst_conn.execute_batch(
        "PRAGMA journal_mode = OFF;
         PRAGMA synchronous = OFF;
         CREATE TABLE tracks (
             n INTEGER PRIMARY KEY,
             id TEXT,
             title TEXT,
             duration REAL,
             info TEXT
         );",
    )?;

    let mut sel = src_conn.prepare("SELECT n, id, title, duration, info FROM tracks")?;
    let mut rows = sel.query([])?;

    let tx = dst_conn.transaction()?;
    {
        let mut ins = tx.prepare(
            "INSERT INTO tracks (n, id, title, duration, info) VALUES (?1, ?2, ?3, ?4, ?5)",
        )?;
        while let Some(row) = rows.next()? {
            let n: i64 = row.get(0)?;
            let id: Option<String> = row.get(1)?;
            let title: Option<String> = row.get(2)?;
            let duration: Option<f64> = row.get(3)?;
            let info: Option<String> = row.get(4)?;
            ins.execute(rusqlite::params![n, id, title, duration, info])?;
        }
    }
    tx.commit()?;
    dst_conn
        .query_row("SELECT 1 FROM tracks LIMIT 1", [], |_| Ok(()))
        .context("NPC track database is empty")?;
    dst_conn.execute_batch("VACUUM;")?;
    drop(dst_conn);
    fs::rename(&stage.0, dst_tracks)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let p = env::temp_dir().join(format!("leonida_pack_{tag}_{nanos}"));
        fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn errors_do_not_include_redirect_urls() {
        let status = ureq::Response::new(403, "Forbidden", "").unwrap();
        let err = request_error(ureq::Error::Status(403, status));
        assert_eq!(err.to_string(), "HTTP 403");
        let failed = ureq::get("invalid?signature=private").call().unwrap_err();
        let message = format!("{:#}", request_error(failed));
        assert!(!message.is_empty() && !message.contains("private"));
    }

    #[test]
    fn invalid_options_never_fall_through_to_update_or_fetch() {
        for input in [
            "update --chek",
            "update first second",
            "fetch --no-police",
            "fetch --force --unk target",
            "strip no_destination",
            "unknown",
        ] {
            let args = input
                .split_whitespace()
                .map(String::from)
                .collect::<Vec<_>>();
            assert!(run(&args).is_err(), "{input}");
        }
    }

    #[test]
    fn failed_npc_extraction_preserves_existing_database() {
        let dir = temp_dir("partial");
        let src = dir.join("fingerprints.sqlite");
        let dst = dir.join("tracks.sqlite");
        fs::write(&dst, b"previous").unwrap();
        Connection::open(&src)
            .unwrap()
            .execute_batch(
                "CREATE TABLE tracks (n INTEGER, id TEXT, title TEXT, duration REAL, info TEXT);
                 INSERT INTO tracks (n) VALUES (1), (1);",
            )
            .unwrap();
        let result = extract_npc_tracks_sqlite(&src, &dst);
        let bytes = fs::read(&dst).unwrap();
        let files = fs::read_dir(&dir).unwrap().count();
        fs::remove_dir_all(dir).unwrap();
        assert!(result.is_err());
        assert!(bytes == b"previous", "old database was replaced");
        assert_eq!(files, 2);
    }

    #[test]
    fn strip_rejects_in_place_copy_and_preserves_the_source() {
        let source = temp_dir("in_place");
        let music = source.join("music");
        fs::create_dir(&music).unwrap();
        let path = music.join("tracks.sqlite");
        fs::write(&path, b"existing").unwrap();
        let result = cmd_strip(&source, &music.join(".."));
        let saved = fs::read(path).unwrap();
        fs::remove_dir_all(source).unwrap();
        assert!(result.is_err() && saved == b"existing");
    }

    #[test]
    fn strip_refreshes_existing_npc_tracks() {
        let root = temp_dir("refresh");
        let src = root.join("source");
        let dst = root.join("target");
        fs::create_dir_all(src.join("npc")).unwrap();
        fs::create_dir_all(dst.join("npc")).unwrap();
        let target = dst.join("npc/tracks.sqlite");
        fs::write(&target, b"old").unwrap();
        Connection::open(src.join("npc/fingerprints.sqlite"))
            .unwrap()
            .execute_batch(
                "CREATE TABLE tracks (n INTEGER, id TEXT, title TEXT, duration REAL, info TEXT);
                 INSERT INTO tracks (n, id) VALUES (1, 'current');",
            )
            .unwrap();
        cmd_strip(&src, &dst).unwrap();
        let id = Connection::open(target)
            .unwrap()
            .query_row("SELECT id FROM tracks", [], |r| r.get::<_, String>(0));
        fs::remove_dir_all(root).unwrap();
        assert_eq!(id.unwrap(), "current");
    }

    #[test]
    fn strip_removes_npy_and_extracts_npc_tracks() {
        let src = temp_dir("src");
        let dst = temp_dir("dst");

        let npc_dir = src.join("npc");
        fs::create_dir_all(&npc_dir).unwrap();
        fs::write(npc_dir.join("npc.postings.packed.npy"), b"FAKE_NPY_DATA").unwrap();
        fs::write(npc_dir.join("conversations.json"), b"{}").unwrap();

        let fp_conn = Connection::open(npc_dir.join("fingerprints.sqlite")).unwrap();
        fp_conn
            .execute_batch(
                "CREATE TABLE tracks (n INTEGER, id TEXT, title TEXT, duration REAL, info TEXT);
                 CREATE TABLE npc_fp_state (k TEXT, v BLOB);
                 INSERT INTO tracks VALUES (1, 'audio_1', 'Test NPC', 2.5, '{\"context_hash\":\"deadbeef\"}');
                 INSERT INTO npc_fp_state VALUES ('dummy', X'DEADBEEF');",
            )
            .unwrap();
        drop(fp_conn);

        let sub_conn = Connection::open(npc_dir.join("subtitles.zh-Hans.sqlite")).unwrap();
        sub_conn
            .execute_batch(
                "CREATE TABLE subtitle_cue (audio_id TEXT, a REAL, b REAL, src TEXT, zh TEXT, speaker TEXT);
                 INSERT INTO subtitle_cue VALUES ('audio_1', 0.0, 2.0, 'Hey!', '嘿！', NULL);",
            )
            .unwrap();
        drop(sub_conn);

        cmd_strip(&src, &dst).unwrap();

        assert!(!dst.join("npc/npc.postings.packed.npy").exists());
        assert!(!dst.join("npc/fingerprints.sqlite").exists());
        assert!(dst.join("npc/tracks.sqlite").is_file());
        assert!(dst.join("npc/subtitles.zh-Hans.sqlite").is_file());
        assert!(dst.join("npc/conversations.json").is_file());

        let db = SubtitleDatabase::open(&dst, "zh-Hans").unwrap();
        assert_eq!(db.npc.tracks.len(), 1);
        assert_eq!(db.npc.cues_pool.len(), 1);
        assert!(db.npc.get_by_context_hash(0xdeadbeef).is_some());

        let _ = fs::remove_dir_all(&src);
        let _ = fs::remove_dir_all(&dst);
    }
}
