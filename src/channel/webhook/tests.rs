use super::*;

fn notification(text: &str) -> Notification {
    Notification {
        kind: Kind::Down,
        sites: vec!["shop".into()],
        text: text.into(),
        ..Notification::default()
    }
}

#[test]
fn slack_text_cannot_contain_mentions_or_links() {
    assert_eq!(
        body(WebhookFormat::Slack, &notification("<!here> & x")),
        r#"{"text":"&lt;!here&gt; &amp; x"}"#
    );
}

#[test]
fn discord_text_is_shortened_and_mentions_nobody() {
    let json: Value =
        serde_json::from_str(&body(WebhookFormat::Discord, &notification(&"x".repeat(3000)))).unwrap();
    assert_eq!(json["content"].as_str().unwrap().chars().count(), DISCORD_MAX_CHARS);
    assert_eq!(json["allowed_mentions"]["parse"], json!([]));
}

#[test]
fn the_generic_webhook_names_the_event_and_the_site() {
    let json: Value = serde_json::from_str(&body(WebhookFormat::Json, &notification("x"))).unwrap();
    assert_eq!((&json["event"], &json["sites"]), (&json!("down"), &json!(["shop"])));
}
