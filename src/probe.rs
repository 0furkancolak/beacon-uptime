//! Checks a single site.

use std::io::Read;
use std::time::{Duration, Instant};

use ureq::http::Response;
use ureq::{Agent, Body};

use crate::clock::Timestamp;
use crate::config::Site;
use crate::http;

/// Only this much of a response is searched for the expected text.
const MAX_SEARCHED_BYTES: u64 = 1024 * 1024;

#[derive(Debug, Clone)]
pub struct CheckResult {
    pub outcome: Outcome,
    pub response_time: Duration,
    pub finished_at: Timestamp,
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
        CheckResult { outcome, response_time: started_at.elapsed(), finished_at: Timestamp::now() }
    }

    /// Time to sleep so that checks start once per interval no matter how long each one takes.
    pub fn pause_after(&self, result: &CheckResult) -> Duration {
        self.site.interval.saturating_sub(result.response_time)
    }

    fn request(&self) -> Outcome {
        let result = self.agent.get(&self.site.url).call();
        let verdict = result
            .map_err(|error| http::describe_error(&error))
            .and_then(|response| self.check_status(&response).and_then(|()| self.check_text(response)));
        match verdict {
            Ok(()) => Outcome::Passed,
            Err(reason) => Outcome::Failed { reason },
        }
    }

    fn check_status(&self, response: &Response<Body>) -> Result<(), String> {
        let expected = self.site.expected_status;
        match response.status().as_u16() {
            status if u64::from(status) == expected => Ok(()),
            status => Err(format!("HTTP {status}, expected {expected}")),
        }
    }

    /// Reads the body only when there is a text to look for.
    fn check_text(&self, response: Response<Body>) -> Result<(), String> {
        let Some(expected) = &self.site.expected_text else {
            return Ok(());
        };
        let mut body = Vec::new();
        response
            .into_body()
            .into_reader()
            .take(MAX_SEARCHED_BYTES)
            .read_to_end(&mut body)
            .map_err(|error| http::describe_error(&error.into()))?;
        if contains(&body, expected.as_bytes()) {
            return Ok(());
        }
        Err("expected text not found".into())
    }
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|window| window == needle)
}
