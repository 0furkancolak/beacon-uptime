use super::*;

const HOUR: u64 = 60 * 60;

fn at(secs: u64) -> Timestamp {
    Timestamp::from_epoch_secs(secs)
}

fn check(outcome: Outcome, response_ms: u64, secs: u64) -> CheckResult {
    CheckResult { outcome, response_time: Duration::from_millis(response_ms), finished_at: at(secs) }
}

fn passed(response_ms: u64, secs: u64) -> CheckResult {
    check(Outcome::Passed, response_ms, secs)
}

fn failed(secs: u64) -> CheckResult {
    check(Outcome::Failed { reason: "timed out".into() }, 10_000, secs)
}

#[test]
fn failures_lower_the_uptime_but_not_the_response_time() {
    let mut history = History::default();
    history.record(&passed(100, 0));
    history.record(&passed(300, HOUR));
    history.record(&failed(2 * HOUR));

    let statistics = history.statistics(at(2 * HOUR));

    assert_eq!((statistics.checks, statistics.passed), (3, 2));
    assert_eq!(statistics.average_response, Some(Duration::from_millis(200)));
    assert_eq!(statistics.uptime_percent(), Some(66.66));
}

#[test]
fn results_older_than_a_day_are_forgotten() {
    let mut history = History::default();
    history.record(&failed(0));
    history.record(&passed(100, HOUR));
    assert_eq!(history.statistics(at(24 * HOUR)).checks, 1);

    history.record(&passed(100, 24 * HOUR));
    assert_eq!(history.buckets.len(), 2);
}

#[test]
fn the_number_of_stored_buckets_is_bounded() {
    let mut history = History::default();
    for minute in 0..3 * 24 * 60 {
        history.record(&passed(1, minute * 60));
    }
    assert!(history.buckets.len() <= 96, "{}", history.buckets.len());
}

#[test]
fn an_empty_history_has_no_numbers() {
    let statistics = History::default().statistics(at(0));
    assert_eq!(statistics.uptime_percent(), None);
    assert_eq!(statistics.average_response, None);
}

#[test]
fn a_single_failure_never_rounds_up_to_full_uptime() {
    let statistics = Statistics { checks: 1_000_000, passed: 999_999, average_response: None };
    assert_eq!(statistics.uptime_percent(), Some(99.99));
}

#[test]
fn a_clock_that_was_set_back_does_not_keep_future_results() {
    let mut history = History::default();
    history.record(&failed(100 * HOUR));
    history.record(&passed(1, HOUR));
    assert_eq!(history.statistics(at(HOUR)).checks, 1);
}
