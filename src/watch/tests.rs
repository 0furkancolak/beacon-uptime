use super::*;

use StartPhase::{Complete, WaitingForFirstResults};

#[test]
fn an_unchanged_status_needs_no_table() {
    assert_eq!(table_delay(Status::Up, Status::Up, Complete), None);
    assert_eq!(table_delay(Status::Down, Status::Down, WaitingForFirstResults), None);
}

#[test]
fn first_results_wait_for_the_other_sites_for_a_limited_time() {
    assert_eq!(table_delay(Status::Pending, Status::Up, WaitingForFirstResults), Some(FIRST_RESULTS_WAIT));
    assert_eq!(
        table_delay(Status::Pending, Status::Failing, WaitingForFirstResults),
        Some(FIRST_RESULTS_WAIT)
    );
    assert_eq!(table_delay(Status::Pending, Status::Up, Complete), Some(CHANGE_GROUPING_TIME));
}

#[test]
fn outages_and_recoveries_do_not_wait_for_first_results() {
    for (previous, current) in
        [(Status::Pending, Status::Down), (Status::Failing, Status::Down), (Status::Down, Status::Up)]
    {
        assert_eq!(table_delay(previous, current, WaitingForFirstResults), Some(CHANGE_GROUPING_TIME));
    }
}
