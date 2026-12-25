//! Check results of the last 30 days, summed up per UTC day.

use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

use crate::clock::Timestamp;
use crate::history::uptime_percent;
use crate::probe::{CheckResult, Outcome};

#[cfg(test)]
mod tests;

pub const WEEK_DAYS: u64 = 7;
pub const MONTH_DAYS: u64 = 30;

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct DailyHistory {
    days: VecDeque<Day>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Day {
    days_since_epoch: u64,
    checks: u64,
    passed: u64,
}

impl Day {
    /// Days from the future exist only after the system clock was set back, and are not trusted.
    fn is_among_last(&self, count: u64, today: u64) -> bool {
        today.checked_sub(self.days_since_epoch).is_some_and(|age| age < count)
    }
}

impl DailyHistory {
    pub fn record(&mut self, result: &CheckResult) {
        let today = result.finished_at.days_since_epoch();
        self.days.retain(|day| day.is_among_last(MONTH_DAYS, today));

        let index = self.days.iter().position(|day| day.days_since_epoch == today).unwrap_or_else(|| {
            self.days.push_back(Day { days_since_epoch: today, checks: 0, passed: 0 });
            self.days.len() - 1
        });
        let day = &mut self.days[index];
        day.checks = day.checks.saturating_add(1);
        if result.outcome == Outcome::Passed {
            day.passed = day.passed.saturating_add(1);
        }
    }

    /// Covers today and the days before it, `day_count` in total. `None` without any check.
    pub fn uptime_percent(&self, day_count: u64, now: Timestamp) -> Option<f64> {
        let today = now.days_since_epoch();
        let recent = || self.days.iter().filter(|day| day.is_among_last(day_count, today));
        let passed = recent().map(|day| day.passed).fold(0, u64::saturating_add);
        let checks = recent().map(|day| day.checks).fold(0, u64::saturating_add);
        uptime_percent(passed, checks)
    }
}
