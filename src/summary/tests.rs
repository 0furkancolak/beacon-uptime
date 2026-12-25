use super::*;
use crate::overview::OutageOverview;

fn at(text: &str) -> Timestamp {
    UtcOffset::default().parse_timestamp(text).unwrap()
}

fn schedule(period: Period) -> SummarySchedule {
    SummarySchedule {
        period,
        at: "09:00".parse().unwrap(),
        utc_offset: "+03:00".parse().unwrap(),
        channel_indices: vec![0],
    }
}

#[test]
fn a_daily_summary_is_due_once_per_day_in_local_time() {
    let daily = schedule(Period::Day);
    let yesterday = at("2026-12-24 06:00");
    assert!(!daily.is_due(yesterday, at("2026-12-25 05:59")));
    assert!(daily.is_due(yesterday, at("2026-12-25 06:00")));
    assert!(!daily.is_due(at("2026-12-25 06:00"), at("2026-12-25 20:00")));
}

#[test]
fn a_weekly_summary_waits_for_its_day() {
    let weekly = schedule(Period::Week(Weekday::Monday));
    // 21 and 28 December 2026 are Mondays.
    let sent = at("2026-12-21 06:00");
    assert!(!weekly.is_due(sent, at("2026-12-28 05:59")));
    assert!(weekly.is_due(sent, at("2026-12-28 06:00")));
    assert!(weekly.is_due(sent, at("2027-01-02 12:00")), "missed while the program was off");
}

fn site(label: &str, uptime_24h: Option<f64>) -> SiteOverview {
    SiteOverview {
        label: label.into(),
        address: String::new(),
        status: "up",
        response_time: None,
        recent_responses: Vec::new(),
        uptime_24h,
        uptime_7d: None,
        uptime_30d: None,
        detail: String::new(),
    }
}

#[test]
fn the_worst_site_comes_first_and_old_downtime_is_left_out() {
    let outage = |since: &str, until: &str| OutageOverview {
        site: "shop".into(),
        since: at(since),
        until: Some(at(until)),
        reason: String::new(),
    };
    let overview = Overview {
        at: at("2026-12-25 06:00"),
        sites: vec![site("new", None), site("blog", Some(100.0)), site("shop", Some(90.0))],
        outages: vec![
            outage("2026-12-24 05:00", "2026-12-24 06:10"),
            outage("2026-12-20 05:00", "2026-12-20 06:00"),
        ],
    };

    let text = create(Period::Day, &overview).text;

    let expected = "🔔 SUMMARY: last 24 hours\n3 site(s), 0 down now\n\
                    shop: 90.00%, 1 outage(s), 10m 0s down\nblog: 100.00%\nnew: -";
    assert_eq!(text, expected);
}
