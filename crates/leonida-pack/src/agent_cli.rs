use crate::{
    discovery::{
        self, enable_pengvin_mod, ensure_vicehook_in_frame, resolve_plugin_dest, Installation,
        RuntimeKind, PENGVIN_LIBRARY, PENGVIN_MOD_ID,
    },
    fetch, index_radio, langs,
};
use anyhow::{bail, ensure, Context, Result};
use leonida_core::{
    config::LeonidaConfig,
    diag::{format_diagnostic_report, ChannelHealth, DiagnosticReportInput},
};
use leonida_db::{discover_languages, SubtitleDatabase};
use serde::Serialize;
use std::{
    env, fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

#[derive(Debug, Serialize)]
pub struct DiscoverOutput {
    pub ok: bool,
    pub installations: Vec<Installation>,
}

pub fn cmd_discover(json_out: bool) -> Result<()> {
    let installations = discovery::discover(None)?;
    if json_out {
        println!(
            "{}",
            serde_json::to_string_pretty(&DiscoverOutput {
                ok: true,
                installations,
            })?
        );
        return Ok(());
    }
    if installations.is_empty() {
        println!("No supported GTA VI launcher/mods installation detected.");
        return Ok(());
    }
    for (i, inst) in installations.iter().enumerate() {
        println!(
            "[{}] {:?} | launcher={} | mods={}",
            i + 1,
            inst.kind,
            inst.launcher.as_deref().unwrap_or("unknown"),
            inst.mods.display()
        );
        if let Some(game) = &inst.game {
            println!("    game: {}", game.display());
        }
        for hint in &inst.hints {
            println!("    hint: {hint}");
        }
    }
    Ok(())
}

#[derive(Debug, Serialize)]
pub struct DoctorCheck {
    pub name: String,
    pub ok: bool,
    pub detail: String,
}

#[derive(Debug, Serialize)]
pub struct DoctorReport {
    pub ok: bool,
    pub healthy: bool,
    pub mods: PathBuf,
    pub kind: RuntimeKind,
    pub db_dir: Option<PathBuf>,
    pub languages: Vec<String>,
    pub checks: Vec<DoctorCheck>,
    pub hints: Vec<String>,
}

fn resolve_single_target(explicit: Option<&Path>) -> Result<Installation> {
    let mut found = discovery::discover(explicit)?;
    ensure!(
        !found.is_empty(),
        "no supported installation found; pass an explicit target directory"
    );
    ensure!(
        found.len() == 1,
        "multiple installations found ({}); pass an explicit target directory",
        found
            .iter()
            .map(|i| i.mods.display().to_string())
            .collect::<Vec<_>>()
            .join(", ")
    );
    Ok(found.remove(0))
}

pub fn run_doctor(target: &Installation) -> DoctorReport {
    let mut checks = Vec::new();
    let mut healthy = true;

    match discovery::validate_installation(target) {
        Ok(()) => checks.push(DoctorCheck {
            name: "runtime".to_string(),
            ok: true,
            detail: format!("{:?} validated", target.kind),
        }),
        Err(e) => {
            healthy = false;
            checks.push(DoctorCheck {
                name: "runtime".to_string(),
                ok: false,
                detail: e.to_string(),
            });
        }
    }

    let plugin_ok = match target.kind {
        RuntimeKind::PengVIn => {
            let mod_dir = target.mods.join(PENGVIN_MOD_ID);
            mod_dir.join("mod.toml").is_file() && mod_dir.join(PENGVIN_LIBRARY).is_file()
        }
        _ => {
            let dest = resolve_plugin_dest(&target.mods, "LeonidaSub.asi");
            dest.is_file()
        }
    };
    if !plugin_ok {
        healthy = false;
    }
    checks.push(DoctorCheck {
        name: "plugin".to_string(),
        ok: plugin_ok,
        detail: if plugin_ok {
            "plugin binary present".to_string()
        } else {
            "plugin binary missing".to_string()
        },
    });

    let cfg_path = target.mods.join("LeonidaSub.toml");
    let cfg = match LeonidaConfig::load_or_default(&cfg_path) {
        Ok(cfg) => Some(cfg),
        Err(e) => {
            healthy = false;
            checks.push(DoctorCheck {
                name: "config".to_string(),
                ok: false,
                detail: format!("Check LeonidaSub.toml: {e}"),
            });
            None
        }
    };
    if discovery::bogdy_manages_plugin(&target.mods) {
        checks.push(DoctorCheck {
            name: "bogdy_import".to_string(),
            ok: false,
            detail: "Disable the imported LeonidaSub in Bogdy Mods, start and exit once, then install into the active version's mods folder.".to_string(),
        });
        healthy = false;
    }
    let db_dir = cfg
        .as_ref()
        .and_then(|c| c.general.db_dir.as_ref().map(|d| target.mods.join(d)))
        .or_else(|| {
            LeonidaConfig::db_search_paths(&target.mods)
                .find(|d| d.is_dir() && !discover_languages(d).is_empty())
        });

    let mut languages = Vec::new();
    if let Some(ref db) = db_dir {
        languages = discover_languages(db);
        let preferred = cfg
            .as_ref()
            .map(|c| c.general.language.as_str())
            .unwrap_or("zh-Hans");
        match SubtitleDatabase::open(db, preferred) {
            Ok(loaded) => {
                let all_ok = loaded.stats.music_tracks > 0
                    && loaded.stats.radio_tracks > 0
                    && loaded.stats.npc_tracks > 0;
                if !all_ok {
                    healthy = false;
                }
                checks.push(DoctorCheck {
                    name: "database".to_string(),
                    ok: all_ok,
                    detail: format!(
                        "music={} radio={} npc={} police={}",
                        loaded.stats.music_tracks,
                        loaded.stats.radio_tracks,
                        loaded.stats.npc_tracks,
                        loaded.stats.police_tracks
                    ),
                });
            }
            Err(e) => {
                healthy = false;
                checks.push(DoctorCheck {
                    name: "database".to_string(),
                    ok: false,
                    detail: format!("failed to open db: {e}"),
                });
            }
        }
    } else {
        healthy = false;
        checks.push(DoctorCheck {
            name: "database".to_string(),
            ok: false,
            detail: "No subtitle library found. Run Setup beside the loaded LeonidaSub.asi or set general.db_dir in LeonidaSub.toml.".to_string(),
        });
    }

    DoctorReport {
        ok: true,
        healthy,
        mods: target.mods.clone(),
        kind: target.kind,
        db_dir,
        languages,
        checks,
        hints: target.hints.clone(),
    }
}

pub fn cmd_doctor(explicit: Option<&Path>, json_out: bool) -> Result<()> {
    let target = resolve_single_target(explicit)?;
    let report = run_doctor(&target);
    if json_out {
        println!("{}", serde_json::to_string_pretty(&report)?);
    } else {
        println!(
            "LeonidaSub Doctor: {} ({:?}) -> {}",
            report.mods.display(),
            report.kind,
            if report.healthy {
                "HEALTHY"
            } else {
                "ISSUES FOUND"
            }
        );
        for c in &report.checks {
            println!(
                "  [{}] {}: {}",
                if c.ok { "OK" } else { "ERR" },
                c.name,
                c.detail
            );
        }
        for hint in &report.hints {
            println!("  [HINT] {hint}");
        }
    }
    if !report.healthy {
        if json_out {
            return Err(crate::JsonReportedError("doctor reported issues".to_string()).into());
        }
        bail!("doctor reported issues");
    }
    Ok(())
}

#[derive(Debug, Serialize)]
pub struct InstallOutput {
    pub ok: bool,
    pub mods: PathBuf,
    pub kind: RuntimeKind,
    pub db_dir: PathBuf,
    pub plugin_path: PathBuf,
    pub vicehook_ini_updated: bool,
    pub pengvin_enabled: bool,
    pub radio_indexed: bool,
    pub languages: Vec<String>,
    pub hints: Vec<String>,
}

fn same_file_path(a: &Path, b: &Path) -> bool {
    if a == b {
        return true;
    }
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(ca), Ok(cb)) => ca == cb,
        _ => false,
    }
}

