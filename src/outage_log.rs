//! The most recent finished outages of a site.

use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

use crate::clock::Timestamp;

#[cfg(test)]
mod tests;

const CAPACITY: usize = 100;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FinishedOutage {
    pub since: Timestamp,
    pub until: Timestamp,
    pub reason: String,
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct OutageLog {
    outages: VecDeque<FinishedOutage>,
}

impl OutageLog {
    pub fn add(&mut self, outage: FinishedOutage) {
        if self.outages.len() >= CAPACITY {
            self.outages.pop_front();
        }
        self.outages.push_back(outage);
    }

    pub fn newest_first(&self) -> impl Iterator<Item = &FinishedOutage> {
        self.outages.iter().rev()
    }
}
