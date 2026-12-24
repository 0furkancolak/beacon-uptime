//! Delivers notifications on its own thread, so a Telegram outage never delays the site checks.

use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

use crate::alert::Notification;
use crate::checks::Event;
use crate::output::BackgroundOutput;
use crate::telegram::{SendError, TelegramClient};

#[cfg(test)]
mod tests;

const FIRST_RETRY_DELAY: Duration = Duration::from_secs(1);
const MAX_RETRY_DELAY: Duration = Duration::from_secs(60);
const REJECTED_RETRY_DELAY: Duration = Duration::from_secs(30 * 60);

pub struct Notifier {
    queue: Sender<Notification>,
}

impl Notifier {
    /// Reports every delivery as an event, in the order the notifications were sent here.
    pub fn start(client: TelegramClient, events: Sender<Event>, diagnostics: BackgroundOutput) -> Self {
        let (queue, notifications) = mpsc::channel();
        thread::spawn(move || deliver_all(&client, &notifications, &events, &diagnostics));
        Self { queue }
    }

    pub fn send(&self, notifications: Vec<Notification>) -> Result<(), String> {
        for notification in notifications {
            self.queue.send(notification).map_err(|_| "the notification thread stopped")?;
        }
        Ok(())
    }
}

fn deliver_all(
    client: &TelegramClient,
    notifications: &Receiver<Notification>,
    events: &Sender<Event>,
    diagnostics: &BackgroundOutput,
) {
    for notification in notifications {
        deliver(client, &notification, diagnostics);
        if events.send(Event::NotificationDelivered).is_err() {
            return;
        }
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