fn copy_file_atomic(src: &Path, dst: &Path, executable: bool) -> Result<()> {
    if same_file_path(src, dst) {
        return Ok(());
    }
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent)?;
    }
    let (guard, mut out) = crate::TempFileGuard::create(dst)?;
    let mut input = fs::File::open(src)?;
    io::copy(&mut input, &mut out)?;
    out.sync_all()?;
    drop(out);
    if executable {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&guard.0, fs::Permissions::from_mode(0o755))?;
        }
    }
    fs::rename(&guard.0, dst)?;
    Ok(())
}

fn write_install_receipt(mods_dir: &Path, files: &crate::program::Files) -> Result<()> {
    if files.is_empty() {
        return Ok(());
    }
    let receipt_path = mods_dir.join(crate::program::RECEIPT);
    let bytes = crate::program::receipt(env!("CARGO_PKG_VERSION"), files)?;
    let (guard, mut out) = crate::TempFileGuard::create(&receipt_path)?;
    out.write_all(&bytes)?;
    out.sync_all()?;
    drop(out);
    fs::rename(&guard.0, &receipt_path)?;
    Ok(())
}

fn install_pengvin_plugin(mods_dir: &Path, exe_dir: Option<&Path>) -> Result<PathBuf> {
    let mod_dir = mods_dir.join(PENGVIN_MOD_ID);
    fs::create_dir_all(&mod_dir)?;
    let mod_toml = mod_dir.join("mod.toml");
    let bundled_toml = exe_dir.map(|d| d.join("pengvin").join(PENGVIN_MOD_ID).join("mod.toml"));
    if let Some(src_toml) = bundled_toml.filter(|p| p.is_file()) {
        copy_file_atomic(&src_toml, &mod_toml, false)?;
    } else if !mod_toml.is_file() {
        let (guard, mut out) = crate::TempFileGuard::create(&mod_toml)?;
        out.write_all(
            concat!(
                "name = \"LeonidaSub\"\n",
                "version = \"",
                env!("CARGO_PKG_VERSION"),
                "\"\n",
                "author = \"LeonidaSub Contributors\"\n",
                "description = \"Real-time 4-channel subtitles & tactical police dispatch HUD\"\n",
                "library = \"libleonidasub_pengvin.so\"\n",
                "abi = \"1.8\"\n",
                "enabled = false\n"
            )
            .as_bytes(),
        )?;
        out.sync_all()?;
        drop(out);
        fs::rename(&guard.0, &mod_toml)?;
    }
    let so_dst = mod_dir.join(PENGVIN_LIBRARY);
    if let Some(src_dir) = exe_dir {
        let src_so = [
            src_dir.join(PENGVIN_LIBRARY),
            src_dir
                .join("pengvin")
                .join(PENGVIN_MOD_ID)
                .join(PENGVIN_LIBRARY),
        ]
        .into_iter()
        .find(|p| p.is_file());
        if let Some(src_so) = src_so {
            copy_file_atomic(&src_so, &so_dst, true)?;
        }
    }
    if !so_dst.is_file() {
        bail!("missing libleonidasub_pengvin.so beside leonidasub-pack");
    }
    copy_pack_helper_if_present(exe_dir, &mod_dir)?;
    Ok(so_dst)
}

