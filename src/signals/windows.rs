//! Turns console events and changes of the configuration file into events.
//!
//! Windows has no signal that asks for a reload, so the program looks at the file instead.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::mpsc::Sender;
use std::thread;
use std::time::{Duration, SystemTime};

use windows_sys::Win32::Foundation::{FALSE, STATUS_CONTROL_C_EXIT, TRUE};
use windows_sys::Win32::System::Console::SetConsoleCtrlHandler;
use windows_sys::core::BOOL;

use super::Signal;
use crate::checks::Event;

/// A change takes effect at the second look after it, when the writer is likely to be done.
const FILE_LOOK_INTERVAL: Duration = Duration::from_secs(1);

/// The system calls the handler without any argument of ours.
static CONSOLE_EVENTS: OnceLock<Sender<Event>> = OnceLock::new();

/// Ctrl+C, Ctrl+Break, a closed window, the end of the session or a shutdown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StopSignal;

impl StopSignal {
    /// Ends the process with the code that Windows itself uses after Ctrl+C.
    pub fn end_process(self) -> Result<(), String> {
        std::process::exit(STATUS_CONTROL_C_EXIT)
    }
}

pub fn listen(events: Sender<Event>, config_path: &Path) -> Result<(), String> {
    let watch = FileWatch::new(config_path.to_owned());
    let reload_events = events.clone();
    thread::spawn(move || watch.report_changes(&reload_events));

    CONSOLE_EVENTS.get_or_init(|| events);
    // SAFETY: the handler is a function of this program and stays valid until the process ends.
    if unsafe { SetConsoleCtrlHandler(Some(stop_on_console_event), TRUE) } == FALSE {
        return Err(format!("cannot listen for Ctrl+C: {}", io::Error::last_os_error().kind()));
    }
    Ok(())
}

/// Runs on a thread of its own. Windows ends the process as soon as this returns after the window was
/// closed, so it waits until the program has saved its state and ends itself.
unsafe extern "system" fn stop_on_console_event(_kind: u32) -> BOOL {
    let is_stopping = CONSOLE_EVENTS
        .get()
        .is_some_and(|events| events.send(Event::Signal(Signal::Stop(StopSignal))).is_ok());
    if is_stopping {
        loop {
            thread::park();
        }
    }
    FALSE
}

type Look = Option<(u64, SystemTime)>;

struct FileWatch {
    path: PathBuf,
    reported: Look,
    last_seen: Look,
}

impl FileWatch {
    fn new(path: PathBuf) -> Self {
        let now = look_at(&path);
        Self { path, reported: now, last_seen: now }
    }

    fn report_changes(mut self, events: &Sender<Event>) {
        loop {
            thread::sleep(FILE_LOOK_INTERVAL);
            if self.has_settled_change() && events.send(Event::Signal(Signal::ReloadConfiguration)).is_err() {
                return;
            }
        }
    }

    fn has_settled_change(&mut self) -> bool {
        let now = look_at(&self.path);
        let is_settled = now == self.last_seen;
        self.last_seen = now;
        if !is_settled || now == self.reported {
            return false;
        }
        self.reported = now;
        true
    }
}

fn look_at(path: &Path) -> Look {
    let metadata = path.metadata().ok()?;
    Some((metadata.len(), metadata.modified().ok()?))
}
