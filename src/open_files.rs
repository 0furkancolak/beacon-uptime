//! Allows the process enough open files for many sites that answer slowly at the same time.

/// macOS starts programs with a limit of 256. Every check in progress needs a connection, and checks from
/// before a reload may still be waiting, so 200 sites could exceed that and would all be reported as down.
#[cfg(target_os = "macos")]
pub fn raise_limit() -> std::io::Result<()> {
    use std::ffi::c_int;
    use std::io;

    /// From `sys/resource.h`.
    const RLIMIT_NOFILE: c_int = 8;
    /// `OPEN_MAX`, the largest value that `setrlimit` documents as accepted.
    const WANTED: u64 = 10_240;

    #[repr(C)]
    struct FileLimit {
        current: u64,
        highest_allowed: u64,
    }

    unsafe extern "C" {
        fn getrlimit(resource: c_int, limit: *mut FileLimit) -> c_int;
        fn setrlimit(resource: c_int, limit: *const FileLimit) -> c_int;
    }

    let mut limit = FileLimit { current: 0, highest_allowed: 0 };
    // SAFETY: `limit` has the layout of `struct rlimit` and lives through the call.
    if unsafe { getrlimit(RLIMIT_NOFILE, &raw mut limit) } != 0 {
        return Err(io::Error::last_os_error());
    }
    let raised = WANTED.min(limit.highest_allowed);
    if limit.current >= raised {
        return Ok(());
    }
    limit.current = raised;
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
