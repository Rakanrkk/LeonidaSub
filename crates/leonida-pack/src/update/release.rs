use crate::program::parse_semver;
use crate::request_error;
use anyhow::{bail, Context, Result};
use serde_json::Value;

const LATEST_RELEASE_API: &str = "https://api.github.com/repos/Rakanrkk/LeonidaSub/releases/latest";
const LATEST_RELEASE_WEB: &str = "https://github.com/Rakanrkk/LeonidaSub/releases/latest";
const RELEASE_DOWNLOAD_BASE: &str = "https://github.com/Rakanrkk/LeonidaSub/releases/download";

pub(super) struct LatestReleaseInfo {
    pub tag: String,
    pub asset_url: String,
    pub sums_url: String,
}

pub(super) struct ReleaseEndpoints {
    pub api_url: String,
    pub web_url: String,
    pub download_base: String,
    pub allow_loopback_http: bool,
}

pub(super) fn is_loopback_http(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("http://") else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.contains('@') {
        return false;
    }
    let Some((host, port)) = authority.split_once(':') else {
        return false;
    };
    matches!(host, "127.0.0.1" | "localhost")
        && !port.is_empty()
        && port.bytes().all(|b| b.is_ascii_digit())
        && port.parse::<u16>().is_ok()
}

pub(super) fn validate_release_url(url: &str, allow_loopback_http: bool) -> Result<()> {
    if let Some(rest) = url.strip_prefix("https://") {
        let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
        if !authority.is_empty() && !authority.contains('@') {
            return Ok(());
        }
    }
    if allow_loopback_http && is_loopback_http(url) {
        return Ok(());
    }
    bail!("refusing non-HTTPS release URL: {url}")
}

pub(super) fn release_endpoints() -> Result<ReleaseEndpoints> {
    let env_url = |key: &str| {
        std::env::var(key)
            .ok()
            .map(|v| v.trim().to_owned())
            .filter(|v| !v.is_empty())
    };
    let custom_api = env_url("LEONIDASUB_RELEASE_API_URL");
    let custom_base = env_url("LEONIDASUB_RELEASE_BASE_URL")
        .map(|v| v.trim_end_matches('/').to_owned())
        .filter(|v| !v.is_empty());

    let allow_loopback_http = custom_api.as_deref().is_some_and(is_loopback_http)
        || custom_base.as_deref().is_some_and(is_loopback_http);

    let api_url = custom_api.unwrap_or_else(|| LATEST_RELEASE_API.to_owned());
    let (web_url, download_base) = match custom_base {
        Some(base) => (format!("{base}/latest"), base),
        None => (
            LATEST_RELEASE_WEB.to_owned(),
            RELEASE_DOWNLOAD_BASE.to_owned(),
        ),
    };
    validate_release_url(&api_url, allow_loopback_http)?;
    validate_release_url(&web_url, allow_loopback_http)?;
    validate_release_url(&download_base, allow_loopback_http)?;
    Ok(ReleaseEndpoints {
        api_url,
        web_url,
        download_base,
        allow_loopback_http,
    })
}

pub(super) fn resolve_latest_release(
    agent: &ureq::Agent,
    endpoints: &ReleaseEndpoints,
    asset_name: &str,
) -> Result<LatestReleaseInfo> {
    let mut req = agent
        .get(&endpoints.api_url)
        .set("Accept", "application/vnd.github+json");
    if endpoints.api_url.starts_with("https://api.github.com/") {
        if let Ok(token) = std::env::var("GITHUB_TOKEN").or_else(|_| std::env::var("GH_TOKEN")) {
            let token = token.trim();
            if !token.is_empty() {
                req = req.set("Authorization", &format!("Bearer {token}"));
            }
        }
    }

    if let Ok(resp) = req.call() {
        if let Ok(body) = resp.into_string() {
            if let Ok(rel) = serde_json::from_str::<Value>(&body) {
                if let (Some(tag), Some(assets)) = (
                    rel.get("tag_name").and_then(|v| v.as_str()),
                    rel.get("assets").and_then(|v| v.as_array()),
                ) {
                    let asset_url = assets
                        .iter()
                        .find(|a| a.get("name").and_then(|n| n.as_str()) == Some(asset_name))
                        .and_then(|a| a.get("browser_download_url").and_then(|u| u.as_str()))
                        .with_context(|| format!("{asset_name} not found in latest release"))?;
                    let sums_url = assets
                        .iter()
                        .find(|a| a.get("name").and_then(|n| n.as_str()) == Some("SHA256SUMS.txt"))
                        .and_then(|a| a.get("browser_download_url").and_then(|u| u.as_str()))
                        .context(
                            "SHA256SUMS.txt not found in latest release; refusing unverified update",
                        )?;
                    validate_release_url(asset_url, endpoints.allow_loopback_http)?;
                    validate_release_url(sums_url, endpoints.allow_loopback_http)?;
                    return Ok(LatestReleaseInfo {
                        tag: tag.to_string(),
                        asset_url: asset_url.to_string(),
                        sums_url: sums_url.to_string(),
                    });
                }
            }
        }
    }

    // Fallback: follow github.com/releases/latest redirect (zero GitHub API rate limit)
    let web_resp = agent
        .get(&endpoints.web_url)
        .call()
        .map_err(request_error)
        .context("failed to query GitHub latest release (API & web redirect both failed)")?;
    let final_url = web_resp.get_url().to_string();
    validate_release_url(&final_url, endpoints.allow_loopback_http)?;
    let tag = extract_tag_from_release_url(&final_url)
        .context("could not extract a release tag from the GitHub redirect")?;
    let asset_url = format!("{}/{tag}/{asset_name}", endpoints.download_base);
    let sums_url = format!("{}/{tag}/SHA256SUMS.txt", endpoints.download_base);
    validate_release_url(&asset_url, endpoints.allow_loopback_http)?;
    validate_release_url(&sums_url, endpoints.allow_loopback_http)?;
    Ok(LatestReleaseInfo {
        asset_url,
        sums_url,
        tag,
    })
}

pub(super) fn extract_tag_from_release_url(url: &str) -> Option<String> {
    let base = url.split(['?', '#']).next()?.trim_end_matches('/');
    let (_, tag) = base.rsplit_once("/releases/tag/")?;
    let tag = tag.trim();
    if tag.is_empty() || tag.contains('/') {
        return None;
    }
    Some(tag.to_string())
}

pub(super) fn is_up_to_date(current: &str, latest: &str) -> Result<bool> {
    let installed = parse_semver(current).context("invalid installed version")?;
    let available = parse_semver(latest).context("expected a stable vMAJOR.MINOR.PATCH release")?;
    Ok(available <= installed)
}

pub(super) fn parse_sha256_for<'a>(sums: &'a str, filename: &str) -> Option<&'a str> {
    let mut expected = None;
    for raw_line in sums.lines() {
        let line = raw_line.trim_start_matches('\u{feff}').trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.split_whitespace();
        let (Some(hash), Some(name)) = (parts.next(), parts.next()) else {
            continue;
        };
        if name
            .strip_prefix('*')
            .unwrap_or(name)
            .eq_ignore_ascii_case(filename)
        {
            if expected.is_some()
                || parts.next().is_some()
                || hash.len() != 64
                || !hash.bytes().all(|b| b.is_ascii_hexdigit())
            {
                return None;
            }
            expected = Some(hash);
        }
    }
    expected
}
