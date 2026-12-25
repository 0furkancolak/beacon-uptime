use super::*;

use StartPhase::{Complete, WaitingForFirstResults};

#[test]
fn an_unchanged_status_needs_no_table() {
    assert_eq!(table_delay(Change::None, Complete), None);
    assert_eq!(table_delay(Change::None, WaitingForFirstResults), None);
}

#[test]
fn first_results_wait_for_the_other_sites_for_a_limited_time() {
    assert_eq!(table_delay(Change::FirstResult, WaitingForFirstResults), Some(FIRST_RESULTS_WAIT));
    assert_eq!(table_delay(Change::FirstResult, Complete), Some(CHANGE_GROUPING_TIME));
}

#[test]
fn outages_and_recoveries_do_not_wait_for_first_results() {
    assert_eq!(table_delay(Change::Status, WaitingForFirstResults), Some(CHANGE_GROUPING_TIME));
}
