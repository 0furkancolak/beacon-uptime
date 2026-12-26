//! Command line arguments.

use std::ffi::OsString;
use std::path::PathBuf;

use crate::once::Format;
use crate::watch::View;

#[cfg(test)]
mod tests;

pub fn usage() -> String {
    format!("{USAGE}{RELOAD}{EXIT_CODES}")
}

const USAGE: &str = "\
Polls the sites in a TOML file and reports outages.

Usage: beacon-uptime [--tui | --once [--json] [--html <FILE>]] <CONFIG.toml>
       beacon-uptime check <CONFIG.toml>
       beacon-uptime history [--json] <CONFIG.toml> [SITE]
       beacon-uptime test-notify <CONFIG.toml> [CHANNEL]
       beacon-uptime launchd <CONFIG.toml>

Commands:
  check          Validate the configuration and the environment without using the network
  history        Show stored outages and the uptime of the last 24 hours, 7 and 30 days
  test-notify    Send a test message to every channel, or only to the named one
  launchd        Print a macOS service definition, without installing it

Options:
      --tui      Show a live screen instead of printing tables (q quits)
      --once     Check every site once, print the table and exit (sends no notification)
      --json     With --once or history, print JSON instead of text
      --html <FILE>  With --once, also write a status page. Addresses are left out
                 unless html_show_addresses is set
  -h, --help     Print this help
  -V, --version  Print the version

Environment:
  Notifications go to Telegram unless the configuration has [[channel]] entries.
  TELEGRAM_BOT_TOKEN  Token of the bot that sends the notifications
  TELEGRAM_CHAT_ID    Chat that receives them
  Other secrets are read from the variables that the configuration names.

Outages and unsent notifications are kept in a state file next to the configuration
(sites.toml: sites.state.json). Set save_state = false in the configuration to turn this off.
";

#[cfg(unix)]
const RELOAD: &str = "
Signals:
  SIGHUP reads the configuration again. Changed channels need a restart.
";
#[cfg(windows)]
const RELOAD: &str = "
Reload:
  The configuration is read again when its file changes. Changed channels need a restart.
";

const EXIT_CODES: &str = "
Exit codes: 0 success, 1 a check (--once) or a test message failed, 2 usage, configuration
or runtime error
";

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Watch(PathBuf, View),
    CheckOnce { config_path: PathBuf, format: Format, html_path: Option<PathBuf> },
    CheckConfig(PathBuf),
    Launchd(PathBuf),
    History { config_path: PathBuf, site: Option<String>, format: Format },
    TestNotify { config_path: PathBuf, channel: Option<String> },
    Help,
    Version,
}

pub fn parse(args: impl Iterator<Item = OsString>) -> Result<Command, String> {
    let args: Vec<OsString> = args.collect();
    let has = |short: &str, long: &str| args.iter().any(|arg| arg == short || arg == long);
    if has("-h", "--help") {
        return Ok(Command::Help);
    }
    if has("-V", "--version") {
        return Ok(Command::Version);
    }
    match args.split_first() {
        Some((name, rest)) if name == "check" => Ok(Command::CheckConfig(parse_path(rest)?)),
        Some((name, rest)) if name == "launchd" => Ok(Command::Launchd(parse_path(rest)?)),
        Some((name, rest)) if name == "history" => {
            let (format, rest) = take_json_option(rest);
            let (config_path, site) = parse_path_and_name(&rest)?;
            Ok(Command::History { config_path, site, format })
        }
        Some((name, rest)) if name == "test-notify" => {
            let (config_path, channel) = parse_path_and_name(rest)?;
            Ok(Command::TestNotify { config_path, channel })
        }
        _ => parse_monitoring(&args),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Watch(View),
    Once,
}

impl Mode {
    fn or(self, chosen: Self) -> Result<Self, String> {
        if self == Self::Watch(View::Tables) || self == chosen {
            return Ok(chosen);
        }
        Err("--tui and --once cannot be combined, see --help".into())
    }
}

/// Arguments without a command name: monitor continuously or once.
fn parse_monitoring(args: &[OsString]) -> Result<Command, String> {
    let mut mode = Mode::Watch(View::Tables);
    let mut format = Format::Table;
    let mut html_path = None;
    let mut paths = Vec::new();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--once") => mode = mode.or(Mode::Once)?,
            Some("--tui") => mode = mode.or(Mode::Watch(View::LiveScreen))?,
            Some("--json") => format = Format::Json,
            Some("--html") => html_path = Some(args.next().ok_or("--html needs a file name")?.into()),
            _ => paths.push(arg.clone()),
        }
    }

    let path = parse_path(&paths)?;
    if html_path.is_some() && mode != Mode::Once {
        return Err("--html needs --once; while watching, html_file in the configuration is used".into());
    }
    match (mode, format) {
        (Mode::Once, _) => Ok(Command::CheckOnce { config_path: path, format, html_path }),
        (Mode::Watch(_), Format::Json) => Err("--json needs --once, see --help".into()),
        (Mode::Watch(view), Format::Table) => Ok(Command::Watch(path, view)),
    }
}

fn parse_path(args: &[OsString]) -> Result<PathBuf, String> {
    match parse_path_and_name(args)? {
        (path, None) => Ok(path),
        (_, Some(_)) => Err("only one configuration file is accepted, see --help".into()),
    }
}

fn take_json_option(args: &[OsString]) -> (Format, Vec<OsString>) {
    let rest: Vec<OsString> = args.iter().filter(|arg| *arg != "--json").cloned().collect();
    let format = if rest.len() < args.len() { Format::Json } else { Format::Table };
    (format, rest)
}

/// `<CONFIG> [NAME]`, without any options.
fn parse_path_and_name(args: &[OsString]) -> Result<(PathBuf, Option<String>), String> {
    let is_option = |arg: &&OsString| arg.to_string_lossy().starts_with('-');
    if let Some(option) = args.iter().find(is_option) {
        return Err(format!("unknown option {option:?}, see --help"));
    }
    match args {
        [] => Err("missing configuration file, see --help".into()),
        [path] => Ok((path.into(), None)),
        [path, name] => Ok((path.into(), Some(name.to_string_lossy().into_owned()))),
        _ => Err("too many arguments, see --help".into()),
    }
}
