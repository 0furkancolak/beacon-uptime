//! Decides when a site that still answers has become too slow.

use std::time::Duration;

use crate::clock::Timestamp;
use crate::probe::{CheckResult, Outcome};

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlownessRule {
    pub limit: Duration,
    /// How many checks in a row it takes to change between slow and normal.
    pub threshold: u64,
}

#[derive(Debug, PartialEq, Eq)]
pub enum SlownessChange {
    BecameSlow { response_time: Duration, limit: Duration, checks: u64 },
    BecameNormal { response_time: Duration, since: Timestamp, at: Timestamp },
}

pub struct Slowness {
    rule: Option<SlownessRule>,
    slow_since: Option<Timestamp>,
    /// Checks in a row that disagree with the current state, and when the first of them ended.
    disagreeing: u64,
    disagreeing_since: Option<Timestamp>,
}

impl Slowness {
    /// Continues with a slow period from the last run, if there was one.
    pub fn new(rule: Option<SlownessRule>, slow_since: Option<Timestamp>) -> Self {
        let slow_since = slow_since.filter(|_| rule.is_some());
        Self { rule, slow_since, disagreeing: 0, disagreeing_since: None }
    }

    pub fn slow_since(&self) -> Option<Timestamp> {
        self.slow_since
    }

    /// Failed checks say nothing about the speed; they only interrupt a series.
    pub fn record(&mut self, result: &CheckResult) -> Option<SlownessChange> {
        let SlownessRule { limit, threshold } = self.rule?;
        let is_slow = result.response_time > limit;
        if result.outcome != Outcome::Passed || is_slow == self.slow_since.is_some() {
            self.disagreeing = 0;
            self.disagreeing_since = None;
            return None;
        }

        self.disagreeing += 1;
        let first_at = *self.disagreeing_since.get_or_insert(result.finished_at);
        if self.disagreeing < threshold {
            return None;
        }
        let checks = std::mem::take(&mut self.disagreeing);
        self.disagreeing_since = None;
        let response_time = result.response_time;
        match self.slow_since.take() {
            Some(since) => {
                Some(SlownessChange::BecameNormal { response_time, since, at: result.finished_at })
            }
            None => {
                self.slow_since = Some(first_at);
                Some(SlownessChange::BecameSlow { response_time, limit, checks })
            }
        }
    }
}