fn copy_pack_helper_if_present(src_dir: Option<&Path>, dst_dir: &Path) -> Result<()> {
    let Some(src_dir) = src_dir else {
        return Ok(());
    };
    for name in ["leonidasub-pack.exe", "leonidasub-pack"] {
        let src = src_dir.join(name);
        if src.is_file() {
            let dst = dst_dir.join(name);
            copy_file_atomic(&src, &dst, true)?;
        }
    }
    Ok(())
}

pub fn cmd_install(
    explicit: Option<&Path>,
    _yes: bool,
    req_langs: &[String],
    include_police: bool,
    json_out: bool,
    extract_npc_fn: fn(&Path, &Path) -> Result<()>,
) -> Result<()> {
    let exe_dir = env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(PathBuf::from));
    let mut stdout = io::stdout().lock();
    let emit = |line: &str| {
        if json_out {
            eprintln!("{line}");
        } else {
            println!("{line}");
        }
    };
    cmd_install_with_io(
        explicit,
        exe_dir.as_deref(),
        req_langs,
        include_police,
        json_out,
        extract_npc_fn,
        &mut stdout,
        &emit,
    )
}

#[allow(clippy::too_many_arguments)]
fn cmd_install_with_io(
    explicit: Option<&Path>,
    exe_dir: Option<&Path>,
    req_langs: &[String],
    include_police: bool,
    json_out: bool,
    extract_npc_fn: fn(&Path, &Path) -> Result<()>,
    out_writer: &mut dyn Write,
    progress: &(dyn Fn(&str) + Sync),
) -> Result<()> {
    let target = resolve_single_target(explicit)?;
    ensure!(
        !discovery::running(&target),
        "game is currently running; close it before installing"
    );

    let mut vicehook_ini_updated = false;
    let mut pengvin_enabled = false;
    let mut hints = target.hints;
    let mut recorded = crate::program::Files::new();
    let plugin_path = match target.kind {
        RuntimeKind::PengVIn => {
            let so_dst = install_pengvin_plugin(&target.mods, exe_dir)?;
            enable_pengvin_mod(&target.mods)?;
            pengvin_enabled = true;
            let mod_dir = target.mods.join(PENGVIN_MOD_ID);
            recorded.insert(
                format!("{PENGVIN_MOD_ID}/{PENGVIN_LIBRARY}"),
                crate::program::digest(&so_dst)?,
            );
            let mod_toml = mod_dir.join("mod.toml");
            if mod_toml.is_file() {
                recorded.insert(
                    format!("{PENGVIN_MOD_ID}/mod.toml"),
                    crate::program::digest(&mod_toml)?,
                );
            }
            let pack_helper = mod_dir.join("leonidasub-pack");
            if pack_helper.is_file() {
                recorded.insert(
                    format!("{PENGVIN_MOD_ID}/leonidasub-pack"),
                    crate::program::digest(&pack_helper)?,
                );
            }
            so_dst
        }
        _ => {
            fs::create_dir_all(&target.mods)?;
            let asi_dst = resolve_plugin_dest(&target.mods, "LeonidaSub.asi");
            let mut found_src = false;
            if let Some(src_dir) = exe_dir {
                let src_asi = [
                    src_dir.join("LeonidaSub.asi"),
                    src_dir.join("LeonidaSub.dll"),
                ]
                .into_iter()
                .find(|p| p.is_file());
                if let Some(src_asi) = src_asi {
                    found_src = true;
                    copy_file_atomic(&src_asi, &asi_dst, false)?;
                }
            }
            if !found_src {
                if !asi_dst.is_file() {
                    bail!("missing LeonidaSub.asi beside leonidasub-pack");
                }
                hints.push(
                    "no new LeonidaSub.asi payload found beside leonidasub-pack; kept existing plugin binary".to_string(),
                );
            }
            if matches!(target.kind, RuntimeKind::WineProton | RuntimeKind::WinMac) {
                vicehook_ini_updated = ensure_vicehook_in_frame(&target.mods.join("ViceHook.ini"))?;
            }
            copy_pack_helper_if_present(exe_dir, &target.mods)?;
            recorded.insert(
                "LeonidaSub.asi".to_string(),
                crate::program::digest(&asi_dst)?,
            );
            for helper in ["leonidasub-pack.exe", "leonidasub-pack"] {
                let helper_path = target.mods.join(helper);
                if helper_path.is_file() {
                    recorded.insert(helper.to_string(), crate::program::digest(&helper_path)?);
                }
            }
            asi_dst
        }
    };
    write_install_receipt(&target.mods, &recorded)?;

    let db_dir = target.mods.join("LeonidaSub").join("db");
    fetch::cmd_fetch_with_sink(
        &db_dir,
        include_police,
        false,
        extract_npc_fn,
        json_out,
        progress,
    )?;
    if !req_langs.is_empty() {
        let mut search_dirs = Vec::new();
        if let Some(d) = exe_dir {
            search_dirs.push(d.to_path_buf());
        }
        langs::fetch_language_packs(&db_dir, req_langs, &search_dirs, false)?;
    }

    let cfg_path = target.mods.join("LeonidaSub.toml");
    if !cfg_path.is_file() && !req_langs.is_empty() {
        fs::write(
            &cfg_path,
            format!("[general]\nlanguage = \"{}\"\n", req_langs[0].trim()),
        )?;
    }

    let mut radio_indexed = false;
    if let Some(game) = &target.game {
        let rpf = game.join("audio.rpf");
        if rpf.is_file() && !db_dir.join("radio/recordings.v1.json").is_file() {
            radio_indexed = index_radio::run_with_progress(&rpf, &db_dir, json_out).is_ok();
        }
    }

    let out = InstallOutput {
        ok: true,
        mods: target.mods,
        kind: target.kind,
        db_dir: db_dir.clone(),
        plugin_path,
        vicehook_ini_updated,
        pengvin_enabled,
        radio_indexed,
        languages: discover_languages(&db_dir),
        hints,
    };

    if json_out {
        writeln!(out_writer, "{}", serde_json::to_string_pretty(&out)?)?;
    } else {
        writeln!(
            out_writer,
            "Installed LeonidaSub into {}",
            out.mods.display()
        )?;
    }
    Ok(())
}

