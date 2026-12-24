use super::*;
use crate::probe::Outcome;

const DAY_SECS: u64 = 24 * 60 * 60;
const WARNING_PERIOD: Duration = Duration::from_secs(14 * DAY_SECS);

fn monitored(saved: Option<SavedSite>) -> MonitoredSite {
    MonitoredSite::new(Site::example(), 2, saved)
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

fn restart(site: &MonitoredSite) -> MonitoredSite {
    monitored(Some(site.to_saved()))
}

#[test]
fn an_outage_survives_a_restart_without_a_second_notification() {
    let mut site = monitored(None);
    assert_eq!(site.record_check(failure()), (Change::FirstResult, None));
    assert!(site.record_check(failure()).1.is_some());

    let mut restarted = restart(&site);
    assert_eq!(restarted.health.status(), Status::Down);
    assert_eq!(restarted.record_check(failure()), (Change::FirstResult, None));
    let (change, notification) = restarted.record_check(check(Outcome::Passed));
    assert_eq!(change, Change::Status);
    assert_eq!(notification.unwrap().summary, "UP home");
}

#[test]
fn failures_below_the_threshold_start_over_after_a_restart() {
    let mut site = monitored(None);
    site.record_check(failure());
    assert!(restart(&site).record_check(failure()).1.is_none());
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
