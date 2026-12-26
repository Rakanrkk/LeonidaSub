use crate::discovery;
use anyhow::Result;
use leonida_core::i18n::{Locale, Message};
use std::path::PathBuf;

pub fn ui_locale() -> Locale {
    static LOCALE: std::sync::OnceLock<Locale> = std::sync::OnceLock::new();
    *LOCALE.get_or_init(|| {
        if let Ok(env_lang) = std::env::var("LEONIDASUB_SETUP_LANGUAGE") {
            let trimmed = env_lang.trim();
            if trimmed.eq_ignore_ascii_case("zh") {
                return Locale::ZhHans;
            }
            if !trimmed.is_empty() {
                return Locale::resolve(trimmed, "en");
            }
        }
        detect_system_locale()
    })
}

#[cfg(windows)]
fn detect_system_locale() -> Locale {
    use windows::Win32::Globalization::GetUserDefaultUILanguage;
    let lang_id = unsafe { GetUserDefaultUILanguage() };
    let primary = lang_id & 0x03ff;
    let sub = (lang_id >> 10) & 0x3f;
    match primary {
        0x04 => match sub {
            0x01 | 0x03 | 0x05 => Locale::ZhHant,
            _ => Locale::ZhHans,
        },
        0x11 => Locale::Ja,
        0x12 => Locale::Ko,
        0x19 => Locale::Ru,
        0x0c => Locale::Fr,
        0x07 => Locale::De,
        0x10 => Locale::It,
        0x15 => Locale::Pl,
        0x16 => Locale::PtBr,
        0x0a => {
            if sub == 0x01 || sub == 0x03 {
                Locale::Es
            } else {
                Locale::Es419
            }
        }
        0x1e => Locale::Th,
        0x1f => Locale::Tr,
        _ => Locale::En,
    }
}

#[cfg(not(windows))]
fn detect_system_locale() -> Locale {
    for var in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(val) = std::env::var(var) {
            let clean = val.split('.').next().unwrap_or("").trim();
            if !clean.is_empty()
                && !clean.eq_ignore_ascii_case("C")
                && !clean.eq_ignore_ascii_case("POSIX")
            {
                return Locale::resolve(clean, "en");
            }
        }
    }
    Locale::En
}

fn zh() -> bool {
    ui_locale().is_chinese()
}

fn msg(m: Message) -> &'static str {
    ui_locale().text(m)
}

fn tr<'a>(cn: &'a str, en: &'a str) -> &'a str {
    if zh() {
        cn
    } else {
        en
    }
}

#[cfg(any(windows, test))]
fn status(line: &str, chinese: bool) -> Option<(String, Option<usize>)> {
    let say = |cn: &'static str, en: &'static str| if chinese { cn } else { en };
    if line == "[verify]" {
        return Some((
            say("正在校验四路字幕库", "Checking all four subtitle channels").to_owned(),
            None,
        ));
    }
    if line.starts_with("[extract] ") {
        return Some((
            say("正在解压字幕库", "Extracting the subtitle library").to_owned(),
            None,
        ));
    }
    let mut values = line
        .strip_prefix("[download] ")?
        .split_ascii_whitespace()
        .map(|value| value.parse::<usize>().ok());
    let received = values.next()??;
    let total = values.next()??;
    let local = values.next()??;
    let rate = values.next()??;
    let retries = values.next()??;
    let ready = received.checked_add(local)?;
    if total == 0 || ready > total {
        return None;
    }
    let percent = ready.checked_mul(100)? / total;
    let mib = |bytes: usize| bytes as f64 / 1048576.0;
    if !chinese {
        let mut text = format!(
            "Preparing subtitles   {percent}%   {:.1} / {:.1} MiB",
            mib(ready),
            mib(total)
        );
        if local > 0 {
            text.push_str(&format!("   {:.1} MiB reused", mib(local)));
        }
        if received > 0 {
            text.push_str(&format!("\nAverage speed {:.2} MiB/s", mib(rate)));
        } else if ready < total {
            text.push_str("\nChecking local files or connecting to GitHub");
        }
        if retries > 0 {
            text.push_str(&format!("   Retries {retries}"));
        }
        return Some((text, Some(percent)));
    }
    let mut text = format!(
        "正在准备字幕　{percent}%　{:.1} / {:.1} MiB",
        mib(ready),
        mib(total)
    );
    if local > 0 {
        text.push_str(&format!("　已复用 {:.1} MiB", mib(local)));
    }
    if received > 0 {
        text.push_str(&format!("\n平均下载速度 {:.2} MiB/s", mib(rate)));
    } else if ready < total {
        text.push_str(say(
            "\n正在检查本地文件或连接下载源",
            "\nChecking local files or connecting to GitHub",
        ));
    }
    if retries > 0 {
        text.push_str(&format!("　已重试 {retries} 次"));
    }
    Some((text, Some(percent)))
}

