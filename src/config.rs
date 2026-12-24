//! Reads and validates the TOML configuration.

use std::collections::HashSet;
use std::fs::File;
use std::io::Read;
use std::net::IpAddr;
use std::ops::RangeInclusive;
use std::path::Path;
use std::time::Duration;

use serde::Deserialize;
use ureq::http::Uri;

#[cfg(test)]
mod tests;

const MAX_FILE_BYTES: u64 = 1024 * 1024;
const MAX_SITES: usize = 200;
const MAX_NAME_CHARS: usize = 60;
const MAX_URL_BYTES: usize = 2048;
const INTERVAL_SECS: RangeInclusive<u64> = 1..=86_400;
const TIMEOUT_SECS: RangeInclusive<u64> = 1..=300;
const EXPECTED_STATUS: RangeInclusive<u64> = 200..=599;
const FAILURE_THRESHOLD: RangeInclusive<u64> = 1..=100;

#[derive(Debug)]
pub struct Config {
    pub failure_threshold: u64,
    pub table_interval: Duration,
    pub telegram_base_url: String,
    pub sites: Vec<Site>,
}

#[derive(Debug, Clone)]
pub struct Site {
    pub name: String,
    pub url: String,
    pub interval: Duration,
    pub timeout: Duration,
    pub expected_status: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawConfig {
    #[serde(default = "default_failure_threshold")]
    failure_threshold: u64,
    #[serde(default = "default_interval_secs")]
    table_interval_secs: u64,
    #[serde(default)]
    telegram: RawTelegram,
    #[serde(default, rename = "site")]
    sites: Vec<RawSite>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawTelegram {
    base_url: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSite {
    name: String,
    url: String,
    #[serde(default = "default_interval_secs")]
    interval_secs: u64,
    #[serde(default = "default_timeout_secs")]
    timeout_secs: u64,
    #[serde(default = "default_expected_status")]
    expected_status: u64,
}

impl Default for RawTelegram {
    fn default() -> Self {
        Self { base_url: "https://api.telegram.org".into() }
    }
}

fn default_failure_threshold() -> u64 {
    3
}

fn default_interval_secs() -> u64 {
    60
}

fn default_timeout_secs() -> u64 {
    10
}

fn default_expected_status() -> u64 {
    200
}

impl Config {
    pub fn load(path: &Path) -> Result<Self, String> {
        let text =
            read_limited(path).map_err(|reason| format!("cannot read {}: {reason}", path.display()))?;
        Self::parse(&text).map_err(|reason| format!("invalid configuration {}: {reason}", path.display()))
    }

    fn parse(text: &str) -> Result<Self, String> {
        let raw: RawConfig = toml::from_str(text).map_err(|error| describe_toml_error(text, &error))?;
        check_range("failure_threshold", raw.failure_threshold, &FAILURE_THRESHOLD)?;
        check_range("table_interval_secs", raw.table_interval_secs, &INTERVAL_SECS)?;
        check_telegram_base_url(&raw.telegram.base_url)?;

        Ok(Self {
            failure_threshold: raw.failure_threshold,
            table_interval: Duration::from_secs(raw.table_interval_secs),
            telegram_base_url: raw.telegram.base_url.trim_end_matches('/').to_owned(),
            sites: validate_sites(raw.sites)?,
        })
    }
}

fn read_limited(path: &Path) -> Result<String, String> {
    let file = File::open(path).map_err(|error| error.to_string())?;
    let mut text = String::new();
    file.take(MAX_FILE_BYTES + 1).read_to_string(&mut text).map_err(|error| error.to_string())?;
    if text.len() as u64 > MAX_FILE_BYTES {
        return Err(format!("file is larger than {MAX_FILE_BYTES} bytes"));
    }
    Ok(text)
}

/// The default rendering quotes the offending line, which could be a token pasted into the wrong place.
fn describe_toml_error(text: &str, error: &toml::de::Error) -> String {
    let text_before_error = error.span().and_then(|span| text.get(..span.start));
    match text_before_error {
        Some(before) => format!("line {}: {}", before.matches('\n').count() + 1, error.message()),
        None => error.message().to_owned(),
    }
}

fn validate_sites(raw_sites: Vec<RawSite>) -> Result<Vec<Site>, String> {
    if raw_sites.is_empty() {
        return Err("at least one [[site]] is required".into());
    }
    if raw_sites.len() > MAX_SITES {
        return Err(format!("at most {MAX_SITES} sites are supported"));
    }

    let mut seen_names = HashSet::new();
    let mut sites = Vec::with_capacity(raw_sites.len());
    for raw in raw_sites {
        let site = validate_site(raw)?;
        if !seen_names.insert(site.name.clone()) {
            return Err(format!("site name {:?} is used more than once", site.name));
        }
        sites.push(site);
    }
    Ok(sites)
}

fn validate_site(raw: RawSite) -> Result<Site, String> {
    check_name(&raw.name)?;
    let in_site = |reason: String| format!("site {:?}: {reason}", raw.name);
    parse_http_url(&raw.url).map_err(|reason| in_site(format!("url {reason}")))?;
    check_range("interval_secs", raw.interval_secs, &INTERVAL_SECS).map_err(in_site)?;
    check_range("timeout_secs", raw.timeout_secs, &TIMEOUT_SECS).map_err(in_site)?;
    check_range("expected_status", raw.expected_status, &EXPECTED_STATUS).map_err(in_site)?;

    Ok(Site {
        interval: Duration::from_secs(raw.interval_secs),
        timeout: Duration::from_secs(raw.timeout_secs),
        expected_status: raw.expected_status,
        name: raw.name,
        url: raw.url,
    })
}

fn check_name(name: &str) -> Result<(), String> {
    if name.trim().is_empty() {
        return Err("a site name is empty".into());
    }
    if name.chars().count() > MAX_NAME_CHARS {
        return Err(format!("a site name is longer than {MAX_NAME_CHARS} characters"));
    }
    if name.chars().any(char::is_control) {
        return Err(format!("site name {name:?} contains control characters"));
    }
    Ok(())
}

fn check_range(field: &str, value: u64, allowed: &RangeInclusive<u64>) -> Result<(), String> {
    if allowed.contains(&value) {
        return Ok(());
    }
    Err(format!("{field} must be between {} and {}, got {value}", allowed.start(), allowed.end()))
}

/// Error texts leave the URL out because it may carry a secret.
fn parse_http_url(url: &str) -> Result<Uri, &'static str> {
    if url.len() > MAX_URL_BYTES {
        return Err("is too long");
    }
    let uri: Uri = url.parse().map_err(|_| "is not valid")?;
    if !matches!(uri.scheme_str(), Some("http" | "https")) {
        return Err("must start with http:// or https://");
    }
    if uri.host().is_none_or(str::is_empty) {
        return Err("has no host");
    }
    if uri.authority().is_some_and(|authority| authority.as_str().contains('@')) {
        return Err("must not contain a user name or password");
    }
    Ok(uri)
}

fn check_telegram_base_url(url: &str) -> Result<(), String> {
    let uri = parse_http_url(url).map_err(|reason| format!("telegram.base_url {reason}"))?;
    if uri.query().is_some() {
        return Err("telegram.base_url must not contain a query".into());
    }
    // The token is part of the request path, so plain HTTP would expose it on the network.
    if uri.scheme_str() == Some("http") && !uri.host().is_some_and(is_loopback) {
        return Err("telegram.base_url must use https:// unless it points to this machine".into());
    }
    Ok(())
}

fn is_loopback(host: &str) -> bool {
    let address = host.trim_start_matches('[').trim_end_matches(']');
    host == "localhost" || address.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
}
