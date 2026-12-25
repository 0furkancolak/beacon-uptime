//! Delivers the notifications of one channel on its own thread, so an outage there delays nothing else.

use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

use crate::alert::Notification;
use crate::channel::{Client, SendError};
use crate::checks::Event;
use crate::output::BackgroundOutput;

#[cfg(test)]
mod tests;

const FIRST_RETRY_DELAY: Duration = Duration::from_secs(1);
const MAX_RETRY_DELAY: Duration = Duration::from_secs(60);
const REJECTED_RETRY_DELAY: Duration = Duration::from_secs(30 * 60);

pub struct Notifier {
    queue: Sender<Notification>,
}

struct Courier {
    channel_index: usize,
    client: Client,
    events: Sender<Event>,
    diagnostics: BackgroundOutput,
}

impl Notifier {
    /// Reports every delivery as an event, in the order the notifications were sent here.
    pub fn start(
        channel_index: usize,
        client: Client,
        events: Sender<Event>,
        diagnostics: BackgroundOutput,
    ) -> Self {
        let (queue, notifications) = mpsc::channel();
        let courier = Courier { channel_index, client, events, diagnostics };
        thread::spawn(move || courier.deliver_all(&notifications));
        Self { queue }
    }

    pub fn send(&self, notifications: Vec<Notification>) -> Result<(), String> {
        for notification in notifications {
            self.queue.send(notification).map_err(|_| "a notification thread stopped")?;
        }
        Ok(())
    }
}

impl Courier {
    fn deliver_all(&self, notifications: &Receiver<Notification>) {
        for notification in notifications {
            self.deliver(&notification);
            let delivered = Event::NotificationDelivered { channel_index: self.channel_index };
            if self.events.send(delivered).is_err() {
                return;
            }
        }
    }

    /// Retries until the notification is accepted, which also keeps notifications in order.
    fn deliver(&self, notification: &Notification) {
        let summary = &notification.summary;
        let mut backoff = Backoff::new();
        while let Err(error) = self.client.send(notification) {
            let delay = backoff.delay_after(&error);
            let reason = describe(&error);
            self.diagnostics
                .log(&format!("notification failed: {summary}: {reason}; retrying in {}s", delay.as_secs()));
            thread::sleep(delay);
        }
    }
}

pub fn describe(error: &SendError) -> String {
    match error {
        SendError::Temporary(reason) => reason.clone(),
        SendError::RateLimited { retry_after } => {
            format!("the channel asked to wait {}s", retry_after.as_secs())
        }
        SendError::Rejected { status, advice } => format!("rejected with HTTP {status}, {advice}"),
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
