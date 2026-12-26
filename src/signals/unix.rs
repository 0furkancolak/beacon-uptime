//! Reacts to signals on a thread of its own and passes them on as events.

use std::path::Path;
use std::sync::mpsc::Sender;
use std::thread;

use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};
use signal_hook::iterator::Signals;
use signal_hook::low_level::emulate_default_handler;

use super::Signal;
use super::terminal::AttachedTerminals;
use crate::checks::Event;

/// The signal that ended the program, which the calling process may want to know.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StopSignal {
    number: i32,
}

/// A signal asks for a reload, so the file itself does not matter here.
pub fn listen(events: Sender<Event>, _config_path: &Path) -> Result<(), String> {
    let mut signals = Signals::new([SIGHUP, SIGINT, SIGTERM])
        .map_err(|error| format!("cannot listen for signals: {}", error.kind()))?;
    let started_with = AttachedTerminals::now();
    thread::spawn(move || {
        for number in signals.forever() {
            let signal = match number {
                // A closed terminal window sends the same signal as a reload request.
                SIGHUP if AttachedTerminals::now() == started_with => Signal::ReloadConfiguration,
                _ => Signal::Stop(StopSignal { number }),
            };
            if events.send(Event::Signal(signal)).is_err() {
                return;
            }
        }
    });
    Ok(())
}

impl StopSignal {
    /// Ends the process the way the signal would have done without this program's own handling.
    pub fn end_process(self) -> Result<(), String> {
        emulate_default_handler(self.number).map_err(|error| format!("cannot stop: {}", error.kind()))
    }
}
