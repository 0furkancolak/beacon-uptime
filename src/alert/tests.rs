use super::*;

fn site() -> Site {
    Site {
        name: "home".into(),
        url: "https://example.com/".into(),
        interval: Duration::from_secs(60),
        timeout: Duration::from_secs(10),
        expected_status: 200,
    }
}

#[test]
fn down_message_has_the_reason_and_the_count() {
    let transition = Transition::WentDown { failures: 3, reason: "timed out".into() };
    let Notification { summary, text } = notification(&site(), &transition);
    assert_eq!(summary, "DOWN home");
    assert_eq!(text, "🔴 DOWN: home\nhttps://example.com/\ntimed out (3 consecutive failures)");
}

#[test]
fn a_single_failure_is_not_plural() {
    let transition = Transition::WentDown { failures: 1, reason: "timed out".into() };
    let text = notification(&site(), &transition).text;
    assert!(text.ends_with("timed out (1 failure)"), "{text}");
}

#[test]
fn recovery_message_has_the_downtime() {
    let transition = Transition::Recovered { downtime: Duration::from_secs(125) };
    let Notification { summary, text } = notification(&site(), &transition);
    assert_eq!(summary, "UP home");
    assert_eq!(text, "🟢 UP: home\nhttps://example.com/\nRecovered after 2m 5s");
}

#[test]
fn durations_use_the_two_largest_units() {
    assert_eq!(format_duration(Duration::from_millis(900)), "0s");
    assert_eq!(format_duration(Duration::from_secs(59)), "59s");
    assert_eq!(format_duration(Duration::from_secs(60)), "1m 0s");
    assert_eq!(format_duration(Duration::from_secs(3 * 3600 + 61)), "3h 1m");
}
