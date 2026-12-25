//! JSON output of `--once --json`.

use serde::Serialize;

use crate::clock::Timestamp;
use crate::daily::{MONTH_DAYS, WEEK_DAYS};
use crate::monitored_site::MonitoredSite;
use crate::output;
use crate::probe::Outcome;

#[derive(Serialize)]
struct Report<'a> {
    checked_at: String,
    all_passed: bool,
    sites: Vec<SiteReport<'a>>,
}

#[derive(Serialize)]
struct SiteReport<'a> {
    name: &'a str,
    group: Option<&'a str>,
    passed: bool,
    status: &'static str,
    slow: bool,
    failure: Option<&'a str>,
    response_ms: Option<u128>,
    certificate_expires_at: Option<String>,
    last_24h: StatisticsReport,
    uptime_7d_percent: Option<f64>,
    uptime_30d_percent: Option<f64>,
}

#[derive(Serialize)]
struct StatisticsReport {
    checks: u64,
    uptime_percent: Option<f64>,
    average_response_ms: Option<u128>,
}

pub fn render(sites: &[MonitoredSite], now: Timestamp) -> Result<String, String> {
    let report = Report {
        checked_at: now.to_rfc3339(),
        all_passed: sites.iter().all(MonitoredSite::last_check_passed),
        sites: sites.iter().map(|site| site_report(site, now)).collect(),
    };
    output::to_json(&report)
}

fn site_report(monitored: &MonitoredSite, now: Timestamp) -> SiteReport<'_> {
    let last_check = monitored.health.last_check();
    let statistics = monitored.history.statistics(now);
    SiteReport {
        name: &monitored.site.name,
        group: monitored.site.group.as_deref(),
        slow: monitored.slowness.slow_since().is_some(),
        passed: monitored.last_check_passed(),
        status: monitored.status_name(),
        failure: last_check.and_then(|check| match &check.outcome {
            Outcome::Passed => None,
            Outcome::Failed { reason } => Some(reason.as_str()),
        }),
        response_ms: last_check.map(|check| check.response_time.as_millis()),
        certificate_expires_at: monitored.certificate_expires_at.map(Timestamp::to_rfc3339),
        last_24h: StatisticsReport {
            checks: statistics.checks,
            uptime_percent: statistics.uptime_percent(),
            average_response_ms: statistics.average_response.map(|average| average.as_millis()),
        },
        uptime_7d_percent: monitored.daily.uptime_percent(WEEK_DAYS, now),
        uptime_30d_percent: monitored.daily.uptime_percent(MONTH_DAYS, now),
    }
}
