//! Tells an outage of a site from a missing network connection of this computer.

use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use crate::network;

#[cfg(test)]
mod tests;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(3);
/// Sites that fail together share one answer instead of all asking the same hosts.
const ANSWER_LIFETIME: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Network {
    Available,
    Unavailable,
}

pub struct Connectivity {
    hosts: Vec<(String, u16)>,
    last_answer: Mutex<Option<(Instant, Network)>>,
}

impl Connectivity {
    pub fn new(hosts: Vec<(String, u16)>) -> Self {
        Self { hosts, last_answer: Mutex::new(None) }
    }

    /// The network counts as available if one of the hosts can be reached, or if there is none to ask.
    pub fn network(&self) -> Network {
        // Held while connecting, so that the other sites wait for the answer.
        let mut last_answer = self.last_answer.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, network)) = last_answer.filter(|(at, _)| at.elapsed() < ANSWER_LIFETIME) {
            return network;
        }
        let can_connect =
            |(host, port): &(String, u16)| network::connect(host, *port, CONNECT_TIMEOUT).is_ok();
        let network = if self.hosts.is_empty() || self.hosts.iter().any(can_connect) {
            Network::Available
        } else {
            Network::Unavailable
        };
        *last_answer = Some((Instant::now(), network));
        network
    }
}
