//! Delivers notifications on its own thread, so a Telegram outage never delays the site checks.

use std::sync::mpsc::{self, Receiver, SyncSender, TrySendError};
use std::thread;
use std::time::Duration;

use crate::output::log;
use crate::telegram::TelegramClient;

#[cfg(test)]
mod tests;

const QUEUE_CAPACITY: usize = 1000;
const FIRST_RETRY_DELAY: Duration = Duration::from_secs(1);
const MAX_RETRY_DELAY: Duration = Duration::from_secs(60);

pub struct Notifier {
    queue: SyncSender<String>,
}

impl Notifier {
    pub fn start(client: TelegramClient) -> Self {
        let (queue, messages) = mpsc::sync_channel(QUEUE_CAPACITY);
        thread::spawn(move || deliver_all(&client, &messages));
        Self { queue }
    }

    pub fn notify(&self, message: String) -> Result<(), String> {
        match self.queue.try_send(message) {
            Ok(()) => Ok(()),
            Err(TrySendError::Full(_)) => {
                log("notification dropped: too many are waiting for Telegram");
                Ok(())
            }
            Err(TrySendError::Disconnected(_)) => Err("the notification thread stopped".into()),
        }
    }
}

fn deliver_all(client: &TelegramClient, messages: &Receiver<String>) {
    for message in messages {
        deliver(client, &message);
    }
}

/// Retries until Telegram accepts the message, which also keeps notifications in order.
fn deliver(client: &TelegramClient, message: &str) {
    let mut delay = FIRST_RETRY_DELAY;
    while let Err(reason) = client.send(message) {
        log(&format!("notification failed: {reason}; retrying in {}s", delay.as_secs()));
        thread::sleep(delay);
        delay = next_delay(delay);
    }
    log("notification sent");
}

fn next_delay(delay: Duration) -> Duration {
    (delay * 2).min(MAX_RETRY_DELAY)
}
