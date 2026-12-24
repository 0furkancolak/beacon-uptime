//! Delivers notifications on its own thread, so a Telegram outage never delays the site checks.

use std::sync::mpsc::{self, Receiver, SyncSender, TrySendError};
use std::thread;
use std::time::Duration;

use crate::output::BackgroundOutput;
use crate::telegram::TelegramClient;

#[cfg(test)]
mod tests;

const QUEUE_CAPACITY: usize = 1000;
const FIRST_RETRY_DELAY: Duration = Duration::from_secs(1);
const MAX_RETRY_DELAY: Duration = Duration::from_secs(60);

pub struct Notifier {
    queue: SyncSender<String>,
    diagnostics: BackgroundOutput,
}

impl Notifier {
    pub fn start(client: TelegramClient, diagnostics: BackgroundOutput) -> Self {
        let (queue, messages) = mpsc::sync_channel(QUEUE_CAPACITY);
        let delivery_log = diagnostics.clone();
        thread::spawn(move || deliver_all(&client, &messages, &delivery_log));
        Self { queue, diagnostics }
    }

    pub fn notify(&self, message: String) -> Result<(), String> {
        match self.queue.try_send(message) {
            Ok(()) => Ok(()),
            Err(TrySendError::Full(_)) => {
                self.diagnostics.log("notification dropped: too many are waiting for Telegram");
                Ok(())
            }
            Err(TrySendError::Disconnected(_)) => Err("the notification thread stopped".into()),
        }
    }
}

fn deliver_all(client: &TelegramClient, messages: &Receiver<String>, diagnostics: &BackgroundOutput) {
    for message in messages {
        deliver(client, &message, diagnostics);
    }
}

/// Retries until Telegram accepts the message, which also keeps notifications in order.
fn deliver(client: &TelegramClient, message: &str, diagnostics: &BackgroundOutput) {
    let mut delay = FIRST_RETRY_DELAY;
    while let Err(reason) = client.send(message) {
        diagnostics.log(&format!("notification failed: {reason}; retrying in {}s", delay.as_secs()));
        thread::sleep(delay);
        delay = next_delay(delay);
    }
    diagnostics.log("notification sent");
}

fn next_delay(delay: Duration) -> Duration {
    (delay * 2).min(MAX_RETRY_DELAY)
}
