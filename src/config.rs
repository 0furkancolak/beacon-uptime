//! Reads and validates the TOML configuration.

use std::collections::HashSet;
use std::fs::File;
use std::io::Read;
use std::net::IpAddr;
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Deserialize;
use ureq::http::Uri;
use ureq::http::uri::Authority;

use crate::tls::TrustedRoots;

mod channel;
mod toml_error;

pub use channel::{
    ChannelConfig, ChannelKind, DEFAULT_CHANNEL, TelegramSettings, WebhookFormat, WebhookSettings,
};
use channel::{RawChannel, RawTelegram};

#[cfg(test)]
mod tests;

const MAX_FILE_BYTES: u64 = 1024 * 1024;
const MAX_SITES: usize = 200;
const MAX_NAME_CHARS: usize = 60;
const MAX_URL_BYTES: usize = 2048;
const MAX_EXPECTED_TEXT_BYTES: usize = 1000;
const INTERVAL_SECS: RangeInclusive<u64> = 1..=86_400;
const TIMEOUT_SECS: RangeInclusive<u64> = 1..=300;
const EXPECTED_STATUS: RangeInclusive<u64> = 200..=599;
const CERTIFICATE_WARNING_DAYS: RangeInclusive<u64> = 0..=365;
const SECS_PER_DAY: u64 = 24 * 60 * 60;
const DEFAULT_STATE_EXTENSION: &str = "state.json";
const FAILURE_THRESHOLD: RangeInclusive<u64> = 1..=100;

#[derive(Debug)]
pub struct Config {
    pub failure_threshold: u64,
    pub table_interval: Duration,
    pub channels: Vec<ChannelConfig>,
    /// `None` if the state is not to be kept.
    pub state_path: Option<PathBuf>,
    /// `None` if certificates are not to be watched.
    pub certificate_warning: Option<Duration>,
    pub sites: Vec<Site>,
}

#[derive(Debug, Clone)]
pub struct Site {
    pub name: String,
    pub url: String,
    pub interval: Duration,
    pub timeout: Duration,
    pub expected_status: u64,
    pub expected_text: Option<String>,
    pub trusted_roots: TrustedRoots,
    /// Indices into `Config::channels`.
    pub channel_indices: Vec<usize>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawConfig {
    #[serde(default = "default_failure_threshold")]
    failure_threshold: u64,
    #[serde(default = "default_interval_secs")]
    table_interval_secs: u64,
    #[serde(default = "default_certificate_warning_days")]
    certificate_warning_days: u64,
    #[serde(default = "default_save_state")]
    save_state: bool,
    state_file: Option<PathBuf>,
    #[serde(default)]
    telegram: RawTelegram,
    #[serde(default, rename = "channel")]
    channels: Vec<RawChannel>,
    #[serde(default, rename = "site")]
    sites: Vec<RawSite>,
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
    expected_text: Option<String>,
    ca_file: Option<PathBuf>,
    channels: Option<Vec<String>>,
}

fn default_failure_threshold() -> u64 {
    3
}

fn default_certificate_warning_days() -> u64 {
    14
}

fn default_save_state() -> bool {
    true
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
        Self::parse(&text, path)
            .map_err(|reason| format!("invalid configuration {}: {reason}", path.display()))
    }

