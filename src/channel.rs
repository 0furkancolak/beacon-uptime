//! Places that notifications are sent to.

use std::time::Duration;

use serde_json::Value;
use ureq::Body;
use ureq::http::Response;

use crate::alert::Notification;
use crate::config::{ChannelConfig, ChannelKind};

mod telegram;
mod webhook;

#[cfg(test)]
mod tests;

/// Generous because giving up on a message that was already accepted sends it twice.
const SEND_TIMEOUT: Duration = Duration::from_secs(60);
const MAX_REFUSAL_BYTES: u64 = 64 * 1024;
const MIN_RETRY_AFTER: Duration = Duration::from_secs(1);
/// Protects against a nonsensical value that would silence notifications for good.
const MAX_RETRY_AFTER: Duration = Duration::from_secs(24 * 60 * 60);

#[derive(Debug, PartialEq, Eq)]
pub enum SendError {
    Temporary(String),
    RateLimited {
        retry_after: Duration,
    },
    /// Sending again cannot help until somebody fixes the service or its settings.
    Rejected {
        status: u16,
        advice: &'static str,
    },
}

/// Holds secrets, so it deliberately has no `Debug`.
pub enum Client {
    Telegram(telegram::TelegramClient),
    Webhook(webhook::WebhookClient),
}

impl Client {
    /// Reads the secrets of the channel from the environment.
    pub fn new(config: &ChannelConfig) -> Result<Self, String> {
        let client = match &config.kind {
            ChannelKind::Telegram(settings) => telegram::TelegramClient::new(settings).map(Self::Telegram),
            ChannelKind::Webhook(settings) => webhook::WebhookClient::new(settings).map(Self::Webhook),
        };
        client.map_err(|reason| format!("channel {}: {reason}", config.name))
    }

    pub fn send(&self, notification: &Notification) -> Result<(), SendError> {
        match self {
            Self::Telegram(client) => client.send(&notification.text),
            Self::Webhook(client) => client.send(notification),
        }
    }
}

/// Reads how long the service wants to be left alone, from the header or from the JSON body.
fn read_retry_after(response: Response<Body>) -> Option<Duration> {
    let header = response.headers().get("retry-after").and_then(|value| value.to_str().ok());
    if let Some(secs) = header.and_then(|text| text.trim().parse().ok()) {
        return Some(bounded_wait(secs));
    }
    let body = response.into_body().into_with_config().limit(MAX_REFUSAL_BYTES).read_to_vec().ok()?;
    parse_retry_after(&body)
}

fn parse_retry_after(body: &[u8]) -> Option<Duration> {
    let refusal: Value = serde_json::from_slice(body).ok()?;
    // Telegram nests the value, Discord does not and uses fractions of a second.
    let value = refusal.pointer("/parameters/retry_after").or(refusal.get("retry_after"))?;
    value.as_f64().filter(|secs| *secs >= 0.0).map(bounded_wait)
}

fn bounded_wait(secs: f64) -> Duration {
    let longest = MAX_RETRY_AFTER.as_secs_f64();
    Duration::from_secs_f64(secs.ceil().min(longest)).max(MIN_RETRY_AFTER)
}

/// Cuts at a character boundary and marks the cut.
fn truncate(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_owned();
    }
    text.chars().take(max_chars.saturating_sub(1)).chain(['…']).collect()
}