pub fn build_diagnostic_text(target: Option<&Installation>) -> String {
    let mut input = DiagnosticReportInput {
        version: env!("CARGO_PKG_VERSION").to_string(),
        os_summary: format!("{} {}", env::consts::OS, env::consts::ARCH),
        host_loader: target
            .and_then(|t| t.launcher.clone())
            .unwrap_or_else(|| "unknown".to_string()),
        requested_backend: "auto".to_string(),
        active_backend: "offline-cli".to_string(),
        ui_language: "auto".to_string(),
        subtitle_language: "zh-Hans".to_string(),
        issues_url: "https://github.com/Rakanrkk/LeonidaSub/issues".to_string(),
        ..Default::default()
    };

    if let Some(inst) = target {
        input
            .known_paths
            .push((inst.mods.display().to_string(), "<MODS_DIR>".to_string()));
        if let Some(game) = &inst.game {
            input
                .known_paths
                .push((game.display().to_string(), "<GAME_DIR>".to_string()));
        }
        let cfg_path = inst.mods.join("LeonidaSub.toml");
        if let Ok(cfg) = LeonidaConfig::load_or_default(&cfg_path) {
            input.requested_backend = format!("{:?}", cfg.render.backend);
            input.ui_language = cfg.general.ui_language.clone();
            input.subtitle_language = cfg.general.language.clone();
        }
        let report = run_doctor(inst);
        for check in &report.checks {
            let health = if check.ok {
                ChannelHealth::Active
            } else {
                ChannelHealth::Degraded(check.detail.clone())
            };
            input
                .channels
                .push((check.name.clone(), check.detail.clone(), health));
        }
        let log_path = inst.mods.join("LeonidaSub.probe.log");
        if let Ok(text) = fs::read_to_string(log_path) {
            let lines: Vec<String> = text.lines().map(String::from).collect();
            let start = lines.len().saturating_sub(40);
            input.probe_log_tail = lines[start..].to_vec();
        }
    }

    format_diagnostic_report(&input)
}

