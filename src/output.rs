//! Tables go to stdout, diagnostics go to stderr.

use std::io::{self, Write};
use std::sync::mpsc::{self, Receiver, SyncSender, TrySendError};
use std::thread;

use serde::Serialize;

use crate::clock::Timestamp;

/// Enough for a burst of status changes; more would only become outdated while the output is stuck.
const QUEUE_CAPACITY: usize = 64;

/// Writes on its own thread, so a full pipe or a paused terminal never delays checks and notifications.
#[derive(Clone)]
pub struct BackgroundOutput {
    queue: SyncSender<String>,
}

#[derive(Debug)]
pub struct OutputClosed;

impl BackgroundOutput {
    pub fn stdout() -> Self {
        Self::start(io::stdout())
    }

    pub fn stderr() -> Self {
        Self::start(io::stderr())
    }

    pub fn start(stream: impl Write + Send + 'static) -> Self {
        let (queue, texts) = mpsc::sync_channel(QUEUE_CAPACITY);
        thread::spawn(move || write_all(stream, &texts));
        Self { queue }
    }

    /// Never waits: the text is dropped if the output has been stuck for too long.
    pub fn write(&self, text: String) -> Result<(), OutputClosed> {
        match self.queue.try_send(text) {
            Ok(()) | Err(TrySendError::Full(_)) => Ok(()),
            Err(TrySendError::Disconnected(_)) => Err(OutputClosed),
        }
    }

    /// Diagnostics are best effort: a closed stderr must not stop the checks.
    pub fn log(&self, message: &str) {
        let _ = self.write(format!("{}  {message}\n", Timestamp::now()));
    }
}

/// Ends at the first failed write, which closes the queue and so tells the sender.
fn write_all(mut stream: impl Write, texts: &Receiver<String>) {
    for text in texts {
        if write_now(&mut stream, &text).is_err() {
            return;
        }
    }
}

pub fn to_json(value: &impl Serialize) -> Result<String, String> {
    let json = serde_json::to_string_pretty(value).map_err(|_| "cannot create the JSON output")?;
    Ok(json + "\n")
}

/// Unlike `print!`, reports a closed output (for example `| head`) instead of panicking.
pub fn print(text: &str) -> Result<(), String> {
    write_now(&mut io::stdout(), text).map_err(|error| format!("cannot write output: {}", error.kind()))
}

/// For use before or without a `BackgroundOutput`.
pub fn print_diagnostic(message: &str) {
    let _ = writeln!(io::stderr(), "{message}");
}

fn write_now(stream: &mut impl Write, text: &str) -> io::Result<()> {
    stream.write_all(text.as_bytes())?;
    stream.flush()
}
