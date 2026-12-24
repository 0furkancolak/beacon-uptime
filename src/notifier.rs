//! Delivers notifications on its own thread, so a Telegram outage never delays the site checks.

use std::sync::mpsc::{self, Receiver, SyncSender, TrySendError};
use std::thread;
use std::time::Duration;

use crate::alert::Notification;
use crate::output::BackgroundOutput;
use crate::telegram::{SendError, TelegramClient};

#[cfg(test)]
mod tests;

const QUEUE_CAPACITY: usize = 1000;
const FIRST_RETRY_DELAY: Duration = Duration::from_secs(1);
const MAX_RETRY_DELAY: Duration = Duration::from_secs(60);
const REJECTED_RETRY_DELAY: Duration = Duration::from_secs(30 * 60);

pub struct Notifier {
    queue: SyncSender<Notification>,
    diagnostics: BackgroundOutput,
}

impl Notifier {
    pub fn start(client: TelegramClient, diagnostics: BackgroundOutput) -> Self {
        let (queue, notifications) = mpsc::sync_channel(QUEUE_CAPACITY);
        let delivery_log = diagnostics.clone();
        thread::spawn(move || deliver_all(&client, &notifications, &delivery_log));
        Self { queue, diagnostics }
    }

    pub fn notify(&self, notification: Notification) -> Result<(), String> {
        match self.queue.try_send(notification) {
            Ok(()) => Ok(()),
            Err(TrySendError::Full(Notification { summary, .. })) => {
                self.diagnostics.log(&format!("notification dropped, too many are waiting: {summary}"));
                Ok(())
            }
            Err(TrySendError::Disconnected(_)) => Err("the notification thread stopped".into()),
        }
    }
}

fn deliver_all(
    client: &TelegramClient,
    notifications: &Receiver<Notification>,
    diagnostics: &BackgroundOutput,
) {
    for notification in notifications {
        deliver(client, &notification, diagnostics);
    }
}

/// Retries until Telegram accepts the notification, which also keeps notifications in order.
fn deliver(client: &TelegramClient, notification: &Notification, diagnostics: &BackgroundOutput) {
    let summary = &notification.summary;
    let mut backoff = Backoff::new();
    while let Err(error) = client.send(&notification.text) {
        let delay = backoff.delay_after(&error);
        let reason = describe(&error);
        diagnostics
            .log(&format!("notification failed: {summary}: {reason}; retrying in {}s", delay.as_secs()));
        thread::sleep(delay);
    }
    diagnostics.log(&format!("notification sent: {summary}"));
}

fn describe(error: &SendError) -> String {
    match error {
        SendError::Temporary(reason) => reason.clone(),
        SendError::RateLimited { .. } => "Telegram asked to slow down".into(),
        SendError::Rejected { status, advice } => {
            format!("Telegram rejected it with HTTP {status}, {advice}")
        }
    }
}

struct Backoff {
    next_delay: Duration,
}

impl Backoff {
    fn new() -> Self {
        Self { next_delay: FIRST_RETRY_DELAY }
    }

    fn delay_after(&mut self, error: &SendError) -> Duration {
        match error {
            SendError::RateLimited { retry_after } => *retry_after,
            SendError::Rejected { .. } => REJECTED_RETRY_DELAY,
            SendError::Temporary(_) => {
                let delay = self.next_delay;
                self.next_delay = (delay * 2).min(MAX_RETRY_DELAY);
                delay
            }
        }
    }
}
