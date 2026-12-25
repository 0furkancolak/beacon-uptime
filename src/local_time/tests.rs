use super::*;

fn offset(text: &str) -> UtcOffset {
    text.parse().unwrap()
}

#[test]
fn local_dates_are_converted_to_utc() {
    let at = |zone: &str, text: &str| offset(zone).parse_timestamp(text).map(Timestamp::to_rfc3339);
    assert_eq!(at("+03:00", "2026-12-25 02:30").unwrap(), "2026-12-24T23:30:00Z");
    assert_eq!(at("-05:30", "2026-12-31 20:00").unwrap(), "2027-01-01T01:30:00Z");
    for broken in ["2026-12-25", "2026-13-01 00:00", "2026-02-30 00:00", "2026-1-1 00:00", "2026-01-01 24:00"]
    {
        assert!(at("+00:00", broken).is_err(), "{broken}");
    }
}

#[test]
fn day_and_time_follow_the_offset() {
    // A Thursday evening in UTC, already Friday in Istanbul.
    let moment = offset("+00:00").parse_timestamp("2026-12-24 22:15").unwrap();
    let local = offset("+03:00").local_time(moment);
    assert_eq!((local.weekday(), local.time), (Weekday::Friday, "01:15".parse().unwrap()));
    assert_eq!(local.day_before().weekday(), Weekday::Thursday);
    assert_eq!(offset("+03:00").timestamp(local), moment);
}

#[test]
fn malformed_offsets_and_times_are_refused() {
    for broken in ["", "3", "+3:00", "03:00", "+15:00", "+03:60", "Z"] {
        assert!(broken.parse::<UtcOffset>().is_err(), "{broken}");
    }
    for broken in ["24:00", "2:30", "02:60", "02", "0a:00"] {
        assert!(broken.parse::<TimeOfDay>().is_err(), "{broken}");
    }
}
