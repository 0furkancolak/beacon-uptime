//! Check results of the last 24 hours, summed up per quarter of an hour to keep them small.

use std::collections::VecDeque;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::clock::Timestamp;
use crate::probe::{CheckResult, Outcome};

#[cfg(test)]
mod tests;

const WINDOW: Duration = Duration::from_secs(24 * 60 * 60);
const BUCKET_SECS: u64 = 15 * 60;

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct History {
    buckets: VecDeque<Bucket>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Bucket {
    start: Timestamp,
    checks: u64,
    passed: u64,
    passed_total_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Statistics {
    pub checks: u64,
    pub passed: u64,
    /// Failed checks are left out: their duration is mostly the timeout.
    pub average_response: Option<Duration>,
}

impl History {
    pub fn record(&mut self, result: &CheckResult) {
        let now = result.finished_at;
        self.buckets.retain(|bucket| is_in_window(bucket, now));

        let bucket = self.bucket_at(now);
        bucket.checks = bucket.checks.saturating_add(1);
        if result.outcome == Outcome::Passed {
            let response_ms = u64::try_from(result.response_time.as_millis()).unwrap_or(u64::MAX);
            bucket.passed = bucket.passed.saturating_add(1);
            bucket.passed_total_ms = bucket.passed_total_ms.saturating_add(response_ms);
        }
    }

    pub fn statistics(&self, now: Timestamp) -> Statistics {
        let recent = || self.buckets.iter().filter(|bucket| is_in_window(bucket, now));
        let sum = |field: fn(&Bucket) -> u64| recent().map(field).fold(0, u64::saturating_add);
        let passed = sum(|bucket| bucket.passed);
        let total_ms = sum(|bucket| bucket.passed_total_ms);
        Statistics {
            checks: sum(|bucket| bucket.checks),
            passed,
            average_response: total_ms.checked_div(passed).map(Duration::from_millis),
        }
    }

    fn bucket_at(&mut self, now: Timestamp) -> &mut Bucket {
        let start = Timestamp::from_epoch_secs(now.epoch_secs() / BUCKET_SECS * BUCKET_SECS);
        let index = self.buckets.iter().position(|bucket| bucket.start == start).unwrap_or_else(|| {
            self.buckets.push_back(Bucket { start, checks: 0, passed: 0, passed_total_ms: 0 });
            self.buckets.len() - 1
        });
        &mut self.buckets[index]
    }
}

/// Buckets from the future exist only after the system clock was set back, and are not trusted.
fn is_in_window(bucket: &Bucket, now: Timestamp) -> bool {
    bucket.start <= now && now.since(bucket.start) < WINDOW
}

impl Statistics {
    pub fn uptime_percent(&self) -> Option<f64> {
        uptime_percent(self.passed, self.checks)
    }
}

/// Rounded down to two decimals, so that a single failure never shows as 100%.
pub fn uptime_percent(passed: u64, checks: u64) -> Option<f64> {
    let hundredths = (u128::from(passed) * 10_000).checked_div(u128::from(checks))?;
    Some(hundredths as f64 / 100.0)
}
