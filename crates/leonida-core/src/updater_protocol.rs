#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParsedUpdate {
    Updated { latest: Option<String> },
    UpdateAvailable { latest: Option<String> },
    UpToDate,
    Failed(String),
}

pub fn parse_update_output(raw: &str, exit_ok: bool) -> ParsedUpdate {
    let trimmed = raw.trim();
    let status = extract_json_string(trimmed, "status");
    let latest = extract_json_string(trimmed, "latest");

    match status.as_deref() {
        Some("updated") => ParsedUpdate::Updated { latest },
        Some("update_available") => ParsedUpdate::UpdateAvailable { latest },
        Some("up_to_date" | "throttled" | "skipped") => ParsedUpdate::UpToDate,
        Some(other) => ParsedUpdate::Failed(format!("unexpected updater status: {other}")),
        None if exit_ok => ParsedUpdate::UpToDate,
        None => ParsedUpdate::Failed(
            extract_json_string(trimmed, "error")
                .unwrap_or_else(|| "invalid updater json output".to_owned()),
        ),
    }
}

pub fn extract_json_string(raw: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\"");
    let mut rest = raw;
    while let Some(pos) = rest.find(&needle) {
        rest = rest.get(pos + needle.len()..)?;
        let after_ws = rest.trim_start();
        let Some(after_colon) = after_ws.strip_prefix(':') else {
            continue;
        };
        let value = after_colon.trim_start();
        let Some(content) = value.strip_prefix('"') else {
            continue;
        };
        let mut chars = content.chars();
        let mut out = String::new();
        while let Some(ch) = chars.next() {
            match ch {
                '\\' => {
                    let esc = chars.next()?;
                    match esc {
                        '"' => out.push('"'),
                        '\\' => out.push('\\'),
                        '/' => out.push('/'),
                        'n' => out.push('\n'),
                        'r' => out.push('\r'),
                        't' => out.push('\t'),
                        other => out.push(other),
                    }
                }
                '"' => return Some(out),
                other => out.push(other),
            }
        }
        return None;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_all_known_statuses() {
        assert_eq!(
            parse_update_output(r#"{"status":"updated","latest":"1.2.0"}"#, true),
            ParsedUpdate::Updated {
                latest: Some("1.2.0".to_owned()),
            }
        );
        assert_eq!(
            parse_update_output(r#"{"status":"update_available","latest":"1.3.0"}"#, true),
            ParsedUpdate::UpdateAvailable {
                latest: Some("1.3.0".to_owned()),
            }
        );
        for status in ["up_to_date", "throttled", "skipped"] {
            assert_eq!(
                parse_update_output(&format!(r#"{{"status":"{status}"}}"#), true),
                ParsedUpdate::UpToDate
            );
        }
        assert_eq!(
            parse_update_output(r#"{"status":"mystery"}"#, true),
            ParsedUpdate::Failed("unexpected updater status: mystery".to_owned())
        );
    }

    #[test]
    fn handles_missing_status_and_escaped_errors() {
        assert_eq!(parse_update_output("", true), ParsedUpdate::UpToDate);
        assert_eq!(
            parse_update_output("", false),
            ParsedUpdate::Failed("invalid updater json output".to_owned())
        );
        assert_eq!(
            parse_update_output(
                r#"{"error":"failed: \"C:\\mods\\path\"\nline2\/end"}"#,
                false
            ),
            ParsedUpdate::Failed("failed: \"C:\\mods\\path\"\nline2/end".to_owned())
        );
        assert_eq!(
            parse_update_output(r#"{"status":null,"latest":"2.0.0"}"#, false),
            ParsedUpdate::Failed("invalid updater json output".to_owned())
        );
    }
}
