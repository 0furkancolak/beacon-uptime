use super::*;

fn at(text: &str) -> Timestamp {
    UtcOffset::default().parse_timestamp(text).unwrap()
}

fn sundays(start: &str, end: &str) -> Maintenance {
    Maintenance::Daily {
        start: start.parse().unwrap(),
        end: end.parse().unwrap(),
        days: vec![Weekday::Sunday],
        utc_offset: "+03:00".parse().unwrap(),
    }
}

#[test]
fn a_single_period_ends_at_its_end() {
    let period = Maintenance::Once { start: at("2026-12-25 02:00"), end: at("2026-12-25 03:00") };
    assert!(!period.covers(at("2026-12-25 01:59")));
    assert!(period.covers(at("2026-12-25 02:00")));
    assert!(!period.covers(at("2026-12-25 03:00")));
}

#[test]
fn a_weekly_period_uses_the_local_day() {
    let period = sundays("01:00", "02:00");
    assert!(period.covers(at("2026-12-26 22:30")), "it is already Sunday in the configured offset");
    assert!(!period.covers(at("2026-12-27 22:30")));
}

#[test]
fn a_period_over_midnight_belongs_to_the_day_it_starts() {
    let period = sundays("23:00", "01:00");
    assert!(period.covers(at("2026-12-27 20:30")), "Sunday 23:30");
    assert!(period.covers(at("2026-12-27 21:30")), "Monday 00:30");
    assert!(!period.covers(at("2026-12-26 21:30")), "Sunday 00:30");
    assert!(!period.covers(at("2026-12-27 22:00")), "Monday 01:00");
}
