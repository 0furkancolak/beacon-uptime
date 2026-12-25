use super::*;
use crate::health::Status;
use crate::maintenance::Maintenance;

const DAY_SECS: u64 = 24 * 60 * 60;
const WARNING_PERIOD: Duration = Duration::from_secs(14 * DAY_SECS);

fn monitored(saved: Option<SavedSite>) -> MonitoredSite {
    MonitoredSite::new(Site::example(), &Rules::with_failure_threshold(2), saved)
}

fn on_day(day: u64) -> Timestamp {
    Timestamp::from_epoch_secs(day * DAY_SECS)
}

fn check(outcome: Outcome) -> CheckResult {
    CheckResult { outcome, response_time: Duration::ZERO, finished_at: on_day(1) }
}

fn failure() -> CheckResult {
    check(Outcome::Failed { reason: "timed out".into() })
}

impl MonitoredSite {
    fn record_check(&mut self, result: CheckResult) -> (Change, Vec<Notification>) {
        self.record(result, Network::Available)
    }
}

fn restart(site: &MonitoredSite) -> MonitoredSite {
    monitored(Some(site.to_saved()))
}

#[test]
fn an_outage_survives_a_restart_without_a_second_notification() {
    let mut site = monitored(None);
    assert_eq!(site.record_check(failure()), (Change::FirstResult, vec![]));
    assert_eq!(site.record_check(failure()).1.len(), 1);

    let mut restarted = restart(&site);
    assert_eq!(restarted.health.status(), Status::Down);
    assert_eq!(restarted.record_check(failure()), (Change::FirstResult, vec![]));
    let (change, notifications) = restarted.record_check(check(Outcome::Passed));
    assert_eq!(change, Change::Status);
    assert_eq!(notifications[0].summary, "UP home");
}

#[test]
fn failures_below_the_threshold_start_over_after_a_restart() {
    let mut site = monitored(None);
    site.record_check(failure());
    assert!(restart(&site).record_check(failure()).1.is_empty());
}

#[test]
fn each_certificate_is_warned_about_once() {
    let mut site = monitored(None);
    assert!(site.record_certificate(on_day(30), on_day(15), WARNING_PERIOD).is_none());
    assert!(site.record_certificate(on_day(30), on_day(16), WARNING_PERIOD).is_some());
    assert!(site.record_certificate(on_day(30), on_day(17), WARNING_PERIOD).is_none());
    assert!(restart(&site).record_certificate(on_day(30), on_day(17), WARNING_PERIOD).is_none());
}

#[test]
fn a_renewed_certificate_is_warned_about_again() {
    let mut site = monitored(None);
    assert!(site.record_certificate(on_day(30), on_day(20), WARNING_PERIOD).is_some());
    assert!(site.record_certificate(on_day(120), on_day(20), WARNING_PERIOD).is_none());
    assert!(site.record_certificate(on_day(120), on_day(110), WARNING_PERIOD).is_some());
    assert_eq!(site.warned_certificates, [on_day(120)]);
}

#[test]
fn an_outage_during_maintenance_is_notified_only_if_it_lasts_longer() {
    let maintenance = Maintenance::Once { start: on_day(1), end: on_day(2) };
    let example = Site { maintenance: vec![maintenance], ..Site::example() };
    let mut site = MonitoredSite::new(example, &Rules::with_failure_threshold(1), None);

    assert_eq!(site.record_check(failure()), (Change::FirstResult, vec![]));
    assert_eq!(site.record_check(failure()), (Change::None, vec![]));
    assert_eq!(site.status_name(), "maintenance");
    assert_eq!(site.history.statistics(on_day(1)).checks, 0);
    assert!(site.record_certificate(on_day(3), on_day(1), WARNING_PERIOD).is_none());

    let afterwards = CheckResult { finished_at: on_day(2), ..failure() };
    let (change, notifications) = site.record_check(afterwards);
    assert_eq!((change, notifications[0].summary.as_str()), (Change::Status, "DOWN home"));
    assert!(site.record_certificate(on_day(3), on_day(2), WARNING_PERIOD).is_some());
}

#[test]
fn a_recovery_during_maintenance_is_notified_afterwards() {
    let maintenance = Maintenance::Once { start: on_day(1), end: on_day(2) };
    let example = Site { maintenance: vec![maintenance], ..Site::example() };
    let mut site = MonitoredSite::new(example, &Rules::with_failure_threshold(1), None);
    let at = |day, outcome| CheckResult { finished_at: on_day(day), ..check(outcome) };
    let failed = Outcome::Failed { reason: "timed out".into() };
    assert_eq!(site.record_check(at(0, failed)).1.len(), 1);

    assert_eq!(site.record_check(at(1, Outcome::Passed)).1, vec![]);
    assert_eq!(site.record_check(at(2, Outcome::Passed)).1[0].summary, "UP home");
}

#[test]
fn a_lasting_outage_is_repeated_with_its_reason_and_duration() {
    let rules = Rules { reminder_interval: Some(WARNING_PERIOD), ..Rules::with_failure_threshold(1) };
    let mut site = MonitoredSite::new(Site::example(), &rules, None);
    site.record_check(failure());

    let later = CheckResult { finished_at: on_day(15), ..failure() };
    let (change, notifications) = site.record_check(later);

    assert_eq!((change, notifications.len()), (Change::Status, 1));
    assert_eq!(notifications[0].summary, "STILL DOWN home");
    assert!(notifications[0].text.contains("\ntimed out\nDown for 336h 0m, since 1970-01-02"));
}

#[test]
fn failures_without_a_network_are_not_held_against_the_site() {
    let mut site = monitored(None);
    for _ in 0..5 {
        assert_eq!(site.record(failure(), Network::Unavailable).1, vec![]);
    }
    assert_eq!(site.status_name(), "offline");
    assert_eq!(site.history.statistics(on_day(1)).checks, 0);
    assert_eq!(site.record_check(failure()), (Change::Status, vec![]));
    assert_eq!(site.record_check(failure()).1.len(), 1);
}
