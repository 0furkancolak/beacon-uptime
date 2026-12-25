//! Checks a single site.

use std::time::{Duration, Instant};

use crate::clock::Timestamp;
use crate::config::{Site, Target};

mod dns;
mod http;
mod tcp;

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

/// May hold secrets, so it deliberately has no `Debug`.
pub enum Probe {
    Http(Box<http::HttpProbe>),
    Tcp(tcp::TcpProbe),
    Dns(dns::DnsProbe),
}

impl Probe {
    /// Reads the secrets of the site from the environment.
    pub fn new(site: &Site) -> Result<Self, String> {
        match &site.target {
            Target::Http(target) => http::HttpProbe::new(target, site.timeout)
                .map(|probe| Self::Http(Box::new(probe)))
                .map_err(|reason| format!("site {}: {reason}", site.name)),
            Target::Tcp { host, port } => Ok(Self::Tcp(tcp::TcpProbe::new(host, *port, site.timeout))),
            Target::Dns { host, expected_ip } => {
                Ok(Self::Dns(dns::DnsProbe::new(host, *expected_ip, site.timeout)))
            }
        }
    }

    pub fn check(&self) -> CheckResult {
        let started_at = Instant::now();
        let verdict = match self {
            Self::Http(probe) => probe.check(),
            Self::Tcp(probe) => probe.check(),
            Self::Dns(probe) => probe.check(),
        };
        let outcome = match verdict {
            Ok(()) => Outcome::Passed,
            Err(reason) => Outcome::Failed { reason },
        };
        CheckResult { outcome, response_time: started_at.elapsed(), finished_at: Timestamp::now() }
    }
}
