//! Talks to the running program with console events and through its configuration file.

use std::io;
use std::os::windows::process::CommandExt;
use std::process::{Command, ExitStatus};

use windows_sys::Win32::Foundation::STATUS_CONTROL_C_EXIT;
use windows_sys::Win32::System::Console::{CTRL_BREAK_EVENT, GenerateConsoleCtrlEvent};
use windows_sys::Win32::System::Threading::CREATE_NEW_PROCESS_GROUP;

/// Without a process group of its own, an event for the program would also stop the tests.
/// Without `SystemRoot`, Windows cannot open any network connection.
pub fn prepare(command: &mut Command) {
    command.creation_flags(CREATE_NEW_PROCESS_GROUP);
    command.env("SystemRoot", std::env::var_os("SystemRoot").unwrap());
}

/// Windows can send Ctrl+Break to one process group, but Ctrl+C only to a whole console.
pub fn interrupt(process: u32) {
    // SAFETY: the call takes two numbers and touches no memory of this process.
    let sent = unsafe { GenerateConsoleCtrlEvent(CTRL_BREAK_EVENT, process) };
    assert_ne!(sent, 0, "{}", io::Error::last_os_error());
}

pub fn terminate(process: u32) {
    interrupt(process);
}

/// The changed file is the request.
pub fn ask_for_reload(_process: u32) {}

pub fn was_interrupted(status: ExitStatus) -> bool {
    status.code() == Some(STATUS_CONTROL_C_EXIT)
}

pub fn was_terminated(status: ExitStatus) -> bool {
    was_interrupted(status)
}
