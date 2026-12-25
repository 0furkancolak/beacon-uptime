mod alert;
mod atomic_file;
mod certificate;
mod channel;
mod check_config;
mod checks;
mod cli;
mod clock;
mod config;
mod connectivity;
mod daily;
mod dispatcher;
mod health;
mod history;
mod http;
mod launchd;
mod local_time;
mod maintenance;
mod merge;
mod monitored_site;
mod network;
mod notifier;
mod once;
mod open_files;
mod outage_log;
mod outbox;
mod output;
mod overview;
mod probe;
mod report;
mod secret;
mod show_history;
mod signals;
mod slowness;
mod state;
mod status_page;
mod summary;
mod table;
mod terminal;
mod test_notify;
mod tls;
mod tui;
mod watch;

use std::process::ExitCode;

use cli::Command;
use config::Config;

const EXIT_FAILED: u8 = 1;
const EXIT_PROGRAM_ERROR: u8 = 2;

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(message) => {
            output::print_diagnostic(&format!("error: {message}"));
            ExitCode::from(EXIT_PROGRAM_ERROR)
        }
    }
}

fn run() -> Result<ExitCode, String> {
    if let Err(error) = open_files::raise_limit() {
        output::print_diagnostic(&format!("cannot raise the limit of open files: {}", error.kind()));
    }
    match cli::parse(std::env::args_os().skip(1))? {
        Command::Help => output::print(cli::USAGE)?,
        Command::Version => output::print(concat!("beacon-uptime ", env!("CARGO_PKG_VERSION"), "\n"))?,
        Command::Watch(path, view) => watch::run(path, view)?,
        Command::CheckConfig(path) => check_config::run(&path)?,
        Command::Launchd(path) => launchd::run(&path)?,
        Command::CheckOnce { config_path, format, html_path } => {
            let config = Config::load(&config_path)?;
            if once::run(&config, format, html_path.as_deref())? == once::Summary::SomeFailed {
                return Ok(ExitCode::from(EXIT_FAILED));
            }
        }
        Command::History { config_path, site, format } => {
            show_history::run(&Config::load(&config_path)?, site.as_deref(), format)?;
        }
        Command::TestNotify { config_path, channel } => {
            let config = Config::load(&config_path)?;
            if test_notify::run(&config, channel.as_deref())? == test_notify::Summary::SomeFailed {
                return Ok(ExitCode::from(EXIT_FAILED));
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}
