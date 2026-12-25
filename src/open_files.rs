//! Allows the process enough open files for many sites that answer slowly at the same time.

/// macOS starts programs with a limit of 256. Every check in progress needs a connection, and checks from
/// before a reload may still be waiting, so 200 sites could exceed that and would all be reported as down.
#[cfg(target_os = "macos")]
pub fn raise_limit() -> std::io::Result<()> {
    use std::io;

    use libc::{RLIMIT_NOFILE, getrlimit, rlimit, setrlimit};

    /// `OPEN_MAX`, the largest value that `setrlimit` documents as accepted.
    const WANTED: u64 = 10_240;

    let mut limit = rlimit { rlim_cur: 0, rlim_max: 0 };
    // SAFETY: `limit` lives through the call.
    if unsafe { getrlimit(RLIMIT_NOFILE, &raw mut limit) } != 0 {
        return Err(io::Error::last_os_error());
    }
    let raised = WANTED.min(limit.rlim_max);
    if limit.rlim_cur >= raised {
        return Ok(());
    }
    limit.rlim_cur = raised;
    // SAFETY: as above, and the call only reads `limit`.
    if unsafe { setrlimit(RLIMIT_NOFILE, &raw const limit) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Other systems are left as their administrator set them.
#[cfg(not(target_os = "macos"))]
pub fn raise_limit() -> std::io::Result<()> {
    Ok(())
}
