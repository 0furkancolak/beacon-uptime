//! Generic JSON webhook, ntfy, and webhooks compatible with Slack or Discord.

use serde_json::{Value, json};
use ureq::Agent;
use ureq::http::Response;

use super::{SEND_TIMEOUT, SendError, read_retry_after, truncate};
use crate::alert::{Kind, Notification};
use crate::config::{WebhookFormat, WebhookSettings, check_secret_url};
use crate::http;
use crate::secret::EnvVariable;
use crate::tls::TrustedRoots;

#[cfg(test)]
mod tests;

const DISCORD_MAX_CHARS: usize = 2000;
const NTFY_MAX_CHARS: usize = 1000;

pub struct WebhookClient {
    agent: Agent,
    format: WebhookFormat,
    url: String,
    authorization: Option<String>,
}

impl WebhookClient {
    pub fn new(settings: &WebhookSettings) -> Result<Self, String> {
        let url = settings.url.read()?;
        check_secret_url(&url).map_err(|reason| format!("the URL in {} {reason}", settings.url.name()))?;
        let authorization = settings.token.as_ref().map(read_bearer_token).transpose()?;
        let agent = http::new_agent(SEND_TIMEOUT, &TrustedRoots::BuiltIn, http::Redirects::Return);
        Ok(Self { agent, format: settings.format, url, authorization })
    }

    pub fn send(&self, notification: &Notification) -> Result<(), SendError> {
        let mut request = self.agent.post(&self.url).content_type(content_type(self.format));
        if let Some(authorization) = &self.authorization {
            request = request.header("Authorization", authorization);
        }
        if self.format == WebhookFormat::Ntfy && notification.kind == Kind::Down {
            request = request.header("Priority", "high");
        }
        let response = request
            .send(body(self.format, notification))
            .map_err(|error| SendError::Temporary(http::describe_error(&error)))?;
        if response.status().is_success() {
            return Ok(());
        }
        Err(describe_refusal(response))
    }
}

fn read_bearer_token(variable: &EnvVariable) -> Result<String, String> {
    let token = variable.read()?;
    if token.chars().all(|c| c.is_ascii_graphic()) {
        return Ok(format!("Bearer {token}"));
    }
    Err(variable.invalid())
}

fn describe_refusal(response: Response<ureq::Body>) -> SendError {
    let status = response.status().as_u16();
    let temporary = SendError::Temporary(format!("the channel answered HTTP {status}"));
    match status {
        400 | 401 | 403 | 404 | 410 => {
            SendError::Rejected { status, advice: "check the URL and the token of this channel" }
        }
        429 => {
            read_retry_after(response).map_or(temporary, |retry_after| SendError::RateLimited { retry_after })
        }
        _ => temporary,
    }
}

fn content_type(format: WebhookFormat) -> &'static str {
    match format {
        WebhookFormat::Ntfy => "text/plain; charset=utf-8",
        WebhookFormat::Json | WebhookFormat::Slack | WebhookFormat::Discord => "application/json",
    }
}

fn body(format: WebhookFormat, notification: &Notification) -> String {
    let text = &notification.text;
    match format {
        WebhookFormat::Json => to_json(&json!({
            "event": notification.kind,
            "sites": notification.sites,
            "summary": notification.summary,
            "text": text,
        })),
        WebhookFormat::Ntfy => truncate(text, NTFY_MAX_CHARS),
        WebhookFormat::Slack => to_json(&json!({ "text": escape_for_slack(text) })),
        // Without `allowed_mentions` a site name such as "@everyone" would alert the whole server.
        WebhookFormat::Discord => to_json(&json!({
            "content": truncate(text, DISCORD_MAX_CHARS),
            "allowed_mentions": { "parse": [] },
        })),
    }
}

fn to_json(value: &Value) -> String {
    value.to_string()
}

fn escape_for_slack(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}
