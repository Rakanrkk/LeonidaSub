//! Build a local entry-hash index for standalone radio speech. No network or DB writes.
mod metadata;

use super::TempFileGuard;
use anyhow::{ensure, Context, Result};
use leonida_db::radio::recordings::{self, Recording, RecordingMap};
use metadata::Source;
use rusqlite::{Connection, OpenFlags};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

pub fn run(archive: &Path, db: &Path) -> Result<()> {
    run_with_progress(archive, db, false)
}

pub fn find_audio_rpf_for_mods(mods_dir: &Path) -> Option<PathBuf> {
    find_audio_rpf_for_mods_with_env(mods_dir, |var| std::env::var(var).ok())
}

fn find_audio_rpf_for_mods_with_env(
    mods_dir: &Path,
    get_env: impl FnMut(&str) -> Option<String>,
) -> Option<PathBuf> {
    let base = std::path::absolute(mods_dir).unwrap_or_else(|_| mods_dir.to_path_buf());
    for root in base.ancestors().take(4) {
        let candidate = root.join("audio.rpf");
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    // Check local hint files (both full game dirs and audio.rpf-only dirs)
    // before falling back to LARP_GAME_DIR/DARNER_GAME_DIR env vars.
    for hint_file in ["game-dir.txt", "larp-game-dir.txt"] {
        for root in base.ancestors().take(4) {
            if let Ok(line) = fs::read_to_string(root.join(hint_file)) {
                if let Some(dir) = crate::discovery::game_dir_hint_path(root, &line) {
                    let candidate = dir.join("audio.rpf");
                    if candidate.is_file() {
                        return Some(candidate);
                    }
                }
            }
        }
    }
    if let Some(game) = crate::discovery::associated_game_with_env(&base, get_env) {
        let candidate = game.join("audio.rpf");
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

pub fn index_radio_best_effort(mods_dir: &Path, progress_to_stderr: bool) -> bool {
    let Some(db_dir) = unindexed_radio_db(mods_dir) else {
        return false;
    };
    let Some(archive) = find_audio_rpf_for_mods(mods_dir) else {
        return false;
    };
    run_with_progress(&archive, &db_dir, progress_to_stderr).is_ok()
}

fn unindexed_radio_db(mods_dir: &Path) -> Option<PathBuf> {
    crate::agent_cli::db_dir_candidates(mods_dir)
        .into_iter()
        .find(|db| {
            let radio_dir = db.join("radio");
            radio_dir.join("tracks.sqlite").is_file()
                && !radio_dir.join("recordings.v1.json").is_file()
        })
}

pub fn run_with_progress(archive: &Path, db: &Path, progress_to_stderr: bool) -> Result<()> {
    let dir = db.join("radio");
    let conn =
        Connection::open_with_flags(dir.join("tracks.sqlite"), OpenFlags::SQLITE_OPEN_READ_ONLY)
            .context("install the radio database first")?;
    let map = build(&conn, &metadata::read(archive)?)?;
    let bytes = serde_json::to_vec(&map)?;
    ensure!(
        bytes.len() as u64 <= recordings::MAX_BYTES,
        "radio index too large"
    );
    let dest = dir.join(recordings::FILE_NAME);
    let (temp, mut file) = TempFileGuard::create(&dest)?;
    file.write_all(&bytes)?;
    file.sync_all()?;
    drop(file);
    fs::rename(&temp.0, &dest)?;
    let msg = format!(
        "Indexed {} radio programs. Restart LeonidaSub to use them.",
        map.recordings.len()
    );
    if progress_to_stderr {
        eprintln!("{msg}");
    } else {
        println!("{msg}");
    }
    Ok(())
}

fn hex(value: &Value) -> Option<u32> {
    u32::from_str_radix(value.as_str()?.trim_start_matches("0x"), 16).ok()
}

fn compatible(source: &Source, info: &Value, duration: f64, mixed: bool) -> bool {
    let ms = f64::from(source.duration_ms);
    if !duration.is_finite() || (duration * 1000.0 - ms).abs() > 70.0 {
        return false;
    }
    // Mixed shows carry a container hash in place of bank size and raw duration.
    if mixed {
        return hex(&info["bank_container_hashes"]) == Some(source.bank);
    }
    // The database's raw duration estimate is rounded to hundredths of a second.
    if info["bank_size"].as_u64() != Some(u64::from(source.bank_size))
        || !info["duration_estimate"]
            .as_f64()
            .is_some_and(|s| (s * 1000.0 - ms).abs() <= 5.001)
    {
        return false;
    }
    match info.get("wave_references") {
        None => true,
        Some(Value::Array(waves)) => {
            waves.is_empty()
                || waves.iter().any(|wave| {
                    hex(&wave["bank_hash"]) == Some(source.bank)
                        && hex(&wave["wave_hash"]) == Some(source.wave)
                })
        }
        _ => false,
    }
}

fn build(conn: &Connection, sources: &[Source]) -> Result<RecordingMap> {
    let audio_revision = recordings::revision(conn)?;
    ensure!(!audio_revision.trim().is_empty(), "missing audio revision");
    let mut by_stream = HashMap::<u32, Vec<&Source>>::new();
    for source in sources {
        by_stream
            .entry(source.wave & 0x1fff_ffff)
            .or_default()
            .push(source);
    }
    let mut used = HashSet::new();
    let mut recordings = Vec::new();
    let mut stmt = conn.prepare("SELECT id, duration, info FROM tracks")?;
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        let info: Value = serde_json::from_str(row.get_ref(2)?.as_str()?)?;
        let category = info["refs"][0]["category"].as_str().unwrap_or_default();
        if !matches!(
            category,
            "news" | "advert" | "banter" | "ident" | "show" | "talk" | "podcast" | "mixed_radio"
        ) {
            continue;
        }
        let audio_id: String = row.get(0)?;
        let duration: f64 = row.get(1)?;
        // Mixed shows can have a zero stream_id field. The audio ID suffix is
        // the stream shared by all supported standalone program types.
        let (_, suffix) = audio_id
            .rsplit_once('_')
            .context("invalid radio audio ID")?;
        let stream = u32::from_str_radix(suffix, 16)?;
        let mixed = category == "mixed_radio";
        ensure!(
            stream > 0 && (mixed || hex(&info["stream_id"]) == Some(stream)),
            "inconsistent radio stream"
        );
        let mut candidates = by_stream
            .get(&stream)
            .into_iter()
            .flatten()
            .filter(|s| compatible(s, &info, duration, mixed));
        let source = candidates
            .next()
            .context("unmatched radio program, check game and database versions")?;
        ensure!(
            candidates.next().is_none() && used.insert(source.entry_hash),
            "ambiguous radio program"
        );
        ensure!(
            !matches!(source.entry_hash, 0 | u32::MAX)
                && (1_001..10_800_000).contains(&source.duration_ms),
            "invalid recording metadata"
        );
        recordings.push(Recording {
            entry_hash: source.entry_hash,
            duration_ms: source.duration_ms,
            audio_id,
        });
    }
    ensure!(!recordings.is_empty(), "no standalone radio programs");
    recordings.sort_unstable_by_key(|r| r.entry_hash);
    Ok(RecordingMap {
        audio_revision,
        recordings,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unindexed_radio_db_and_archive_follow_native_wrapper_layout() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let mods = root.join("native/plugins");
        let radio = root.join("native/LeonidaSub/db/radio");
        fs::create_dir_all(&mods).unwrap();
        fs::create_dir_all(&radio).unwrap();

        assert_eq!(unindexed_radio_db(&mods), None);
        fs::write(radio.join("tracks.sqlite"), b"placeholder").unwrap();
        assert_eq!(
            unindexed_radio_db(&mods),
            Some(root.join("native/LeonidaSub/db"))
        );

        assert_eq!(find_audio_rpf_for_mods(&mods), None);
        let rpf = root.join("audio.rpf");
        fs::write(&rpf, b"rpf-stub").unwrap();
        assert_eq!(find_audio_rpf_for_mods(&mods), Some(rpf));

        // Already indexed library is skipped.
        fs::write(radio.join("recordings.v1.json"), b"{}").unwrap();
        assert_eq!(unindexed_radio_db(&mods), None);
    }

    #[test]
    fn find_audio_rpf_strips_game_exe_filename_from_game_dir_txt() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let mods = root.join("Larp").join("mods");
        let game = root.join("Game");
        fs::create_dir_all(&mods).unwrap();
        fs::create_dir_all(&game).unwrap();

        let rpf = game.join("audio.rpf");
        fs::write(&rpf, b"rpf-stub").unwrap();
        let exe_path = game.join("Game_Scarlett_Master.EXE");
        fs::write(
            root.join("Larp").join("game-dir.txt"),
            format!("\"{}\"\r\n", exe_path.display()),
        )
        .unwrap();

        assert_eq!(find_audio_rpf_for_mods(&mods), Some(rpf));
    }

    #[test]
    fn find_audio_rpf_uses_larp_game_dir_txt() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let mods = root.join("Cointosser").join("mods");
        let game = root.join("Game");
        fs::create_dir_all(&mods).unwrap();
        fs::create_dir_all(&game).unwrap();

        let rpf = game.join("audio.rpf");
        fs::write(&rpf, b"rpf-stub").unwrap();
        let exe_path = game.join(crate::discovery::GAME);
        fs::write(&exe_path, b"").unwrap();
        fs::write(
            root.join("Cointosser").join("larp-game-dir.txt"),
            format!("{}\r\n", game.display()),
        )
        .unwrap();

        assert_eq!(find_audio_rpf_for_mods(&mods), Some(rpf));
    }

    #[test]
    fn local_hint_audio_rpf_only_dir_beats_env_fallback() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let mods = root.join("Launcher").join("mods");
        let hint_only_rpf_dir = root.join("HintAudio");
        let env_game_dir = root.join("EnvGame");
        fs::create_dir_all(&mods).unwrap();
        fs::create_dir_all(&hint_only_rpf_dir).unwrap();
        fs::create_dir_all(&env_game_dir).unwrap();

        let hint_rpf = hint_only_rpf_dir.join("audio.rpf");
        fs::write(&hint_rpf, b"hint-rpf").unwrap();
        fs::write(env_game_dir.join(crate::discovery::GAME), b"").unwrap();
        fs::write(env_game_dir.join("audio.rpf"), b"env-rpf").unwrap();

        let env_lookup = |var: &str| {
            (var == "LARP_GAME_DIR").then(|| env_game_dir.to_string_lossy().into_owned())
        };

        // game-dir.txt pointing at audio.rpf-only dir beats LARP_GAME_DIR.
        fs::write(
            root.join("Launcher").join("game-dir.txt"),
            format!("{}\n", hint_only_rpf_dir.display()),
        )
        .unwrap();
        assert_eq!(
            find_audio_rpf_for_mods_with_env(&mods, env_lookup),
            Some(hint_rpf.clone())
        );

        // Same for larp-game-dir.txt.
        fs::remove_file(root.join("Launcher").join("game-dir.txt")).unwrap();
        fs::write(
            root.join("Launcher").join("larp-game-dir.txt"),
            format!("{}\n", hint_only_rpf_dir.display()),
        )
        .unwrap();
        assert_eq!(
            find_audio_rpf_for_mods_with_env(&mods, env_lookup),
            Some(hint_rpf)
        );
    }

    #[test]
    fn radio_index_requires_a_unique_source_and_ignores_live_voice_inserts() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            r#"
            CREATE TABLE meta (key TEXT, value TEXT);
            INSERT INTO meta VALUES ('audio_revision', 'test');
            CREATE TABLE tracks (id TEXT, duration REAL, info TEXT);
            INSERT INTO tracks VALUES
              ('news_a_31', 60.04, '{"refs":[{"category":"news"}],"stream_id":"31",
               "duration_estimate":60,"bank_size":128}'),
              ('show_b_31', 60.04, '{"refs":[{"category":"mixed_radio"}],
               "stream_id":"0","bank_container_hashes":"b"}'),
              ('insert', 60.04, '{"refs":[{"category":"speech"}]}');
        "#,
        )
        .unwrap();
        let source = |entry_hash, bank, bank_size| Source {
            entry_hash,
            bank,
            bank_size,
            wave: 0xe000_0031,
            duration_ms: 60_000,
        };
        let mut sources = vec![source(202, 11, 256), source(101, 10, 128)];
        let map = build(&conn, &sources).unwrap();
        assert_eq!(map.recordings.len(), 2);
        assert_eq!(map.recordings[0].audio_id, "news_a_31");
        assert_eq!(map.recordings[1].audio_id, "show_b_31");
        sources.push(source(303, 12, 128));
        assert!(build(&conn, &sources).is_err());
        sources[2].duration_ms += 500;
        assert!(build(&conn, &sources).is_ok());
        sources[0].bank = 12;
        assert!(build(&conn, &sources).is_err());
    }
}
