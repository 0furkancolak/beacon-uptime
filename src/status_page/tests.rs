use super::*;
use crate::clock::Timestamp;

fn overview() -> Overview {
    let site = SiteOverview {
        label: "<script>shop".into(),
        address: "https://intern.example/?key=1&x=\"2\"".into(),
        status: "down",
        response_time: None,
        recent_responses: Vec::new(),
        uptime_24h: Some(99.5),
        uptime_7d: None,
        uptime_30d: None,
        detail: "timed out".into(),
    };
    let outage = OutageOverview {
        site: "<script>shop".into(),
        since: Timestamp::from_epoch_secs(0),
        until: None,
        reason: "timed out".into(),
    };
    Overview { at: Timestamp::from_epoch_secs(60), sites: vec![site], outages: vec![outage] }
}

#[test]
fn names_are_escaped_and_addresses_hidden() {
    let page = render(&overview(), Addresses::Hidden);
    assert!(page.contains("&lt;script&gt;shop") && !page.contains("<script"), "{page}");
    assert!(!page.contains("intern.example"), "{page}");
    assert!(page.contains("<h1>1 site is down</h1>") && page.contains("1m 0s, still down"), "{page}");
}

#[test]
fn addresses_are_shown_and_escaped_on_request() {
    let page = render(&overview(), Addresses::Shown);
    assert!(page.contains("https://intern.example/?key=1&amp;x=&quot;2&quot;"), "{page}");
}
