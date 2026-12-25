//! `[summary]`.

use serde::Deserialize;

use super::ChannelConfig;
use super::site::find_channels;
use crate::local_time::UtcOffset;
use crate::summary::{Period, SummarySchedule};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawSummary {
    every: Every,
    at: String,
    weekday: Option<String>,
    channels: Option<Vec<String>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Every {
    Day,
    Week,
}

pub fn validate(
    raw: RawSummary,
    utc_offset: UtcOffset,
    channels: &[ChannelConfig],
) -> Result<SummarySchedule, String> {
    let period = match (raw.every, raw.weekday) {
        (Every::Day, None) => Period::Day,
        (Every::Day, Some(_)) => return Err("summary.weekday needs every = \"week\"".into()),
        (Every::Week, None) => return Err("summary.weekday is missing".into()),
        (Every::Week, Some(day)) => {
            Period::Week(day.parse().map_err(|reason| format!("summary.weekday {reason}"))?)
        }
    };
    Ok(SummarySchedule {
        period,
        at: raw.at.parse().map_err(|reason| format!("summary.at {reason}"))?,
        utc_offset,
        channel_indices: find_channels(raw.channels.as_deref(), channels)
            .map_err(|reason| format!("summary.{reason}"))?,
    })
}
