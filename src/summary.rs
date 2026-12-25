//! The daily or weekly message about how the sites did.

use std::time::Duration;

use crate::alert::{Kind, Notification, format_duration};
use crate::clock::Timestamp;
use crate::local_time::{TimeOfDay, UtcOffset, Weekday};
use crate::overview::{Overview, SiteOverview, format_percent};

#[cfg(test)]
mod tests;

const DAY: Duration = Duration::from_secs(24 * 60 * 60);
const DAYS_PER_WEEK: u32 = 7;
const MAX_LISTED_SITES: usize = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Period {
    Day,
    /// Ends on this day of the week.
    Week(Weekday),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SummarySchedule {
    pub period: Period,
    pub at: TimeOfDay,
    pub utc_offset: UtcOffset,
    /// Indices into `Config::channels`.
    pub channel_indices: Vec<usize>,
}

impl SummarySchedule {
    /// A summary that was missed while the program was off is sent once, not once per missed period.
    pub fn is_due(&self, last_sent_at: Timestamp, now: Timestamp) -> bool {
        self.latest_planned(now) > last_sent_at
    }

    fn latest_planned(&self, now: Timestamp) -> Timestamp {
        let mut planned = self.utc_offset.local_time(now).at(self.at);
        for _ in 0..=DAYS_PER_WEEK {
            let is_right_day = match self.period {
                Period::Day => true,
                Period::Week(weekday) => planned.weekday() == weekday,
            };
            if is_right_day && self.utc_offset.timestamp(planned) <= now {
                break;
            }
            planned = planned.day_before();
        }
        self.utc_offset.timestamp(planned)
    }
}

impl Period {
    fn duration(self) -> Duration {
        match self {
            Self::Day => DAY,
            Self::Week(_) => DAY * DAYS_PER_WEEK,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Day => "last 24 hours",
            Self::Week(_) => "last 7 days",
        }
    }

    fn uptime(self, site: &SiteOverview) -> Option<f64> {
        match self {
            Self::Day => site.uptime_24h,
            Self::Week(_) => site.uptime_7d,
        }
    }
}

/// Lists the sites with the lowest uptime first.
pub fn create(period: Period, overview: &Overview) -> Notification {
    let mut sites: Vec<&SiteOverview> = overview.sites.iter().collect();
    let sort_key = |site: &SiteOverview| period.uptime(site).unwrap_or(f64::INFINITY);
    sites.sort_by(|first, second| sort_key(first).total_cmp(&sort_key(second)));

    let down = sites.iter().filter(|site| site.status == "down").count();
    let headline = format!("SUMMARY: {}", period.name());
    let mut lines = vec![
        format!("{} {headline}", Kind::Summary.symbol()),
        format!("{} site(s), {down} down now", sites.len()),
    ];
    lines.extend(sites.iter().take(MAX_LISTED_SITES).map(|site| site_line(period, site, overview)));
    if sites.len() > MAX_LISTED_SITES {
        lines.push(format!("and {} more", sites.len() - MAX_LISTED_SITES));
    }
    Notification {
        kind: Kind::Summary,
        sites: Vec::new(),
        summary: "SUMMARY".into(),
        text: lines.join("\n"),
        short: headline,
    }
}

fn site_line(period: Period, site: &SiteOverview, overview: &Overview) -> String {
    let start =
        Timestamp::from_epoch_secs(overview.at.epoch_secs().saturating_sub(period.duration().as_secs()));
    // Only the part of an outage inside the period counts.
    let downtimes: Vec<Duration> = overview
        .outages
        .iter()
        .filter(|outage| outage.site == site.label)
        .map(|outage| outage.until.unwrap_or(overview.at).since(outage.since.max(start)))
        .filter(|downtime| !downtime.is_zero())
        .collect();
    let uptime = format_percent(period.uptime(site));
    match downtimes.len() {
        0 => format!("{}: {uptime}", site.label),
        count => {
            let total = format_duration(downtimes.iter().sum());
            format!("{}: {uptime}, {count} outage(s), {total} down", site.label)
        }
    }
}
