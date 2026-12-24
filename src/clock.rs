//! UTC timestamps for the output, so that a saved log tells when an outage happened.

use std::time::{SystemTime, UNIX_EPOCH};

#[cfg(test)]
mod tests;

const SECS_PER_MINUTE: u64 = 60;
const SECS_PER_HOUR: u64 = 60 * SECS_PER_MINUTE;
const SECS_PER_DAY: u64 = 24 * SECS_PER_HOUR;
const EPOCH_YEAR: u64 = 1970;

pub fn utc_now() -> String {
    // A clock set before 1970 is shown as the epoch: a wrong timestamp must not stop the checks.
    let since_epoch = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    format_utc(since_epoch.as_secs())
}

fn format_utc(epoch_secs: u64) -> String {
    let (year, month, day) = date_of(epoch_secs / SECS_PER_DAY);
    let second_of_day = epoch_secs % SECS_PER_DAY;
    let hour = second_of_day / SECS_PER_HOUR;
    let minute = second_of_day % SECS_PER_HOUR / SECS_PER_MINUTE;
    let second = second_of_day % SECS_PER_MINUTE;
    format!("{year}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02} UTC")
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
