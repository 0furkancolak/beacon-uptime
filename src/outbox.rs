//! Notifications that a channel has not accepted yet, oldest first.

use std::collections::VecDeque;

use crate::alert::Notification;
use crate::merge::merge_similar;

#[cfg(test)]
mod tests;

const CAPACITY: usize = 1000;

#[derive(Default)]
pub struct Outbox {
    waiting: VecDeque<Notification>,
    /// How many of the oldest ones the notifier already has.
    handed_over: usize,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Added {
    Queued,
    DroppedBecauseFull,
}

impl Outbox {
    pub fn restore(notifications: impl Iterator<Item = Notification>) -> Self {
        Self { waiting: notifications.take(CAPACITY).collect(), handed_over: 0 }
    }

    pub fn add(&mut self, notification: Notification) -> Added {
        if self.waiting.len() >= CAPACITY {
            return Added::DroppedBecauseFull;
        }
        self.waiting.push_back(notification);
        Added::Queued
    }

    pub fn waiting(&self) -> impl Iterator<Item = &Notification> {
        self.waiting.iter()
    }

    /// Similar ones are combined first, which also changes what is still waiting.
    pub fn hand_over_new(&mut self) -> Vec<Notification> {
        let new = self.waiting.split_off(self.handed_over);
        let new = merge_similar(&Vec::from(new));
        self.waiting.extend(new.iter().cloned());
        self.handed_over = self.waiting.len();
        new
    }

    /// The notifier delivers in order, so a delivery always concerns the oldest notification.
    pub fn confirm_oldest(&mut self) -> Option<Notification> {
        self.handed_over = self.handed_over.saturating_sub(1);
        self.waiting.pop_front()
    }
}
