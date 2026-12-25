use super::*;
use crate::config::{Rules, Site};
use crate::connectivity::Network;

const CHECKED_AT_SECS: u64 = 1000;
const DAY: Duration = Duration::from_secs(24 * 60 * 60);

fn site(name: &str, failure_threshold: u64, outcomes: &[Outcome]) -> MonitoredSite {
    let site = Site { name: name.into(), ..Site::example() };
    let mut monitored = MonitoredSite::new(site, &Rules::with_failure_threshold(failure_threshold), None);
    for outcome in outcomes {
        let result = CheckResult {
            outcome: outcome.clone(),
            response_time: Duration::from_millis(42),
            finished_at: Timestamp::from_epoch_secs(CHECKED_AT_SECS),
        };
        monitored.record(result, Network::Available);
    }
    monitored
}

#[test]
fn columns_line_up_and_show_each_state() {
    let failure = Outcome::Failed { reason: "HTTP 500, expected 200".into() };
    let mut up = site("çay", 1, &[Outcome::Passed]);
    let now = Timestamp::from_epoch_secs(CHECKED_AT_SECS + 5);
    up.certificate_expires_at = Some(Timestamp::from_epoch_secs(CHECKED_AT_SECS + 5 + 3 * DAY.as_secs()));
    let sites = [
        up,
        site("long name", 1, &[Outcome::Passed, Outcome::Passed, failure.clone()]),
        site("b", 2, &[failure]),
        site("c", 1, &[]),
    ];

    let table = render(&sites, Some(7 * DAY), now);

    let expected = "\
SITE       STATUS   FAILURES  TIME   CHECKED  UP 24H   AVG 24H  DETAIL
çay        UP       0         42 ms  5s ago   100.00%  42 ms    ok, certificate expires in 3 days
long name  DOWN     1         42 ms  5s ago   66.66%   42 ms    HTTP 500, expected 200
b          FAILING  1         42 ms  5s ago   0.00%    -        HTTP 500, expected 200
c          PENDING  0         -      -        -        -        -
";
    assert_eq!(table, expected);
    assert!(!render(&sites, Some(2 * DAY), now).contains("certificate"));
}
