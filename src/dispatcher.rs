//! Hands notifications to the channels and remembers what each channel has not accepted yet.

use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use crate::alert::Notification;
use crate::channel::Client;
use crate::checks::Event;
use crate::config::ChannelConfig;
use crate::notifier::Notifier;
use crate::outbox::{Added, Outbox};
use crate::output::BackgroundOutput;
use crate::state::PendingNotification;

pub struct Dispatcher {
    channels: Vec<Channel>,
    grouping_time: Duration,
    diagnostics: BackgroundOutput,
}

struct Channel {
    name: String,
    outbox: Outbox,
    notifier: Notifier,
    /// `None` if there is nothing new to hand over.
    hand_over_at: Option<Instant>,
}

impl Dispatcher {
    pub fn start(
        configs: &[ChannelConfig],
        grouping_time: Duration,
        pending: Vec<PendingNotification>,
        events: &Sender<Event>,
        diagnostics: &BackgroundOutput,
    ) -> Result<Self, String> {
        // Every secret is read before the first thread starts.
        let clients = configs.iter().map(Client::new).collect::<Result<Vec<_>, _>>()?;
        let mut channels = Vec::new();
        for (channel_index, (config, client)) in configs.iter().zip(clients).enumerate() {
            let for_channel = pending.iter().filter(|pending| pending.channel == config.name);
            channels.push(Channel {
                name: config.name.clone(),
                outbox: Outbox::restore(for_channel.map(|pending| pending.notification.clone())),
                notifier: Notifier::start(channel_index, client, events.clone(), diagnostics.clone()),
                hand_over_at: Some(Instant::now()),
            });
        }
        let dispatcher = Self { channels, grouping_time, diagnostics: diagnostics.clone() };
        dispatcher.log_restored(pending.len());
        Ok(dispatcher)
    }

    fn log_restored(&self, stored: usize) {
        let restored: usize = self.channels.iter().map(|channel| channel.outbox.waiting().count()).sum();
        if restored > 0 {
            self.diagnostics
                .log(&format!("{restored} notification(s) from the last run are still to be sent"));
        }
        if stored > restored {
            let lost = stored - restored;
            self.diagnostics.log(&format!("{lost} notification(s) dropped, their channel no longer exists"));
        }
    }

    /// New notifications wait for a moment, so that similar ones can be sent as one.
    pub fn queue(&mut self, channel_indices: &[usize], notification: &Notification) {
        let hand_over_at = Instant::now() + self.grouping_time;
        for index in channel_indices {
            let channel = &mut self.channels[*index];
            if channel.outbox.add(notification.clone()) == Added::DroppedBecauseFull {
                let summary = &notification.summary;
                self.diagnostics.log(&format!("notification dropped, too many are waiting: {summary}"));
            }
            channel.hand_over_at.get_or_insert(hand_over_at);
        }
    }

    pub fn next_hand_over_at(&self) -> Option<Instant> {
        self.channels.iter().filter_map(|channel| channel.hand_over_at).min()
    }

    pub fn send_due(&mut self) -> Result<(), String> {
        let now = Instant::now();
        let is_due = |channel: &&mut Channel| channel.hand_over_at.is_some_and(|at| at <= now);
        for channel in self.channels.iter_mut().filter(is_due) {
            channel.hand_over_at = None;
            channel.notifier.send(channel.outbox.hand_over_new())?;
        }
        Ok(())
    }

    pub fn confirm(&mut self, channel_index: usize) -> Option<Delivered> {
        let channel = &mut self.channels[channel_index];
        let notification = channel.outbox.confirm_oldest()?;
        Some(Delivered { summary: notification.summary, channel: channel.name.clone() })
    }

    pub fn log_delivery(&self, delivered: &Delivered) {
        self.diagnostics.log(&format!("notification sent: {} ({})", delivered.summary, delivered.channel));
    }

    pub fn pending(&self) -> Vec<PendingNotification> {
        let of_channel = |channel: &Channel| -> Vec<PendingNotification> {
            let pending = |notification: &Notification| PendingNotification {
                channel: channel.name.clone(),
                notification: notification.clone(),
            };
            channel.outbox.waiting().map(pending).collect()
        };
        self.channels.iter().flat_map(of_channel).collect()
    }
}

pub struct Delivered {
    summary: String,
    channel: String,
}
