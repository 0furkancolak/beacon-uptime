//! Turns a stream of check results into up and down decisions.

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

/// A change worth notifying about.
#[derive(Debug, PartialEq, Eq)]
pub enum Transition {
    WentDown { failures: u64, reason: String, since: Timestamp },
    Recovered { since: Timestamp, at: Timestamp },
}

pub struct Health {
    failure_threshold: u64,
    consecutive_failures: u64,
    first_failure_at: Option<Timestamp>,
    status: Status,
    last_check: Option<CheckResult>,
}

impl Health {
    pub fn new(failure_threshold: u64) -> Self {
        Self {
            failure_threshold,
            consecutive_failures: 0,
            first_failure_at: None,
            status: Status::Pending,
            last_check: None,
        }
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
        self.consecutive_failures += 1;
        let since = *self.first_failure_at.get_or_insert(now);
        if self.status == Status::Down {
            return None;
        }
        if self.consecutive_failures < self.failure_threshold {
            self.status = Status::Failing;
            return None;
        }
        self.status = Status::Down;
        Some(Transition::WentDown { failures: self.consecutive_failures, reason: reason.to_owned(), since })
    }
}
