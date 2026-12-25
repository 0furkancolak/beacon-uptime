//! Turns a stream of check results into up and down decisions.

use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::clock::Timestamp;
use crate::probe::{CheckResult, Outcome};

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Pending,
    Up,
    /// Failing, but not often enough in a row to count as down.
    Failing,
    Down,
}

impl Status {
    pub fn name(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Up => "up",
            Self::Failing => "failing",
            Self::Down => "down",
        }
    }
}

/// A change worth notifying about.
#[derive(Debug, PartialEq, Eq)]
pub enum Transition {
    WentDown { failures: u64, reason: String, since: Timestamp },
    Recovered { since: Timestamp, at: Timestamp },
}

/// An outage that was already reported.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Outage {
    pub since: Timestamp,
    pub consecutive_failures: u64,
    /// Empty if an older version stored the outage.
    #[serde(default)]
    pub reason: String,
    /// When people last heard about this outage.
    #[serde(default)]
    pub notified_at: Option<Timestamp>,
}

pub struct Health {
    failure_threshold: u64,
    consecutive_failures: u64,
    first_failure_at: Option<Timestamp>,
    outage_reason: String,
    notified_at: Option<Timestamp>,
    status: Status,
    last_check: Option<CheckResult>,
}

impl Health {
    /// Continues with an outage from the last run, if there was one.
    pub fn new(failure_threshold: u64, outage: Option<Outage>) -> Self {
        Self {
            failure_threshold,
            consecutive_failures: outage.as_ref().map_or(0, |outage| outage.consecutive_failures),
            first_failure_at: outage.as_ref().map(|outage| outage.since),
            status: if outage.is_some() { Status::Down } else { Status::Pending },
            notified_at: outage.as_ref().and_then(|outage| outage.notified_at),
            outage_reason: outage.map(|outage| outage.reason).unwrap_or_default(),
            last_check: None,
        }
    }

    pub fn outage(&self) -> Option<Outage> {
        let since = self.first_failure_at.filter(|_| self.status == Status::Down)?;
        let reason = self.outage_reason.clone();
        let notified_at = self.notified_at;
        Some(Outage { since, consecutive_failures: self.consecutive_failures, reason, notified_at })
    }

    /// Returns the outage once per `interval` as long as it lasts.
    pub fn outage_to_repeat(&mut self, interval: Duration, now: Timestamp) -> Option<Outage> {
        let outage = self.outage()?;
        if now.since(outage.notified_at.unwrap_or(outage.since)) < interval {
            return None;
        }
        self.notified_at = Some(now);
        Some(outage)
    }

    /// Keeps a result for display that must not change the status.
    pub fn observe(&mut self, result: CheckResult) {
        self.last_check = Some(result);
    }

    pub fn status(&self) -> Status {
        self.status
    }

    pub fn consecutive_failures(&self) -> u64 {
        self.consecutive_failures
    }

    pub fn last_check(&self) -> Option<&CheckResult> {
        self.last_check.as_ref()
    }

    pub fn record(&mut self, result: CheckResult) -> Option<Transition> {
        let transition = match &result.outcome {
            Outcome::Passed => self.record_success(result.finished_at),
            Outcome::Failed { reason } => self.record_failure(reason, result.finished_at),
        };
        self.last_check = Some(result);
        transition
    }

    fn record_success(&mut self, now: Timestamp) -> Option<Transition> {
        let was_down = self.status == Status::Down;
        let first_failure_at = self.first_failure_at.take();
        self.status = Status::Up;
        self.consecutive_failures = 0;

        let since = first_failure_at?;
        was_down.then_some(Transition::Recovered { since, at: now })
    }

    fn record_failure(&mut self, reason: &str, now: Timestamp) -> Option<Transition> {
        self.consecutive_failures = self.consecutive_failures.saturating_add(1);
        let since = *self.first_failure_at.get_or_insert(now);
        if self.status == Status::Down {
            return None;
        }
        if self.consecutive_failures < self.failure_threshold {
            self.status = Status::Failing;
            return None;
        }
        self.status = Status::Down;
        self.outage_reason = reason.to_owned();
        self.notified_at = Some(now);
        Some(Transition::WentDown { failures: self.consecutive_failures, reason: reason.to_owned(), since })
    }
}
