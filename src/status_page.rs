//! Writes the overview as a single HTML file without scripts or external resources.

use std::path::{Path, PathBuf};

use crate::alert::format_duration;
use crate::atomic_file;
use crate::overview::{OutageOverview, Overview, SiteOverview, format_percent, format_response};

#[cfg(test)]
mod tests;

const MAX_SHOWN_OUTAGES: usize = 20;
const STYLE: &str = "\
:root{color-scheme:light dark}\
body{font:16px/1.5 system-ui,sans-serif;max-width:60rem;margin:2rem auto;padding:0 1rem}\
table{border-collapse:collapse;width:100%}\
th,td{text-align:left;padding:.4rem .8rem .4rem 0;border-bottom:1px solid #8884}\
.scroll{overflow-x:auto}\
.status{font-weight:600}\
.up{color:#1a7f37}.failing{color:#9a6700}.down{color:#cf222e}\
@media(prefers-color-scheme:dark){.up{color:#3fb950}.failing{color:#d29922}.down{color:#f85149}}";

/// Addresses may be internal or carry a key, so they are only shown on request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Addresses {
    Hidden,
    Shown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusPage {
    pub path: PathBuf,
    pub addresses: Addresses,
}

impl StatusPage {
    pub fn write(&self, overview: &Overview) -> Result<(), String> {
        write(&self.path, overview, self.addresses)
    }
}

pub fn write(path: &Path, overview: &Overview, addresses: Addresses) -> Result<(), String> {
    atomic_file::replace(path, render(overview, addresses).as_bytes())
        .map_err(|error| format!("the status page cannot be written: {}", error.kind()))
}

fn render(overview: &Overview, addresses: Addresses) -> String {
    let sites: String = overview.sites.iter().map(|site| site_row(site, addresses)).collect();
    format!(
        "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width\">\n\
         <meta name=\"robots\" content=\"noindex\">\n\
         <meta http-equiv=\"Content-Security-Policy\" \
         content=\"default-src 'none'; style-src 'unsafe-inline'\">\n\
         <meta http-equiv=\"refresh\" content=\"60\">\n\
         <title>{headline}</title>\n<style>{STYLE}</style>\n</head>\n<body>\n\
         <h1>{headline}</h1>\n<p>As of {at}</p>\n<div class=\"scroll\"><table>\n\
         <tr><th>Site</th><th>Status</th><th>Response</th><th>24 hours</th><th>7 days</th><th>30 days</th></tr>\n\
         {sites}</table></div>\n<h2>Recent outages</h2>\n{outages}</body>\n</html>\n",
        headline = headline(overview),
        at = overview.at,
        outages = outage_list(overview),
    )
}

fn headline(overview: &Overview) -> String {
    match overview.sites.iter().filter(|site| site.status == "down").count() {
        0 => "No outage".into(),
        1 => "1 site is down".into(),
        count => format!("{count} sites are down"),
    }
}

fn site_row(site: &SiteOverview, addresses: Addresses) -> String {
    let address = match addresses {
        Addresses::Hidden => String::new(),
        Addresses::Shown => format!("<br><small>{}</small>", escape(&site.address)),
    };
    format!(
        "<tr><td>{}{address}</td><td class=\"status {status}\">{status}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>\n",
        escape(&site.label),
        format_response(site.response_time),
        format_percent(site.uptime_24h),
        format_percent(site.uptime_7d),
        format_percent(site.uptime_30d),
        status = site.status,
    )
}

fn outage_list(overview: &Overview) -> String {
    if overview.outages.is_empty() {
        return "<p>None recorded.</p>\n".into();
    }
    let item = |outage: &OutageOverview| {
        let duration = format_duration(outage.duration(overview.at));
        let suffix = if outage.until.is_none() { ", still down" } else { "" };
        let (since, site, reason) = (outage.since, escape(&outage.site), escape(&outage.reason));
        format!("<li>{since}: {site}, {duration}{suffix} ({reason})</li>\n")
    };
    let items: String = overview.outages.iter().take(MAX_SHOWN_OUTAGES).map(item).collect();
    format!("<ul>\n{items}</ul>\n")
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}
