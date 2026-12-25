//! What notifications say.

use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::clock::Timestamp;
use crate::config::Site;
use crate::health::{Outage, Transition};
use crate::slowness::SlownessChange;

#[cfg(test)]
mod tests;

const SECS_PER_MINUTE: u64 = 60;
const SECS_PER_HOUR: u64 = 60 * SECS_PER_MINUTE;
const SECS_PER_DAY: u64 = 24 * SECS_PER_HOUR;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Down,
    Up,
    Reminder,
    Slow,
    NormalSpeed,
    Certificate,
    Summary,
    Test,
    /// Only found in state files of older versions, which did not store the kind.
    #[default]
    Unknown,
}

impl Kind {
    pub fn headline(self) -> &'static str {
        match self {
            Self::Down => "DOWN",
            Self::Up => "UP",
            Self::Reminder => "STILL DOWN",
            Self::Slow => "SLOW",
            Self::NormalSpeed => "NORMAL SPEED",
            Self::Certificate => "CERTIFICATE",
            Self::Summary => "SUMMARY",
            Self::Test => "TEST",
            Self::Unknown => "NOTIFICATION",
        }
    }

    pub fn symbol(self) -> &'static str {
        match self {
            Self::Down | Self::Reminder => "🔴",
            Self::Up | Self::NormalSpeed => "🟢",
            Self::Slow | Self::Certificate => "🟡",
            Self::Summary | Self::Test | Self::Unknown => "🔔",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Notification {
    #[serde(default)]
    pub kind: Kind,
    #[serde(default)]
    pub sites: Vec<String>,
    /// Names the event in the log, for example "DOWN shop".
    pub summary: String,
    pub text: String,
    /// The site and the most important fact, for a line in a list.
    #[serde(default)]
    pub short: String,
}

impl Notification {
    fn about(site: &Site, kind: Kind, fact: &str, facts: &[String]) -> Self {
        let headline = kind.headline();
        let label = site.label();
        let address = site.address();
        let lines: Vec<String> = facts.iter().map(|fact| format!("\n{fact}")).collect();
        Self {
            kind,
            sites: vec![site.name.clone()],
            summary: format!("{headline} {label}"),
            text: format!("{} {headline}: {label}\n{address}{}", kind.symbol(), lines.concat()),
            short: format!("{label}: {fact}"),
        }
    }
}

pub fn for_transition(site: &Site, transition: &Transition) -> Notification {
    match transition {
        Transition::WentDown { failures, reason, since } => {
            let facts =
                [format!("{reason} ({})", format_failures(*failures)), format!("Failing since {since}")];
            Notification::about(site, Kind::Down, reason, &facts)
        }
        Transition::Recovered { since, at } => {
            let downtime = format!("Downtime: {}", format_duration(at.since(*since)));
            let facts = [format!("Recovered at {at}"), downtime.clone()];
            Notification::about(site, Kind::Up, &downtime, &facts)
        }
    }
}

pub fn for_reminder(site: &Site, outage: &Outage, now: Timestamp) -> Notification {
    let duration = format!("Down for {}", format_duration(now.since(outage.since)));
    let facts = [outage.reason.clone(), format!("{duration}, since {}", outage.since)];
    Notification::about(site, Kind::Reminder, &duration, &facts)
}

pub fn for_slowness(site: &Site, change: &SlownessChange) -> Notification {
    match change {
        SlownessChange::BecameSlow { response_time, limit, checks } => {
            let took = format!("{} ms, limit {} ms", response_time.as_millis(), limit.as_millis());
            let facts = [format!("Answered in {took} ({})", format_slow_checks(*checks))];
            Notification::about(site, Kind::Slow, &took, &facts)
        }
        SlownessChange::BecameNormal { response_time, since, at } => {
            let took = format!("{} ms", response_time.as_millis());
            let duration = format_duration(at.since(*since));
            let facts = [format!("Answered in {took}"), format!("Was slow for {duration}")];
            Notification::about(site, Kind::NormalSpeed, &took, &facts)
        }
    }
}

pub fn for_certificate(site: &Site, expires_at: Timestamp, now: Timestamp) -> Notification {
    let expiry = format!("Expires {}, at {expires_at}", format_days_left(expires_at, now));
    Notification::about(site, Kind::Certificate, &expiry, std::slice::from_ref(&expiry))
}

pub fn for_test(now: Timestamp) -> Notification {
    Notification {
        kind: Kind::Test,
        sites: Vec::new(),
        short: String::new(),
        summary: "TEST".into(),
        text: format!("🔔 TEST: beacon-uptime can reach this channel.\nSent at {now}"),
    }
}

pub fn format_days_left(expires_at: Timestamp, now: Timestamp) -> String {
    match expires_at.since(now).as_secs() / SECS_PER_DAY {
        0 => "in less than a day".into(),
        1 => "in 1 day".into(),
        days => format!("in {days} days"),
    }
}

fn format_slow_checks(count: u64) -> String {
    match count {
        1 => "1 slow check".into(),
        _ => format!("{count} slow checks in a row"),
    }
}

fn format_failures(count: u64) -> String {
    match count {
        1 => "1 failure".into(),
        _ => format!("{count} consecutive failures"),
    }
}

pub fn format_duration(duration: Duration) -> String {
    let total_secs = duration.as_secs();
    let hours = total_secs / SECS_PER_HOUR;
    let minutes = total_secs % SECS_PER_HOUR / SECS_PER_MINUTE;
    let seconds = total_secs % SECS_PER_MINUTE;
    match (hours, minutes) {
        (0, 0) => format!("{seconds}s"),
        (0, _) => format!("{minutes}m {seconds}s"),
        _ => format!("{hours}h {minutes}m"),
    }
}
