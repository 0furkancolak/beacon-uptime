//! Reads and validates the TOML configuration.

use std::fs::File;
use std::io::Read;
use std::net::IpAddr;
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Deserialize;
use ureq::http::Uri;
use ureq::http::uri::Authority;

use crate::local_time::UtcOffset;
use crate::secret::EnvVariable;
use crate::status_page::{Addresses, StatusPage};
use crate::summary::SummarySchedule;

mod channel;
mod maintenance;
mod site;
mod summary;
mod toml_error;

pub use channel::{
    ChannelConfig, ChannelKind, DEFAULT_CHANNEL, TelegramSettings, WebhookFormat, WebhookSettings,
};
use channel::{RawChannel, RawTelegram};
use maintenance::RawMaintenance;
use site::RawSite;
pub use site::{ExpectedJson, HttpTarget, RequestBody, Site, Target};
use summary::RawSummary;

#[cfg(test)]
mod tests;

const MAX_FILE_BYTES: u64 = 1024 * 1024;
const MAX_NAME_CHARS: usize = 60;
const MAX_URL_BYTES: usize = 2048;
const INTERVAL_SECS: RangeInclusive<u64> = 1..=86_400;
const GROUPING_SECS: RangeInclusive<u64> = 0..=600;
const MAX_CONNECTIVITY_HOSTS: usize = 5;
const CERTIFICATE_WARNING_DAYS: RangeInclusive<u64> = 0..=365;
const SECS_PER_DAY: u64 = 24 * 60 * 60;
const DEFAULT_STATE_EXTENSION: &str = "state.json";
const CONSECUTIVE_CHECKS: RangeInclusive<u64> = 1..=100;
const REMINDER_SECS: RangeInclusive<u64> = 0..=30 * SECS_PER_DAY;

#[derive(Debug)]
pub struct Config {
    pub rules: Rules,
    pub table_interval: Duration,
    /// How long a notification waits for similar ones.
    pub grouping_time: Duration,
    /// Reachable whenever this computer has a network connection. May be empty.
    pub connectivity_hosts: Vec<(String, u16)>,
    pub channels: Vec<ChannelConfig>,
    /// `None` if the state is not to be kept.
    pub state_path: Option<PathBuf>,
    /// `None` if certificates are not to be watched.
    pub certificate_warning: Option<Duration>,
    pub html_addresses: Addresses,
    /// `None` if no page is to be kept up to date while watching.
    pub status_page: Option<StatusPage>,
    pub summary: Option<SummarySchedule>,
    pub sites: Vec<Site>,
}

/// What it takes until something is notified, the same for all sites.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rules {
    pub failure_threshold: u64,
    pub slow_threshold: u64,
    /// `None` if a lasting outage is not to be repeated.
    pub reminder_interval: Option<Duration>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawConfig {
    #[serde(default = "default_failure_threshold")]
    failure_threshold: u64,
    #[serde(default = "default_slow_threshold")]
    slow_threshold: u64,
    #[serde(default)]
    reminder_secs: u64,
    utc_offset: Option<String>,
    #[serde(default = "default_grouping_secs")]
    grouping_secs: u64,
    #[serde(default)]
    connectivity_hosts: Vec<String>,
    #[serde(default = "default_interval_secs")]
    table_interval_secs: u64,
    #[serde(default = "default_certificate_warning_days")]
    certificate_warning_days: u64,
    #[serde(default = "default_save_state")]
    save_state: bool,
    state_file: Option<PathBuf>,
    html_file: Option<PathBuf>,
    #[serde(default)]
    html_show_addresses: bool,
    summary: Option<RawSummary>,
    #[serde(default)]
    telegram: RawTelegram,
    #[serde(default, rename = "channel")]
    channels: Vec<RawChannel>,
    #[serde(default)]
    maintenance: Vec<RawMaintenance>,
    #[serde(default, rename = "site")]
    sites: Vec<RawSite>,
}

fn default_failure_threshold() -> u64 {
    3
}

fn default_slow_threshold() -> u64 {
    3
}

