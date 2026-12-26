//! `launchd`: prints a macOS service definition. Installing it is left to the user.
//!
//! Only text is produced here, so this works on Linux as well; launchd itself is part of macOS.

use std::path::Path;

use crate::config::Config;
use crate::output;
use crate::secret::EnvVariable;

#[cfg(test)]
mod tests;

const LABEL: &str = "local.beacon-uptime";
const KEYCHAIN_SERVICE: &str = "beacon-uptime";

struct Service<'a> {
    program: &'a str,
    config: &'a str,
    /// Directory of the configuration, where the log files go.
    directory: &'a str,
    secrets: Vec<&'a EnvVariable>,
}

pub fn run(config_path: &Path) -> Result<(), String> {
    // The definition names a shell and file paths that do not exist there.
    if cfg!(windows) {
        return Err("launchd is part of macOS, so there is no service definition on Windows".into());
    }
    let config = Config::load(config_path)?;
    let program =
        std::env::current_exe().map_err(|error| format!("cannot locate the program: {}", error.kind()))?;
    let config_path = config_path
        .canonicalize()
        .map_err(|error| format!("cannot locate the configuration: {}", error.kind()))?;
    let service = Service {
        program: as_text(&program)?,
        config: as_text(&config_path)?,
        directory: as_text(config_path.parent().unwrap_or(Path::new("/")))?,
        secrets: config.secrets(),
    };
    output::print(&render_plist(&service))?;
    output::print_diagnostic(&render_instructions(&service));
    Ok(())
}

/// XML cannot carry control characters, not even escaped ones.
fn as_text(path: &Path) -> Result<&str, String> {
    path.to_str()
        .filter(|text| !text.chars().any(char::is_control))
        .ok_or_else(|| "a path contains characters that a plist cannot hold".into())
}

fn render_plist(service: &Service) -> String {
    let script = escape_xml(&render_script(service));
    let directory = escape_xml(service.directory);
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key>
  <string>{LABEL}</string>
  <key>ProgramArguments</key>
  <array>
    <string>/bin/sh</string>
    <string>-c</string>
    <string>{script}</string>
  </array>
  <key>RunAtLoad</key>
  <true/>
  <key>KeepAlive</key>
  <true/>
  <key>ThrottleInterval</key>
  <integer>60</integer>
  <key>StandardOutPath</key>
  <string>{directory}/beacon-uptime.table.log</string>
  <key>StandardErrorPath</key>
  <string>{directory}/beacon-uptime.events.log</string>
</dict>
</plist>
"#
    )
}

/// Reads the secrets from the keychain, so that none of them ends up in the plist.
fn render_script(service: &Service) -> String {
    let read_secret = |variable: &&EnvVariable| {
        let name = variable.name();
        format!(
            "{name}=\"$(security find-generic-password -s {KEYCHAIN_SERVICE} -a {name} -w)\"\nexport {name}\n"
        )
    };
    let secrets: String = service.secrets.iter().map(read_secret).collect();
    format!("{secrets}exec {} {}", quote_for_shell(service.program), quote_for_shell(service.config))
}

fn render_instructions(service: &Service) -> String {
    let store_secret = |variable: &&EnvVariable| {
        format!("  security add-generic-password -s {KEYCHAIN_SERVICE} -a {} -w\n", variable.name())
    };
    let secrets: String = service.secrets.iter().map(store_secret).collect();
    format!(
        "\nNothing was installed. Save the text above as ~/Library/LaunchAgents/{LABEL}.plist,\n\
         store the secrets (each command asks for the value):\n{secrets}\
         and start the service:\n  \
         launchctl bootstrap gui/$(id -u) ~/Library/LaunchAgents/{LABEL}.plist"
    )
}

fn quote_for_shell(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

fn escape_xml(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}
