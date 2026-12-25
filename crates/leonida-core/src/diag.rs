use std::fmt::Write;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChannelHealth {
    Active,
    Degraded(String),
    Disabled(Vec<&'static str>),
}

impl ChannelHealth {
    pub fn format_short(&self) -> String {
        match self {
            Self::Active => "Active".to_string(),
            Self::Degraded(reason) => format!("Degraded ({reason})"),
            Self::Disabled(missing) => {
                if missing.is_empty() {
                    "Disabled".to_string()
                } else {
                    format!("Disabled (missing: {})", missing.join(", "))
                }
            }
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct DiagnosticReportInput {
    pub version: String,
    pub os_summary: String,
    pub host_loader: String,
    pub requested_backend: String,
    pub active_backend: String,
    pub backend_fallbacks: Vec<String>,
    pub ui_language: String,
    pub subtitle_language: String,
    pub channels: Vec<(String, String, ChannelHealth)>,
    pub anchor_rvas: Vec<(String, Option<u64>)>,
    pub probe_log_tail: Vec<String>,
    pub known_paths: Vec<(String, String)>,
    pub issues_url: String,
}

fn replace_case_insensitive_normalized(input: &str, needle: &str, replacement: &str) -> String {
    if needle.is_empty() {
        return input.to_string();
    }
    let norm_input: String = input
        .chars()
        .map(|c| {
            if c == '/' {
                '\\'
            } else {
                c.to_ascii_lowercase()
            }
        })
        .collect();
    let norm_needle: String = needle
        .chars()
        .map(|c| {
            if c == '/' {
                '\\'
            } else {
                c.to_ascii_lowercase()
            }
        })
        .collect();
    let trimmed_needle = norm_needle.trim_end_matches('\\');
    if trimmed_needle.is_empty() {
        return input.to_string();
    }

    let mut out = String::with_capacity(input.len());
    let mut cursor = 0;
    let in_bytes = input.as_bytes();
    let norm_bytes = norm_input.as_bytes();
    let n_bytes = trimmed_needle.as_bytes();

    if norm_input.len() != input.len() {
        return replace_known_charwise(input, trimmed_needle, replacement);
    }

    while cursor < norm_bytes.len() {
        if cursor + n_bytes.len() <= norm_bytes.len()
            && &norm_bytes[cursor..cursor + n_bytes.len()] == n_bytes
        {
            out.push_str(replacement);
            cursor += n_bytes.len();
        } else {
            let Some(ch) = input.get(cursor..).and_then(|s| s.chars().next()) else {
                break;
            };
            let len = ch.len_utf8();
            out.push_str(&input[cursor..cursor + len]);
            cursor += len;
        }
    }
    let _ = in_bytes;
    out
}

fn replace_known_charwise(input: &str, norm_needle: &str, replacement: &str) -> String {
    let needle_chars: Vec<char> = norm_needle.chars().collect();
    let in_chars: Vec<char> = input.chars().collect();
    let norm_chars: Vec<char> = in_chars
        .iter()
        .map(|&c| {
            if c == '/' {
                '\\'
            } else {
                c.to_ascii_lowercase()
            }
        })
        .collect();
    let mut out = String::with_capacity(input.len());
    let mut i = 0;
    while i < in_chars.len() {
        if i + needle_chars.len() <= norm_chars.len()
            && norm_chars[i..i + needle_chars.len()] == needle_chars[..]
        {
            out.push_str(replacement);
            i += needle_chars.len();
        } else {
            out.push(in_chars[i]);
            i += 1;
        }
    }
    out
}

fn scan_username_end(chars: &[char], start: usize) -> usize {
    let mut scan = start;
    while scan < chars.len()
        && !matches!(
            chars[scan],
            '\\' | '/' | '\t' | '\r' | '\n' | '"' | '\'' | ',' | ';' | ')' | ']' | '}'
        )
    {
        scan += 1;
    }
    if scan < chars.len() && matches!(chars[scan], '\\' | '/') {
        return scan;
    }
    let mut end = start;
    while end < chars.len()
        && !matches!(
            chars[end],
            '\\' | '/' | ' ' | '\t' | '\r' | '\n' | '"' | '\'' | ',' | ';' | ')' | ']' | '}'
        )
    {
        end += 1;
    }
    end
}

fn scrub_user_home_prefix(text: &str, prefix: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let norm: Vec<char> = chars
        .iter()
        .map(|&c| {
            if c == '/' {
                '\\'
            } else {
                c.to_ascii_lowercase()
            }
        })
        .collect();
    let p_chars: Vec<char> = prefix
        .chars()
        .map(|c| {
            if c == '/' {
                '\\'
            } else {
                c.to_ascii_lowercase()
            }
        })
        .collect();

    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        if i + p_chars.len() <= norm.len() && norm[i..i + p_chars.len()] == p_chars[..] {
            if p_chars.starts_with(&['c', ':', '\\', 'u'])
                && i >= 4
                && norm[i - 4..i] == ['\\', '\\', '?', '\\']
            {
                let remove_len = 4;
                if out.len() >= remove_len && out.ends_with("\\\\?\\") {
                    out.truncate(out.len() - remove_len);
                }
            }
            let match_end = scan_username_end(&chars, i + p_chars.len());
            if match_end > i + p_chars.len() {
                out.push_str("<USER_HOME>");
                i = match_end;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

fn scrub_windows_drive_users(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let norm: Vec<char> = chars
        .iter()
        .map(|&c| {
            if c == '/' {
                '\\'
            } else {
                c.to_ascii_lowercase()
            }
        })
        .collect();
    let tag: [char; 8] = [':', '\\', 'u', 's', 'e', 'r', 's', '\\'];

    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        if i + 9 <= norm.len() && norm[i].is_ascii_alphabetic() && norm[i + 1..i + 9] == tag[..] {
            if out.ends_with("\\\\?\\") {
                out.truncate(out.len() - 4);
            }
            let end = scan_username_end(&chars, i + 9);
            if end > i + 9 {
                out.push_str("<USER_HOME>");
                i = end;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

pub fn sanitize_text(raw: &str, known_paths: &[(&str, &str)]) -> String {
    let mut text = raw.to_string();
    let env_homes: Vec<String> = ["USERPROFILE", "HOME"]
        .into_iter()
        .filter_map(|k| std::env::var(k).ok())
        .filter(|v| !v.trim().is_empty())
        .collect();
    let mut sorted: Vec<(&str, &str)> = known_paths
        .iter()
        .copied()
        .filter(|(p, _)| !p.trim().is_empty())
        .collect();
    for home in &env_homes {
        sorted.push((home.as_str(), "<USER_HOME>"));
    }
    sorted.sort_by_key(|a| std::cmp::Reverse(a.0.len()));

    for (path, label) in sorted {
        let stripped = path
            .strip_prefix(r"\\?\")
            .or_else(|| path.strip_prefix("//?/"))
            .unwrap_or(path);
        let extended = format!(r"\\?\{stripped}");
        text = replace_case_insensitive_normalized(&text, &extended, label);
        text = replace_case_insensitive_normalized(&text, stripped, label);
    }

    text = scrub_windows_drive_users(&text);
    text = scrub_user_home_prefix(&text, "/Users/");
    text = scrub_user_home_prefix(&text, "/home/");
    text
}

pub fn format_diagnostic_report(input: &DiagnosticReportInput) -> String {
    let path_refs: Vec<(&str, &str)> = input
        .known_paths
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    let clean = |s: &str| sanitize_text(s, &path_refs);

    let mut out = String::new();
    let _ = writeln!(out, "LeonidaSub Diagnostic Report");
    let _ = writeln!(out, "============================");
    let _ = writeln!(out, "Version: {}", clean(&input.version));
    let _ = writeln!(out, "OS/Runtime: {}", clean(&input.os_summary));
    let _ = writeln!(out, "Host Loader: {}", clean(&input.host_loader));
    let _ = writeln!(
        out,
        "Backend: active={} (requested={})",
        clean(&input.active_backend),
        clean(&input.requested_backend)
    );
    if !input.backend_fallbacks.is_empty() {
        let _ = writeln!(out, "Backend Fallbacks:");
        for fb in &input.backend_fallbacks {
            let _ = writeln!(out, "  - {}", clean(fb));
        }
    }
    let _ = writeln!(
        out,
        "Languages: ui={} subtitle={}",
        clean(&input.ui_language),
        clean(&input.subtitle_language)
    );

    if !input.channels.is_empty() {
        let _ = writeln!(out);
        let _ = writeln!(out, "[Channels]");
        for (name, coverage, health) in &input.channels {
            let _ = writeln!(
                out,
                "  {name}: {} | {}",
                clean(coverage),
                clean(&health.format_short())
            );
        }
    }

    if !input.anchor_rvas.is_empty() {
        let _ = writeln!(out);
        let _ = writeln!(out, "[Anchors (RVA)]");
        for (name, rva) in &input.anchor_rvas {
            match rva {
                Some(offset) => {
                    let _ = writeln!(out, "  {name}: 0x{offset:X}");
                }
                None => {
                    let _ = writeln!(out, "  {name}: MISSING");
                }
            }
        }
    }

    if !input.probe_log_tail.is_empty() {
        let _ = writeln!(out);
        let _ = writeln!(out, "[Probe Log Tail]");
        for line in &input.probe_log_tail {
            let _ = writeln!(out, "  {}", clean(line));
        }
    }

    if !input.issues_url.is_empty() {
        let _ = writeln!(out);
        let _ = writeln!(out, "Issues: {}", clean(&input.issues_url));
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_scrubs_extended_mixed_case_and_unix_paths() {
        let raw = concat!(
            r"Error in \\?\c:\users\Alice\AppData\Local\Temp\x.log",
            " and ",
            r"C:/USERS/Bob/Desktop/file.txt",
            " and /Users/carol/Library/Logs/a.log",
            " and /home/dave/.local/share/PengVIn/mods",
            " game=",
            r"D:/Games/GTA6/mods/LeonidaSub/LeonidaSub.asi",
        );
        let out = sanitize_text(
            raw,
            &[
                (r"d:\games\gta6", "<GAME_DIR>"),
                (r"\\?\d:\games\gta6\mods", "<MODS_DIR>"),
            ],
        );
        assert!(!out.contains("Alice"), "{out}");
        assert!(!out.contains("Bob"), "{out}");
        assert!(!out.contains("carol"), "{out}");
        assert!(!out.contains("dave"), "{out}");
        assert!(!out.contains(r"\\?\"), "{out}");
        assert!(out.contains("<USER_HOME>"), "{out}");
        assert!(out.contains("<MODS_DIR>"), "{out}");
    }

    #[test]
    fn sanitize_scrubs_usernames_with_spaces() {
        let raw = r"Win: C:\Users\John Doe\AppData\Local\x.log and Mac: /Users/Jane Smith/Library/Logs/y.log";
        let out = sanitize_text(raw, &[]);
        assert!(!out.contains("John"), "{out}");
        assert!(!out.contains("Doe"), "{out}");
        assert!(!out.contains("Jane"), "{out}");
        assert!(!out.contains("Smith"), "{out}");
        assert!(out.contains(r"<USER_HOME>\AppData\Local\x.log"), "{out}");
        assert!(out.contains("<USER_HOME>/Library/Logs/y.log"), "{out}");
    }

    #[test]
    fn format_report_sanitizes_fields_and_lists_health_and_rvas() {
        let input = DiagnosticReportInput {
            version: "1.0.0".into(),
            os_summary: "Windows 11 x64".into(),
            host_loader: "ViceHook 0.30".into(),
            requested_backend: "auto".into(),
            active_backend: "dcomp".into(),
            backend_fallbacks: vec!["dcomp init failed -> layered".into()],
            ui_language: "zh-Hans".into(),
            subtitle_language: "zh-Hans".into(),
            channels: vec![
                ("radio".into(), "zh-Hans".into(), ChannelHealth::Active),
                (
                    "npc".into(),
                    "en".into(),
                    ChannelHealth::Degraded("no bone fn".into()),
                ),
                (
                    "police".into(),
                    "zh-Hans".into(),
                    ChannelHealth::Disabled(vec!["g_PoliceScanner"]),
                ),
            ],
            anchor_rvas: vec![
                ("g_RadioManager_slot".into(), Some(0x1234AB)),
                ("GetBoneWorldPos".into(), None),
            ],
            probe_log_tail: vec![r"opened C:\Users\SecretUser\Documents\a.sqlite".into()],
            known_paths: vec![],
            issues_url: "https://github.com/example/LeonidaSub/issues".into(),
        };
        let report = format_diagnostic_report(&input);
        assert!(report.contains("0x1234AB"));
        assert!(report.contains("MISSING"));
        assert!(report.contains("Active"));
        assert!(report.contains("Degraded (no bone fn)"));
        assert!(report.contains("Disabled (missing: g_PoliceScanner)"));
        assert!(!report.contains("SecretUser"));
        assert!(report.contains("<USER_HOME>"));
    }
}
