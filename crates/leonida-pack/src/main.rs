mod fetch;
mod update;

use anyhow::{bail, Context, Result};
use leonida_db::{discover_languages, SubtitleDatabase};
use rusqlite::{Connection, OpenFlags};
use std::env;
use std::fs;
use std::path::Path;

fn main() -> Result<()> {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        print_usage();
        return Ok(());
    }

    match args[1].as_str() {
        "inspect" => {
            if args.len() < 3 {
                bail!("usage: leonidasub-pack inspect <db_dir>");
            }
            cmd_inspect(Path::new(&args[2]))
        }
        "strip" => {
            if args.len() < 4 {
                bail!("usage: leonidasub-pack strip <src_db_dir> <dst_db_dir>");
            }
            cmd_strip(Path::new(&args[2]), Path::new(&args[3]))
        }
        "fetch" => {
            if args.len() < 3 {
                bail!("usage: leonidasub-pack fetch <dst_db_dir> [--no-police] [--force]");
            }
            let include_police = !args.iter().skip(3).any(|a| a == "--no-police");
            let force = args.iter().skip(3).any(|a| a == "--force");
            fetch::cmd_fetch(
                Path::new(&args[2]),
                include_police,
                force,
                extract_npc_tracks_sqlite,
            )
        }
        "update" => {
            let check_only = args.iter().skip(2).any(|a| a == "--check");
            let dir_arg = args
                .iter()
                .skip(2)
                .find(|a| !a.starts_with("--"))
                .map(Path::new);
            let default_dir = env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(|d| d.to_path_buf()))
                .unwrap_or_else(|| Path::new(".").to_path_buf());
            let target_dir = dir_arg.unwrap_or(default_dir.as_path());
            update::cmd_update(target_dir, check_only)
        }
        _ => {
            print_usage();
            Ok(())
        }
    }
}

fn print_usage() {
    eprintln!("leonidasub-pack <command>");
    eprintln!("  fetch <dst_db_dir> [--no-police] [--force]  Download pure SQLite subtitles via HTTP Range");
    eprintln!("  update [mods_dir] [--check]                 Check or self-update LeonidaSub from GitHub Releases");
    eprintln!("  inspect <db_dir>                            Inspect subtitle vs fingerprint sizes & key coverage");
    eprintln!("  strip <src_db_dir> <dst_db_dir>             Strip fingerprints & .npy into pure-subtitle package");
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
        "Total: {:.2} MB | Pure-Subtitle: {:.2} MB | Fingerprint/Redundant: {:.2} MB",
        sizes.total_bytes as f64 / 1_048_576.0,
        sizes.subtitle_bytes as f64 / 1_048_576.0,
        sizes.fingerprint_bytes as f64 / 1_048_576.0,
    );
    println!("Available languages: {:?}", db.stats.available_languages);
    println!("Load time ({}): {} ms", db.stats.active_language, db.stats.load_ms);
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
        "Radio: {} tracks, {} cues | bank_stream={} trackid={} wave_hash={} wave_name={}",
        db.radio.tracks.len(),
        db.radio.cue_count,
        db.radio.by_bank_stream.len(),
        db.radio.by_trackid.len(),
        db.radio.by_wave_hash.len(),
        db.radio.by_wave_name_joaat.len(),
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
    let before = measure_dir(src_dir)?;
    fs::create_dir_all(dst_dir)?;

    for module in ["music", "radio", "npc", "police"] {
        let src_mod = src_dir.join(module);
        if !src_mod.is_dir() {
            continue;
        }
        let dst_mod = dst_dir.join(module);
        fs::create_dir_all(&dst_mod)?;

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
                let dst_tracks = dst_mod.join("tracks.sqlite");
                if !dst_tracks.exists() {
                    extract_npc_tracks_sqlite(&path, &dst_tracks)?;
                }
                continue;
            }

            if lower.ends_with(".sqlite") || lower == "conversations.json" {
                fs::copy(&path, dst_mod.join(&name))
                    .with_context(|| format!("copying {}", path.display()))?;
            }
        }
    }

    let after = measure_dir(dst_dir)?;
    println!("=== LeonidaSub Strip Complete ===");
    println!("Source:      {} ({:.2} MB)", src_dir.display(), before.total_bytes as f64 / 1_048_576.0);
    println!("Destination: {} ({:.2} MB)", dst_dir.display(), after.total_bytes as f64 / 1_048_576.0);
    if before.total_bytes > 0 {
        let saved_pct = (1.0 - (after.total_bytes as f64 / before.total_bytes as f64)) * 100.0;
        println!("Reduced by:  {:.1}%", saved_pct);
    }
    Ok(())
}

fn extract_npc_tracks_sqlite(src_fp: &Path, dst_tracks: &Path) -> Result<()> {
    if dst_tracks.exists() {
        fs::remove_file(dst_tracks)?;
    }
    let src_conn = Connection::open_with_flags(src_fp, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let mut dst_conn = Connection::open(dst_tracks)?;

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
        let mut ins = tx.prepare("INSERT INTO tracks (n, id, title, duration, info) VALUES (?1, ?2, ?3, ?4, ?5)")?;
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
    dst_conn.execute_batch("VACUUM;")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let p = env::temp_dir().join(format!("leonida_pack_{tag}_{nanos}"));
        fs::create_dir_all(&p).unwrap();
        p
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
