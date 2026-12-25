//! Combines many similar notifications into one, so a shared cause does not flood a channel.

use crate::alert::{Kind, Notification};

#[cfg(test)]
mod tests;

/// Fewer than this stay separate, because the full messages say more.
const MIN_MERGED: usize = 3;
const MAX_LISTED: usize = 20;

/// Only neighbours are combined, so an outage and its recovery never change places.
pub fn merge_similar(notifications: &[Notification]) -> Vec<Notification> {
    let runs = notifications.chunk_by(|first, second| first.kind == second.kind);
    let merge_run = |run: &[Notification]| match run {
        [first, ..] if run.len() >= MIN_MERGED && is_about_sites(first.kind) => vec![merge(first.kind, run)],
        _ => run.to_vec(),
    };
    runs.flat_map(merge_run).collect()
}

fn is_about_sites(kind: Kind) -> bool {
    match kind {
        Kind::Down | Kind::Up | Kind::Reminder | Kind::Slow | Kind::NormalSpeed | Kind::Certificate => true,
        Kind::Summary | Kind::Test | Kind::Unknown => false,
    }
}

fn merge(kind: Kind, run: &[Notification]) -> Notification {
    let headline = format!("{}: {} sites", kind.headline(), run.len());
    let mut lines = vec![format!("{} {headline}", kind.symbol())];
    lines.extend(run.iter().take(MAX_LISTED).map(|notification| notification.short.clone()));
    if run.len() > MAX_LISTED {
        lines.push(format!("and {} more", run.len() - MAX_LISTED));
    }
    Notification {
        kind,
        sites: run.iter().flat_map(|notification| notification.sites.clone()).collect(),
        summary: headline.clone(),
        text: lines.join("\n"),
        short: headline,
    }
}
