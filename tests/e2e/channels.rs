//! Notification channels other than the default one.

use std::path::PathBuf;
use std::process::{Command, Output};

use serde_json::Value;

use crate::support::{MockServer, Program, Reply, command, write_config};
use crate::watch::wait_for_requests;

const SECRET_PATH: &str = "/hook/top-secret";

/// One server per channel type; the environment variables hold their secret URLs.
struct Channels {
    webhook: MockServer,
    ntfy: MockServer,
    slack: MockServer,
    discord: MockServer,
}

impl Channels {
    fn start() -> Self {
        let server = || MockServer::start(Reply::Status(200));
        Self { webhook: server(), ntfy: server(), slack: server(), discord: server() }
    }

    fn config(&self, sites: &str) -> PathBuf {
        let channel = |kind: &str| {
            format!(
                "[[channel]]\nname = 'my-{kind}'\ntype = '{kind}'\nurl_env = '{}_URL'\n",
                kind.to_uppercase()
            )
        };
        let channels: String = ["webhook", "ntfy", "slack", "discord"].map(channel).concat();
        let with_token = channels.replace("'NTFY_URL'", "'NTFY_URL'\ntoken_env = 'NTFY_TOKEN'");
        write_config(&format!("failure_threshold = 1\n{with_token}{sites}"))
    }

    fn command(&self) -> Command {
        let mut command = command();
        let url = |server: &MockServer| server.url() + SECRET_PATH;
        command
            .env("WEBHOOK_URL", url(&self.webhook))
            .env("NTFY_URL", url(&self.ntfy))
            .env("NTFY_TOKEN", "ntfy-secret")
            .env("SLACK_URL", url(&self.slack))
            .env("DISCORD_URL", url(&self.discord));
        command
    }
}

fn site(name: &str, url: &str, extra: &str) -> String {
    format!("[[site]]\nname = '{name}'\nurl = '{url}'\ninterval_secs = 1\n{extra}\n")
}

fn all_output(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned() + &String::from_utf8_lossy(&output.stderr)
}

fn json_body(server: &MockServer, index: usize) -> Value {
    serde_json::from_str(&server.requests()[index].body).unwrap()
}

#[test]
fn every_channel_type_gets_the_outage_in_its_own_format() {
    let channels = Channels::start();
    let broken = MockServer::start(Reply::Status(500));
    let config = channels.config(&site("shop", &broken.url(), ""));

    let program = Program::spawn(channels.command().arg(config));
    for name in ["my-webhook", "my-ntfy", "my-slack", "my-discord"] {
        program.wait_for_output(&format!("notification sent: DOWN shop ({name})"));
    }

    let webhook = json_body(&channels.webhook, 0);
    assert_eq!((webhook["event"].as_str(), webhook["sites"][0].as_str()), (Some("down"), Some("shop")));
    assert!(json_body(&channels.slack, 0)["text"].as_str().unwrap().contains("DOWN: shop"));
    assert!(json_body(&channels.discord, 0)["content"].as_str().unwrap().contains("DOWN: shop"));
    let ntfy = &channels.ntfy.requests()[0];
    assert_eq!(ntfy.path, SECRET_PATH);
    assert!(ntfy.body.contains("DOWN: shop"));
    assert!(ntfy.headers.contains(&"authorization: bearer ntfy-secret".into()), "{:?}", ntfy.headers);
    assert!(!program.output().contains("secret"), "{}", program.output());
}

#[test]
fn a_site_only_uses_the_channels_it_names() {
    let channels = Channels::start();
    let broken = MockServer::start(Reply::Status(500));
    let sites = site("first", &broken.url(), "channels = ['my-slack']")
        + &site("second", &broken.url(), "channels = ['my-discord']")
        + &site("silent", &broken.url(), "channels = []");

    let program = Program::spawn(channels.command().arg(channels.config(&sites)));
    program.wait_for_output("notification sent: DOWN first (my-slack)");
    program.wait_for_output("notification sent: DOWN second (my-discord)");
    program.wait_for_output("silent  DOWN");

    assert_eq!(channels.slack.request_count(), 1);
    assert_eq!(channels.discord.request_count(), 1);
    assert_eq!(channels.webhook.request_count() + channels.ntfy.request_count(), 0);
}

#[test]
fn a_failing_channel_does_not_hold_back_the_others() {
    let channels = Channels::start();
    channels.webhook.set_reply(Reply::Hang);
    channels.slack.set_reply(Reply::Status(500));
    let broken = MockServer::start(Reply::Status(500));
    let config = channels.config(&site("shop", &broken.url(), ""));

    let program = Program::spawn(channels.command().arg(&config));
    program.wait_for_output("notification sent: DOWN shop (my-discord)");
    wait_for_requests(&channels.slack, 2);
    program.wait_for_output("notification sent: DOWN shop (my-ntfy)");
    drop(program);

    // Only the channels that did not accept it get it again after a restart.
    channels.webhook.set_reply(Reply::Status(200));
    channels.slack.set_reply(Reply::Status(200));
    let restarted = Program::spawn(channels.command().arg(&config));
    restarted.wait_for_output("notification sent: DOWN shop (my-webhook)");
    restarted.wait_for_output("notification sent: DOWN shop (my-slack)");
    assert_eq!(channels.discord.request_count(), 1);
    assert_eq!(channels.ntfy.request_count(), 1);
}

#[test]
fn test_notify_reports_each_channel() {
    let channels = Channels::start();
    channels.slack.set_reply(Reply::Status(404));
    let config = channels.config(&site("shop", "http://127.0.0.1:1", ""));

    let output = channels.command().arg("test-notify").arg(&config).output().unwrap();
    let text = all_output(&output);
    assert_eq!(output.status.code(), Some(1), "{text}");
    assert!(
        text.contains("my-webhook: sent") && text.contains("my-slack: failed, rejected with HTTP 404"),
        "{text}"
    );
    assert!(!text.contains("secret"), "{text}");

    let output = channels.command().arg("test-notify").arg(&config).arg("my-discord").output().unwrap();
    assert!(output.status.success());
    assert_eq!((channels.discord.request_count(), channels.webhook.request_count()), (2, 1));
}

#[test]
fn a_missing_or_unsafe_channel_url_stops_the_start() {
    let channels = Channels::start();
    let config = channels.config(&site("shop", "http://127.0.0.1:1", ""));

    let missing = channels.command().env_remove("SLACK_URL").arg(&config).output().unwrap();
    assert_eq!(missing.status.code(), Some(2));
    assert!(all_output(&missing).contains("SLACK_URL is not set"));

    let unsafe_url = "http://example.com/top-secret";
    let refused = channels.command().env("SLACK_URL", unsafe_url).arg(&config).output().unwrap();
    assert_eq!(refused.status.code(), Some(2));
    assert!(all_output(&refused).contains("must use https://") && !all_output(&refused).contains("secret"));
}
