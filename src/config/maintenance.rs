//! `[[maintenance]]`.

use serde::Deserialize;

use super::Site;
use crate::local_time::{UtcOffset, Weekday};
use crate::maintenance::Maintenance;

const MAX_PERIODS: usize = 100;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawMaintenance {
    start: Option<String>,
    end: Option<String>,
    daily_start: Option<String>,
    daily_end: Option<String>,
    days: Option<Vec<String>>,
    sites: Option<Vec<String>>,
    groups: Option<Vec<String>>,
}

/// Gives every period to the sites it is about.
pub fn assign(raw: Vec<RawMaintenance>, utc_offset: UtcOffset, sites: &mut [Site]) -> Result<(), String> {
    if raw.len() > MAX_PERIODS {
        return Err(format!("at most {MAX_PERIODS} maintenance periods are supported"));
    }
    for (index, raw) in raw.iter().enumerate() {
        assign_one(raw, utc_offset, sites)
            .map_err(|reason| format!("maintenance number {}: {reason}", index + 1))?;
    }
    Ok(())
}

fn assign_one(raw: &RawMaintenance, utc_offset: UtcOffset, sites: &mut [Site]) -> Result<(), String> {
    let maintenance = parse(raw, utc_offset)?;
    let names = raw.sites.as_deref().unwrap_or_default();
    let groups = raw.groups.as_deref().unwrap_or_default();
    if names.iter().any(|name| !sites.iter().any(|site| site.name == *name)) {
        return Err("sites names a site that does not exist".into());
    }
    if groups.iter().any(|group| !sites.iter().any(|site| site.group.as_ref() == Some(group))) {
        return Err("groups names a group that does not exist".into());
    }

    let is_for_all = raw.sites.is_none() && raw.groups.is_none();
    for site in sites {
        let is_in_group = site.group.as_ref().is_some_and(|group| groups.contains(group));
        if is_for_all || is_in_group || names.contains(&site.name) {
            site.maintenance.push(maintenance.clone());
        }
    }
    Ok(())
}

fn parse(raw: &RawMaintenance, utc_offset: UtcOffset) -> Result<Maintenance, String> {
    match (&raw.start, &raw.end, &raw.daily_start, &raw.daily_end) {
        (Some(start), Some(end), None, None) if raw.days.is_none() => {
            let start = utc_offset.parse_timestamp(start).map_err(|reason| format!("start {reason}"))?;
            let end = utc_offset.parse_timestamp(end).map_err(|reason| format!("end {reason}"))?;
            if end <= start {
                return Err("end must be later than start".into());
            }
            Ok(Maintenance::Once { start, end })
        }
        (None, None, Some(start), Some(end)) => {
            let start = start.parse().map_err(|reason| format!("daily_start {reason}"))?;
            let end = end.parse().map_err(|reason| format!("daily_end {reason}"))?;
            if start == end {
                return Err("daily_start and daily_end must differ".into());
            }
            Ok(Maintenance::Daily { start, end, days: parse_days(raw.days.as_deref())?, utc_offset })
        }
        _ => Err("needs either start and end, or daily_start and daily_end with optional days".into()),
    }
}

fn parse_days(days: Option<&[String]>) -> Result<Vec<Weekday>, String> {
    match days {
        None => Ok(Weekday::ALL.to_vec()),
        Some([]) => Err("days is empty".into()),
        Some(days) => {
            let parse = |day: &String| day.parse().map_err(|reason| format!("each of days {reason}"));
            days.iter().map(parse).collect()
        }
    }
}
