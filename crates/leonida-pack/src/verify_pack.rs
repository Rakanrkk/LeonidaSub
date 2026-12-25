use crate::langs::extract_pack_zip;
use anyhow::{bail, Result};
use rusqlite::{Connection, OpenFlags};
use serde::Serialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

pub const REQUIRED_META_KEYS: &[&str] = &[
    "resource_id",
    "audio_revision",
    "subtitle_revision",
    "language",
    "pack_tier",
    "schema_version",
];

#[derive(Debug, Clone, Serialize)]
pub struct SqliteCheckResult {
    pub path: String,
    pub ok: bool,
    pub integrity_ok: bool,
    pub meta: BTreeMap<String, String>,
    pub missing_meta_keys: Vec<String>,
    pub valid_locale: bool,
    pub total_cues: u64,
    pub translated_cues: u64,
    pub invalid_timestamps: u64,
    pub coverage_pct: f64,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PackVerificationReport {
    pub path: String,
    pub ok: bool,
    pub files: Vec<SqliteCheckResult>,
}

pub fn is_valid_bcp47(tag: &str) -> bool {
    let trimmed = tag.trim();
    if trimmed.is_empty() || trimmed.len() > 35 {
        return false;
    }
    let parts: Vec<&str> = trimmed.split('-').collect();
    if parts.is_empty() {
        return false;
    }
    let primary = parts[0];
    if !(2..=3).contains(&primary.len()) || !primary.bytes().all(|b| b.is_ascii_alphabetic()) {
        return false;
    }
    parts[1..].iter().all(|sub| {
        !sub.is_empty() && sub.len() <= 8 && sub.bytes().all(|b| b.is_ascii_alphanumeric())
    })
}

pub fn verify_sqlite_file(path: &Path) -> SqliteCheckResult {
    let display = path.display().to_string();
    let mut res = SqliteCheckResult {
        path: display,
        ok: false,
        integrity_ok: false,
        meta: BTreeMap::new(),
        missing_meta_keys: Vec::new(),
        valid_locale: false,
        total_cues: 0,
        translated_cues: 0,
        invalid_timestamps: 0,
        coverage_pct: 0.0,
        errors: Vec::new(),
    };

    let conn = match Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY) {
        Ok(c) => c,
        Err(e) => {
            res.errors.push(format!("cannot open sqlite: {e}"));
            return res;
        }
    };

