//! Passes on what the system and the user ask of the running program: to stop, or to read the
//! configuration again.

#[cfg(unix)]
mod terminal;
#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;

#[cfg(unix)]
pub use unix::{StopSignal, listen};
#[cfg(windows)]
pub use windows::{StopSignal, listen};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Signal {
    ReloadConfiguration,
    Stop(StopSignal),
}
