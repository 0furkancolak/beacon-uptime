use std::time::Duration;

use super::*;

const DAY_SECS: u64 = 24 * 60 * 60;

fn on_day(day: u64) -> Timestamp {
    Timestamp::from_epoch_secs(day * DAY_SECS + 5)
}

fn record(history: &mut DailyHistory, day: u64, outcome: Outcome) {
    history.record(&CheckResult { outcome, response_time: Duration::ZERO, finished_at: on_day(day) });
}

fn failed() -> Outcome {
    Outcome::Failed { reason: "timed out".into() }
}

#[test]
fn week_and_month_count_different_days() {
    let mut history = DailyHistory::default();
    record(&mut history, 1, failed());
    record(&mut history, 20, failed());
    for day in [24, 30, 30] {
        record(&mut history, day, Outcome::Passed);
    }
    assert_eq!(history.uptime_percent(WEEK_DAYS, on_day(30)), Some(100.0));
    assert_eq!(history.uptime_percent(MONTH_DAYS, on_day(30)), Some(60.0));
    assert_eq!(history.uptime_percent(MONTH_DAYS, on_day(31)), Some(75.0));
    assert_eq!(history.uptime_percent(WEEK_DAYS, on_day(90)), None);
}

#[test]
fn only_a_month_is_stored() {
    let mut history = DailyHistory::default();
    for day in 0..100 {
        record(&mut history, day, Outcome::Passed);
    }
    assert_eq!(history.days.len(), 30);
}

#[test]
fn a_clock_that_was_set_back_does_not_keep_future_days() {
    let mut history = DailyHistory::default();
    record(&mut history, 50, failed());
    record(&mut history, 10, Outcome::Passed);
    assert_eq!(history.uptime_percent(MONTH_DAYS, on_day(10)), Some(100.0));
}
