//! Keeps outages, statistics and unsent notifications on disk across restarts.

use std::ffi::OsString;
use std::fs::{self, File, TryLockError};
use std::io::{self, ErrorKind, Read, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::alert::Notification;
use crate::clock::Timestamp;
use crate::config::DEFAULT_CHANNEL;
use crate::daily::DailyHistory;
use crate::health::Outage;
use crate::history::History;
use crate::outage_log::OutageLog;

#[cfg(test)]
mod tests;

const FORMAT_VERSION: u32 = 1;
const MAX_FILE_BYTES: u64 = 16 * 1024 * 1024;

#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedState {
    version: u32,
    pub sites: Vec<SavedSite>,
    pub pending_notifications: Vec<PendingNotification>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PendingNotification {
    /// Older versions knew no other channel.
    #[serde(default = "default_channel")]
    pub channel: String,
    #[serde(flatten)]
    pub notification: Notification,
}

fn default_channel() -> String {
    DEFAULT_CHANNEL.into()
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedSite {
    pub name: String,
    pub url: String,
    pub outage: Option<Outage>,
    pub history: History,
    #[serde(default)]
    pub daily: DailyHistory,
    #[serde(default)]
    pub outages: OutageLog,
    #[serde(default)]
    pub slow_since: Option<Timestamp>,
    /// Expiry dates of the certificates that were already warned about.
    pub warned_certificates: Vec<Timestamp>,
}

impl SavedState {
    pub fn new(sites: Vec<SavedSite>, pending_notifications: Vec<PendingNotification>) -> Self {
        Self { version: FORMAT_VERSION, sites, pending_notifications }
    }

    pub fn empty() -> Self {
        Self::new(Vec::new(), Vec::new())
    }

    /// A site whose URL was changed counts as a new one.
    pub fn take_site(&mut self, name: &str, url: &str) -> Option<SavedSite> {
        let index = self.sites.iter().position(|site| site.name == name && site.url == url)?;
        Some(self.sites.swap_remove(index))
    }
}

#[derive(Debug)]
pub enum LoadError {
    Unreadable(ErrorKind),
    Damaged,
}

/// Returns an empty state if there is no file yet.
pub fn load(path: &Path) -> Result<SavedState, LoadError> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(SavedState::empty()),
        Err(error) => return Err(LoadError::Unreadable(error.kind())),
    };
    let mut bytes = Vec::new();
    file.take(MAX_FILE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| LoadError::Unreadable(error.kind()))?;
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err(LoadError::Damaged);
    }
    match serde_json::from_slice::<SavedState>(&bytes) {
        Ok(state) if state.version == FORMAT_VERSION => Ok(state),
        _ => Err(LoadError::Damaged),
    }
}

/// The state file of a running program. The lock is released when this value is dropped or the process ends.
#[derive(Debug)]
pub struct StateFile {
    path: PathBuf,
    _lock: File,
}

#[derive(Debug)]
pub enum OpenError {
    InUse,
    Unavailable(ErrorKind),
}

impl StateFile {
    pub fn open(path: PathBuf) -> Result<Self, OpenError> {
        // The state file itself is replaced by every save, so the lock needs a file of its own.
        let lock =
            File::create(sibling(&path, "lock")).map_err(|error| OpenError::Unavailable(error.kind()))?;
        match lock.try_lock() {
            Ok(()) => Ok(Self { path, _lock: lock }),
            Err(TryLockError::WouldBlock) => Err(OpenError::InUse),
            Err(TryLockError::Error(error)) => Err(OpenError::Unavailable(error.kind())),
        }
    }

    pub fn load(&self) -> Result<SavedState, LoadError> {
        load(&self.path)
    }

    /// Keeps a damaged file for inspection instead of overwriting it.
    pub fn set_aside(&self) -> io::Result<()> {
        fs::rename(&self.path, sibling(&self.path, "corrupt"))
    }

    /// Replaces the file in one step, so an interruption leaves either the old or the new state.
    pub fn save(&self, state: &SavedState) -> io::Result<()> {
        let temporary_path = sibling(&self.path, "tmp");
        let mut file = File::create(&temporary_path)?;
        file.write_all(&serde_json::to_vec(state)?)?;
        file.sync_all()?;
        fs::rename(&temporary_path, &self.path)
    }
}

fn sibling(path: &Path, extension: &str) -> PathBuf {
    let mut name = OsString::from(path);
    name.push(".");
    name.push(extension);
    PathBuf::from(name)
}
