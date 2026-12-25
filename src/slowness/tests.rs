use super::*;

const LIMIT: Duration = Duration::from_millis(500);
const RULE: SlownessRule = SlownessRule { limit: LIMIT, threshold: 2 };

fn result(outcome: Outcome, response_ms: u64, secs: u64) -> CheckResult {
    let response_time = Duration::from_millis(response_ms);
    CheckResult { outcome, response_time, finished_at: Timestamp::from_epoch_secs(secs) }
}

fn answered(response_ms: u64, secs: u64) -> CheckResult {
    result(Outcome::Passed, response_ms, secs)
}

#[test]
fn both_changes_need_several_checks_in_a_row() {
    let mut slowness = Slowness::new(Some(RULE), None);
    assert_eq!(slowness.record(&answered(501, 1)), None);
    assert_eq!(slowness.record(&answered(500, 2)), None);
    assert_eq!(slowness.record(&answered(700, 3)), None);
    let response_time = Duration::from_millis(800);
    let slow = SlownessChange::BecameSlow { response_time, limit: LIMIT, checks: 2 };
    assert_eq!(slowness.record(&answered(800, 4)), Some(slow));
    assert_eq!(slowness.slow_since(), Some(Timestamp::from_epoch_secs(3)));
    assert_eq!(slowness.record(&answered(900, 5)), None);

    assert_eq!(slowness.record(&answered(10, 6)), None);
    assert!(matches!(slowness.record(&answered(10, 7)), Some(SlownessChange::BecameNormal { .. })));
    assert_eq!(slowness.slow_since(), None);
}

#[test]
fn failures_interrupt_the_series_but_do_not_count_as_slow() {
    let mut slowness = Slowness::new(Some(RULE), None);
    let failed = || result(Outcome::Failed { reason: "timed out".into() }, 10_000, 1);
    assert_eq!(slowness.record(&answered(900, 1)), None);
    assert_eq!(slowness.record(&failed()), None);
    assert_eq!(slowness.record(&failed()), None);
    assert_eq!(slowness.record(&answered(900, 2)), None);
}

#[test]
fn a_slow_period_continues_after_a_restart_unless_the_rule_is_gone() {
    let since = Some(Timestamp::from_epoch_secs(1));
    assert_eq!(Slowness::new(Some(RULE), since).record(&answered(900, 2)), None);
    assert_eq!(Slowness::new(None, since).slow_since(), None);
}
