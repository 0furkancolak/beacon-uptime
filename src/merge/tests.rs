use super::*;

fn notification(kind: Kind, site: usize) -> Notification {
    Notification {
        kind,
        sites: vec![format!("s{site}")],
        summary: format!("{} s{site}", kind.headline()),
        short: format!("s{site}: timed out"),
        text: "long text".into(),
    }
}

fn summaries(notifications: &[Notification]) -> Vec<String> {
    merge_similar(notifications).into_iter().map(|notification| notification.summary).collect()
}

#[test]
fn many_outages_become_one_message_that_names_every_site() {
    let outages: Vec<_> = (0..3).map(|site| notification(Kind::Down, site)).collect();
    let merged = merge_similar(&outages);
    assert_eq!(merged.len(), 1);
    assert_eq!(merged[0].text, "🔴 DOWN: 3 sites\ns0: timed out\ns1: timed out\ns2: timed out");
    assert_eq!(merged[0].sites, ["s0", "s1", "s2"]);
}

#[test]
fn few_or_unrelated_notifications_stay_separate() {
    use Kind::{Down, Test, Up};
    let kinds = [Down, Down, Up, Down, Test, Test, Test];
    let notifications: Vec<_> = kinds.into_iter().map(|kind| notification(kind, 1)).collect();
    assert_eq!(merge_similar(&notifications), notifications);
}

#[test]
fn different_kinds_are_not_mixed() {
    use Kind::{Down, Up};
    let notifications: Vec<_> =
        [Down, Down, Down, Up].into_iter().map(|kind| notification(kind, 1)).collect();
    assert_eq!(summaries(&notifications), ["DOWN: 3 sites", "UP s1"]);
}

#[test]
fn a_long_list_is_cut() {
    let outages: Vec<_> = (0..50).map(|site| notification(Kind::Down, site)).collect();
    let text = &merge_similar(&outages)[0].text;
    assert_eq!(text.lines().count(), 1 + MAX_LISTED + 1);
    assert!(text.ends_with("\nand 30 more"), "{text}");
}