#[cfg(windows)]
fn fetch_matching_community_pack(db_dir: &std::path::Path) {
    let locale = ui_locale();
    if matches!(locale, Locale::En | Locale::ZhHans) {
        return;
    }
    let code = locale.bcp47().to_string();
    let _ = leonida_pack::langs::fetch_language_packs(db_dir, &[code], &[], false);
}

#[cfg(windows)]
mod win_ui {
    use super::*;
    use crate::{
        discovery::Installation,
        install::{self, Maintenance},
        library::{self, Plan},
    };
    use anyhow::Context;
    use std::{
        ffi::OsString,
        os::windows::ffi::OsStringExt,
        sync::{
            atomic::{AtomicBool, Ordering},
            Mutex,
        },
        thread,
    };
    use windows::{
        core::{HRESULT, HSTRING, PCWSTR},
        Win32::{
            Foundation::{ERROR_CANCELLED, HWND, LPARAM, S_FALSE, S_OK, WPARAM},
            Globalization::SetThreadUILanguage,
            System::Com::*,
            UI::{
                Controls::*,
                HiDpi::{
                    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
                },
                Shell::*,
                WindowsAndMessaging::{MessageBoxW, SendMessageW, MB_ICONERROR},
            },
        },
    };

    #[derive(Default)]
    struct Progress {
        done: AtomicBool,
        message: Mutex<Option<(String, Option<usize>)>>,
    }

    fn dialog(
        title: &str,
        text: &str,
        choices: &[&str],
        busy: Option<&Progress>,
    ) -> Result<Option<usize>> {
        let title = HSTRING::from(title);
        let text = HSTRING::from(text);
        let win_title = HSTRING::from(msg(Message::SetupWindowTitle));
        let labels = choices
            .iter()
            .map(|s| HSTRING::from(*s))
            .collect::<Vec<_>>();
        let buttons = labels
            .iter()
            .enumerate()
            .map(|(i, label)| TASKDIALOG_BUTTON {
                nButtonID: 100 + i as i32,
                pszButtonText: PCWSTR(label.as_ptr()),
            })
            .collect::<Vec<_>>();
        let mut cfg = TASKDIALOGCONFIG {
            cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
            pszWindowTitle: PCWSTR(win_title.as_ptr()),
            pszMainInstruction: PCWSTR(title.as_ptr()),
            pszContent: PCWSTR(text.as_ptr()),
            dwFlags: TDF_ALLOW_DIALOG_CANCELLATION | TDF_CAN_BE_MINIMIZED,
            cButtons: buttons.len() as u32,
            pButtons: buttons.as_ptr(),
            cxWidth: 310,
            ..Default::default()
        };
        if let Some(done) = busy {
            cfg.dwFlags = TDF_CALLBACK_TIMER | TDF_CAN_BE_MINIMIZED | TDF_SHOW_MARQUEE_PROGRESS_BAR;
            cfg.pfCallback = Some(progress);
            cfg.lpCallbackData = std::ptr::from_ref(done) as isize;
        } else if buttons.len() > 1 {
            cfg.dwFlags =
                TDF_ALLOW_DIALOG_CANCELLATION | TDF_CAN_BE_MINIMIZED | TDF_USE_COMMAND_LINKS;
            cfg.dwCommonButtons = TDCBF_CANCEL_BUTTON;
        }
        let mut id = 0;
        unsafe {
            TaskDialogIndirect(&cfg, Some(&mut id), None, None)?;
        }
        Ok((id >= 100).then_some((id - 100) as usize))
    }

