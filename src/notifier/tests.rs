use super::*;

#[test]
fn temporary_errors_wait_twice_as_long_each_time_up_to_the_limit() {
    let mut backoff = Backoff::new();
    let error = SendError::Temporary("timed out".into());
    let delays = [(); 8].map(|()| backoff.delay_after(&error).as_secs());
    assert_eq!(delays, [1, 2, 4, 8, 16, 32, 60, 60]);
}

#[test]
fn other_errors_have_their_own_delay() {
    let mut backoff = Backoff::new();
    let retry_after = Duration::from_secs(300);
    assert_eq!(backoff.delay_after(&SendError::RateLimited { retry_after }), retry_after);
    let rejected = SendError::Rejected { status: 401, advice: "" };
    assert_eq!(backoff.delay_after(&rejected), REJECTED_RETRY_DELAY);
}
