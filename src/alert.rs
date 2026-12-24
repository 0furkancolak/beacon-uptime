//! Texts of the Telegram notifications.

use std::time::Duration;

use crate::config::Site;
use crate::health::Transition;

#[cfg(test)]
mod tests;

const SECS_PER_MINUTE: u64 = 60;
const SECS_PER_HOUR: u64 = 60 * SECS_PER_MINUTE;

pub fn message(site: &Site, transition: &Transition) -> String {
    let Site { name, url, .. } = site;
    match transition {
        Transition::WentDown { failures, reason } => {
            format!("🔴 DOWN: {name}\n{url}\n{reason} ({failures} consecutive failures)")
        }
        Transition::Recovered { downtime } => {
            format!("🟢 UP: {name}\n{url}\nRecovered after {}", format_duration(*downtime))
        }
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
