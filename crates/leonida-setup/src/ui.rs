use crate::{
    discovery::{self, Installation},
    install,
    library::{self, Plan},
};
use anyhow::{Context, Result};
use std::{
    ffi::OsString,
    os::windows::ffi::OsStringExt,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    thread,
};
use windows::{
    core::{w, HRESULT, HSTRING, PCWSTR},
    Win32::{
        Foundation::{ERROR_CANCELLED, HWND, LPARAM, S_FALSE, S_OK, WPARAM},
        System::Com::*,
        UI::{
            Controls::*,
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

fn status(line: &str) -> Option<(String, Option<usize>)> {
    if line == "[verify]" {
        return Some(("正在校验四路字幕库".to_owned(), None));
    }
    if line.starts_with("[extract] ") {
        return Some(("正在解压字幕库".to_owned(), None));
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
        text.push_str("\n正在检查本地文件或连接下载源");
    }
    if retries > 0 {
        text.push_str(&format!("　已重试 {retries} 次"));
    }
    Some((text, Some(percent)))
}

fn dialog(
    title: &str,
    text: &str,
    choices: &[&str],
    busy: Option<&Progress>,
) -> Result<Option<usize>> {
    let title = HSTRING::from(title);
    let text = HSTRING::from(text);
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
        pszWindowTitle: w!("LeonidaSub 安装程序"),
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
        cfg.dwFlags = TDF_ALLOW_DIALOG_CANCELLATION | TDF_CAN_BE_MINIMIZED | TDF_USE_COMMAND_LINKS;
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
            let next = state.message.lock().unwrap().take();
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
    unsafe {
        MessageBoxW(
            None,
            &HSTRING::from(message),
            w!("LeonidaSub 安装失败"),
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
                options.push("选择其他目录".to_owned());
                let labels = options.iter().map(String::as_str).collect::<Vec<_>>();
                match dialog(
                    "选择正在使用的 ViceHook",
                    "发现多个插件目录，请选择启动游戏所用的那一个。",
                    &labels,
                    None,
                )? {
                    None => return Ok(None),
                    Some(i) if i < candidates.len() => return Ok(Some(candidates.remove(i))),
                    _ => String::new(),
                }
            }
            Err(e) => format!("{e:#}"),
            _ => "未找到可用的 ViceHook.dll。".to_string(),
        };
        if !detail.is_empty() && dialog("需要 ViceHook",
            &format!("{detail}\n\n请先按兼容层说明安装 ViceHook。\nhttps://github.com/0x000NULL/vicehook#install"),
            &["选择游戏或插件目录", "退出"], None)? != Some(0) { return Ok(None); }
        folder = pick("选择游戏、兼容层或 ViceHook.dll 所在的目录")?;
        if folder.is_none() {
            return Ok(None);
        }
    }
}

fn action(plan: &Plan) -> &'static str {
    match plan.action() {
        "reuse" => "使用已有四路字幕库",
        "extract" => "离线安装四路字幕",
        _ => "优先使用安装程序旁的 LocalizationPlus 2026.12.7 原版 ZIP，仅下载缺失部分，最多 165 MiB。请预留 3 GiB。",
    }
}

fn run_install(target: &Installation, plan: &Plan) -> Result<()> {
    let progress = Progress::default();
    thread::scope(|scope| -> Result<()> {
        let worker = scope.spawn(|| {
            let result = install::install(target, plan, |line| {
                if let Some(message) = status(line) {
                    *progress.message.lock().unwrap() = Some(message);
                }
            });
            progress.done.store(true, Ordering::Release);
            result
        });
        dialog(
            "正在安装 LeonidaSub",
            action(plan),
            &["请稍候"],
            Some(&progress),
        )?;
        worker.join().ok().context("安装线程异常退出")??;
        Ok(())
    })?;
    dialog(
        "安装完成",
        "进入单人游戏后按 End 预览字幕布局，再按一次返回游戏。",
        &["完成"],
        None,
    )?;
    Ok(())
}

pub fn run() -> Result<()> {
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
    }
    let Some(mut target) = choose(None)? else {
        return Ok(());
    };
    let mut manual = None;
    loop {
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
            details.push_str(&format!("游戏　{}\n", game.display()));
        }
        details.push_str(&format!(
            "插件　{}\n字幕　{}\n\n{}",
            target.mods.display(),
            plan.db.display(),
            action(&plan)
        ));
        if plan.original.is_some() {
            details.push_str(if plan.redirect {
                "\n备份原配置，只更新字幕库路径。"
            } else {
                "\n保留现有配置。"
            });
        }
        let heading = format!("安装 LeonidaSub {}", env!("CARGO_PKG_VERSION"));
        match dialog(
            &heading,
            &details,
            &["一键安装", "更换插件目录", "选择已有字幕库"],
            None,
        )? {
            Some(0) => return run_install(&target, &plan),
            Some(1) => {
                if let Some(path) = pick("选择游戏、兼容层或 ViceHook.dll 所在的目录")?
                {
                    if let Some(chosen) = choose(Some(path))? {
                        target = chosen;
                        manual = None;
                    }
                }
            }
            Some(2) => {
                if let Some(path) = pick("选择包含 music、radio、npc 和 police 的目录")? {
                    manual = Some(path);
                }
            }
            _ => return Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::status;

    #[test]
    fn progress_counts_local_bytes_separately() {
        let (initial, _) = status("[download] 0 4194304 0 0 0").unwrap();
        assert!(initial.contains("检查本地文件"));
        let (cached, position) = status("[download] 0 4194304 4194304 0 0").unwrap();
        assert_eq!(position, Some(100));
        assert!(!cached.contains("连接"));
        assert!(cached.contains("已复用 4.0 MiB"));
        let (text, position) = status("[download] 1048576 4194304 2097152 524288 1").unwrap();
        assert_eq!(position, Some(75));
        assert!(text.contains("已复用 2.0 MiB"));
        assert!(text.contains("0.50 MiB/s"));
        assert!(text.contains("已重试 1 次"));
        assert_eq!(status("[verify]").unwrap().1, None);
        assert!(status("[download] 3 2 1 0 0").is_none());
        assert!(status("[download] 0 0 0 0 0").is_none());
        assert!(status("[download] missing").is_none());
    }
}
