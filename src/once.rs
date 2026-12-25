//! `--once`: a single check of every site.

use std::path::Path;
use std::sync::mpsc;

use crate::checks::{self, Event, Repeat};
use crate::clock::Timestamp;
use crate::config::Config;
use crate::monitored_site::MonitoredSite;
use crate::output;
use crate::overview::Overview;
use crate::report;
use crate::state::{self, SavedState};
use crate::status_page;
use crate::table;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Table,
    Json,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Summary {
    AllPassed,
    SomeFailed,
}

/// Shows the stored statistics but neither changes the state file nor sends notifications.
pub fn run(config: &Config, format: Format, html_path: Option<&Path>) -> Result<Summary, String> {
    let mut sites = MonitoredSite::restore_all(config, &mut load_state(config));
    let (sender, events) = mpsc::channel();
    let _running = checks::start(config, Repeat::Once, 0, &sender)?;
    drop(sender);
    for event in events {
        record(&mut sites, event);
    }

    let now = Timestamp::now();
    output::print(&match format {
        Format::Table => format!("{now}\n{}\n", table::render(&sites, config.certificate_warning, now)),
        Format::Json => report::render(&sites, now)?,
    })?;
    if let Some(path) = html_path {
        status_page::write(path, &Overview::new(&sites, now), config.html_addresses)?;
    }
    let all_passed = sites.iter().all(MonitoredSite::last_check_passed);
    Ok(if all_passed { Summary::AllPassed } else { Summary::SomeFailed })
}

fn load_state(config: &Config) -> SavedState {
    let loaded = config.state_path.as_deref().map(state::load);
    match loaded {
        Some(Ok(state)) => state,
        Some(Err(_)) => {
            output::print_diagnostic("the state file cannot be read, stored statistics are left out");
            SavedState::empty()
        }
        None => SavedState::empty(),
    }
}

fn record(sites: &mut [MonitoredSite], event: Event) {
    match event {
        Event::Checked { site, result, network } => {
            sites[site.index].record(result, network);
        }
        Event::CertificateRead { site, expiry } => {
            sites[site.index].certificate_expires_at = expiry.ok();
        }
        Event::NotificationDelivered { .. } | Event::Signal(_) | Event::QuitRequested => {}
    }
}
