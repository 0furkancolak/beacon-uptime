//! `[telegram]` and `[[channel]]`.

use std::collections::HashSet;

use serde::Deserialize;

use super::{check_name, check_secret_url};
use crate::secret::EnvVariable;

/// The channel that exists when none is configured.
pub const DEFAULT_CHANNEL: &str = "telegram";
const MAX_CHANNELS: usize = 20;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelConfig {
    pub name: String,
    pub kind: ChannelKind,
}

impl ChannelConfig {
    pub fn secrets(&self) -> Vec<&EnvVariable> {
        match &self.kind {
            ChannelKind::Telegram(telegram) => vec![&telegram.token, &telegram.chat_id],
            ChannelKind::Webhook(webhook) => [&webhook.url].into_iter().chain(&webhook.token).collect(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChannelKind {
    Telegram(TelegramSettings),
    Webhook(WebhookSettings),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TelegramSettings {
    pub base_url: String,
    pub token: EnvVariable,
    pub chat_id: EnvVariable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebhookSettings {
    pub format: WebhookFormat,
    /// Such URLs contain a secret, so only the variable that holds it is configured.
    pub url: EnvVariable,
    pub token: Option<EnvVariable>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WebhookFormat {
    Json,
    Ntfy,
    Slack,
    Discord,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawTelegram {
    base_url: String,
}

impl Default for RawTelegram {
    fn default() -> Self {
        Self { base_url: "https://api.telegram.org".into() }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawChannel {
    name: String,
    r#type: RawChannelType,
    url_env: Option<String>,
    token_env: Option<String>,
    chat_id_env: Option<String>,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum RawChannelType {
    Telegram,
    Webhook,
    Ntfy,
    Slack,
    Discord,
}

pub fn validate(raw_channels: Vec<RawChannel>, telegram: &RawTelegram) -> Result<Vec<ChannelConfig>, String> {
    let base_url = validate_telegram_base_url(&telegram.base_url)?;
    if raw_channels.is_empty() {
        let kind = telegram_kind(base_url, None, None)?;
        return Ok(vec![ChannelConfig { name: DEFAULT_CHANNEL.into(), kind }]);
    }
    if raw_channels.len() > MAX_CHANNELS {
        return Err(format!("at most {MAX_CHANNELS} channels are supported"));
    }

    let mut seen_names = HashSet::new();
    let mut channels = Vec::with_capacity(raw_channels.len());
    for raw in raw_channels {
        check_name("channel", &raw.name)?;
        let name = raw.name.clone();
        if !seen_names.insert(name.clone()) {
            return Err(format!("channel name {name:?} is used more than once"));
        }
        let kind =
            validate_kind(raw, base_url.clone()).map_err(|reason| format!("channel {name:?}: {reason}"))?;
        channels.push(ChannelConfig { name, kind });
    }
    Ok(channels)
}

fn validate_kind(raw: RawChannel, base_url: String) -> Result<ChannelKind, String> {
    let format = match raw.r#type {
        RawChannelType::Telegram if raw.url_env.is_some() => {
            return Err("url_env is not used by telegram channels".into());
        }
        RawChannelType::Telegram => return telegram_kind(base_url, raw.token_env, raw.chat_id_env),
        RawChannelType::Webhook => WebhookFormat::Json,
        RawChannelType::Ntfy => WebhookFormat::Ntfy,
        RawChannelType::Slack => WebhookFormat::Slack,
        RawChannelType::Discord => WebhookFormat::Discord,
    };
    if raw.chat_id_env.is_some() {
        return Err("chat_id_env is only used by telegram channels".into());
    }
    let url_env = raw.url_env.ok_or("url_env is missing")?;
    Ok(ChannelKind::Webhook(WebhookSettings {
        format,
        url: variable("url_env", url_env)?,
        token: raw.token_env.map(|name| variable("token_env", name)).transpose()?,
    }))
}

fn telegram_kind(
    base_url: String,
    token_env: Option<String>,
    chat_id_env: Option<String>,
) -> Result<ChannelKind, String> {
    Ok(ChannelKind::Telegram(TelegramSettings {
        base_url,
        token: variable("token_env", token_env.unwrap_or("TELEGRAM_BOT_TOKEN".into()))?,
        chat_id: variable("chat_id_env", chat_id_env.unwrap_or("TELEGRAM_CHAT_ID".into()))?,
    }))
}

pub fn variable(field: &str, name: String) -> Result<EnvVariable, String> {
    EnvVariable::new(name).map_err(|reason| format!("{field} {reason}"))
}

/// The token is part of the request path, so the same rules apply as for a URL with a secret.
fn validate_telegram_base_url(url: &str) -> Result<String, String> {
    check_secret_url(url).map_err(|reason| format!("telegram.base_url {reason}"))?;
    if url.contains('?') {
        return Err("telegram.base_url must not contain a query".into());
    }
    Ok(url.trim_end_matches('/').to_owned())
}
