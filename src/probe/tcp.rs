//! Passes if a TCP connection can be opened.

use std::time::Duration;

use crate::http::describe_io_error;
use crate::network;

pub struct TcpProbe {
    host: String,
    port: u16,
    timeout: Duration,
}

impl TcpProbe {
    pub fn new(host: &str, port: u16, timeout: Duration) -> Self {
        Self { host: host.to_owned(), port, timeout }
    }

    pub fn check(&self) -> Result<(), String> {
        let connection = network::connect(&self.host, self.port, self.timeout);
        connection.map(drop).map_err(|error| describe_io_error(&error))
    }
}
