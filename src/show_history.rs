//! `history`: prints stored outages and uptime without checking anything.

use std::time::Duration;

use serde::Serialize;

use crate::alert::format_duration;
use crate::clock::Timestamp;
use crate::config::Config;
use crate::daily::{MONTH_DAYS, WEEK_DAYS};
use crate::monitored_site::MonitoredSite;
use crate::once::Format;
use crate::output;
use crate::state::{self, LoadError};

const NO_VALUE: &str = "-";
/// Outages that older versions stored have no reason.
const UNKNOWN_REASON: &str = "reason not recorded";

#[derive(Serialize)]
struct SiteHistory {
    name: String,
    uptime_24h_percent: Option<f64>,
    uptime_7d_percent: Option<f64>,
    uptime_30d_percent: Option<f64>,
    outages: Vec<OutageEntry>,
}

#[derive(Serialize)]
struct OutageEntry {
    since: String,
    /// `None` while the outage lasts.
    until: Option<String>,
    duration_secs: u64,
    reason: String,
}

pub fn run(config: &Config, only_site: Option<&str>, format: Format) -> Result<(), String> {
    let path = config.state_path.as_deref().ok_or("save_state is off, so there is no history")?;
    let mut state = state::load(path).map_err(|error| match error {
        LoadError::Damaged => "the state file is damaged".to_owned(),
        LoadError::Unreadable(reason) => format!("the state file cannot be read: {reason}"),
    })?;
    let now = Timestamp::now();
    let sites = MonitoredSite::restore_all(config, &mut state);
    let is_wanted = |site: &&MonitoredSite| only_site.is_none_or(|name| site.site.name == name);
    let histories: Vec<_> = sites.iter().filter(is_wanted).map(|site| site_history(site, now)).collect();
    if histories.is_empty() {
        return Err("there is no site with that name".into());
    }
    output::print(&match format {
        Format::Table => histories.iter().map(render_text).collect::<Vec<_>>().join("\n"),
        Format::Json => output::to_json(&histories)?,
    })
}

fn site_history(monitored: &MonitoredSite, now: Timestamp) -> SiteHistory {
    let ongoing = monitored.health.outage().map(|outage| entry(outage.since, None, &outage.reason, now));
    let finished = monitored.outages.newest_first();
    let finished = finished.map(|outage| entry(outage.since, Some(outage.until), &outage.reason, now));
    SiteHistory {
        name: monitored.site.name.clone(),
        uptime_24h_percent: monitored.history.statistics(now).uptime_percent(),
        uptime_7d_percent: monitored.daily.uptime_percent(WEEK_DAYS, now),
        uptime_30d_percent: monitored.daily.uptime_percent(MONTH_DAYS, now),
        outages: ongoing.into_iter().chain(finished).collect(),
    }
}

fn entry(since: Timestamp, until: Option<Timestamp>, reason: &str, now: Timestamp) -> OutageEntry {
    OutageEntry {
        since: since.to_rfc3339(),
        until: until.map(Timestamp::to_rfc3339),
        duration_secs: until.unwrap_or(now).since(since).as_secs(),
        reason: if reason.is_empty() { UNKNOWN_REASON.into() } else { reason.to_owned() },
    }
}

fn render_text(site: &SiteHistory) -> String {
    let percent = |value: Option<f64>| value.map_or(NO_VALUE.into(), |value| format!("{value:.2}%"));
    let mut text = format!(
        "{}  up 24h {}, 7d {}, 30d {}\n",
        site.name,
        percent(site.uptime_24h_percent),
        percent(site.uptime_7d_percent),
        percent(site.uptime_30d_percent)
    );
    if site.outages.is_empty() {
        text += "  no outages recorded\n";
    }
    for outage in &site.outages {
        let duration = format_duration(Duration::from_secs(outage.duration_secs));
        let suffix = if outage.until.is_none() { " (still down)" } else { "" };
        text += &format!("  {}  {duration:>9}  {}{suffix}\n", outage.since, outage.reason);
    }
    text
}
