//! Tables go to stdout, diagnostics go to stderr.

use std::io::Write;

/// Unlike `print!`, reports a closed output (for example `| head`) instead of panicking.
pub fn print(text: &str) -> Result<(), String> {
    let mut stdout = std::io::stdout().lock();
    stdout
        .write_all(text.as_bytes())
        .and_then(|()| stdout.flush())
        .map_err(|error| format!("cannot write output: {}", error.kind()))
}

/// Diagnostics are best effort: a closed stderr must not stop the checks.
pub fn log(message: &str) {
    let _ = writeln!(std::io::stderr(), "{message}");
}
