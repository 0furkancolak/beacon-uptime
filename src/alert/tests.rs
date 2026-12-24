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
    assert_eq!(
        message(&site(), &transition),
        "🔴 DOWN: home\nhttps://example.com/\ntimed out (3 consecutive failures)"
    );
}

#[test]
fn recovery_message_has_the_downtime() {
    let transition = Transition::Recovered { downtime: Duration::from_secs(125) };
    assert_eq!(message(&site(), &transition), "🟢 UP: home\nhttps://example.com/\nRecovered after 2m 5s");
}

#[test]
fn durations_use_the_two_largest_units() {
    assert_eq!(format_duration(Duration::from_millis(900)), "0s");
    assert_eq!(format_duration(Duration::from_secs(59)), "59s");
    assert_eq!(format_duration(Duration::from_secs(60)), "1m 0s");
    assert_eq!(format_duration(Duration::from_secs(3 * 3600 + 61)), "3h 1m");
}
