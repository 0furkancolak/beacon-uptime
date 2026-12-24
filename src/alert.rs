//! Texts of the Telegram notifications.

use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::clock::Timestamp;
use crate::config::Site;
use crate::health::Transition;

#[cfg(test)]
mod tests;

const SECS_PER_MINUTE: u64 = 60;
const SECS_PER_HOUR: u64 = 60 * SECS_PER_MINUTE;
const SECS_PER_DAY: u64 = 24 * SECS_PER_HOUR;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Notification {
    /// Names the event in the log, for example "DOWN shop".
    pub summary: String,
    pub text: String,
}

pub fn for_transition(site: &Site, transition: &Transition) -> Notification {
    let Site { name, url, .. } = site;
    match transition {
        Transition::WentDown { failures, reason, since } => Notification {
            summary: format!("DOWN {name}"),
            text: format!(
                "🔴 DOWN: {name}\n{url}\n{reason} ({})\nFailing since {since}",
                format_failures(*failures)
            ),
        },
        Transition::Recovered { since, at } => Notification {
            summary: format!("UP {name}"),
            text: format!(
                "🟢 UP: {name}\n{url}\nRecovered at {at}\nDowntime: {}",
                format_duration(at.since(*since))
            ),
        },
    }
}

pub fn for_certificate(site: &Site, expires_at: Timestamp, now: Timestamp) -> Notification {
    let Site { name, url, .. } = site;
    Notification {
        summary: format!("CERTIFICATE {name}"),
        text: format!(
            "🟡 CERTIFICATE: {name}\n{url}\nExpires {}, at {expires_at}",
            format_days_left(expires_at, now)
        ),
    }
}

pub fn format_days_left(expires_at: Timestamp, now: Timestamp) -> String {
    match expires_at.since(now).as_secs() / SECS_PER_DAY {
        0 => "in less than a day".into(),
        1 => "in 1 day".into(),
        days => format!("in {days} days"),
    }
}

fn format_failures(count: u64) -> String {
    match count {
        1 => "1 failure".into(),
        _ => format!("{count} consecutive failures"),
    }
}

fn format_duration(duration: Duration) -> String {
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
