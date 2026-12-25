use super::{regular, PENGVIN_MOD_ID};
use crate::TempFileGuard;
use anyhow::{ensure, Result};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use toml_edit::{value, DocumentMut};

fn write_atomic_regular(path: &Path, bytes: &[u8]) -> Result<()> {
    ensure!(
        !path.exists() || regular(path, false),
        "refusing to write non-regular file: {}",
        path.display()
    );
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let (guard, mut file) = TempFileGuard::create(path)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    fs::rename(&guard.0, path)?;
    Ok(())
}

#[derive(Clone, Copy)]
enum IniEncoding {
    Utf8,
    Utf8Bom,
    Utf16LeBom,
    Utf16BeBom,
}

fn decode_ini(bytes: &[u8]) -> Result<(IniEncoding, String)> {
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        ensure!(rest.len() % 2 == 0, "invalid UTF-16 LE ViceHook.ini");
        let units: Vec<u16> = rest
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&c| u16::from_le_bytes(c))
            .collect();
        return Ok((IniEncoding::Utf16LeBom, String::from_utf16(&units)?));
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        ensure!(rest.len() % 2 == 0, "invalid UTF-16 BE ViceHook.ini");
        let units: Vec<u16> = rest
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&c| u16::from_be_bytes(c))
            .collect();
        return Ok((IniEncoding::Utf16BeBom, String::from_utf16(&units)?));
    }
    if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return Ok((IniEncoding::Utf8Bom, String::from_utf8(rest.to_vec())?));
    }
    Ok((IniEncoding::Utf8, String::from_utf8(bytes.to_vec())?))
}

fn encode_ini(encoding: IniEncoding, text: &str) -> Vec<u8> {
    match encoding {
        IniEncoding::Utf8 => text.as_bytes().to_vec(),
        IniEncoding::Utf8Bom => {
            let mut out = Vec::with_capacity(3 + text.len());
            out.extend_from_slice(&[0xEF, 0xBB, 0xBF]);
            out.extend_from_slice(text.as_bytes());
            out
        }
        IniEncoding::Utf16LeBom => {
            let mut out = vec![0xFF, 0xFE];
            for u in text.encode_utf16() {
                out.extend_from_slice(&u.to_le_bytes());
            }
            out
        }
        IniEncoding::Utf16BeBom => {
            let mut out = vec![0xFE, 0xFF];
            for u in text.encode_utf16() {
                out.extend_from_slice(&u.to_be_bytes());
            }
            out
        }
    }
}

pub fn enable_pengvin_mod(mods_root: &Path) -> Result<PathBuf> {
    let state_dir = mods_root.join(".pengvin");
    fs::create_dir_all(&state_dir)?;
    let state_path = state_dir.join("state.toml");
    let mut doc = if state_path.exists() {
        ensure!(
            regular(&state_path, false),
            "refusing to read non-regular file: {}",
            state_path.display()
        );
        fs::read_to_string(&state_path)?.parse::<DocumentMut>()?
    } else {
        DocumentMut::new()
    };
    doc[PENGVIN_MOD_ID] = value(true);
    write_atomic_regular(&state_path, doc.to_string().as_bytes())?;
    Ok(state_path)
}

pub fn ensure_vicehook_in_frame(ini_path: &Path) -> Result<bool> {
    if !ini_path.exists() {
        write_atomic_regular(ini_path, b"[overlay]\nin_frame=1\n")?;
        return Ok(true);
    }
    ensure!(
        regular(ini_path, false),
        "refusing to modify non-regular file: {}",
        ini_path.display()
    );

    let raw_bytes = fs::read(ini_path)?;
    let (encoding, body) = decode_ini(&raw_bytes)?;
    let line_ending = if body.contains("\r\n") { "\r\n" } else { "\n" };

    let mut in_overlay = false;
    let mut overlay_header_idx = None;
    let mut overlay_end_idx = None;
    let lines: Vec<&str> = body.lines().collect();

    for (idx, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            if in_overlay {
                overlay_end_idx = Some(idx);
                in_overlay = false;
            }
            let section = trimmed[1..trimmed.len() - 1].trim();
            if section.eq_ignore_ascii_case("overlay") {
                in_overlay = true;
                overlay_header_idx = Some(idx);
            }
            continue;
        }
        if in_overlay {
            if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
                continue;
            }
            if let Some((k, _)) = trimmed.split_once('=') {
                if k.trim().eq_ignore_ascii_case("in_frame") {
                    return Ok(false);
                }
            }
        }
    }

    let mut out_lines: Vec<String> = lines.into_iter().map(String::from).collect();
    if let Some(header_idx) = overlay_header_idx {
        let insert_at = overlay_end_idx.unwrap_or(out_lines.len());
        let pos = if insert_at > header_idx + 1 {
            insert_at
        } else {
            header_idx + 1
        };
        out_lines.insert(pos, "in_frame=1".to_string());
    } else {
        if !out_lines.is_empty() && !out_lines.last().is_some_and(|l| l.is_empty()) {
            out_lines.push(String::new());
        }
        out_lines.push("[overlay]".to_string());
        out_lines.push("in_frame=1".to_string());
    }

    let mut result = out_lines.join(line_ending);
    result.push_str(line_ending);
    write_atomic_regular(ini_path, &encode_ini(encoding, &result))?;
    Ok(true)
}
