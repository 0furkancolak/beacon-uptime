//! HTTP client setup shared by the site checks and the Telegram client.

use std::io::{self, ErrorKind};
use std::time::Duration;

use ureq::{Agent, Error};

use crate::tls::TrustedRoots;

#[cfg(test)]
mod tests;

const MAX_FOLLOWED_REDIRECTS: u32 = 5;
const TLS_FAILURE: &str = "TLS handshake failed, the certificate may be invalid";
const CLOSED_BY_SERVER: &str = "the server closed the connection before the response was complete";
const HOST_NOT_FOUND: &str = "host not found";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Redirects {
    /// Hand the redirect itself to the caller.
    Return,
    Follow,
}

impl Redirects {
    fn limit(self) -> u32 {
        match self {
            Self::Return => 0,
            Self::Follow => MAX_FOLLOWED_REDIRECTS,
        }
    }
}

/// The timeout covers the whole exchange, from the DNS lookup to the response headers.
pub fn new_agent(timeout: Duration, trusted_roots: &TrustedRoots, redirects: Redirects) -> Agent {
    Agent::config_builder()
        .timeout_global(Some(timeout))
        .tls_config(trusted_roots.to_http_config())
        .http_status_as_error(false)
        .max_redirects(redirects.limit())
        // A reused connection could hide that the server no longer accepts new ones.
        .max_idle_connections(0)
        .user_agent(concat!("beacon-uptime/", env!("CARGO_PKG_VERSION")))
        .build()
        .into()
}

/// Uses fixed texts because the library's own messages may contain the URL, and with it the bot token.
pub fn describe_error(error: &Error) -> String {
    match error {
        Error::Timeout(_) => "timed out".into(),
        Error::HostNotFound => HOST_NOT_FOUND.into(),
        Error::ConnectionFailed => "connection failed".into(),
        Error::Io(io_error) => describe_io_error(io_error),
        Error::Tls(_) | Error::Rustls(_) => TLS_FAILURE.into(),
        Error::InvalidProxyUrl | Error::ConnectProxyFailed(_) => "proxy connection failed".into(),
        Error::Protocol(_) | Error::Http(_) | Error::LargeResponseHeader(..) => {
            "invalid HTTP response".into()
        }
        Error::TooManyRedirects | Error::RedirectFailed => "too many or invalid redirects".into(),
        _ => "request failed".into(),
    }
}

pub fn describe_io_error(error: &io::Error) -> String {
    match error.kind() {
        ErrorKind::WouldBlock | ErrorKind::TimedOut => "timed out".into(),
        // The TLS library wraps its errors, such as an untrusted certificate, in this kind.
        ErrorKind::InvalidData => TLS_FAILURE.into(),
        // The standard library has no stable kind for a failed DNS lookup, only this text.
        _ if error.to_string().starts_with("failed to lookup address") => HOST_NOT_FOUND.into(),
        ErrorKind::UnexpectedEof
        | ErrorKind::ConnectionReset
        | ErrorKind::ConnectionAborted
        | ErrorKind::BrokenPipe => CLOSED_BY_SERVER.into(),
        kind => kind.to_string(),
    }
}
