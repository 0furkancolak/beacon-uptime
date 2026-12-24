//! Minimal Telegram Bot API client.

use std::time::Duration;

use ureq::Agent;

use crate::http;

#[cfg(test)]
mod tests;

const TOKEN_VARIABLE: &str = "TELEGRAM_BOT_TOKEN";
const CHAT_ID_VARIABLE: &str = "TELEGRAM_CHAT_ID";
const MAX_CREDENTIAL_BYTES: usize = 256;
/// Generous because giving up on a message that Telegram has already accepted sends it twice.
const SEND_TIMEOUT: Duration = Duration::from_secs(60);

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

pub struct TelegramClient {
    agent: Agent,
    send_message_url: String,
    chat_id: String,
}

impl TelegramClient {
    pub fn new(base_url: &str, credentials: Credentials) -> Self {
        Self {
            agent: http::new_agent(SEND_TIMEOUT),
            send_message_url: format!("{base_url}/bot{}/sendMessage", credentials.token),
            chat_id: credentials.chat_id,
        }
    }

    pub fn send(&self, text: &str) -> Result<(), String> {
        let form = [("chat_id", self.chat_id.as_str()), ("text", text)];
        let response = self
            .agent
            .post(&self.send_message_url)
            .send_form(form)
            .map_err(|error| http::describe_error(&error))?;
        if response.status().is_success() {
            return Ok(());
        }
        Err(format!("Telegram answered HTTP {}", response.status().as_u16()))
    }
}