fn default_grouping_secs() -> u64 {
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

impl Config {
    pub fn load(path: &Path) -> Result<Self, String> {
        let text =
            read_limited(path).map_err(|reason| format!("cannot read {}: {reason}", path.display()))?;
        Self::parse(&text, path)
            .map_err(|reason| format!("invalid configuration {}: {reason}", path.display()))
    }

    fn parse(text: &str, config_path: &Path) -> Result<Self, String> {
        let raw: RawConfig = toml::from_str(text).map_err(|error| toml_error::describe(text, &error))?;
        check_range("failure_threshold", raw.failure_threshold, &CONSECUTIVE_CHECKS)?;
        check_range("slow_threshold", raw.slow_threshold, &CONSECUTIVE_CHECKS)?;
        check_range("reminder_secs", raw.reminder_secs, &REMINDER_SECS)?;
        check_range("table_interval_secs", raw.table_interval_secs, &INTERVAL_SECS)?;
        check_range("certificate_warning_days", raw.certificate_warning_days, &CERTIFICATE_WARNING_DAYS)?;
        let channels = channel::validate(raw.channels, &raw.telegram)?;

        check_range("grouping_secs", raw.grouping_secs, &GROUPING_SECS)?;
        let utc_offset = parse_utc_offset(raw.utc_offset.as_deref())?;

        // Relative paths belong to the configuration, not to the directory the program was started in.
        let directory = config_path.parent().unwrap_or(Path::new(""));
        let state_path = match raw.state_file {
            Some(file) => directory.join(file),
            None => config_path.with_extension(DEFAULT_STATE_EXTENSION),
        };
        let mut sites = site::validate(raw.sites, directory, &channels)?;
        maintenance::assign(raw.maintenance, utc_offset, &mut sites)?;
        let schedule = |raw| summary::validate(raw, utc_offset, &channels);
        let summary = raw.summary.map(schedule).transpose()?;
        let addresses = if raw.html_show_addresses { Addresses::Shown } else { Addresses::Hidden };
        let warning_days = Some(raw.certificate_warning_days).filter(|days| *days > 0);
        Ok(Self {
            rules: Rules {
                failure_threshold: raw.failure_threshold,
                slow_threshold: raw.slow_threshold,
                reminder_interval: Some(raw.reminder_secs).filter(|secs| *secs > 0).map(Duration::from_secs),
            },
            grouping_time: Duration::from_secs(raw.grouping_secs),
            connectivity_hosts: parse_connectivity_hosts(&raw.connectivity_hosts)?,
            table_interval: Duration::from_secs(raw.table_interval_secs),
            state_path: raw.save_state.then_some(state_path),
            certificate_warning: warning_days.map(|days| Duration::from_secs(days * SECS_PER_DAY)),
            status_page: raw.html_file.map(|file| StatusPage { path: directory.join(file), addresses }),
            html_addresses: addresses,
            summary,
            sites,
            channels,
        })
    }
}

impl Config {
    /// Every variable that has to be set, each one once.
    pub fn secrets(&self) -> Vec<&EnvVariable> {
        let of_channels = self.channels.iter().flat_map(ChannelConfig::secrets);
        let of_sites = self.sites.iter().flat_map(Site::secrets);
        let mut unique: Vec<&EnvVariable> = Vec::new();
        for variable in of_channels.chain(of_sites) {
            if !unique.contains(&variable) {
                unique.push(variable);
            }
        }
        unique
    }
}

fn parse_connectivity_hosts(addresses: &[String]) -> Result<Vec<(String, u16)>, String> {
    if addresses.len() > MAX_CONNECTIVITY_HOSTS {
        return Err(format!("connectivity_hosts has more than {MAX_CONNECTIVITY_HOSTS} entries"));
    }
    addresses.iter().map(|address| site::parse_host_and_port("connectivity_hosts", address)).collect()
}

fn parse_utc_offset(text: Option<&str>) -> Result<UtcOffset, String> {
    text.map_or(Ok(UtcOffset::default()), |text| {
        text.parse().map_err(|reason| format!("utc_offset {reason}"))
    })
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
