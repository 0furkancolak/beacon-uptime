use std::time::Duration;

use super::*;

struct Scenario {
    health: Health,
    clock_secs: u64,
}

impl Scenario {
    fn new(failure_threshold: u64) -> Self {
        Self { health: Health::new(failure_threshold, None), clock_secs: 0 }
    }

    /// Records one check, one second after the previous one.
    fn record(&mut self, outcome: Outcome) -> Option<Transition> {
        self.clock_secs += 1;
        self.health.record(CheckResult {
            outcome,
            response_time: Duration::ZERO,
            finished_at: at(self.clock_secs),
        })
    }

    fn pass(&mut self) -> Option<Transition> {
        self.record(Outcome::Passed)
    }

    fn fail(&mut self) -> Option<Transition> {
        self.record(Outcome::Failed { reason: "timed out".into() })
    }
}

fn at(secs: u64) -> Timestamp {
    Timestamp::from_epoch_secs(secs)
}

fn went_down(failures: u64, since_secs: u64) -> Option<Transition> {
    Some(Transition::WentDown { failures, reason: "timed out".into(), since: at(since_secs) })
}

#[test]
fn starts_pending_and_goes_up_silently() {
    let mut site = Scenario::new(3);
    assert_eq!(site.health.status(), Status::Pending);
    assert_eq!(site.pass(), None);
    assert_eq!(site.health.status(), Status::Up);
}

#[test]
fn goes_down_once_after_consecutive_failures() {
    let mut site = Scenario::new(3);
    assert_eq!(site.fail(), None);
    assert_eq!(site.fail(), None);
    assert_eq!(site.health.status(), Status::Failing);
    assert_eq!(site.fail(), went_down(3, 1));
    assert_eq!(site.health.status(), Status::Down);
    assert_eq!(site.fail(), None);
    assert_eq!(site.fail(), None);
}

#[test]
fn a_success_resets_the_failure_count() {
    let mut site = Scenario::new(3);
    for _ in 0..5 {
        assert_eq!(site.fail(), None);
        assert_eq!(site.fail(), None);
        assert_eq!(site.pass(), None);
    }
    assert_eq!(site.health.consecutive_failures(), 0);
}

#[test]
fn recovers_once_and_measures_from_the_first_failure() {
    let mut site = Scenario::new(2);
    site.fail();
    site.fail();
    site.fail();
    assert_eq!(site.pass(), Some(Transition::Recovered { since: at(1), at: at(4) }));
    assert_eq!(site.pass(), None);
}

#[test]
fn a_second_outage_is_reported_again() {
    let mut site = Scenario::new(1);
    assert_eq!(site.fail(), went_down(1, 1));
    assert!(site.pass().is_some());
    assert_eq!(site.fail(), went_down(1, 3));
}

#[test]
fn a_lasting_outage_is_repeated_once_per_interval() {
    const INTERVAL: Duration = Duration::from_secs(10);
    let mut site = Scenario::new(1);
    assert!(site.health.outage_to_repeat(INTERVAL, at(100)).is_none());
    site.fail();
    assert!(site.health.outage_to_repeat(INTERVAL, at(10)).is_none());
    assert_eq!(site.health.outage_to_repeat(INTERVAL, at(11)).unwrap().since, at(1));
    assert!(site.health.outage_to_repeat(INTERVAL, at(20)).is_none());

    let mut restarted = Health::new(1, site.health.outage());
    assert!(restarted.outage_to_repeat(INTERVAL, at(20)).is_none());
    assert!(restarted.outage_to_repeat(INTERVAL, at(21)).is_some());
}
