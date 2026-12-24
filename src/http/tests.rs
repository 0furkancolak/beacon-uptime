use super::*;

fn describe_io(kind: ErrorKind, text: &str) -> String {
    describe_error(&Error::Io(io::Error::new(kind, text)))
}

#[test]
fn io_errors_become_readable_reasons() {
    assert_eq!(describe_io(ErrorKind::ConnectionRefused, "os text"), "connection refused");
    assert_eq!(describe_io(ErrorKind::UnexpectedEof, "peer disconnected"), CLOSED_BY_SERVER);
    assert_eq!(describe_io(ErrorKind::ConnectionReset, "os text"), CLOSED_BY_SERVER);
    assert_eq!(describe_io(ErrorKind::InvalidData, "invalid peer certificate"), TLS_FAILURE);
    assert_eq!(describe_io(ErrorKind::Other, "failed to lookup address information: x"), HOST_NOT_FOUND);
}

#[test]
fn urls_inside_errors_are_never_repeated() {
    let url = "https://api.telegram.org/bot123:secret/sendMessage";
    for error in [
        Error::BadUri(url.into()),
        Error::RequireHttpsOnly(url.into()),
        Error::ConnectProxyFailed(url.into()),
    ] {
        assert!(!describe_error(&error).contains("secret"));
    }
}
