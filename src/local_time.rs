//! Wall-clock times of the user, given as a fixed distance from UTC.
//!
//! A time zone database would be a large dependency; the price is that daylight saving is not followed.

use std::str::FromStr;

use crate::clock::{Timestamp, UtcDateTime};

#[cfg(test)]
mod tests;

const SECS_PER_MINUTE: u64 = 60;
const SECS_PER_HOUR: u64 = 60 * SECS_PER_MINUTE;
const SECS_PER_DAY: u64 = 24 * SECS_PER_HOUR;
const MAX_OFFSET_HOURS: u64 = 14;
const DAYS_PER_WEEK: u64 = 7;
/// 1 January 1970 was a Thursday, and `Weekday::ALL` starts on Monday.
const WEEKDAY_OF_EPOCH: u64 = 3;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct UtcOffset {
    secs: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Weekday {
    Monday,
    Tuesday,
    Wednesday,
    Thursday,
    Friday,
    Saturday,
    Sunday,
}

impl Weekday {
    pub const ALL: [Self; DAYS_PER_WEEK as usize] = [
        Self::Monday,
        Self::Tuesday,
        Self::Wednesday,
        Self::Thursday,
        Self::Friday,
        Self::Saturday,
        Self::Sunday,
    ];

    fn of_day(days_since_epoch: u64) -> Self {
        Self::ALL[((days_since_epoch + WEEKDAY_OF_EPOCH) % DAYS_PER_WEEK) as usize]
    }
}

impl FromStr for Weekday {
    type Err = &'static str;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        match text {
            "monday" => Ok(Self::Monday),
            "tuesday" => Ok(Self::Tuesday),
            "wednesday" => Ok(Self::Wednesday),
            "thursday" => Ok(Self::Thursday),
            "friday" => Ok(Self::Friday),
            "saturday" => Ok(Self::Saturday),
            "sunday" => Ok(Self::Sunday),
            _ => Err("must be a lower-case English day name such as \"monday\""),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TimeOfDay {
    secs: u64,
}

impl FromStr for TimeOfDay {
    type Err = &'static str;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let (hour, minute) = parse_hour_and_minute(text).ok_or("must look like \"02:30\"")?;
        if hour > 23 {
            return Err("must look like \"02:30\"");
        }
        Ok(Self { secs: hour * SECS_PER_HOUR + minute * SECS_PER_MINUTE })
    }
}

/// A day and a time of day as seen by the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalTime {
    days_since_epoch: u64,
    pub time: TimeOfDay,
}

impl LocalTime {
    pub fn weekday(&self) -> Weekday {
        Weekday::of_day(self.days_since_epoch)
    }

    pub fn day_before(&self) -> Self {
        Self { days_since_epoch: self.days_since_epoch.saturating_sub(1), time: self.time }
    }

    pub fn at(self, time: TimeOfDay) -> Self {
        Self { time, ..self }
    }
}

impl UtcOffset {
    pub fn local_time(self, moment: Timestamp) -> LocalTime {
        let secs = moment.epoch_secs().saturating_add_signed(self.secs);
        LocalTime { days_since_epoch: secs / SECS_PER_DAY, time: TimeOfDay { secs: secs % SECS_PER_DAY } }
    }

    pub fn timestamp(self, local: LocalTime) -> Timestamp {
        let secs = local.days_since_epoch * SECS_PER_DAY + local.time.secs;
        Timestamp::from_epoch_secs(secs.saturating_add_signed(-self.secs))
    }

    /// Reads a local date and time such as `2026-12-25 02:30`.
    pub fn parse_timestamp(self, text: &str) -> Result<Timestamp, &'static str> {
        self.try_parse_timestamp(text).ok_or("must look like \"2026-12-25 02:30\"")
    }

    fn try_parse_timestamp(self, text: &str) -> Option<Timestamp> {
        let (date, time) = text.split_once(' ')?;
        let mut parts = date.split('-');
        let (year, month, day) = (parts.next()?, parts.next()?, parts.next()?);
        if parts.next().is_some() {
            return None;
        }
        let (hour, minute) = parse_hour_and_minute(time)?;
        let date_time = UtcDateTime {
            year: parse_digits(year, 4)?,
            month: parse_digits(month, 2)?,
            day: parse_digits(day, 2)?,
            hour,
            minute,
            second: 0,
        };
        let as_if_utc = date_time.to_timestamp()?.epoch_secs();
        Some(Timestamp::from_epoch_secs(as_if_utc.saturating_add_signed(-self.secs)))
    }
}

impl FromStr for UtcOffset {
    type Err = &'static str;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        const EXPLANATION: &str = "must look like \"+03:00\" and be at most 14 hours";
        let (sign, distance) = match (text.strip_prefix('+'), text.strip_prefix('-')) {
            (Some(distance), _) => (1, distance),
            (_, Some(distance)) => (-1, distance),
            _ => return Err(EXPLANATION),
        };
        let (hours, minutes) = parse_hour_and_minute(distance).ok_or(EXPLANATION)?;
        let secs = hours * SECS_PER_HOUR + minutes * SECS_PER_MINUTE;
        if secs > MAX_OFFSET_HOURS * SECS_PER_HOUR {
            return Err(EXPLANATION);
        }
        Ok(Self { secs: sign * secs.cast_signed() })
    }
}

fn parse_hour_and_minute(text: &str) -> Option<(u64, u64)> {
    let (hour, minute) = text.split_once(':')?;
    let minute = parse_digits(minute, 2).filter(|minute| *minute < 60)?;
    Some((parse_digits(hour, 2)?, minute))
}

fn parse_digits(text: &str, length: usize) -> Option<u64> {
    let is_well_formed = text.len() == length && text.bytes().all(|byte| byte.is_ascii_digit());
    is_well_formed.then(|| text.parse().ok())?
}
