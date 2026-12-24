//! Minimal Telegram Bot API client.

use std::time::Duration;

use serde::Deserialize;
use ureq::http::Response;
use ureq::{Agent, Body};

use crate::http;
use crate::tls::TrustedRoots;

#[cfg(test)]
mod tests;

const TOKEN_VARIABLE: &str = "TELEGRAM_BOT_TOKEN";
const CHAT_ID_VARIABLE: &str = "TELEGRAM_CHAT_ID";
const MAX_CREDENTIAL_BYTES: usize = 256;
/// Generous because giving up on a message that Telegram has already accepted sends it twice.
const SEND_TIMEOUT: Duration = Duration::from_secs(60);

const MAX_REFUSAL_BYTES: u64 = 64 * 1024;
const MIN_RETRY_AFTER: Duration = Duration::from_secs(1);
/// Protects against a nonsensical value that would silence notifications for good.
const MAX_RETRY_AFTER: Duration = Duration::from_secs(24 * 60 * 60);

/// Deliberately has no `Debug` or `Display`, so it cannot be logged by accident.
pub struct Credentials {
    token: String,
    chat_id: String,
}

impl Credentials {
    pub fn from_env() -> Result<Self, String> {
        Ok(Self {
            token: read_variable(TOKEN_VARIABLE, is_token_char)?,
            chat_id: read_variable(CHAT_ID_VARIABLE, is_chat_id_char)?,
        })
    }
}

fn read_variable(name: &str, is_allowed: fn(char) -> bool) -> Result<String, String> {
    let value = std::env::var_os(name).ok_or_else(|| format!("{name} is not set"))?;
    // The error names the variable only: its value is a secret even when it is malformed.
    let value = value.into_string().map_err(|_| format!("{name} is not valid"))?;
    if !is_valid_credential(&value, is_allowed) {
        return Err(format!("{name} is not valid"));
    }
    Ok(value)
}

fn is_valid_credential(value: &str, is_allowed: fn(char) -> bool) -> bool {
    !value.is_empty() && value.len() <= MAX_CREDENTIAL_BYTES && value.chars().all(is_allowed)
}

/// The token becomes part of the URL path, so characters with a meaning there are refused.
fn is_token_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, ':' | '_' | '-')
}

fn is_chat_id_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '@' | '_' | '-')
}

#[derive(Debug, PartialEq, Eq)]
pub enum SendError {
    Temporary(String),
    RateLimited {
        retry_after: Duration,
    },
    /// Sending again cannot help until somebody fixes the bot or its settings.
    Rejected {
        status: u16,
        advice: &'static str,
    },
}

pub struct TelegramClient {
    agent: Agent,
    send_message_url: String,
    chat_id: String,
}

impl TelegramClient {
    pub fn new(base_url: &str, credentials: Credentials) -> Self {
        Self {
            agent: http::new_agent(SEND_TIMEOUT, &TrustedRoots::BuiltIn),
            send_message_url: format!("{base_url}/bot{}/sendMessage", credentials.token),
            chat_id: credentials.chat_id,
        }
    }

    pub fn send(&self, text: &str) -> Result<(), SendError> {
        let form = [("chat_id", self.chat_id.as_str()), ("text", text)];
        let response = self
            .agent
            .post(&self.send_message_url)
            .send_form(form)
            .map_err(|error| SendError::Temporary(http::describe_error(&error)))?;
        if response.status().is_success() {
            return Ok(());
        }
        Err(describe_refusal(response))
    }
}

fn describe_refusal(response: Response<Body>) -> SendError {
    let status = response.status().as_u16();
    match status {
        // Telegram answers 404 when the token does not even look like one.
        401 | 404 => SendError::Rejected { status, advice: "check TELEGRAM_BOT_TOKEN" },
        400 | 403 => SendError::Rejected {
            status,
            advice: "check TELEGRAM_CHAT_ID and that the bot is allowed to write to that chat",
        },
        429 => match read_retry_after(response) {
            Some(retry_after) => SendError::RateLimited { retry_after },
            None => SendError::Temporary(describe_status(status)),
        },
        _ => SendError::Temporary(describe_status(status)),
    }
}

fn describe_status(status: u16) -> String {
    format!("Telegram answered HTTP {status}")
}

#[derive(Deserialize)]
struct RefusalBody {
    parameters: RefusalParameters,
}

#[derive(Deserialize)]
struct RefusalParameters {
    retry_after: u64,
}

fn read_retry_after(response: Response<Body>) -> Option<Duration> {
    let body = response.into_body().into_with_config().limit(MAX_REFUSAL_BYTES).read_to_vec().ok()?;
    parse_retry_after(&body)
}

fn parse_retry_after(body: &[u8]) -> Option<Duration> {
    let refusal: RefusalBody = serde_json::from_slice(body).ok()?;
    Some(Duration::from_secs(refusal.parameters.retry_after).clamp(MIN_RETRY_AFTER, MAX_RETRY_AFTER))
}
