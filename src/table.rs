//! Renders the status table.

use std::time::Instant;

use crate::health::{Health, Status};
use crate::probe::{CheckResult, Outcome};

#[cfg(test)]
mod tests;

const HEADER: [&str; 6] = ["SITE", "STATUS", "FAILURES", "TIME", "CHECKED", "DETAIL"];
const COLUMN_GAP: &str = "  ";
const NO_VALUE: &str = "-";

type Row = [String; HEADER.len()];

pub fn render<'a>(sites: impl Iterator<Item = (&'a str, &'a Health)>, now: Instant) -> String {
    let mut rows = vec![HEADER.map(String::from)];
    rows.extend(sites.map(|(name, health)| site_row(name, health, now)));

    let widths = column_widths(&rows);
    rows.iter().map(|row| render_row(row, &widths) + "\n").collect()
}

fn site_row(name: &str, health: &Health, now: Instant) -> Row {
    let last_check = health.last_check();
    let or_no_value = |value: Option<String>| value.unwrap_or_else(|| NO_VALUE.into());
    [
        name.to_owned(),
        status_label(health.status()).to_owned(),
        health.consecutive_failures().to_string(),
        or_no_value(last_check.map(|check| format!("{} ms", check.response_time.as_millis()))),
        or_no_value(last_check.map(|check| age_label(check, now))),
        or_no_value(last_check.map(detail)),
    ]
}

fn status_label(status: Status) -> &'static str {
    match status {
        Status::Pending => "PENDING",
        Status::Up => "UP",
        Status::Failing => "FAILING",
        Status::Down => "DOWN",
    }
}

fn age_label(check: &CheckResult, now: Instant) -> String {
    format!("{}s ago", now.saturating_duration_since(check.finished_at).as_secs())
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
