//! Replaces a file in one step, so an interruption leaves either the old or the new contents.

use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

pub fn replace(path: &Path, contents: &[u8]) -> io::Result<()> {
    let temporary_path = sibling(path, "tmp");
    let mut file = File::create(&temporary_path)?;
    file.write_all(contents)?;
    file.sync_all()?;
    fs::rename(&temporary_path, path)
}

/// Appends another extension to the file name.
pub fn sibling(path: &Path, extension: &str) -> PathBuf {
    let mut name = OsString::from(path);
    name.push(".");
    name.push(extension);
    PathBuf::from(name)
}
