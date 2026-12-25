//! Everything known about one site, and what each new observation means.

use std::collections::VecDeque;
use std::time::Duration;

use crate::alert::{self, Notification};
use crate::clock::Timestamp;
use crate::config::{Config, Rules, Site};
use crate::connectivity::Network;
use crate::daily::DailyHistory;
use crate::health::{Health, Outage, Transition};
use crate::history::History;
use crate::outage_log::{FinishedOutage, OutageLog};
use crate::probe::{CheckResult, Outcome};
use crate::slowness::{Slowness, SlownessRule};
use crate::state::{SavedSite, SavedState};

#[cfg(test)]
mod tests;

pub struct MonitoredSite {
    pub site: Site,
    pub health: Health,
    pub slowness: Slowness,
    counting: Counting,
    reminder_interval: Option<Duration>,
    pub history: History,
    pub daily: DailyHistory,
    pub outages: OutageLog,
    pub certificate_expires_at: Option<Timestamp>,
    warned_certificates: Vec<Timestamp>,
    /// Oldest first. `None` stands for a failed check.
    recent_responses: VecDeque<Option<Duration>>,
}

const MAX_RECENT_RESPONSES: usize = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    None,
    /// The first result since the start, without an outage or a recovery.
    FirstResult,
    Status,
}

/// Whether the latest result was used to judge the site.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Counting {
    Counted,
    IgnoredInMaintenance,
    IgnoredWithoutNetwork,
}

impl MonitoredSite {
    /// Creates every configured site, with its past if the state has one.
    pub fn restore_all(config: &Config, state: &mut SavedState) -> Vec<Self> {
        let restore = |site: &Site| {
            let saved = state.take_site(&site.name, &site.address());
            Self::new(site.clone(), &config.rules, saved)
        };
        config.sites.iter().map(restore).collect()
    }

    pub fn new(site: Site, rules: &Rules, saved: Option<SavedSite>) -> Self {
        let saved = saved.unwrap_or_else(|| SavedSite {
            name: site.name.clone(),
            url: site.address(),
            outage: None,
            history: History::default(),
            daily: DailyHistory::default(),
            outages: OutageLog::default(),
            slow_since: None,
            warned_certificates: Vec::new(),
        });
        let threshold = rules.slow_threshold;
        let slowness_rule = site.slow_limit.map(|limit| SlownessRule { limit, threshold });
        Self {
            health: Health::new(rules.failure_threshold, saved.outage),
            slowness: Slowness::new(slowness_rule, saved.slow_since),
            counting: Counting::Counted,
            reminder_interval: rules.reminder_interval,
            history: saved.history,
            daily: saved.daily,
            outages: saved.outages,
            certificate_expires_at: None,
            warned_certificates: saved.warned_certificates,
            recent_responses: VecDeque::new(),
            site,
        }
    }

    pub fn to_saved(&self) -> SavedSite {
        SavedSite {
            name: self.site.name.clone(),
            url: self.site.address(),
            outage: self.health.outage(),
            history: self.history.clone(),
            daily: self.daily.clone(),
            outages: self.outages.clone(),
            slow_since: self.slowness.slow_since(),
            warned_certificates: self.warned_certificates.clone(),
        }
    }

    pub fn record(&mut self, result: CheckResult, network: Network) -> (Change, Vec<Notification>) {
        let is_first_result = self.is_waiting_for_first_result();
        let status_before = self.status_name();
        self.remember_response(&result);
        self.counting = if self.site.is_in_maintenance(result.finished_at) {
            Counting::IgnoredInMaintenance
        } else if network == Network::Unavailable {
            Counting::IgnoredWithoutNetwork
        } else {
            Counting::Counted
        };
        let notifications = if self.counting == Counting::Counted {
            self.judge(result)
        } else {
            self.health.observe(result);
            Vec::new()
        };

        let change = if !notifications.is_empty() {
            Change::Status
        } else if is_first_result {
            Change::FirstResult
        } else if self.status_name() != status_before {
            Change::Status
        } else {
            Change::None
        };
        (change, notifications)
    }

    fn remember_response(&mut self, result: &CheckResult) {
        if self.recent_responses.len() >= MAX_RECENT_RESPONSES {
            self.recent_responses.pop_front();
        }
        let response = (result.outcome == Outcome::Passed).then_some(result.response_time);
        self.recent_responses.push_back(response);
    }

    pub fn recent_responses(&self) -> impl Iterator<Item = Option<Duration>> {
        self.recent_responses.iter().copied()
    }

    fn judge(&mut self, result: CheckResult) -> Vec<Notification> {
        let now = result.finished_at;
        self.history.record(&result);
        self.daily.record(&result);
        let slowness_change = self.slowness.record(&result);
        let outage_before = self.health.outage();
        let transition = self.health.record(result);
        if let (Some(Transition::Recovered { at, .. }), Some(outage)) = (&transition, outage_before) {
            let Outage { since, reason, .. } = outage;
            self.outages.add(FinishedOutage { since, until: *at, reason });
        }
        let to_repeat =
            self.reminder_interval.and_then(|interval| self.health.outage_to_repeat(interval, now));

        let site = &self.site;
        let transition = transition.map(|transition| alert::for_transition(site, &transition));
        let slowness = slowness_change.map(|change| alert::for_slowness(site, &change));
        let reminder = to_repeat.map(|outage| alert::for_reminder(site, &outage, now));
        [transition, slowness, reminder].into_iter().flatten().collect()
    }

    /// The status in lower case, as used in JSON.
    pub fn status_name(&self) -> &'static str {
        match self.counting {
            Counting::Counted => self.health.status().name(),
            Counting::IgnoredInMaintenance => "maintenance",
            Counting::IgnoredWithoutNetwork => "offline",
        }
    }

    /// Returns a notification the first time a certificate is seen inside the warning period.
    pub fn record_certificate(
        &mut self,
        expires_at: Timestamp,
        now: Timestamp,
        warning_period: Duration,
    ) -> Option<Notification> {
        self.certificate_expires_at = Some(expires_at);
        if self.site.is_in_maintenance(now) {
            return None;
        }
        self.warned_certificates.retain(|warned| *warned > now);
        // Servers behind one name may take turns with different certificates, so all of them are remembered.
        if expires_at.since(now) > warning_period || self.warned_certificates.contains(&expires_at) {
            return None;
        }
        self.warned_certificates.push(expires_at);
        Some(alert::for_certificate(&self.site, expires_at, now))
    }

    pub fn is_waiting_for_first_result(&self) -> bool {
        self.health.last_check().is_none()
    }

    pub fn last_check_passed(&self) -> bool {
        self.health.last_check().is_some_and(|check| check.outcome == Outcome::Passed)
    }
}
