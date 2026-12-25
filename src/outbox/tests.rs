use super::*;

fn notification(summary: &str) -> Notification {
    Notification { summary: summary.into(), text: String::new(), ..Notification::default() }
}

fn summaries(notifications: &[Notification]) -> Vec<&str> {
    notifications.iter().map(|notification| notification.summary.as_str()).collect()
}

#[test]
fn each_notification_is_handed_over_once_but_kept_until_confirmed() {
    let mut outbox = Outbox::restore([notification("old")].into_iter());
    outbox.add(notification("new"));
    assert_eq!(summaries(&outbox.hand_over_new()), ["old", "new"]);
    assert!(outbox.hand_over_new().is_empty());
    assert_eq!(outbox.waiting().count(), 2);

    assert_eq!(outbox.confirm_oldest().unwrap().summary, "old");
    outbox.add(notification("newer"));
    assert_eq!(summaries(&outbox.hand_over_new()), ["newer"]);
}

#[test]
fn a_full_outbox_refuses_more() {
    let mut outbox = Outbox::restore((0..CAPACITY + 5).map(|_| notification("x")));
    assert_eq!(outbox.waiting().count(), CAPACITY);
    assert_eq!(outbox.add(notification("y")), Added::DroppedBecauseFull);
}
