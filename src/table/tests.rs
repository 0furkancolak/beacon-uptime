use std::time::Duration;

use super::*;

fn check(outcome: Outcome, finished_at: Timestamp) -> CheckResult {
    CheckResult { outcome, response_time: Duration::from_millis(42), finished_at }
}

#[test]
fn columns_line_up_and_show_each_state() {
    let checked_at = Timestamp::from_epoch_secs(1000);
    let failure = Outcome::Failed { reason: "HTTP 500, expected 200".into() };
    let pending = Health::new(1);
    let mut up = Health::new(1);
    up.record(check(Outcome::Passed, checked_at));
    let mut down = Health::new(1);
    down.record(check(failure.clone(), checked_at));
    let mut failing = Health::new(2);
    failing.record(check(failure, checked_at));

    let sites = [("çay", &up), ("long name", &down), ("b", &failing), ("c", &pending)];
    let table = render(sites.into_iter(), Timestamp::from_epoch_secs(1005));

    let expected = "\
SITE       STATUS   FAILURES  TIME   CHECKED  DETAIL
çay        UP       0         42 ms  5s ago   ok
long name  DOWN     1         42 ms  5s ago   HTTP 500, expected 200
b          FAILING  1         42 ms  5s ago   HTTP 500, expected 200
c          PENDING  0         -      -        -
";
    assert_eq!(table, expected);
}
