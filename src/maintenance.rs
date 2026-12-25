//! Announced periods in which failures of a site are expected.

use crate::clock::Timestamp;
use crate::local_time::{TimeOfDay, UtcOffset, Weekday};

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Maintenance {
    Once {
        start: Timestamp,
        end: Timestamp,
    },
    /// Lasts past midnight if `end` is earlier than `start`.
    Daily {
        start: TimeOfDay,
        end: TimeOfDay,
        /// The days on which it starts.
        days: Vec<Weekday>,
        utc_offset: UtcOffset,
    },
}

impl Maintenance {
    pub fn covers(&self, moment: Timestamp) -> bool {
        match self {
            Self::Once { start, end } => (*start..*end).contains(&moment),
            Self::Daily { start, end, days, utc_offset } => {
                let now = utc_offset.local_time(moment);
                let starts_today = days.contains(&now.weekday());
                let started_yesterday = days.contains(&now.day_before().weekday());
                if start < end {
                    starts_today && (*start..*end).contains(&now.time)
                } else {
                    (starts_today && now.time >= *start) || (started_yesterday && now.time < *end)
                }
            }
        }
    }
}
