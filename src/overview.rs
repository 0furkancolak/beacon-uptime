//! A summary of all sites for the live screen and the status page.

use std::time::Duration;

use crate::clock::Timestamp;
use crate::daily::{MONTH_DAYS, WEEK_DAYS};
use crate::monitored_site::MonitoredSite;
use crate::probe::Outcome;

#[cfg(test)]
mod tests;

const MAX_OUTAGES: usize = 50;

pub struct Overview {
    pub at: Timestamp,
    pub sites: Vec<SiteOverview>,
    /// Of all sites, newest first.
    pub outages: Vec<OutageOverview>,
}

pub struct SiteOverview {
    pub label: String,
    pub status: &'static str,
    pub response_time: Option<Duration>,
    /// Response times since the start, oldest first. `None` stands for a failed check.
    pub recent_responses: Vec<Option<Duration>>,
    pub uptime_24h: Option<f64>,
    pub uptime_7d: Option<f64>,
    pub uptime_30d: Option<f64>,
    pub detail: String,
}

pub struct OutageOverview {
    pub site: String,
    pub since: Timestamp,
    /// `None` while the outage lasts.
    pub until: Option<Timestamp>,
    pub reason: String,
}

impl OutageOverview {
    pub fn duration(&self, now: Timestamp) -> Duration {
        self.until.unwrap_or(now).since(self.since)
    }
}

impl Overview {
    pub fn new(sites: &[MonitoredSite], now: Timestamp) -> Self {
        let mut outages: Vec<_> = sites.iter().flat_map(outages_of).collect();
        outages.sort_by_key(|outage| std::cmp::Reverse(outage.since));
        outages.truncate(MAX_OUTAGES);
        Self { at: now, sites: sites.iter().map(|site| site_overview(site, now)).collect(), outages }
    }
}

fn site_overview(monitored: &MonitoredSite, now: Timestamp) -> SiteOverview {
    let last_check = monitored.health.last_check();
    let detail = match last_check.map(|check| &check.outcome) {
        None => "",
        Some(Outcome::Passed) if monitored.slowness.slow_since().is_some() => "slow",
        Some(Outcome::Passed) => "ok",
        Some(Outcome::Failed { reason }) => reason,
    };
    SiteOverview {
        label: monitored.site.label(),
        status: monitored.status_name(),
        response_time: last_check.map(|check| check.response_time),
        recent_responses: monitored.recent_responses().collect(),
        uptime_24h: monitored.history.statistics(now).uptime_percent(),
        uptime_7d: monitored.daily.uptime_percent(WEEK_DAYS, now),
        uptime_30d: monitored.daily.uptime_percent(MONTH_DAYS, now),
        detail: detail.to_owned(),
    }
}

fn outages_of(monitored: &MonitoredSite) -> Vec<OutageOverview> {
    let overview = |since, until, reason: &str| OutageOverview {
        site: monitored.site.label(),
        since,
        until,
        reason: reason.to_owned(),
    };
    let ongoing = monitored.health.outage().map(|outage| overview(outage.since, None, &outage.reason));
    let finished = monitored.outages.newest_first();
    ongoing
        .into_iter()
        .chain(finished.map(|outage| overview(outage.since, Some(outage.until), &outage.reason)))
        .collect()
}

pub fn format_percent(percent: Option<f64>) -> String {
    percent.map_or("-".into(), |percent| format!("{percent:.2}%"))
}

pub fn format_response(response_time: Option<Duration>) -> String {
    response_time.map_or("-".into(), |time| format!("{} ms", time.as_millis()))
}
