//! Behaviour that differs between macOS and Linux.

use std::process::{Command, Stdio};
use std::time::Duration;

use crate::support::{MockServer, Program, Reply, command, unused_url, wait_until, write_config};
use crate::watch::{CHAT_ID, TOKEN, config, with_rare_tables};

/// Like a shell in a terminal window: it starts the program and stays its parent.
/// The program writes its process id next to the configuration first. A new terminal has no size.
const SHELL_SCRIPT: &str = r#"stty rows 24 cols 120; sh -c 'echo $$ > "$0.pid"; exec "$@"' "$0" "$@"; true"#;

/// A terminal window that is closed by dropping `window`.
struct InTerminal {
    window: Program,
    program: ProcessId,
}

impl InTerminal {
    fn start(config: &str, options: &[&str]) -> Self {
        let config_path = write_config(config);
        let program = command();
        let mut terminal = Command::new("/usr/bin/script");
        terminal.args(["-q", "/dev/null", "/bin/sh", "-c", SHELL_SCRIPT]).arg(&config_path);
        terminal.arg(program.get_program()).args(options).arg(&config_path);
        terminal.env_clear().env("TERM", "xterm-256color");
        terminal.env("TELEGRAM_BOT_TOKEN", TOKEN).env("TELEGRAM_CHAT_ID", CHAT_ID).stdin(Stdio::piped());
        let window = Program::spawn(&mut terminal);
        let read_id = || std::fs::read_to_string(config_path.with_extension("toml.pid")).unwrap_or_default();
        wait_until("the process id is written", || read_id().ends_with('\n'));
        Self { window, program: ProcessId(read_id().trim().to_owned()) }
    }

    fn close_and_wait_for_exit(self) {
        drop(self.window);
        wait_until("the program ends without its terminal", || !self.program.signal("-0"));
    }
}

/// Killed when a test fails, so that nothing is left behind.
struct ProcessId(String);

impl ProcessId {
    fn signal(&self, option: &str) -> bool {
        Command::new("/bin/kill").args([option, &self.0]).stderr(Stdio::null()).status().unwrap().success()
    }
}

impl Drop for ProcessId {
    fn drop(&mut self) {
        if std::thread::panicking() {
            self.signal("-KILL");
        }
    }
}

#[test]
fn a_closed_terminal_window_stops_the_program() {
    let site = MockServer::start(Reply::Status(200));
    let config = with_rare_tables(config(&site.url(), &unused_url()));
    let terminal = InTerminal::start(&config, &[]);
    terminal.window.wait_for_output("UP");

    terminal.close_and_wait_for_exit();
}

#[test]
fn a_closed_terminal_window_ends_the_live_screen() {
    let site = MockServer::start(Reply::Status(200));
    let terminal = InTerminal::start(&config(&site.url(), &unused_url()), &["--tui"]);
    terminal.window.wait_for_output("UP");

    terminal.close_and_wait_for_exit();
}

#[test]
fn a_reload_request_in_a_terminal_does_not_stop_the_program() {
    let site = MockServer::start(Reply::Status(200));
    let terminal = InTerminal::start(&config(&site.url(), &unused_url()), &[]);
    terminal.window.wait_for_output("UP");

    assert!(terminal.program.signal("-HUP"));

    terminal.window.wait_for_output("configuration reloaded");
    terminal.close_and_wait_for_exit();
}

#[test]
fn a_low_limit_of_open_files_does_not_fail_the_checks() {
    const SITES: usize = 40;
    let server = MockServer::start(Reply::DelayedOk(Duration::from_secs(2)));
    let site = |index| format!("[[site]]\nname = 'site-{index}'\nurl = '{}'\n", server.url());
    let config_path = write_config(&(0..SITES).map(site).collect::<String>());

    let mut shell = Command::new("/bin/sh");
    shell.args(["-c", "ulimit -Sn 20 && exec \"$0\" --once \"$1\"", env!("CARGO_BIN_EXE_beacon-uptime")]);
    let output = shell.arg(&config_path).env_clear().output().unwrap();

    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stdout));
}
