use super::*;

#[test]
fn realistic_credentials_are_accepted() {
    assert!(is_valid_credential("123456:AAE-fake_Token", is_token_char));
    assert!(is_valid_credential("-1001234567890", is_chat_id_char));
    assert!(is_valid_credential("@my_channel", is_chat_id_char));
}

#[test]
fn credentials_that_could_change_the_request_are_refused() {
    for token in ["", "a/b", "a?b", "a#b", "a b", "a\n"] {
        assert!(!is_valid_credential(token, is_token_char), "{token:?}");
    }
    assert!(!is_valid_credential(&"a".repeat(MAX_CREDENTIAL_BYTES + 1), is_token_char));
}

#[test]
fn retry_after_is_read_and_bounded() {
    let body = |secs: &str| format!(r#"{{"ok":false,"parameters":{{"retry_after":{secs}}}}}"#);
    assert_eq!(parse_retry_after(body("35").as_bytes()), Some(Duration::from_secs(35)));
    assert_eq!(parse_retry_after(body("0").as_bytes()), Some(MIN_RETRY_AFTER));
    assert_eq!(parse_retry_after(body(&u64::MAX.to_string()).as_bytes()), Some(MAX_RETRY_AFTER));
    for broken in [body("-1"), body("\"x\""), "{}".into(), "not json".into()] {
        assert_eq!(parse_retry_after(broken.as_bytes()), None, "{broken}");
    }
}
