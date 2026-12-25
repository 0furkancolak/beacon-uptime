use super::*;
use crate::clock::Timestamp;

const SINCE_SECS: u64 = 1_798_151_045;

fn since() -> Timestamp {
    Timestamp::from_epoch_secs(SINCE_SECS)
}

#[test]
fn down_message_has_the_reason_and_the_count() {
    let transition = Transition::WentDown { failures: 3, reason: "timed out".into(), since: since() };
    let Notification { summary, text, .. } = for_transition(&Site::example(), &transition);
    assert_eq!(summary, "DOWN home");
    assert_eq!(
        text,
        "🔴 DOWN: home\nhttps://example.com/\ntimed out (3 consecutive failures)\nFailing since 2026-12-24 22:24:05 UTC"
    );
}

#[test]
fn a_single_failure_is_not_plural() {
    let transition = Transition::WentDown { failures: 1, reason: "timed out".into(), since: since() };
    let text = for_transition(&Site::example(), &transition).text;
    assert!(text.contains("timed out (1 failure)\n"), "{text}");
}

#[test]
fn recovery_message_has_the_downtime() {
    let transition =
        Transition::Recovered { since: since(), at: Timestamp::from_epoch_secs(SINCE_SECS + 125) };
    let Notification { summary, text, .. } = for_transition(&Site::example(), &transition);
    assert_eq!(summary, "UP home");
    assert_eq!(
        text,
        "🟢 UP: home\nhttps://example.com/\nRecovered at 2026-12-24 22:26:10 UTC\nDowntime: 2m 5s"
    );
}

#[test]
fn durations_use_the_two_largest_units() {
    assert_eq!(format_duration(Duration::from_millis(900)), "0s");
    assert_eq!(format_duration(Duration::from_secs(59)), "59s");
    assert_eq!(format_duration(Duration::from_secs(60)), "1m 0s");
    assert_eq!(format_duration(Duration::from_secs(3 * 3600 + 61)), "3h 1m");
}

#[test]
fn certificate_message_has_the_date_and_the_days_left() {
    const DAY_SECS: u64 = 24 * 60 * 60;
    let now = Timestamp::from_epoch_secs(SINCE_SECS - 5 * DAY_SECS - 1);
    let Notification { summary, text, .. } = for_certificate(&Site::example(), since(), now);
    assert_eq!(summary, "CERTIFICATE home");
    assert!(text.ends_with("\nExpires in 5 days, at 2026-12-24 22:24:05 UTC"), "{text}");
    assert_eq!(format_days_left(since(), Timestamp::from_epoch_secs(SINCE_SECS - DAY_SECS)), "in 1 day");
    assert_eq!(format_days_left(since(), Timestamp::from_epoch_secs(SINCE_SECS - 5)), "in less than a day");
}
