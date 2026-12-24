//! Runs the checks, prints the table and hands state changes to the notifier.

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

use crate::alert;
use crate::clock::Timestamp;
use crate::config::{Config, Site};
use crate::health::{Health, Status};
use crate::notifier::Notifier;
use crate::output::{self, BackgroundOutput};
use crate::probe::{CheckResult, Probe};
use crate::table;
use crate::telegram::{Credentials, TelegramClient};

#[cfg(test)]
mod tests;

/// A slow site holds back the first table at most this long.
const FIRST_RESULTS_WAIT: Duration = Duration::from_secs(2);
const CHANGE_GROUPING_TIME: Duration = Duration::from_millis(200);

#[derive(Debug, PartialEq, Eq)]
pub enum Summary {
    AllPassed,
    SomeFailed,
}

#[derive(Clone, Copy)]
enum Repeat {
    Once,
    Forever,
}

struct WatchedSite {
    site: Site,
    health: Health,
}

struct Report {
    site_index: usize,
    result: CheckResult,
}

pub fn run_once(config: Config) -> Result<Summary, String> {
    let mut sites = watched_sites(&config);
    for report in start_probes(&config.sites, Repeat::Once) {
        sites[report.site_index].health.record(report.result);
    }
    output::print(&render_table(&sites))?;

    let all_passed = sites.iter().all(|watched| watched.health.consecutive_failures() == 0);
    Ok(if all_passed { Summary::AllPassed } else { Summary::SomeFailed })
}

/// Returns only on an error; the program is normally stopped with Ctrl+C.
pub fn run_forever(config: Config, credentials: Credentials) -> Result<(), String> {
    let screen = BackgroundOutput::stdout();
    let diagnostics = BackgroundOutput::stderr();
    let telegram = TelegramClient::new(&config.telegram_base_url, credentials);
    let notifier = Notifier::start(telegram, diagnostics.clone());
    let mut sites = watched_sites(&config);
    let reports = start_probes(&config.sites, Repeat::Forever);
    diagnostics.log(&format!("watching {} site(s), press Ctrl+C to stop", sites.len()));

    let mut next_table_at = Instant::now() + config.table_interval;
    loop {
        let wait = next_table_at.saturating_duration_since(Instant::now());
        match reports.recv_timeout(wait) {
            Ok(report) => {
                if let Some(delay) = apply_report(&mut sites, report, &notifier)? {
                    next_table_at = next_table_at.min(Instant::now() + delay);
                }
            }
            Err(RecvTimeoutError::Timeout) => {
                screen.write(render_table(&sites)).map_err(|_| "the output was closed")?;
                next_table_at = Instant::now() + config.table_interval;
            }
            Err(RecvTimeoutError::Disconnected) => return Err("the site checks stopped".into()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StartPhase {
    WaitingForFirstResults,
    Complete,
}

fn start_phase(sites: &[WatchedSite]) -> StartPhase {
    if sites.iter().any(|watched| watched.health.status() == Status::Pending) {
        StartPhase::WaitingForFirstResults
    } else {
        StartPhase::Complete
    }
}

/// How long the table may wait after a site's status changed, or `None` if nothing changed.
///
/// The wait puts changes that arrive together, such as the first results of many sites, into one table.
fn table_delay(previous: Status, current: Status, start: StartPhase) -> Option<Duration> {
    let is_ordinary_first_result = previous == Status::Pending && current != Status::Down;
    if previous == current {
        None
    } else if is_ordinary_first_result && start == StartPhase::WaitingForFirstResults {
        Some(FIRST_RESULTS_WAIT)
    } else {
        Some(CHANGE_GROUPING_TIME)
    }
}

/// Returns how soon the table has to be printed because of this report, if at all.
fn apply_report(
    sites: &mut [WatchedSite],
    report: Report,
    notifier: &Notifier,
) -> Result<Option<Duration>, String> {
    let WatchedSite { site, health } = &mut sites[report.site_index];
    let previous_status = health.status();
    if let Some(transition) = health.record(report.result) {
        notifier.notify(alert::notification(site, &transition))?;
    }
    let status = health.status();
    Ok(table_delay(previous_status, status, start_phase(sites)))
}

fn watched_sites(config: &Config) -> Vec<WatchedSite> {
    let watch =
        |site: &Site| WatchedSite { site: site.clone(), health: Health::new(config.failure_threshold) };
    config.sites.iter().map(watch).collect()
}

/// Gives every site its own thread, so a slow site cannot delay the others.
fn start_probes(sites: &[Site], repeat: Repeat) -> Receiver<Report> {
    let (sender, reports) = mpsc::channel();
    for (site_index, site) in sites.iter().enumerate() {
        let probe = Probe::new(site.clone());
        let sender = sender.clone();
        thread::spawn(move || run_probe(&probe, site_index, &sender, repeat));
    }
    reports
}

fn run_probe(probe: &Probe, site_index: usize, reports: &Sender<Report>, repeat: Repeat) {
    loop {
        let result = probe.check();
        let pause = probe.pause_after(&result);
        let receiver_is_gone = reports.send(Report { site_index, result }).is_err();
        if receiver_is_gone || matches!(repeat, Repeat::Once) {
            return;
        }
        thread::sleep(pause);
    }
}

fn render_table(sites: &[WatchedSite]) -> String {
    let now = Timestamp::now();
    let rows = sites.iter().map(|watched| (watched.site.name.as_str(), &watched.health));
    format!("{}\n{}\n", now, table::render(rows, now))
}