    fn parse(text: &str, config_path: &Path) -> Result<Self, String> {
        let raw: RawConfig = toml::from_str(text).map_err(|error| toml_error::describe(text, &error))?;
        check_range("failure_threshold", raw.failure_threshold, &FAILURE_THRESHOLD)?;
        check_range("table_interval_secs", raw.table_interval_secs, &INTERVAL_SECS)?;
        check_range("certificate_warning_days", raw.certificate_warning_days, &CERTIFICATE_WARNING_DAYS)?;
        let channels = channel::validate(raw.channels, &raw.telegram)?;

        // Relative paths belong to the configuration, not to the directory the program was started in.
        let directory = config_path.parent().unwrap_or(Path::new(""));
        let state_path = match raw.state_file {
            Some(file) => directory.join(file),
            None => config_path.with_extension(DEFAULT_STATE_EXTENSION),
        };
        let warning_days = Some(raw.certificate_warning_days).filter(|days| *days > 0);
        Ok(Self {
            failure_threshold: raw.failure_threshold,
            table_interval: Duration::from_secs(raw.table_interval_secs),
            state_path: raw.save_state.then_some(state_path),
            certificate_warning: warning_days.map(|days| Duration::from_secs(days * SECS_PER_DAY)),
            sites: validate_sites(raw.sites, directory, &channels)?,
            channels,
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

fn validate_sites(
    raw_sites: Vec<RawSite>,
    directory: &Path,
    channels: &[ChannelConfig],
) -> Result<Vec<Site>, String> {
    if raw_sites.is_empty() {
        return Err("at least one [[site]] is required".into());
    }
    if raw_sites.len() > MAX_SITES {
        return Err(format!("at most {MAX_SITES} sites are supported"));
    }

    let mut seen_names = HashSet::new();
    let mut sites = Vec::with_capacity(raw_sites.len());
    for raw in raw_sites {
        let site = validate_site(raw, directory, channels)?;
        if !seen_names.insert(site.name.clone()) {
            return Err(format!("site name {:?} is used more than once", site.name));
        }
        sites.push(site);
    }
    Ok(sites)
}

fn validate_site(raw: RawSite, directory: &Path, channels: &[ChannelConfig]) -> Result<Site, String> {
    check_name("site", &raw.name)?;
    let in_site = |reason: String| format!("site {:?}: {reason}", raw.name);
    parse_http_url(&raw.url).map_err(|reason| in_site(format!("url {reason}")))?;
    check_range("interval_secs", raw.interval_secs, &INTERVAL_SECS).map_err(in_site)?;
    check_range("timeout_secs", raw.timeout_secs, &TIMEOUT_SECS).map_err(in_site)?;
    check_range("expected_status", raw.expected_status, &EXPECTED_STATUS).map_err(in_site)?;
    check_expected_text(raw.expected_text.as_deref()).map_err(in_site)?;
    let ca_path = raw.ca_file.as_deref().map(|file| directory.join(file));
    let trusted_roots = load_trusted_roots(ca_path.as_deref()).map_err(in_site)?;

    let channel_indices = find_channels(raw.channels.as_deref(), channels).map_err(in_site)?;

    Ok(Site {
        trusted_roots,
        channel_indices,
        interval: Duration::from_secs(raw.interval_secs),
        timeout: Duration::from_secs(raw.timeout_secs),
        expected_status: raw.expected_status,
        expected_text: raw.expected_text,
        name: raw.name,
        url: raw.url,
    })
}

/// A site without a `channels` list uses all of them.
fn find_channels(names: Option<&[String]>, channels: &[ChannelConfig]) -> Result<Vec<usize>, String> {
    let Some(names) = names else {
        return Ok((0..channels.len()).collect());
    };
    let find = |name: &String| channels.iter().position(|channel| channel.name == *name);
    let indices: Option<Vec<_>> = names.iter().map(find).collect();
    indices.ok_or_else(|| "channels names a channel that does not exist".into())
}

fn load_trusted_roots(ca_path: Option<&Path>) -> Result<TrustedRoots, String> {
    let Some(path) = ca_path else {
        return Ok(TrustedRoots::BuiltIn);
    };
    let pem = read_limited(path).map_err(|reason| format!("ca_file cannot be read: {reason}"))?;
    TrustedRoots::from_pem(pem.as_bytes()).map_err(|reason| format!("ca_file {reason}"))
}

fn check_name(subject: &str, name: &str) -> Result<(), String> {
    if name.trim().is_empty() {
        return Err(format!("a {subject} name is empty"));
    }
    if name.chars().count() > MAX_NAME_CHARS {
        return Err(format!("a {subject} name is longer than {MAX_NAME_CHARS} characters"));
    }
    if name.chars().any(char::is_control) {
        return Err(format!("a {subject} name contains control characters"));
    }
    Ok(())
}

fn check_expected_text(text: Option<&str>) -> Result<(), String> {
    match text {
        Some("") => Err("expected_text is empty".into()),
        Some(text) if text.len() > MAX_EXPECTED_TEXT_BYTES => {
            Err(format!("expected_text is longer than {MAX_EXPECTED_TEXT_BYTES} bytes"))
        }
        _ => Ok(()),
    }
}

fn check_range(field: &str, value: u64, allowed: &RangeInclusive<u64>) -> Result<(), String> {
    if allowed.contains(&value) {
        return Ok(());
    }
    Err(format!("{field} must be between {} and {}", allowed.start(), allowed.end()))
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
    if !has_usable_port(&uri) {
        return Err("has an invalid port, it must be between 1 and 65535");
    }
    Ok(uri)
}

/// The URL parser accepts ports such as 99999, and the HTTP client would then silently use the default one.
fn has_usable_port(uri: &Uri) -> bool {
    let names_a_port = uri.authority().map(Authority::as_str) != uri.host();
    !names_a_port || uri.port_u16().is_some_and(|port| port > 0)
}

/// For URLs that carry a secret, which plain HTTP would expose on the network.
pub fn check_secret_url(url: &str) -> Result<(), &'static str> {
    let uri = parse_http_url(url)?;
    if uri.scheme_str() == Some("http") && !uri.host().is_some_and(is_loopback) {
        return Err("must use https:// unless it points to this machine");
    }
    Ok(())
}

fn is_loopback(host: &str) -> bool {
    let address = host.trim_start_matches('[').trim_end_matches(']');
    host == "localhost" || address.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
}
