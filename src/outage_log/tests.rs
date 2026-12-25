use super::*;

#[test]
fn the_oldest_outages_are_dropped_when_the_log_is_full() {
    let mut log = OutageLog::default();
    for second in 0..150 {
        let at = Timestamp::from_epoch_secs(second);
        log.add(FinishedOutage { since: at, until: at, reason: "timed out".into() });
    }
    let starts: Vec<u64> = log.newest_first().map(|outage| outage.since.epoch_secs()).collect();
    assert_eq!((starts.len(), starts[0], starts[99]), (100, 149, 50));
}
