use super::*;
use crate::config::{Rules, Site};
use crate::connectivity::Network;
use crate::probe::CheckResult;

fn site(name: &str, outcomes: &[(u64, bool)]) -> MonitoredSite {
    let site = Site { name: name.into(), ..Site::example() };
    let mut monitored = MonitoredSite::new(site, &Rules::with_failure_threshold(1), None);
    for (secs, passed) in outcomes {
        let outcome = if *passed { Outcome::Passed } else { Outcome::Failed { reason: "timed out".into() } };
        let finished_at = Timestamp::from_epoch_secs(*secs);
        let result = CheckResult { outcome, response_time: Duration::from_millis(*secs), finished_at };
        monitored.record(result, Network::Available);
    }
    monitored
}

#[test]
fn outages_of_all_sites_are_sorted_by_their_start() {
    let sites = [site("a", &[(10, false), (20, true), (40, false)]), site("b", &[(30, false), (35, true)])];

    let overview = Overview::new(&sites, Timestamp::from_epoch_secs(50));

    let outages: Vec<_> = overview
        .outages
        .iter()
        .map(|outage| (outage.site.as_str(), outage.duration(overview.at).as_secs(), outage.until.is_none()))
        .collect();
    assert_eq!(outages, [("a", 10, true), ("b", 5, false), ("a", 10, false)]);
    let recent = &overview.sites[0].recent_responses;
    assert_eq!(recent, &[None, Some(Duration::from_millis(20)), None]);
}