    match conn.query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0)) {
        Ok(val) if val.eq_ignore_ascii_case("ok") => res.integrity_ok = true,
        Ok(val) => res
            .errors
            .push(format!("PRAGMA integrity_check failed: {val}")),
        Err(e) => res
            .errors
            .push(format!("PRAGMA integrity_check error: {e}")),
    }

    // Check meta table
    let mut read_meta_rows = |sql: &str| -> Result<(), String> {
        let mut stmt = conn.prepare(sql).map_err(|e| e.to_string())?;
        let mut rows = stmt.query([]).map_err(|e| e.to_string())?;
        while let Some(row) = rows.next().map_err(|e| e.to_string())? {
            let k = match row.get_ref(0) {
                Ok(rusqlite::types::ValueRef::Text(bytes)) => match std::str::from_utf8(bytes) {
                    Ok(s) => s.to_owned(),
                    Err(_) => {
                        res.errors
                            .push("meta table contains invalid UTF-8 key".to_string());
                        continue;
                    }
                },
                Ok(_) => {
                    res.errors
                        .push("meta table contains non-text key".to_string());
                    continue;
                }
                Err(e) => {
                    res.errors.push(format!("reading meta key failed: {e}"));
                    continue;
                }
            };
            let v = match row.get_ref(1) {
                Ok(rusqlite::types::ValueRef::Text(bytes)) => match std::str::from_utf8(bytes) {
                    Ok(s) => s.to_owned(),
                    Err(_) => {
                        res.errors
                            .push(format!("meta key '{k}' contains invalid UTF-8 value"));
                        continue;
                    }
                },
                Ok(rusqlite::types::ValueRef::Null) => String::new(),
                Ok(other) => {
                    res.errors.push(format!(
                        "meta key '{k}' has non-text value ({:?})",
                        other.data_type()
                    ));
                    continue;
                }
                Err(e) => {
                    res.errors
                        .push(format!("reading meta value for '{k}' failed: {e}"));
                    continue;
                }
            };
            res.meta.insert(k, v);
        }
        Ok(())
    };
    if read_meta_rows("SELECT k, v FROM meta").is_err() {
        if let Err(e) = read_meta_rows("SELECT key, value FROM meta") {
            res.errors
                .push(format!("missing or unreadable meta table: {e}"));
        }
    }

    for &key in REQUIRED_META_KEYS {
        if !res.meta.get(key).is_some_and(|v| !v.trim().is_empty()) {
            res.missing_meta_keys.push(key.to_string());
        }
    }
    if !res.missing_meta_keys.is_empty() {
        res.errors.push(format!(
            "missing meta keys: {}",
            res.missing_meta_keys.join(", ")
        ));
    }
    if let Some(sv) = res.meta.get("schema_version") {
        if sv.trim() != "1" {
            res.errors
                .push(format!("unsupported schema_version: {sv} (expected 1)"));
        }
    }
    if let Some(lang) = res.meta.get("language") {
        res.valid_locale = is_valid_bcp47(lang);
        if !res.valid_locale {
            res.errors
                .push(format!("invalid BCP-47 language tag: {lang}"));
        }
    }

    // Check subtitle_cue columns
    let mut cols = BTreeSet::new();
    if let Ok(mut stmt) = conn.prepare("PRAGMA table_info(subtitle_cue)") {
        if let Ok(rows) = stmt.query_map([], |r| r.get::<_, String>(1)) {
            for col in rows.flatten() {
                cols.insert(col.to_ascii_lowercase());
            }
        }
    }
    let target_col = if cols.contains("zh") {
        Some("zh")
    } else if cols.contains("target") {
        Some("target")
    } else {
        None
    };
    for req in ["audio_id", "a", "b", "src", "speaker"] {
        if !cols.contains(req) {
            res.errors
                .push(format!("subtitle_cue missing required column: {req}"));
        }
    }
    if target_col.is_none() {
        res.errors
            .push("subtitle_cue missing translation column (zh or target)".to_string());
    }

    if let Some(tcol) = target_col {
        if cols.contains("a") && cols.contains("b") {
            let sql = format!(
                "SELECT COUNT(*), \
                 COALESCE(SUM(CASE WHEN length(trim(COALESCE({tcol}, ''))) > 0 THEN 1 ELSE 0 END), 0), \
                 COALESCE(SUM(CASE WHEN a IS NULL OR b IS NULL OR a < 0 OR b < a THEN 1 ELSE 0 END), 0) \
                 FROM subtitle_cue"
            );
            match conn.query_row(&sql, [], |r| {
                Ok((
                    r.get::<_, i64>(0)? as u64,
                    r.get::<_, i64>(1)? as u64,
                    r.get::<_, i64>(2)? as u64,
                ))
            }) {
                Ok((total, translated, invalid_ts)) => {
                    res.total_cues = total;
                    res.translated_cues = translated;
                    res.invalid_timestamps = invalid_ts;
                    if total > 0 {
                        res.coverage_pct = (translated as f64 / total as f64) * 100.0;
                    }
                    if invalid_ts > 0 {
                        res.errors.push(format!(
                            "{invalid_ts} rows have invalid timestamps (expected b >= a >= 0)"
                        ));
                    }
                }
                Err(e) => res
                    .errors
                    .push(format!("querying subtitle_cue failed: {e}")),
            }
        }

        if cols.contains("audio_id") && cols.contains("src") && cols.contains("speaker") {
            let utf8_sql = format!("SELECT audio_id, src, {tcol}, speaker FROM subtitle_cue");
            match conn.prepare(&utf8_sql) {
                Ok(mut stmt) => match stmt.query([]) {
                    Ok(mut rows) => {
                        let mut invalid_utf8 = 0u64;
                        loop {
                            match rows.next() {
                                Ok(Some(row)) => {
                                    for idx in 0..4 {
                                        match row.get_ref(idx) {
                                            Ok(rusqlite::types::ValueRef::Text(bytes)) => {
                                                if std::str::from_utf8(bytes).is_err() {
                                                    invalid_utf8 += 1;
                                                }
                                            }
                                            Ok(rusqlite::types::ValueRef::Blob(_)) => {
                                                invalid_utf8 += 1;
                                            }
                                            Ok(_) => {}
                                            Err(_) => {
                                                invalid_utf8 += 1;
                                            }
                                        }
                                    }
                                }
                                Ok(None) => break,
                                Err(e) => {
                                    res.errors
                                        .push(format!("iterating subtitle_cue failed: {e}"));
                                    break;
                                }
                            }
                        }
                        if invalid_utf8 > 0 {
                            res.errors.push(format!(
                                "{invalid_utf8} subtitle_cue text fields contain invalid UTF-8"
                            ));
                        }
                    }
                    Err(e) => res
                        .errors
                        .push(format!("scanning subtitle_cue UTF-8 failed: {e}")),
                },
                Err(e) => res
                    .errors
                    .push(format!("preparing subtitle_cue UTF-8 scan failed: {e}")),
            }
        }
    }

    res.ok = res.integrity_ok
        && res.missing_meta_keys.is_empty()
        && res.valid_locale
        && res.invalid_timestamps == 0
        && res.errors.is_empty();
    res
}

fn collect_sqlite_files(dir: &Path, out: &mut Vec<std::path::PathBuf>) -> Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            collect_sqlite_files(&path, out)?;
        } else if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("sqlite"))
        {
            out.push(path);
        }
    }
    Ok(())
}

