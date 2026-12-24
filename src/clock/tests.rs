use super::*;

#[test]
fn known_moments_are_formatted_as_utc() {
    assert_eq!(format_utc(0), "1970-01-01 00:00:00 UTC");
    assert_eq!(format_utc(951782399), "2000-02-28 23:59:59 UTC");
    assert_eq!(format_utc(951782400), "2000-02-29 00:00:00 UTC");
    assert_eq!(format_utc(1735689599), "2024-12-31 23:59:59 UTC");
    assert_eq!(format_utc(1735689600), "2025-01-01 00:00:00 UTC");
    assert_eq!(format_utc(1798151045), "2026-12-24 22:24:05 UTC");
    assert_eq!(format_utc(4107542400), "2100-03-01 00:00:00 UTC");
}