    unsafe extern "system" fn progress(
        window: HWND,
        msg: TASKDIALOG_NOTIFICATIONS,
        _: WPARAM,
        _: LPARAM,
        data: isize,
    ) -> HRESULT {
        let state = &*(data as *const Progress);
        match msg {
            TDN_CREATED => {
                SendMessageW(window, TDM_ENABLE_BUTTON.0 as u32, WPARAM(100), LPARAM(0));
                SendMessageW(
                    window,
                    TDM_SET_PROGRESS_BAR_MARQUEE.0 as u32,
                    WPARAM(1),
                    LPARAM(35),
                );
            }
            TDN_TIMER if state.done.load(Ordering::Acquire) => {
                SendMessageW(window, TDM_ENABLE_BUTTON.0 as u32, WPARAM(100), LPARAM(1));
                SendMessageW(window, TDM_CLICK_BUTTON.0 as u32, WPARAM(100), LPARAM(0));
            }
            TDN_TIMER => {
                let next = state
                    .message
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .take();
                if let Some((text, percent)) = next {
                    let busy = WPARAM(usize::from(percent.is_none()));
                    SendMessageW(
                        window,
                        TDM_SET_MARQUEE_PROGRESS_BAR.0 as u32,
                        busy,
                        LPARAM(0),
                    );
                    SendMessageW(
                        window,
                        TDM_SET_PROGRESS_BAR_MARQUEE.0 as u32,
                        busy,
                        LPARAM(35),
                    );
                    if let Some(value) = percent {
                        SendMessageW(
                            window,
                            TDM_SET_PROGRESS_BAR_POS.0 as u32,
                            WPARAM(value),
                            LPARAM(0),
                        );
                    }
                    let text = HSTRING::from(text);
                    SendMessageW(
                        window,
                        TDM_SET_ELEMENT_TEXT.0 as u32,
                        WPARAM(TDE_CONTENT.0 as usize),
                        LPARAM(text.as_ptr() as isize),
                    );
                }
            }
            TDN_BUTTON_CLICKED if !state.done.load(Ordering::Acquire) => return S_FALSE,
            _ => (),
        }
        S_OK
    }

    fn pick(title: &str) -> Result<Option<PathBuf>> {
        unsafe {
            let picker: IFileOpenDialog =
                CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
            picker.SetTitle(&HSTRING::from(title))?;
            picker.SetOptions(
                FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST | FOS_DONTADDTORECENT,
            )?;
            match picker.Show(None) {
                Ok(()) => (),
                Err(e) if e.code() == ERROR_CANCELLED.to_hresult() => return Ok(None),
                Err(e) => return Err(e.into()),
            }
            let path = picker.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
            let dir = PathBuf::from(OsString::from_wide(path.as_wide()));
            CoTaskMemFree(Some(path.as_ptr().cast()));
            Ok(Some(dir))
        }
    }

    pub fn error(message: &str) {
        let localized = if !zh() {
            let hint = if message.contains("游戏") || message.contains("更新器") {
                "Close the game and other installers, then try again."
            } else if message.contains("下载") || message.contains("字幕") {
                "Check free space and your connection. Retry with the original ZIPs or choose a complete library."
            } else if message.contains("改动") {
                "Choose Repair and save local changes, or move the edited files out of the mods folder first."
            } else if message.contains("配置") {
                "Fix LeonidaSub.toml or move it aside, then try again."
            } else {
                "Check the selected folder and file permissions, then try again."
            };
            format!("{hint}\n\n{message}")
        } else {
            message.to_string()
        };
        unsafe {
            MessageBoxW(
                None,
                &HSTRING::from(localized),
                &HSTRING::from(msg(Message::SetupFailedTitle)),
                MB_ICONERROR,
            );
        }
    }

