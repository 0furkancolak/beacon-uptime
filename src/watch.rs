//! Continuous mode: turns events into notifications, saved state and tables.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

use crate::alert::Notification;
use crate::checks::{self, Event, Repeat, RunningChecks};
use crate::clock::Timestamp;
use crate::config::Config;
use crate::dispatcher::Dispatcher;
use crate::monitored_site::{Change, MonitoredSite};
use crate::output::BackgroundOutput;
use crate::signals::{self, Signal};
use crate::state::{LoadError, OpenError, SavedState, StateFile};
use crate::table;

#[cfg(test)]
mod tests;

/// A slow site holds back the first table at most this long.
const FIRST_RESULTS_WAIT: Duration = Duration::from_secs(2);
const CHANGE_GROUPING_TIME: Duration = Duration::from_millis(200);
/// Outages and notifications are saved at once, statistics at most this much later.
const STATISTICS_SAVE_DELAY: Duration = Duration::from_secs(60);

struct Watcher {
    config: Config,
    config_path: PathBuf,
    checks: RunningChecks,
    event_sender: Sender<Event>,
    sites: Vec<MonitoredSite>,
    dispatcher: Dispatcher,
    state_file: Option<StateFile>,
    screen: BackgroundOutput,
    diagnostics: BackgroundOutput,
    next_table_at: Instant,
    /// `None` while the file is up to date.
    next_save_at: Option<Instant>,
}

/// Returns only on an error; the program is normally stopped with a signal.
pub fn run(config_path: PathBuf) -> Result<(), String> {
    let config = Config::load(&config_path)?;
    let diagnostics = BackgroundOutput::stderr();
    let state_file = open_state_file(&config, &diagnostics)?;
    let mut state = load_state(state_file.as_ref(), &diagnostics);
    let sites = MonitoredSite::restore_all(&config, &mut state);

    let (sender, events) = mpsc::channel();
    let dispatcher = Dispatcher::start(&config.channels, state.pending_notifications, &sender, &diagnostics)?;
    diagnostics.log(&format!("watching {} site(s), press Ctrl+C to stop", sites.len()));
    let watcher = Watcher {
        checks: checks::start(&config, Repeat::Forever, 0, &sender)?,
        dispatcher,
        sites,
        state_file,
        screen: BackgroundOutput::stdout(),
        diagnostics,
        next_table_at: Instant::now() + config.table_interval,
        next_save_at: None,
        config,
        config_path,
        event_sender: sender.clone(),
    };
    signals::listen(sender)?;
    watcher.run(&events)
}

fn open_state_file(config: &Config, diagnostics: &BackgroundOutput) -> Result<Option<StateFile>, String> {
    let Some(path) = config.state_path.clone() else {
        return Ok(None);
    };
    match StateFile::open(path) {
        Ok(file) => Ok(Some(file)),
        Err(OpenError::InUse) => Err("the state file is already in use by another beacon-uptime".into()),
        Err(OpenError::Unavailable(reason)) => {
            diagnostics.log(&format!("the state will not be saved: {reason}"));
            Ok(None)
        }
    }
}

/// An unusable state file costs the memory of past outages, but must not stop the monitoring.
fn load_state(file: Option<&StateFile>, diagnostics: &BackgroundOutput) -> SavedState {
    let Some(file) = file else {
        return SavedState::empty();
    };
    let problem = match file.load() {
        Ok(state) => return state,
        Err(LoadError::Damaged) => "the state file is damaged".to_owned(),
        Err(LoadError::Unreadable(reason)) => format!("the state file cannot be read: {reason}"),
    };
    let consequence = match file.set_aside() {
        Ok(()) => "it was renamed to .corrupt",
        Err(_) => "it could not be renamed",
    };
    diagnostics.log(&format!("{problem}; {consequence}, starting without a past"));
    SavedState::empty()
}

impl Watcher {
    fn run(mut self, events: &Receiver<Event>) -> Result<(), String> {
        loop {
            // Saved before they are handed over, so an interruption cannot lose a notification.
            self.save_if_due();
            self.dispatcher.send_due()?;
            self.print_table_if_due()?;

            let first_event = events.recv_timeout(self.time_to_next_deadline()).ok();
            for event in first_event.into_iter().chain(events.try_iter()) {
                self.apply(event)?;
            }
        }
    }

    fn time_to_next_deadline(&self) -> Duration {
        let others = [self.next_save_at, self.dispatcher.next_hand_over_at()];
        let deadline = others.into_iter().flatten().fold(self.next_table_at, Instant::min);
        deadline.saturating_duration_since(Instant::now())
    }

