//! Everything known about one site, and what each new observation means.

use std::time::Duration;

use crate::alert::{self, Notification};
use crate::clock::Timestamp;
use crate::config::{Config, Site};
use crate::daily::DailyHistory;
use crate::health::{Health, Outage, Status, Transition};
use crate::history::History;
use crate::outage_log::{FinishedOutage, OutageLog};
use crate::probe::CheckResult;
use crate::state::{SavedSite, SavedState};

#[cfg(test)]
mod tests;

pub struct MonitoredSite {
    pub site: Site,
    pub health: Health,
    pub history: History,
    pub daily: DailyHistory,
    pub outages: OutageLog,
    pub certificate_expires_at: Option<Timestamp>,
    warned_certificates: Vec<Timestamp>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    None,
    /// The first result since the start, without an outage or a recovery.
    FirstResult,
    Status,
}

impl MonitoredSite {
    /// Creates every configured site, with its past if the state has one.
    pub fn restore_all(config: &Config, state: &mut SavedState) -> Vec<Self> {
        let restore = |site: &Site| {
            let saved = state.take_site(&site.name, &site.address());
            Self::new(site.clone(), config.failure_threshold, saved)
        };
        config.sites.iter().map(restore).collect()
    }

    pub fn new(site: Site, failure_threshold: u64, saved: Option<SavedSite>) -> Self {
        let saved = saved.unwrap_or_else(|| SavedSite {
            name: site.name.clone(),
            url: site.address(),
            outage: None,
            history: History::default(),
            daily: DailyHistory::default(),
            outages: OutageLog::default(),
            warned_certificates: Vec::new(),
        });
        Self {
            health: Health::new(failure_threshold, saved.outage),
            history: saved.history,
            daily: saved.daily,
            outages: saved.outages,
            certificate_expires_at: None,
            warned_certificates: saved.warned_certificates,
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
            warned_certificates: self.warned_certificates.clone(),
        }
    }

    pub fn record_check(&mut self, result: CheckResult) -> (Change, Option<Notification>) {
        let is_first_result = self.health.last_check().is_none();
        let previous_status = self.health.status();
        self.history.record(&result);
        self.daily.record(&result);
        let outage_before = self.health.outage();
        let transition = self.health.record(result);
        if let (Some(Transition::Recovered { at, .. }), Some(outage)) = (&transition, outage_before) {
            let Outage { since, reason, .. } = outage;
            self.outages.add(FinishedOutage { since, until: *at, reason });
        }

        let change = match transition {
            Some(_) => Change::Status,
            None if is_first_result => Change::FirstResult,
            None if self.health.status() != previous_status => Change::Status,
            None => Change::None,
        };
        (change, transition.map(|transition| alert::for_transition(&self.site, &transition)))
    }

    /// Returns a notification the first time a certificate is seen inside the warning period.
    pub fn record_certificate(
        &mut self,
        expires_at: Timestamp,
        now: Timestamp,
        warning_period: Duration,
    ) -> Option<Notification> {
        self.certificate_expires_at = Some(expires_at);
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
        self.health.status() == Status::Up
    }
}
