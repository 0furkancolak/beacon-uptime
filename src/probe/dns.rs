//! Passes if a host name can be resolved, optionally to a certain address.

use std::net::IpAddr;
use std::time::Duration;

use crate::http::describe_io_error;
use crate::network;

pub struct DnsProbe {
    host: String,
    expected_ip: Option<IpAddr>,
    timeout: Duration,
}

impl DnsProbe {
    pub fn new(host: &str, expected_ip: Option<IpAddr>, timeout: Duration) -> Self {
        Self { host: host.to_owned(), expected_ip, timeout }
    }

    pub fn check(&self) -> Result<(), String> {
        let addresses =
            network::resolve(&self.host, 0, self.timeout).map_err(|error| describe_io_error(&error))?;
        match self.expected_ip {
            _ if addresses.is_empty() => Err("the name has no address".into()),
            Some(expected) if !addresses.iter().any(|address| address.ip() == expected) => {
                Err("the name resolves to another address than expected_ip".into())
            }
            _ => Ok(()),
        }
    }
}