    fn choose(mut folder: Option<PathBuf>) -> Result<Option<Installation>> {
        loop {
            let found = discovery::discover(folder.as_deref());
            let detail = match found {
                Ok(mut candidates) if candidates.len() == 1 => return Ok(candidates.pop()),
                Ok(mut candidates) if !candidates.is_empty() => {
                    let mut options = candidates
                        .iter()
                        .map(|c| c.mods.display().to_string())
                        .collect::<Vec<_>>();
                    options.push(msg(Message::SetupChooseAnotherFolder).to_owned());
                    let labels = options.iter().map(String::as_str).collect::<Vec<_>>();
                    match dialog(
                        msg(Message::SetupChooseViceHook),
                        tr(
                            "发现多个插件目录，请选择启动游戏所用的那一个。",
                            "Choose the folder used to start your game.",
                        ),
                        &labels,
                        None,
                    )? {
                        None => return Ok(None),
                        Some(i) if i < candidates.len() => return Ok(Some(candidates.remove(i))),
                        _ => String::new(),
                    }
                }
                Err(e) => format!("{e:#}"),
                _ => tr(
                    "未找到可用的 ViceHook.dll。",
                    "No compatible ViceHook.dll was found.",
                )
                .to_string(),
            };
            let store = folder
                .as_deref()
                .is_some_and(leonida_pack::discovery::is_bogdy_store);
            let message = if store {
                tr(
                    "这里是 Bogdy 的模组缓存。请选择启动器当前版本下包含 ViceHook.dll 的 mods 目录，例如 launcher\\versions\\v3.1.1\\mods。",
                    "This is the Bogdy mod cache. Choose the active version's mods folder containing ViceHook.dll, e.g. launcher\\versions\\v3.1.1\\mods.",
                ).to_string()
            } else {
                format!(
                    "{detail}\n\n{}\nhttps://github.com/0x000NULL/vicehook#install",
                    tr(
                        "请先按兼容层说明安装 ViceHook。",
                        "Install ViceHook for your compatibility layer first."
                    )
                )
            };
            if !detail.is_empty()
                && dialog(
                    msg(Message::SetupViceHookRequired),
                    &message,
                    &[
                        tr("选择游戏或插件目录", "Choose a game or mods folder"),
                        msg(Message::SetupExit),
                    ],
                    None,
                )? != Some(0)
            {
                return Ok(None);
            }
            folder = pick(tr(
                "选择游戏、兼容层或 ViceHook.dll 所在的目录",
                "Choose the game, compatibility layer or folder containing ViceHook.dll",
            ))?;
            if folder.is_none() {
                return Ok(None);
            }
        }
    }

