//! Notices that the terminal window the program writes to was closed.

use std::fs::File;
use std::io::{self, IsTerminal, Write};
use std::os::fd::AsFd;

/// `EIO`, the same number on Linux and macOS.
const INPUT_OUTPUT_ERROR: i32 = 5;

/// Which outputs are a working terminal. The input is left out, because `nohup` does not replace it on macOS.
#[derive(PartialEq, Eq)]
pub struct AttachedTerminals {
    output: bool,
    errors: bool,
}

impl AttachedTerminals {
    pub fn now() -> Self {
        Self { output: is_working_terminal(&io::stdout()), errors: is_working_terminal(&io::stderr()) }
    }
}

fn is_working_terminal(stream: &(impl IsTerminal + AsFd)) -> bool {
    stream.is_terminal() && !has_hung_up(stream)
}

/// macOS still calls it a terminal after its window was closed, but refuses even an empty write.
fn has_hung_up(terminal: &impl AsFd) -> bool {
    let empty_write = terminal.as_fd().try_clone_to_owned().and_then(|copy| File::from(copy).write(&[]));
    empty_write.is_err_and(|error| error.raw_os_error() == Some(INPUT_OUTPUT_ERROR))
}
