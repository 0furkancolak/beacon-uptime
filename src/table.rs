//! Renders the status table.

use std::time::Duration;

use crate::alert::format_days_left;
use crate::clock::Timestamp;
use crate::health::Status;
use crate::monitored_site::MonitoredSite;
use crate::probe::{CheckResult, Outcome};

#[cfg(test)]
mod tests;

const HEADER: [&str; 8] = ["SITE", "STATUS", "FAILURES", "TIME", "CHECKED", "UP 24H", "AVG 24H", "DETAIL"];
const COLUMN_GAP: &str = "  ";
const NO_VALUE: &str = "-";

type Row = [String; HEADER.len()];

/// Mentions certificates that expire within `certificate_warning`.
pub fn render(sites: &[MonitoredSite], certificate_warning: Option<Duration>, now: Timestamp) -> String {
    let mut rows = vec![HEADER.map(String::from)];
    rows.extend(sites.iter().map(|site| site_row(site, certificate_warning, now)));

    let widths = column_widths(&rows);
    rows.iter().map(|row| render_row(row, &widths) + "\n").collect()
}

fn site_row(monitored: &MonitoredSite, certificate_warning: Option<Duration>, now: Timestamp) -> Row {
    let health = &monitored.health;
    let last_check = health.last_check();
    let statistics = monitored.history.statistics(now);
    let or_no_value = |value: Option<String>| value.unwrap_or_else(|| NO_VALUE.into());
    let expiring_certificate = monitored
        .certificate_expires_at
        .filter(|expires_at| certificate_warning.is_some_and(|period| expires_at.since(now) <= period));
    let certificate_note = expiring_certificate
        .map(|expires_at| format!(", certificate expires {}", format_days_left(expires_at, now)))
        .unwrap_or_default();
    [
        monitored.site.name.clone(),
        status_label(health.status()).to_owned(),
        health.consecutive_failures().to_string(),
        or_no_value(last_check.map(|check| milliseconds(check.response_time))),
        or_no_value(last_check.map(|check| age_label(check, now))),
        or_no_value(statistics.uptime_percent().map(|percent| format!("{percent:.2}%"))),
        or_no_value(statistics.average_response.map(milliseconds)),
        or_no_value(last_check.map(detail)) + &certificate_note,
    ]
}

fn milliseconds(duration: Duration) -> String {
    format!("{} ms", duration.as_millis())
}

fn status_label(status: Status) -> &'static str {
    match status {
        Status::Pending => "PENDING",
        Status::Up => "UP",
        Status::Failing => "FAILING",
        Status::Down => "DOWN",
    }
}

fn age_label(check: &CheckResult, now: Timestamp) -> String {
    format!("{}s ago", now.since(check.finished_at).as_secs())
}

fn detail(check: &CheckResult) -> String {
    match &check.outcome {
        Outcome::Passed => "ok".into(),
        Outcome::Failed { reason } => reason.clone(),
    }
}

fn column_widths(rows: &[Row]) -> [usize; HEADER.len()] {
    std::array::from_fn(|column| rows.iter().map(|row| row[column].chars().count()).max().unwrap_or_default())
}

fn render_row(row: &Row, widths: &[usize; HEADER.len()]) -> String {
    let cells: Vec<String> = row.iter().zip(widths).map(|(cell, width)| format!("{cell:<width$}")).collect();
    cells.join(COLUMN_GAP).trim_end().to_owned()
}