    fn action(plan: &Plan) -> &'static str {
        match plan.action() {
            "migrate" => tr("复制已有的 Bogdy 字幕库，保留原库。", "Copy the existing Bogdy subtitles and keep the original library."),
            "reuse" => msg(Message::SetupActionReuse),
            "extract" => msg(Message::SetupActionExtract),
            _ => tr(
                "优先使用安装程序旁的 LocalizationPlus 2026.12.7 原版 ZIP，仅下载缺失部分，最多 165 MiB。请预留 3 GiB。",
                "Place the original LocalizationPlus 2026.12.7 ZIPs beside Setup to reuse them. Up to 165 MiB to download. Allow 3 GiB on disk.",
            ),
        }
    }

    fn run_install(target: &Installation, plan: &Plan) -> Result<()> {
        let progress = Progress::default();
        thread::scope(|scope| -> Result<()> {
            let worker = scope.spawn(|| {
                let result = install::install(target, plan, |line| {
                    if let Some(message) = status(line, zh()) {
                        *progress.message.lock().unwrap_or_else(|e| e.into_inner()) = Some(message);
                    }
                });
                if result.is_ok() {
                    fetch_matching_community_pack(&plan.db);
                }
                progress.done.store(true, Ordering::Release);
                result
            });
            dialog(
                msg(Message::SetupInstallTitle),
                action(plan),
                &[msg(Message::SetupPleaseWait)],
                Some(&progress),
            )?;
            worker.join().ok().context("安装线程异常退出")??;
            Ok(())
        })?;
        dialog(
            msg(Message::SetupComplete),
            msg(Message::SetupCompleteHint),
            &[msg(Message::InstallerDone)],
            None,
        )?;
        Ok(())
    }

    fn maintenance(target: &Installation, op: Maintenance) -> Result<bool> {
        let plan = install::maintain(target, op, true, false)?;
        let custom = plan
            .get("custom")
            .and_then(|v| v.as_array())
            .map(Vec::as_slice)
            .unwrap_or(&[])
            .iter()
            .filter_map(|v| v.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        let repair = op == Maintenance::Repair;
        let mut body = format!(
            "{}\n\n{}",
            target.mods.display(),
            tr(
                "保留配置、字幕库和其他插件。",
                "Your settings, subtitles and other plugins stay in place."
            )
        );
        let button = if repair && !custom.is_empty() {
            body.push_str(tr(
                "\n\n下列改动将另存到 LeonidaSub 目录，再恢复安装包中的文件。\n",
                "\n\nSave these edits under LeonidaSub before restoring the packaged files.\n",
            ));
            body.push_str(&custom);
            tr("保留改动并修复", "Save changes and repair")
        } else if repair {
            tr("修复程序文件", "Repair program files")
        } else {
            if !custom.is_empty() {
                body.push_str(tr(
                    "\n\n这些文件有改动，将留在原位。\n",
                    "\n\nThese modified files will remain installed.\n",
                ));
                body.push_str(&custom);
            }
            tr("卸载已核实的程序文件", "Remove verified program files")
        };
        let title = if repair {
            msg(Message::InstallerRepair)
        } else {
            msg(Message::InstallerUninstall)
        };
        if dialog(title, &body, &[msg(Message::Back), button], None)? != Some(1) {
            return Ok(false);
        }
        let result = install::maintain(target, op, false, repair && !custom.is_empty())?;
        let mut detail = tr(
            "配置与字幕库已保留。",
            "Your settings and subtitles were preserved.",
        )
        .to_owned();
        if let Some(path) = result["saved"].as_str() {
            detail.push_str(tr("\n原文件保存在\n", "\nOriginal files saved in\n"));
            detail.push_str(path);
        }
        if !repair && !custom.is_empty() {
            detail.push_str(tr(
                "\n以下文件仍在原位，请自行决定是否移出插件目录。\n",
                "\nReview the edited files still in the mods folder.\n",
            ));
            detail.push_str(&custom);
        }
        dialog(
            if repair {
                msg(Message::SetupRepairComplete)
            } else {
                msg(Message::SetupUninstallComplete)
            },
            &detail,
            &[msg(Message::InstallerDone)],
            None,
        )?;
        Ok(true)
    }

    pub fn run(folder: Option<PathBuf>) -> Result<()> {
        let locale = ui_locale();
        unsafe {
            let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            SetThreadUILanguage(if locale.is_chinese() { 0x0804 } else { 0x0409 });
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        }
        let Some(mut target) = choose(folder)? else {
            return Ok(());
        };
        let mut manual = None;
        let mut offer = true;
        loop {
            if offer && leonida_pack::discovery::bogdy_manages_plugin(&target.mods) {
                let warning = tr(
                    "Bogdy 正在管理导入的 LeonidaSub.asi。请先在模组页停用该导入项，启动并退出一次游戏，再运行安装程序。否则启动器可能会移走安装后的插件。",
                    "Bogdy manages the imported LeonidaSub.asi and may remove the installed plugin. Disable that import on the Mods page, start and exit the game once, then run Setup again.",
                );
                if dialog(
                    "LeonidaSub",
                    warning,
                    &[msg(Message::SetupExit), msg(Message::InstallerInstall)],
                    None,
                )? != Some(1)
                {
                    return Ok(());
                }
                offer = false;
            }
            if offer && install::detected(&target.mods) {
                let description = format!(
                    "{}\n{}",
                    target.mods.display(),
                    tr(
                        "修复与卸载不会更改配置或字幕库。",
                        "Repair and uninstall keep your settings and subtitles."
                    )
                );
                let diag_label = locale.text(Message::InstallerExportDiag);
                match dialog(
                    &format!("LeonidaSub {}", crate::VERSION),
                    &description,
                    &[
                        msg(Message::InstallerInstall),
                        msg(Message::InstallerRepair),
                        msg(Message::InstallerUninstall),
                        diag_label,
                        msg(Message::SetupChangeModsFolder),
                    ],
                    None,
                )? {
                    Some(0) => offer = false,
                    Some(id @ (1 | 2)) => {
                        if maintenance(
                            &target,
                            if id == 1 {
                                Maintenance::Repair
                            } else {
                                Maintenance::Uninstall
                            },
                        )? {
                            return Ok(());
                        }
                        continue;
                    }
                    Some(3) => {
                        let out = install::export_diagnostic(&target)?;
                        dialog(
                            diag_label,
                            &format!("{}", out.display()),
                            &[msg(Message::InstallerDone)],
                            None,
                        )?;
                        continue;
                    }
                    Some(4) => {
                        if let Some(dir) = pick(tr("选择插件目录", "Choose a mods folder"))? {
                            if let Some(next) = choose(Some(dir))? {
                                target = next;
                                manual = None;
                            }
                        }
                        continue;
                    }
                    _ => return Ok(()),
                }
            }
            let plan = match library::plan(&target, manual.as_deref()) {
                Ok(plan) => plan,
                Err(e) if manual.is_some() => {
                    error(&format!("{e:#}"));
                    manual = None;
                    continue;
                }
                Err(e) => return Err(e),
            };
            let mut details = String::new();
            if let Some(game) = &target.game {
                details.push_str(&format!(
                    "{}　{}\n",
                    msg(Message::SetupLabelGame),
                    game.display()
                ));
            }
            details.push_str(&format!(
                "{}　{}\n{}　{}\n\n{}",
                msg(Message::SetupLabelMods),
                target.mods.display(),
                msg(Message::SetupLabelLibrary),
                plan.db.display(),
                action(&plan)
            ));
            if plan.original.is_some() {
                details.push_str(if plan.redirect {
                    tr(
                        "\n备份原配置，只更新字幕库路径。",
                        "\nSave a copy of your settings and change only the library path.",
                    )
                } else {
                    tr("\n保留现有配置。", "\nKeep existing settings.")
                });
            }
            let heading = format!(
                "{} LeonidaSub {}",
                msg(Message::SetupInstall),
                crate::VERSION
            );
            match dialog(
                &heading,
                &details,
                &[
                    msg(Message::SetupInstall),
                    msg(Message::SetupChangeModsFolder),
                    msg(Message::SetupChooseLibrary),
                ],
                None,
            )? {
                Some(0) => return run_install(&target, &plan),
                Some(1) => {
                    if let Some(path) = pick(tr(
                        "选择游戏、兼容层或 ViceHook.dll 所在的目录",
                        "Choose the game, compatibility layer or folder containing ViceHook.dll",
                    ))? {
                        if let Some(chosen) = choose(Some(path))? {
                            target = chosen;
                            offer = true;
                            manual = None;
                        }
                    }
                }
                Some(2) => {
                    if let Some(path) = pick(tr(
                        "选择包含 music、radio、npc 和 police 的目录",
                        "Choose a folder containing music, radio, npc and police",
                    ))? {
                        manual = Some(path);
                    }
                }
                _ => return Ok(()),
            }
        }
    }
}