pub fn cmd_diag(explicit: Option<&Path>, out_path: Option<&Path>) -> Result<()> {
    let target = discovery::discover(explicit).ok().and_then(|mut v| {
        if v.len() == 1 {
            Some(v.remove(0))
        } else {
            None
        }
    });
    let report = build_diagnostic_text(target.as_ref());
    let dest = out_path.map(PathBuf::from).unwrap_or_else(|| {
        target
            .as_ref()
            .map(|t| t.mods.join("LeonidaSub.diag.txt"))
            .unwrap_or_else(|| PathBuf::from("LeonidaSub.diag.txt"))
    });
    fs::write(&dest, report).with_context(|| format!("writing {}", dest.display()))?;
    println!("Wrote diagnostic report to {}", dest.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::discovery::{Installation, RuntimeKind};
    use tempfile::tempdir;

    #[test]
    fn diag_sanitizes_mods_and_game_paths() {
        let dir = tempdir().unwrap();
        let game = dir.path().join("GTA6_SecretGame");
        let mods = game.join("mods_secret");
        fs::create_dir_all(&mods).unwrap();
        let probe_log = mods.join("LeonidaSub.probe.log");
        fs::write(
            &probe_log,
            format!(
                "loaded plugin from {}\ngame root {}\n",
                mods.join("LeonidaSub.asi").display(),
                game.join("game_scarlett_master.exe").display()
            ),
        )
        .unwrap();

        let inst = Installation {
            game: Some(game.clone()),
            mods: mods.clone(),
            kind: RuntimeKind::ViceHook,
            launcher: Some("ViceHook".to_string()),
            hints: Vec::new(),
        };
        let report = build_diagnostic_text(Some(&inst));
        assert!(report.contains("<MODS_DIR>"), "{report}");
        assert!(report.contains("<GAME_DIR>"), "{report}");
        assert!(!report.contains("mods_secret"), "{report}");
        assert!(!report.contains("GTA6_SecretGame"), "{report}");
    }

    #[test]
    fn install_pengvin_copies_nested_bundle_layout_and_rejects_missing_so() {
        let dir = tempdir().unwrap();
        let exe_dir = dir.path().join("bin");
        let mods_dir = dir.path().join("mods");
        let err = install_pengvin_plugin(&mods_dir, Some(&exe_dir)).unwrap_err();
        assert!(err.to_string().contains("libleonidasub_pengvin.so"));

        let nested = exe_dir.join("pengvin").join(PENGVIN_MOD_ID);
        fs::create_dir_all(&nested).unwrap();
        fs::write(nested.join(PENGVIN_LIBRARY), b"fake-so").unwrap();
        fs::write(exe_dir.join("leonidasub-pack"), b"fake-pack").unwrap();
        fs::write(
            nested.join("mod.toml"),
            "name = \"LeonidaSub\"\nenabled = false\n",
        )
        .unwrap();

        let so_dst = install_pengvin_plugin(&mods_dir, Some(&exe_dir)).unwrap();
        assert_eq!(fs::read(&so_dst).unwrap(), b"fake-so");
        assert!(mods_dir.join(PENGVIN_MOD_ID).join("mod.toml").is_file());
        assert_eq!(
            fs::read(mods_dir.join(PENGVIN_MOD_ID).join("leonidasub-pack")).unwrap(),
            b"fake-pack"
        );
    }

    fn seed_minimal_db(db_dir: &Path) {
        for (rel, sql) in [
            (
                "music/tracks.sqlite",
                "CREATE TABLE tracks (n INTEGER PRIMARY KEY, id TEXT, title TEXT, duration REAL, info TEXT);
                 INSERT INTO tracks VALUES (1, 'm1', 'Song', 10.0, '{}');",
            ),
            (
                "music/subtitles.zh-Hans.sqlite",
                "CREATE TABLE subtitle_cue (audio_id TEXT, a REAL, b REAL, src TEXT, zh TEXT, speaker TEXT);
                 INSERT INTO subtitle_cue VALUES ('m1', 0.0, 2.0, 'Hi', '嗨', NULL);",
            ),
            (
                "radio/tracks.sqlite",
                "CREATE TABLE tracks (n INTEGER PRIMARY KEY, id TEXT, title TEXT, duration REAL, info TEXT);
                 INSERT INTO tracks VALUES (1, 'r1', 'Show', 10.0, '{}');",
            ),
            (
                "radio/subtitles.zh-Hans.sqlite",
                "CREATE TABLE subtitle_cue (audio_id TEXT, a REAL, b REAL, src TEXT, zh TEXT, speaker TEXT);
                 INSERT INTO subtitle_cue VALUES ('r1', 0.0, 2.0, 'Yo', '哟', 'DJ');",
            ),
            (
                "npc/tracks.sqlite",
                "CREATE TABLE tracks (n INTEGER PRIMARY KEY, id TEXT, title TEXT, duration REAL, info TEXT);
                 INSERT INTO tracks VALUES (1, 'n1', 'Ped', 5.0, '{}');",
            ),
            (
                "npc/subtitles.zh-Hans.sqlite",
                "CREATE TABLE subtitle_cue (audio_id TEXT, a REAL, b REAL, src TEXT, zh TEXT, speaker TEXT);
                 INSERT INTO subtitle_cue VALUES ('n1', 0.0, 2.0, 'Hey', '嘿', NULL);",
            ),
            (
                "npc/conversations.json",
                "",
            ),
        ] {
            let p = db_dir.join(rel);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            if rel.ends_with(".json") {
                fs::write(&p, b"{}").unwrap();
            } else {
                let conn = rusqlite::Connection::open(&p).unwrap();
                conn.execute_batch(sql).unwrap();
            }
        }
    }

    #[test]
    fn install_json_emits_pure_json_stdout_and_routes_verify_to_progress() {
        let dir = tempdir().unwrap();
        let exe_dir = dir.path().join("release");
        let mods_dir = dir.path().join("pengvin-mods");
        fs::create_dir_all(mods_dir.join(".pengvin")).unwrap();
        let nested = exe_dir.join("pengvin").join(PENGVIN_MOD_ID);
        fs::create_dir_all(&nested).unwrap();
        fs::write(nested.join(PENGVIN_LIBRARY), b"fake-so").unwrap();
        fs::write(
            nested.join("mod.toml"),
            "name = \"LeonidaSub\"\nlibrary = \"libleonidasub_pengvin.so\"\nabi = \"1.8\"\nenabled = false\n",
        )
        .unwrap();

        let db_dir = mods_dir.join("LeonidaSub").join("db");
        seed_minimal_db(&db_dir);

        let mut stdout_buf = Vec::new();
        let progress_lines = std::sync::Mutex::new(Vec::<String>::new());
        let capture = |line: &str| {
            progress_lines.lock().unwrap().push(line.to_string());
        };

        cmd_install_with_io(
            Some(&mods_dir),
            Some(&exe_dir),
            &[],
            false,
            true,
            crate::extract_npc_tracks_sqlite,
            &mut stdout_buf,
            &capture,
        )
        .unwrap();

        let stdout_str = String::from_utf8(stdout_buf).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&stdout_str)
            .unwrap_or_else(|e| panic!("stdout must be pure JSON, got: {stdout_str}\nerr: {e}"));
        assert_eq!(parsed["ok"], serde_json::Value::Bool(true));
        assert_eq!(parsed["kind"], "peng_v_in");
        assert_eq!(parsed["pengvin_enabled"], serde_json::Value::Bool(true));
        assert!(!stdout_str.contains("[verify]"));
        assert!(mods_dir.join(crate::program::RECEIPT).is_file());
        let receipt: serde_json::Value =
            serde_json::from_slice(&fs::read(mods_dir.join(crate::program::RECEIPT)).unwrap())
                .unwrap();
        assert_eq!(receipt["version"], env!("CARGO_PKG_VERSION"));
        assert!(receipt["sha256"]["leonidasub/libleonidasub_pengvin.so"].is_string());

        let captured = progress_lines.lock().unwrap();
        assert!(captured.iter().any(|l| l == "[verify]"), "{captured:?}");
        assert!(
            captured.iter().any(|l| l.starts_with("Verified in ")),
            "{captured:?}"
        );
    }
}
