use std::time::{Duration, UNIX_EPOCH};

use rcgen::{CertificateParams, KeyPair};

use super::*;

fn certificate_expiring_at(epoch_secs: u64) -> Vec<u8> {
    let mut params = CertificateParams::new(vec!["example.com".to_owned()]).unwrap();
    params.not_after = (UNIX_EPOCH + Duration::from_secs(epoch_secs)).into();
    params.self_signed(&KeyPair::generate().unwrap()).unwrap().der().to_vec()
}

#[test]
fn expiry_is_read_in_both_time_formats() {
    let in_2026_as_utc_time = 1_798_151_045;
    let in_2100_as_generalized_time = 4_107_542_400;
    for epoch_secs in [in_2026_as_utc_time, in_2100_as_generalized_time] {
        let expected = Some(Timestamp::from_epoch_secs(epoch_secs));
        assert_eq!(expiry(&certificate_expiring_at(epoch_secs)), expected);
    }
}

#[test]
fn damaged_certificates_have_no_expiry_and_do_not_panic() {
    let certificate = certificate_expiring_at(1_798_151_045);
    for length in 0..100 {
        assert_eq!(expiry(&certificate[..length]), None, "{length}");
    }
    for index in 0..certificate.len() {
        let mut damaged = certificate.clone();
        damaged[index] = 0xff;
        let _ = expiry(&damaged);
    }
}

#[test]
fn impossible_times_are_refused() {
    let utc_time = |content| parse_time(&Element { tag: UTC_TIME, content });
    assert!(utc_time(b"261224222405Z").is_some());
    for broken in
        [&b"261324222405Z"[..], b"261224222405", b"2612242224Z", b"26122422240\xffZ", b"+61224222405Z", b""]
    {
        assert_eq!(utc_time(broken), None);
    }
}
