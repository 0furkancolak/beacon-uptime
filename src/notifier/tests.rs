use super::*;

#[test]
fn retry_delay_doubles_up_to_the_limit() {
    let delays: Vec<u64> = std::iter::successors(Some(FIRST_RETRY_DELAY), |delay| Some(next_delay(*delay)))
        .take(8)
        .map(|d| d.as_secs())
        .collect();
    assert_eq!(delays, [1, 2, 4, 8, 16, 32, 60, 60]);
}
