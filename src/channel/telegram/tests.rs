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