#[cfg(not(windows))]
mod unix_ui {
    use super::*;
    use crate::library;
    use std::io::{self, Write};
    use std::process::Command;

    #[cfg(not(target_os = "macos"))]
    fn has_cmd(name: &str) -> bool {
        Command::new("which")
            .arg(name)
            .output()
            .is_ok_and(|o| o.status.success())
    }

    fn gui_confirm(title: &str, text: &str) -> Option<bool> {
        #[cfg(target_os = "macos")]
        {
            let script = format!(
                "display dialog {text:?} with title {title:?} buttons {{\"Cancel\", \"Install\"}} default button \"Install\""
            );
            Command::new("osascript")
                .args(["-e", &script])
                .status()
                .ok()
                .map(|s| s.success())
        }
        #[cfg(target_os = "linux")]
        {
            if std::env::var_os("DISPLAY").is_none()
                && std::env::var_os("WAYLAND_DISPLAY").is_none()
            {
                return None;
            }
            if has_cmd("zenity") {
                return Command::new("zenity")
                    .args(["--question", "--title", title, "--text", text])
                    .status()
                    .ok()
                    .map(|s| s.success());
            }
            if has_cmd("kdialog") {
                return Command::new("kdialog")
                    .args(["--title", title, "--yesno", text])
                    .status()
                    .ok()
                    .map(|s| s.success());
            }
            None
        }
        #[cfg(not(any(target_os = "linux", target_os = "macos")))]
        {
            let _ = (title, text, has_cmd);
            None
        }
    }

