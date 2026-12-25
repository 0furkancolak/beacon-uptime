//! `test-notify`: sends one test message to each channel when the user asks for it.

use crate::alert;
use crate::channel::Client;
use crate::clock::Timestamp;
use crate::config::{ChannelConfig, Config};
use crate::notifier::describe;
use crate::output;

#[derive(Debug, PartialEq, Eq)]
pub enum Summary {
    AllSent,
    SomeFailed,
}

pub fn run(config: &Config, only_channel: Option<&str>) -> Result<Summary, String> {
    let is_wanted = |channel: &&ChannelConfig| only_channel.is_none_or(|name| channel.name == name);
    let channels: Vec<_> = config.channels.iter().filter(is_wanted).collect();
    if channels.is_empty() {
        return Err("there is no channel with that name".into());
    }

    let mut summary = Summary::AllSent;
    for channel in channels {
        let result = Client::new(channel)?.send(&alert::for_test(Timestamp::now()));
        let outcome = match &result {
            Ok(()) => "sent".to_owned(),
            Err(error) => format!("failed, {}", describe(error)),
        };
        if result.is_err() {
            summary = Summary::SomeFailed;
        }
        output::print(&format!("{}: {outcome}\n", channel.name))?;
    }
    Ok(summary)
}
