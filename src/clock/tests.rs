use super::*;

const KNOWN_MOMENTS: [(u64, &str); 8] = [
    (0, "1970-01-01 00:00:00 UTC"),
    (951_782_399, "2000-02-28 23:59:59 UTC"),
    (951_782_400, "2000-02-29 00:00:00 UTC"),
    (1_735_689_599, "2024-12-31 23:59:59 UTC"),
    (1_735_689_600, "2025-01-01 00:00:00 UTC"),
    (1_798_151_045, "2026-12-24 22:24:05 UTC"),
    (4_107_542_400, "2100-03-01 00:00:00 UTC"),
    (LAST_EPOCH_SECS, "9999-12-31 23:59:59 UTC"),
];

#[test]
fn known_moments_are_formatted_as_utc() {
    for (epoch_secs, expected) in KNOWN_MOMENTS {
        assert_eq!(Timestamp(epoch_secs).to_string(), expected);
    }
    assert_eq!(Timestamp(1_798_151_045).to_rfc3339(), "2026-12-24T22:24:05Z");
}

#[test]
fn dates_convert_back_to_the_same_moment() {
    for (epoch_secs, _) in KNOWN_MOMENTS {
        assert_eq!(Timestamp(epoch_secs).to_utc().to_timestamp(), Some(Timestamp(epoch_secs)));
    }
}

#[test]
fn impossible_dates_are_refused() {
    let date = |year, month, day, hour| UtcDateTime { year, month, day, hour, minute: 0, second: 0 };
    assert!(date(2025, 2, 29, 0).to_timestamp().is_none());
    assert!(date(2025, 13, 1, 0).to_timestamp().is_none());
    assert!(date(2025, 1, 1, 24).to_timestamp().is_none());
    assert!(date(1969, 1, 1, 0).to_timestamp().is_none());
}

#[test]
fn out_of_range_seconds_are_refused_when_read_from_a_file() {
    assert!(Timestamp::try_from(LAST_EPOCH_SECS).is_ok());
    assert!(Timestamp::try_from(u64::MAX).is_err());
}

#[test]
fn a_clock_that_was_set_back_gives_no_negative_duration() {
    assert_eq!(Timestamp(5).since(Timestamp(9)), Duration::ZERO);
}
