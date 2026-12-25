//! Runs the checks of every site on a thread of its own, so a slow site cannot delay the others.

use std::sync::Arc;
use std::sync::mpsc::{SendError, Sender};
use std::thread;
use std::time::Instant;

use crate::certificate::CertificateInspector;
use crate::clock::Timestamp;
use crate::config::{Config, Site};
use crate::connectivity::{Connectivity, Network};
use crate::probe::{CheckResult, Outcome, Probe};

pub enum Event {
    Checked { site_index: usize, result: CheckResult, network: Network },
    CertificateRead { site_index: usize, expiry: Result<Timestamp, String> },
    NotificationDelivered { channel_index: usize },
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Repeat {
    Once,
    Forever,
}

struct SiteChecker {
    site_index: usize,
    site: Site,
    probe: Probe,
    inspector: Option<CertificateInspector>,
    connectivity: Arc<Connectivity>,
    events: Sender<Event>,
}

pub fn start(config: &Config, repeat: Repeat, events: &Sender<Event>) -> Result<(), String> {
    // Every secret is read before the first thread starts.
    let probes = config.sites.iter().map(Probe::new).collect::<Result<Vec<_>, _>>()?;
    let connectivity = Arc::new(Connectivity::new(config.connectivity_hosts.clone()));
    for (site_index, (site, probe)) in config.sites.iter().zip(probes).enumerate() {
        let inspector = config.certificate_warning.and_then(|_| CertificateInspector::new(site));
        let checker = SiteChecker {
            site_index,
            site: site.clone(),
            probe,
            inspector,
            connectivity: Arc::clone(&connectivity),
            events: events.clone(),
        };
        thread::spawn(move || checker.run(repeat));
    }
    Ok(())
}

impl SiteChecker {
    fn run(mut self, repeat: Repeat) {
        loop {
            let started_at = Instant::now();
            let receiver_is_gone = self.check().is_err();
            if receiver_is_gone || repeat == Repeat::Once {
                return;
            }
            // Checks start once per interval no matter how long each one takes.
            thread::sleep(self.site.interval.saturating_sub(started_at.elapsed()));
        }
    }

    fn check(&mut self) -> Result<(), SendError<Event>> {
        let site_index = self.site_index;
        let result = self.probe.check();
        let passed = result.outcome == Outcome::Passed;
        // Only a failure raises the question.
        let network = if passed { Network::Available } else { self.connectivity.network() };
        self.events.send(Event::Checked { site_index, result, network })?;

        let inspector = self.inspector.as_mut().filter(|_| passed);
        match inspector.and_then(CertificateInspector::inspect_if_due) {
            Some(expiry) => self.events.send(Event::CertificateRead { site_index, expiry }),
            None => Ok(()),
        }
    }
}
