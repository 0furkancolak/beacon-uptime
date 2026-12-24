mod alert;
mod certificate;
mod checks;
mod cli;
mod clock;
mod config;
mod health;
mod history;
mod http;
mod monitored_site;
mod notifier;
mod once;
mod outbox;
mod output;
mod probe;
mod report;
mod state;
mod table;
mod telegram;
mod tls;
mod watch;

use std::process::ExitCode;

use cli::Command;
use config::Config;
use telegram::Credentials;

const EXIT_SITE_FAILED: u8 = 1;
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
    match cli::parse(std::env::args_os().skip(1))? {
        Command::Help => output::print(cli::USAGE)?,
        Command::Version => output::print(concat!("beacon-uptime ", env!("CARGO_PKG_VERSION"), "\n"))?,
        Command::Watch(path) => {
            let config = Config::load(&path)?;
            let credentials = Credentials::from_env()?;
            watch::run(config, credentials)?;
        }
        Command::CheckOnce(path, format) => {
            let config = Config::load(&path)?;
            if once::run(&config, format)? == once::Summary::SomeFailed {
                return Ok(ExitCode::from(EXIT_SITE_FAILED));
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}
