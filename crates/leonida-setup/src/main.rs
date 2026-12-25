#![cfg_attr(windows, windows_subsystem = "windows")]

mod discovery;
mod install;
mod library;
mod ui;

use anyhow::{bail, ensure, Context, Result};
use leonida_pack::program;
use serde_json::{json, Value};
use std::{env, fs::File, path::PathBuf, process::ExitCode};

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn command(args: Vec<std::ffi::OsString>) -> Result<Value> {
    let mut folder = None;
    let mut db = None;
    let mut check = false;
    let mut operation = None;
    let mut save = false;
    let mut silent = false;
    let mut req_langs: Vec<String> = Vec::new();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--version") => {
                return Ok(json!({"version":VERSION,"offline":!library::BUNDLE.is_empty()}))
            }
            Some("--dir") if folder.is_none() => {
                folder = Some(PathBuf::from(args.next().context("缺少插件目录")?))
            }
            Some("--db") if db.is_none() => {
                db = Some(PathBuf::from(args.next().context("缺少字幕库目录")?))
            }
            Some("--lang") => {
                let val = args.next().context("缺少语言代码")?;
                for part in val.to_string_lossy().split(',') {
                    let trimmed = part.trim();
                    if !trimmed.is_empty() {
                        req_langs.push(trimmed.to_string());
                    }
                }
            }
            Some("--check") if !check => check = true,
            Some("--repair") if operation.is_none() => {
                operation = Some(install::Maintenance::Repair)
            }
            Some("--uninstall") if operation.is_none() => {
                operation = Some(install::Maintenance::Uninstall)
            }
            Some("--save-changes") if !save => save = true,
            Some("--silent" | "--yes" | "--headless") if !silent => silent = true,
            _ => bail!("未知或重复参数：{}", arg.to_string_lossy()),
        }
    }
    ensure!(
        silent || check,
        "命令行安装请指定 --silent，检查目录请用 --check"
    );
    ensure!(
        !save || operation == Some(install::Maintenance::Repair),
        "仅 --repair 可搭配 --save-changes"
    );
    ensure!(
        operation.is_none() || (folder.is_some() && db.is_none()),
        "修复和卸载请指定 --dir 插件目录，勿使用 --db"
    );
    if operation == Some(install::Maintenance::Uninstall) {
        if let Some(root) = folder.as_deref() {
            if let Some(target) = discovery::orphan(root)? {
                return install::maintain(&target, install::Maintenance::Uninstall, check, false);
            }
        }
    }
    let mut found = discovery::discover(folder.as_deref())?;
    ensure!(
        !found.is_empty(),
        "请先安装 ViceHook，或通过 --dir 指定插件目录"
    );
    ensure!(
        found.len() == 1,
        "发现多个 ViceHook，请用 --dir 指定其中一个：{}",
        found
            .iter()
            .map(|t| t.mods.display().to_string())
            .collect::<Vec<_>>()
            .join("、")
    );
    let target = found.remove(0);
    if let Some(op) = operation {
        return install::maintain(&target, op, check, save);
    }
    install::preflight(&target)?;
    let plan = library::plan(&target, db.as_deref())?;
    let tracks = if check {
        plan.tracks
    } else {
        let config_existed = target.mods.join(library::CONFIG).is_file();
        let t = install::install(&target, &plan, |_| {})?;
        if !req_langs.is_empty() {
            leonida_pack::langs::fetch_language_packs(&plan.db, &req_langs, &[], false)?;
            if !config_existed {
                let cfg_path = target.mods.join(library::CONFIG);
                if let Ok(text) = std::fs::read_to_string(&cfg_path) {
                    if let Ok(mut doc) = text.parse::<toml_edit::DocumentMut>() {
                        doc["general"]["language"] = toml_edit::value(req_langs[0].trim());
                        let _ = std::fs::write(&cfg_path, doc.to_string());
                    }
                }
            }
        }
        Some(t)
    };
    let plugin = discovery::resolve_plugin_dest(&target.mods, "LeonidaSub.asi");
    let installed = if plugin.is_file() {
        Some(program::digest(&plugin)?)
    } else {
        None
    };
    Ok(
        json!({"ok":true,"plugin_sha256":installed, "version":VERSION, "mods":target.mods, "game":target.game,
        "db":plan.db, "action":plan.action(), "check":check, "tracks":tracks}),
    )
}

fn main() -> ExitCode {
    let mut args: Vec<_> = env::args_os().skip(1).collect();
    if args.is_empty() || (args.len() == 3 && args[0] == "--gui" && args[1] == "--dir") {
        return match ui::run(args.get(2).map(PathBuf::from)) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                ui::error(&format!("{e:#}"));
                ExitCode::FAILURE
            }
        };
    }
    let report = if let Some(i) = args.iter().position(|a| a == "--report") {
        args.remove(i);
        let Some(path) = args.get(i) else {
            return ExitCode::FAILURE;
        };
        let Ok(file) = File::create_new(path) else {
            return ExitCode::FAILURE;
        };
        args.remove(i);
        Some(file)
    } else {
        None
    };
    let (status, data) = match command(args) {
        Ok(data) => (ExitCode::SUCCESS, data),
        Err(e) => (
            ExitCode::FAILURE,
            json!({"ok":false,"version":VERSION,"error":format!("{e:#}")}),
        ),
    };
    if let Some(file) = report {
        if serde_json::to_writer(file, &data).is_err() {
            return ExitCode::FAILURE;
        }
    } else {
        println!("{data}");
    }
    status
}
