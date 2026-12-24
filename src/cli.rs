//! Command line arguments.

use std::ffi::OsString;
use std::path::PathBuf;

use crate::once::Format;

#[cfg(test)]
mod tests;

pub const USAGE: &str = "\
Polls the sites in a TOML file and reports outages to Telegram.

Usage: beacon-uptime [--once [--json]] <CONFIG.toml>

Options:
      --once     Check every site once, print the table and exit (sends no notification)
      --json     With --once, print JSON instead of the table
  -h, --help     Print this help
  -V, --version  Print the version

Environment (not needed with --once):
  TELEGRAM_BOT_TOKEN  Token of the bot that sends the notifications
  TELEGRAM_CHAT_ID    Chat that receives them

Outages and unsent notifications are kept in a state file next to the configuration
(sites.toml: sites.state.json). Set save_state = false in the configuration to turn this off.

Exit codes: 0 success, 1 a site failed its check (--once), 2 usage, configuration or runtime error
";

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Watch(PathBuf),
    CheckOnce(PathBuf, Format),
    Help,
    Version,
}

pub fn parse(args: impl Iterator<Item = OsString>) -> Result<Command, String> {
    let mut check_once = false;
    let mut format = Format::Table;
    let mut config_path = None;

    for arg in args {
        match arg.to_str() {
            Some("-h" | "--help") => return Ok(Command::Help),
            Some("-V" | "--version") => return Ok(Command::Version),
            Some("--once") => check_once = true,
            Some("--json") => format = Format::Json,
            Some(option) if option.starts_with('-') => {
                return Err(format!("unknown option {option:?}, see --help"));
            }
            _ if config_path.is_some() => {
                return Err("only one configuration file is accepted, see --help".into());
            }
            _ => config_path = Some(PathBuf::from(arg)),
        }
    }

    let path = config_path.ok_or("missing configuration file, see --help")?;
    match (check_once, format) {
        (true, _) => Ok(Command::CheckOnce(path, format)),
        (false, Format::Json) => Err("--json needs --once, see --help".into()),
        (false, Format::Table) => Ok(Command::Watch(path)),
    }
}
