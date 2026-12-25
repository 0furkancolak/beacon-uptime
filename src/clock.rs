//! Wall-clock time in whole seconds. Unlike `Instant`, it keeps its meaning across restarts.

use std::fmt;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

#[cfg(test)]
mod tests;

const SECS_PER_MINUTE: u64 = 60;
const SECS_PER_HOUR: u64 = 60 * SECS_PER_MINUTE;
const SECS_PER_DAY: u64 = 24 * SECS_PER_HOUR;
const EPOCH_YEAR: u64 = 1970;
const LAST_YEAR: u64 = 9999;
const LAST_EPOCH_SECS: u64 = 253_402_300_799;

/// A moment between the years 1970 and 9999.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "u64")]
pub struct Timestamp(u64);

pub struct UtcDateTime {
    pub year: u64,
    pub month: u64,
    pub day: u64,
    pub hour: u64,
    pub minute: u64,
    pub second: u64,
}

impl Timestamp {
    pub fn now() -> Self {
        // A clock set before 1970 is shown as the epoch: a wrong clock must not stop the checks.
        let since_epoch = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
        Self::from_epoch_secs(since_epoch.as_secs())
    }

    pub fn from_epoch_secs(secs: u64) -> Self {
        Self(secs.min(LAST_EPOCH_SECS))
    }

    pub fn epoch_secs(self) -> u64 {
        self.0
    }

    pub fn days_since_epoch(self) -> u64 {
        self.0 / SECS_PER_DAY
    }

    /// Zero if `earlier` is in fact later, which happens when the system clock is set back.
    pub fn since(self, earlier: Self) -> Duration {
        Duration::from_secs(self.0.saturating_sub(earlier.0))
    }

    pub fn to_rfc3339(self) -> String {
        let UtcDateTime { year, month, day, hour, minute, second } = self.to_utc();
        format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
    }

    fn to_utc(self) -> UtcDateTime {
        let (year, month, day) = date_of(self.days_since_epoch());
        let second_of_day = self.0 % SECS_PER_DAY;
        UtcDateTime {
            year,
            month,
            day,
            hour: second_of_day / SECS_PER_HOUR,
            minute: second_of_day % SECS_PER_HOUR / SECS_PER_MINUTE,
            second: second_of_day % SECS_PER_MINUTE,
        }
    }
}

impl TryFrom<u64> for Timestamp {
    type Error = &'static str;

    fn try_from(secs: u64) -> Result<Self, Self::Error> {
        if secs <= LAST_EPOCH_SECS { Ok(Self(secs)) } else { Err("timestamp out of range") }
    }
}

impl fmt::Display for Timestamp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let UtcDateTime { year, month, day, hour, minute, second } = self.to_utc();
        write!(f, "{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02} UTC")
    }
}

impl UtcDateTime {
    /// `None` if a field is out of range.
    pub fn to_timestamp(&self) -> Option<Timestamp> {
        let is_valid = (EPOCH_YEAR..=LAST_YEAR).contains(&self.year)
            && (1..=12).contains(&self.month)
            && (1..=days_in_month(self.year, self.month)).contains(&self.day)
            && self.hour < 24
            && self.minute < 60
            && self.second < 60;
        if !is_valid {
            return None;
        }
        let days_before_year: u64 = (EPOCH_YEAR..self.year).map(days_in_year).sum();
        let days_before_month: u64 = (1..self.month).map(|month| days_in_month(self.year, month)).sum();
        let days = days_before_year + days_before_month + self.day - 1;
        let second_of_day = self.hour * SECS_PER_HOUR + self.minute * SECS_PER_MINUTE + self.second;
        Some(Timestamp(days * SECS_PER_DAY + second_of_day))
    }
}

fn date_of(days_since_epoch: u64) -> (u64, u64, u64) {
    let mut remaining_days = days_since_epoch;
    let mut year = EPOCH_YEAR;
    while remaining_days >= days_in_year(year) {
        remaining_days -= days_in_year(year);
        year += 1;
    }
    let mut month = 1;
    while remaining_days >= days_in_month(year, month) {
        remaining_days -= days_in_month(year, month);
        month += 1;
    }
    (year, month, remaining_days + 1)
}

fn days_in_year(year: u64) -> u64 {
    if is_leap_year(year) { 366 } else { 365 }
}

fn days_in_month(year: u64, month: u64) -> u64 {
    match month {
        2 if is_leap_year(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

fn is_leap_year(year: u64) -> bool {
    year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400))
}
