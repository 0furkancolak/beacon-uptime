use super::*;

#[test]
fn retry_after_is_read_and_bounded() {
    let telegram = |secs: &str| format!(r#"{{"ok":false,"parameters":{{"retry_after":{secs}}}}}"#);
    assert_eq!(parse_retry_after(telegram("35").as_bytes()), Some(Duration::from_secs(35)));
    assert_eq!(parse_retry_after(telegram("0").as_bytes()), Some(MIN_RETRY_AFTER));
    assert_eq!(parse_retry_after(telegram(&u64::MAX.to_string()).as_bytes()), Some(MAX_RETRY_AFTER));
    assert_eq!(parse_retry_after(br#"{"retry_after":1.2}"#), Some(Duration::from_secs(2)));
    for broken in [telegram("-1"), telegram("\"x\""), "{}".into(), "not json".into()] {
        assert_eq!(parse_retry_after(broken.as_bytes()), None, "{broken}");
    }
}

#[test]
fn long_texts_are_cut_at_a_character_boundary() {
    assert_eq!(truncate("çok", 3), "çok");
    assert_eq!(truncate("çok uzun", 4), "çok…");
}
