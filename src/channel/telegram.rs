//! Minimal Telegram Bot API client.

use ureq::http::Response;
use ureq::{Agent, Body};

use super::{SEND_TIMEOUT, SendError, read_retry_after, truncate};
use crate::config::TelegramSettings;
use crate::http;
use crate::secret::EnvVariable;
use crate::tls::TrustedRoots;

#[cfg(test)]
mod tests;

const MAX_CREDENTIAL_BYTES: usize = 256;
const MAX_TEXT_CHARS: usize = 4000;

fn read_credential(variable: &EnvVariable, is_allowed: fn(char) -> bool) -> Result<String, String> {
    let value = variable.read()?;
    if is_valid_credential(&value, is_allowed) { Ok(value) } else { Err(variable.invalid()) }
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

pub struct TelegramClient {
    agent: Agent,
    send_message_url: String,
    chat_id: String,
}

impl TelegramClient {
    pub fn new(settings: &TelegramSettings) -> Result<Self, String> {
        let token = read_credential(&settings.token, is_token_char)?;
        let chat_id = read_credential(&settings.chat_id, is_chat_id_char)?;
        Ok(Self {
            agent: http::new_agent(SEND_TIMEOUT, &TrustedRoots::BuiltIn, http::Redirects::Return),
            send_message_url: format!("{}/bot{token}/sendMessage", settings.base_url),
            chat_id,
        })
    }

    pub fn send(&self, text: &str) -> Result<(), SendError> {
        let form = [("chat_id", self.chat_id.as_str()), ("text", &truncate(text, MAX_TEXT_CHARS))];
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
        401 | 404 => SendError::Rejected {
            status,
            advice: "check TELEGRAM_BOT_TOKEN (or the token_env of this channel)",
        },
        400 | 403 => SendError::Rejected {
            status,
            advice: "check TELEGRAM_CHAT_ID (or the chat_id_env of this channel) and that the bot is allowed to write to that chat",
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
