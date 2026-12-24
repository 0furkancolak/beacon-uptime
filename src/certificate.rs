//! Reads the expiry date of a site's certificate.
//!
//! The HTTP library does not expose the certificate, so this opens a short connection of its own.

use std::io::{self, ErrorKind, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::time::{Duration, Instant};

use rustls::crypto::aws_lc_rs;
use rustls::pki_types::{CertificateDer, ServerName};
use rustls::{ClientConfig, ClientConnection};
use ureq::http::Uri;

use crate::clock::Timestamp;
use crate::config::Site;
use crate::http;

mod der;

const HTTPS_PORT: u16 = 443;

/// Reads the certificate now and then, not with every check.
pub struct CertificateInspector {
    host: String,
    port: u16,
    tls: Arc<ClientConfig>,
    timeout: Duration,
    next_inspection_at: Instant,
}

impl CertificateInspector {
    const INTERVAL: Duration = Duration::from_secs(60 * 60);

    /// `None` for a site without HTTPS.
    pub fn new(site: &Site) -> Option<Self> {
        let uri: Uri = site.url.parse().ok()?;
        if uri.scheme_str() != Some("https") {
            return None;
        }
        let tls = ClientConfig::builder_with_provider(Arc::new(aws_lc_rs::default_provider()))
            .with_safe_default_protocol_versions()
            .ok()?
            .with_root_certificates(site.trusted_roots.to_root_store())
            .with_no_client_auth();
        Some(Self {
            host: uri.host()?.trim_start_matches('[').trim_end_matches(']').to_owned(),
            port: uri.port_u16().unwrap_or(HTTPS_PORT),
            tls: Arc::new(tls),
            timeout: site.timeout,
            next_inspection_at: Instant::now(),
        })
    }

    /// `None` if the last inspection is still recent.
    pub fn inspect_if_due(&mut self) -> Option<Result<Timestamp, String>> {
        if Instant::now() < self.next_inspection_at {
            return None;
        }
        self.next_inspection_at = Instant::now() + Self::INTERVAL;
        Some(self.read_expiry())
    }

    fn read_expiry(&self) -> Result<Timestamp, String> {
        let certificate = self.fetch_certificate().map_err(|error| http::describe_io_error(&error))?;
        der::expiry(&certificate).ok_or_else(|| "unsupported certificate format".into())
    }

    fn fetch_certificate(&self) -> io::Result<CertificateDer<'static>> {
        let server_name = ServerName::try_from(self.host.clone()).map_err(io::Error::other)?;
        let mut tls = ClientConnection::new(Arc::clone(&self.tls), server_name).map_err(io::Error::other)?;
        let deadline = Instant::now() + self.timeout;
        let mut stream = DeadlineStream { stream: self.connect(deadline)?, deadline };
        while tls.is_handshaking() {
            tls.complete_io(&mut stream)?;
        }
        let certificate = tls.peer_certificates().and_then(<[_]>::first);
        certificate.map(|certificate| certificate.clone().into_owned()).ok_or(ErrorKind::InvalidData.into())
    }

    fn connect(&self, deadline: Instant) -> io::Result<TcpStream> {
        let mut last_error = io::Error::from(ErrorKind::HostUnreachable);
        for address in (self.host.as_str(), self.port).to_socket_addrs()? {
            match TcpStream::connect_timeout(&address, time_left(deadline)?) {
                Ok(stream) => return Ok(stream),
                Err(error) => last_error = error,
            }
        }
        Err(last_error)
    }
}

/// Limits the whole handshake, so a server that sends one byte at a time cannot hold it open.
struct DeadlineStream {
    stream: TcpStream,
    deadline: Instant,
}

impl Read for DeadlineStream {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        self.stream.set_read_timeout(Some(time_left(self.deadline)?))?;
        self.stream.read(buffer)
    }
}

impl Write for DeadlineStream {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.stream.set_write_timeout(Some(time_left(self.deadline)?))?;
        self.stream.write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.stream.flush()
    }
}

fn time_left(deadline: Instant) -> io::Result<Duration> {
    let left = deadline.saturating_duration_since(Instant::now());
    if left.is_zero() { Err(ErrorKind::TimedOut.into()) } else { Ok(left) }
}
