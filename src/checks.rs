//! Runs the checks of every site on a thread of its own, so a slow site cannot delay the others.

use std::convert::Infallible;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SendError, Sender};
use std::thread;
use std::time::{Duration, Instant};

use crate::certificate::CertificateInspector;
use crate::clock::Timestamp;
use crate::config::Config;
use crate::connectivity::{Connectivity, Network};
use crate::probe::{CheckResult, Outcome, Probe};
use crate::signals::Signal;

pub enum Event {
    Checked {
        site: SiteId,
        result: CheckResult,
        network: Network,
    },
    CertificateRead {
        site: SiteId,
        expiry: Result<Timestamp, String>,
    },
    NotificationDelivered {
        channel_index: usize,
    },
    Signal(Signal),
    /// The user closed the live screen.
    QuitRequested,
}

/// Results of checks that were started before a reload carry an older generation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SiteId {
    pub generation: u64,
    pub index: usize,
}

/// The checks end when this value is dropped.
pub struct RunningChecks {
    pub generation: u64,
    _stop_senders: Vec<Sender<Infallible>>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Repeat {
    Once,
    Forever,
}

struct SiteChecker {
    id: SiteId,
    interval: Duration,
    probe: Probe,
    inspector: Option<CertificateInspector>,
    connectivity: Arc<Connectivity>,
    events: Sender<Event>,
}

/// Starts nothing if a secret is missing.
pub fn start(
    config: &Config,
    repeat: Repeat,
    generation: u64,
    events: &Sender<Event>,
) -> Result<RunningChecks, String> {
    let probes = config.sites.iter().map(Probe::new).collect::<Result<Vec<_>, _>>()?;
    let connectivity = Arc::new(Connectivity::new(config.connectivity_hosts.clone()));
    let mut stop_senders = Vec::new();
    for (index, (site, probe)) in config.sites.iter().zip(probes).enumerate() {
        let checker = SiteChecker {
            id: SiteId { generation, index },
            interval: site.interval,
            probe,
            inspector: config.certificate_warning.and_then(|_| CertificateInspector::new(site)),
            connectivity: Arc::clone(&connectivity),
            events: events.clone(),
        };
        let (stop_sender, stop) = mpsc::channel();
        stop_senders.push(stop_sender);
        thread::spawn(move || checker.run(repeat, &stop));
    }
    Ok(RunningChecks { generation, _stop_senders: stop_senders })
}

impl SiteChecker {
    fn run(mut self, repeat: Repeat, stop: &Receiver<Infallible>) {
        loop {
            let started_at = Instant::now();
            let receiver_is_gone = self.check().is_err();
            if receiver_is_gone || repeat == Repeat::Once {
                return;
            }
            // Checks start once per interval no matter how long each one takes.
            let pause = self.interval.saturating_sub(started_at.elapsed());
            if stop.recv_timeout(pause) == Err(RecvTimeoutError::Disconnected) {
                return;
            }
        }
    }

    fn check(&mut self) -> Result<(), SendError<Event>> {
        let site = self.id;
        let result = self.probe.check();
        let passed = result.outcome == Outcome::Passed;
        // Only a failure raises the question.
        let network = if passed { Network::Available } else { self.connectivity.network() };
        self.events.send(Event::Checked { site, result, network })?;

        let inspector = self.inspector.as_mut().filter(|_| passed);
        match inspector.and_then(CertificateInspector::inspect_if_due) {
            Some(expiry) => self.events.send(Event::CertificateRead { site, expiry }),
            None => Ok(()),
        }
    }
}
