//! Talks to the running program with signals.

use std::os::unix::process::ExitStatusExt;
use std::process::{Command, ExitStatus};

const SIGINT: i32 = 2;
const SIGTERM: i32 = 15;

pub fn prepare(_command: &mut Command) {}

pub fn interrupt(process: u32) {
    send_signal(process, "-INT");
}

pub fn terminate(process: u32) {
    send_signal(process, "-TERM");
}

pub fn ask_for_reload(process: u32) {
    send_signal(process, "-HUP");
}

/// The calling process can see which signal ended the program.
pub fn was_interrupted(status: ExitStatus) -> bool {
    status.signal() == Some(SIGINT)
}

pub fn was_terminated(status: ExitStatus) -> bool {
    status.signal() == Some(SIGTERM)
}

fn send_signal(process: u32, option: &str) {
    let status = Command::new("kill").args([option, &process.to_string()]).status().unwrap();
    assert!(status.success());
}