    pub fn error(message: &str) {
        eprintln!("LeonidaSub Setup failed: {message}");
    }

    pub fn run(folder: Option<PathBuf>) -> Result<()> {
        let locale = ui_locale();
        let _ = locale.text(Message::ExportDiag);
        let found = discovery::discover(folder.as_deref())?;
        let target = if let Some(first) = found.into_iter().next() {
            first
        } else {
            anyhow::bail!(
                "{}",
                tr(
                    "未检测到受支持的启动器或插件目录，请使用 --dir 指定路径。",
                    "No supported launcher or mods folder detected. Pass --dir <path>."
                )
            );
        };
        let plan = library::plan(&target, None)?;
        let summary = format!(
            "LeonidaSub {}\nMods: {}\nLibrary: {}",
            crate::VERSION,
            target.mods.display(),
            plan.db.display()
        );
        let proceed = match gui_confirm(msg(Message::SetupWindowTitle), &summary) {
            Some(ans) => ans,
            None => {
                println!("{summary}");
                print!("{} [Y/n] ", msg(Message::SetupProceedPrompt));
                io::stdout().flush()?;
                let mut input = String::new();
                io::stdin().read_line(&mut input)?;
                let trimmed = input.trim();
                trimmed.is_empty()
                    || trimmed.eq_ignore_ascii_case("y")
                    || trimmed.eq_ignore_ascii_case("yes")
            }
        };
        if !proceed {
            return Ok(());
        }
        let mut args = vec![
            "install".to_string(),
            target.mods.to_string_lossy().into_owned(),
            "--yes".to_string(),
        ];
        if !matches!(locale, Locale::En | Locale::ZhHans) {
            args.push("--lang".to_string());
            args.push(locale.bcp47().to_string());
        }
        leonida_pack::run(&args)?;
        println!("{}", msg(Message::SetupComplete));
        Ok(())
    }
}

#[cfg(not(windows))]
pub use unix_ui::{error, run};
#[cfg(windows)]
pub use win_ui::{error, run};

#[cfg(test)]
mod tests {
    use super::status;

    #[test]
    fn progress_counts_local_bytes_separately() {
        let (initial, _) = status("[download] 0 4194304 0 0 0", true).unwrap();
        assert!(initial.contains("检查本地文件"));
        let en = status("[download] 1048576 4194304 2097152 524288 1", false).unwrap();
        assert_eq!(en.1, Some(75));
        assert!(en.0.contains("2.0 MiB reused") && en.0.contains("Retries 1"));
        let (cached, position) = status("[download] 0 4194304 4194304 0 0", true).unwrap();
        assert_eq!(position, Some(100));
        assert!(!cached.contains("连接"));
        assert!(cached.contains("已复用 4.0 MiB"));
        let (text, position) = status("[download] 1048576 4194304 2097152 524288 1", true).unwrap();
        assert_eq!(position, Some(75));
        assert!(text.contains("已复用 2.0 MiB"));
        assert!(text.contains("0.50 MiB/s"));
        assert!(text.contains("已重试 1 次"));
        assert_eq!(status("[verify]", true).unwrap().1, None);
        assert!(status("[download] 3 2 1 0 0", true).is_none());
        assert!(status("[download] 0 0 0 0 0", true).is_none());
        assert!(status("[download] missing", true).is_none());
    }
}
