//! Checks a single site.

use std::time::{Duration, Instant};

use ureq::Agent;

use crate::config::Site;
use crate::http;

#[derive(Debug, Clone)]
pub struct CheckResult {
    pub outcome: Outcome,
    pub response_time: Duration,
    pub finished_at: Instant,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Passed,
    Failed { reason: String },
}

pub struct Probe {
    agent: Agent,
    site: Site,
}

impl Probe {
    pub fn new(site: Site) -> Self {
        Self { agent: http::new_agent(site.timeout), site }
    }

    pub fn check(&self) -> CheckResult {
        let started_at = Instant::now();
        let outcome = self.request();
        let finished_at = Instant::now();
        CheckResult { outcome, response_time: finished_at - started_at, finished_at }
    }

    /// Time to sleep so that checks start once per interval no matter how long each one takes.
    pub fn pause_after(&self, result: &CheckResult) -> Duration {
        self.site.interval.saturating_sub(result.response_time)
    }

    fn request(&self) -> Outcome {
        let expected = self.site.expected_status;
        match self.agent.get(&self.site.url).call() {
            Ok(response) => match response.status().as_u16() {
                status if u64::from(status) == expected => Outcome::Passed,
                status => Outcome::Failed { reason: format!("HTTP {status}, expected {expected}") },
            },
            Err(error) => Outcome::Failed { reason: http::describe_error(&error) },
        }
    }
}
