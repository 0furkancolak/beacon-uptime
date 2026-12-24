use super::*;
use crate::clock::Timestamp;

const SINCE_SECS: u64 = 1_798_151_045;

fn since() -> Timestamp {
    Timestamp::from_epoch_secs(SINCE_SECS)
}

fn site() -> Site {
    Site {
        name: "home".into(),
        url: "https://example.com/".into(),
        interval: Duration::from_secs(60),
        timeout: Duration::from_secs(10),
        expected_status: 200,
        expected_text: None,
    }
}

#[test]
fn down_message_has_the_reason_and_the_count() {
    let transition = Transition::WentDown { failures: 3, reason: "timed out".into(), since: since() };
    let Notification { summary, text } = notification(&site(), &transition);
    assert_eq!(summary, "DOWN home");
    assert_eq!(
        text,
        "🔴 DOWN: home\nhttps://example.com/\ntimed out (3 consecutive failures)\nFailing since 2026-12-24 22:24:05 UTC"
    );
}

#[test]
fn a_single_failure_is_not_plural() {
    let transition = Transition::WentDown { failures: 1, reason: "timed out".into(), since: since() };
    let text = notification(&site(), &transition).text;
    assert!(text.contains("timed out (1 failure)\n"), "{text}");
}

#[test]
fn recovery_message_has_the_downtime() {
    let transition =
        Transition::Recovered { since: since(), at: Timestamp::from_epoch_secs(SINCE_SECS + 125) };
    let Notification { summary, text } = notification(&site(), &transition);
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