pub fn verify_pack(path: &Path) -> Result<PackVerificationReport> {
    let mut files = Vec::new();
    if path.is_file() {
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if ext == "zip" {
            let temp = std::env::temp_dir().join(format!(
                "leonida_verify_{}_{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_nanos()
            ));
            fs::create_dir_all(&temp)?;
            let extract_res = extract_pack_zip(path, &temp);
            let mut sqlite_paths = Vec::new();
            if extract_res.is_ok() {
                let _ = collect_sqlite_files(&temp, &mut sqlite_paths);
                sqlite_paths.sort();
                for sq in &sqlite_paths {
                    files.push(verify_sqlite_file(sq));
                }
            }
            let _ = fs::remove_dir_all(&temp);
            extract_res?;
        } else {
            files.push(verify_sqlite_file(path));
        }
    } else if path.is_dir() {
        let mut sqlite_paths = Vec::new();
        collect_sqlite_files(path, &mut sqlite_paths)?;
        sqlite_paths.sort();
        for sq in &sqlite_paths {
            files.push(verify_sqlite_file(sq));
        }
    } else {
        bail!("path not found: {}", path.display());
    }

    let ok = !files.is_empty() && files.iter().all(|f| f.ok);
    Ok(PackVerificationReport {
        path: path.display().to_string(),
        ok,
        files,
    })
}

pub fn cmd_verify_pack(path: &Path, json_out: bool) -> Result<()> {
    let report = verify_pack(path)?;
    if json_out {
        println!("{}", serde_json::to_string_pretty(&report)?);
    } else {
        println!(
            "Verify pack: {} -> {}",
            report.path,
            if report.ok { "PASS" } else { "FAIL" }
        );
        for f in &report.files {
            println!(
                "  [{}] {} | cues={}/{} ({:.1}%)",
                if f.ok { "OK" } else { "ERR" },
                f.path,
                f.translated_cues,
                f.total_cues,
                f.coverage_pct
            );
            for err in &f.errors {
                println!("      - {err}");
            }
        }
    }
    if !report.ok {
        let msg = format!("pack verification failed for {}", report.path);
        if json_out {
            return Err(crate::JsonReportedError(msg).into());
        }
        bail!("{msg}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_sample_pack(path: &Path, valid_meta: bool, bad_ts: bool) {
        let conn = Connection::open(path).unwrap();
        conn.execute_batch(
            "CREATE TABLE meta (k TEXT PRIMARY KEY, v TEXT);
             CREATE TABLE subtitle_cue (audio_id TEXT, a REAL, b REAL, src TEXT, zh TEXT, speaker TEXT);",
        )
        .unwrap();
        if valid_meta {
            conn.execute_batch(
                "INSERT INTO meta VALUES ('resource_id', 'radio');
                 INSERT INTO meta VALUES ('audio_revision', 'rev1');
                 INSERT INTO meta VALUES ('subtitle_revision', '1.3.0');
                 INSERT INTO meta VALUES ('language', 'ko');
                 INSERT INTO meta VALUES ('pack_tier', 'approved');
                 INSERT INTO meta VALUES ('schema_version', '1');",
            )
            .unwrap();
        }
        if bad_ts {
            conn.execute(
                "INSERT INTO subtitle_cue VALUES ('a1', 5.0, 2.0, 'Hello', '안녕', 'DJ')",
                [],
            )
            .unwrap();
        } else {
            conn.execute(
                "INSERT INTO subtitle_cue VALUES ('a1', 0.5, 2.0, 'Hello', '안녕', 'DJ')",
                [],
            )
            .unwrap();
        }
    }

    #[test]
    fn verify_pack_accepts_valid_and_rejects_bad_samples() {
        let temp = tempfile::tempdir().unwrap();
        let good = temp.path().join("radio.sqlite");
        create_sample_pack(&good, true, false);
        let report = verify_pack(&good).unwrap();
        assert!(report.ok);
        assert_eq!(report.files[0].total_cues, 1);
        assert_eq!(report.files[0].translated_cues, 1);

        let missing_meta = temp.path().join("missing_meta.sqlite");
        create_sample_pack(&missing_meta, false, false);
        let bad1 = verify_pack(&missing_meta).unwrap();
        assert!(!bad1.ok);
        assert!(!bad1.files[0].missing_meta_keys.is_empty());

        let bad_ts = temp.path().join("bad_ts.sqlite");
        create_sample_pack(&bad_ts, true, true);
        let bad2 = verify_pack(&bad_ts).unwrap();
        assert!(!bad2.ok);
        assert_eq!(bad2.files[0].invalid_timestamps, 1);

        let bad_utf8 = temp.path().join("bad_utf8.sqlite");
        create_sample_pack(&bad_utf8, true, false);
        let conn = Connection::open(&bad_utf8).unwrap();
        conn.execute(
            "INSERT INTO subtitle_cue VALUES ('a2', 2.0, 4.0, 'Hi', X'FFFE', 'DJ')",
            [],
        )
        .unwrap();
        drop(conn);
        let bad3 = verify_pack(&bad_utf8).unwrap();
        assert!(!bad3.ok);
        assert!(bad3.files[0]
            .errors
            .iter()
            .any(|e| e.contains("invalid UTF-8")));
    }
}
