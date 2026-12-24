//! Local servers and a process wrapper for the end-to-end tests.

mod https;
mod program;
mod server;

pub use https::HttpsServer;
pub use program::{Program, check_once, command, write_config};
pub use server::{MockServer, Reply, unused_url};

use std::time::{Duration, Instant};

const WAIT_LIMIT: Duration = Duration::from_secs(30);

pub fn wait_until(what: &str, condition: impl Fn() -> bool) {
    let deadline = Instant::now() + WAIT_LIMIT;
    while !condition() {
        assert!(Instant::now() < deadline, "timed out waiting until {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}
