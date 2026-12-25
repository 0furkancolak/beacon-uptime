//! Runs the real program against local servers.

mod certificate;
mod channels;
mod check_once;
#[cfg(target_os = "macos")]
mod macos;
mod many_sites;
mod operation;
mod outage_history;
mod quiet_and_slow;
mod reports;
mod site_types;
mod state;
mod support;
mod watch;