    fn apply(&mut self, event: Event) -> Result<(), String> {
        match event {
            Event::Checked { site, .. } | Event::CertificateRead { site, .. }
                if site.generation != self.checks.generation => {}
            Event::Checked { site, result, network } => {
                let (change, notifications) = self.sites[site.index].record(result, network);
                self.save_within(STATISTICS_SAVE_DELAY);
                for notification in notifications {
                    self.queue(site.index, &notification);
                }
                if let Some(delay) = table_delay(change, self.start_phase()) {
                    self.next_table_at = self.next_table_at.min(Instant::now() + delay);
                }
            }
            Event::CertificateRead { site, expiry } => self.apply_certificate(site.index, expiry),
            Event::NotificationDelivered { channel_index } => {
                if let Some(delivered) = self.dispatcher.confirm(channel_index) {
                    self.save_now();
                    self.dispatcher.log_delivery(&delivered);
                }
            }
            Event::Signal(Signal::ReloadConfiguration) => {
                if let Err(reason) = self.reload() {
                    self.diagnostics.log(&format!("the old configuration stays in use: {reason}"));
                }
            }
            Event::Signal(Signal::Stop(signal)) => {
                self.save_now();
                signal.end_process()?;
            }
        }
        Ok(())
    }

    /// Changes nothing unless the whole new configuration can be used.
    fn reload(&mut self) -> Result<(), String> {
        let config = Config::load(&self.config_path)?;
        if config.channels != self.config.channels || config.state_path != self.config.state_path {
            return Err("changed channels or another state file need a restart".into());
        }
        let generation = self.checks.generation + 1;
        self.checks = checks::start(&config, Repeat::Forever, generation, &self.event_sender)?;

        let saved_sites = self.sites.iter().map(MonitoredSite::to_saved).collect();
        let mut state = SavedState::new(saved_sites, Vec::new());
        self.sites = MonitoredSite::restore_all(&config, &mut state);
        self.config = config;
        self.save_within(Duration::ZERO);
        self.next_table_at = Instant::now() + FIRST_RESULTS_WAIT;
        self.diagnostics.log(&format!("configuration reloaded, watching {} site(s)", self.sites.len()));
        Ok(())
    }

    fn apply_certificate(&mut self, site_index: usize, expiry: Result<Timestamp, String>) {
        let site = &mut self.sites[site_index];
        let warning_period = self.config.certificate_warning.unwrap_or_default();
        match expiry {
            Ok(expires_at) => {
                if let Some(warning) = site.record_certificate(expires_at, Timestamp::now(), warning_period) {
                    self.queue(site_index, &warning);
                }
            }
            Err(reason) => {
                let name = &site.site.name;
                self.diagnostics.log(&format!("certificate date of {name} cannot be read: {reason}"));
            }
        }
    }

    fn queue(&mut self, site_index: usize, notification: &Notification) {
        let channel_indices = &self.sites[site_index].site.channel_indices;
        self.dispatcher.queue(channel_indices, notification, self.config.grouping_time);
        self.save_within(Duration::ZERO);
    }

    fn start_phase(&self) -> StartPhase {
        if self.sites.iter().any(MonitoredSite::is_waiting_for_first_result) {
            StartPhase::WaitingForFirstResults
        } else {
            StartPhase::Complete
        }
    }

    fn save_within(&mut self, delay: Duration) {
        let save_at = Instant::now() + delay;
        self.next_save_at = Some(self.next_save_at.map_or(save_at, |planned| planned.min(save_at)));
    }

    fn save_if_due(&mut self) {
        if self.next_save_at.is_some_and(|save_at| save_at <= Instant::now()) {
            self.save_now();
        }
    }

    fn save_now(&mut self) {
        self.next_save_at = None;
        let Some(file) = &self.state_file else {
            return;
        };
        let sites = self.sites.iter().map(MonitoredSite::to_saved).collect();
        let state = SavedState::new(sites, self.dispatcher.pending());
        if let Err(error) = file.save(&state) {
            self.diagnostics.log(&format!("the state could not be saved: {}", error.kind()));
            self.save_within(STATISTICS_SAVE_DELAY);
        }
    }

    fn print_table_if_due(&mut self) -> Result<(), String> {
        if Instant::now() < self.next_table_at {
            return Ok(());
        }
        self.next_table_at = Instant::now() + self.config.table_interval;
        let now = Timestamp::now();
        let table = table::render(&self.sites, self.config.certificate_warning, now);
        self.screen.write(format!("{now}\n{table}\n")).map_err(|_| "the output was closed".into())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StartPhase {
    WaitingForFirstResults,
    Complete,
}

/// How long the table may wait after a change, or `None` if there is nothing new to show.
///
/// The wait puts changes that arrive together, such as the first results of many sites, into one table.
fn table_delay(change: Change, start: StartPhase) -> Option<Duration> {
    match (change, start) {
        (Change::None, _) => None,
        (Change::FirstResult, StartPhase::WaitingForFirstResults) => Some(FIRST_RESULTS_WAIT),
        (Change::FirstResult, StartPhase::Complete) | (Change::Status, _) => Some(CHANGE_GROUPING_TIME),
    }
}
