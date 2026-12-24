mod alert;
mod cli;
mod config;
mod health;
mod http;
mod notifier;
mod output;
mod probe;
mod table;
mod telegram;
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
            output::log(&format!("error: {message}"));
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
            watch::run_forever(config, credentials)?;
        }
        Command::CheckOnce(path) => {
            let config = Config::load(&path)?;
            if watch::run_once(config)? == watch::Summary::SomeFailed {
                return Ok(ExitCode::from(EXIT_SITE_FAILED));
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}
