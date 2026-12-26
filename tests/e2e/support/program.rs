use std::io::{PipeReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use super::{WAIT_LIMIT, platform, wait_until};

static NEXT_CONFIG_ID: AtomicUsize = AtomicUsize::new(0);

/// Every configuration gets a new directory, because the state file is kept next to it.
pub fn write_config(text: &str) -> PathBuf {
    let id = NEXT_CONFIG_ID.fetch_add(1, Ordering::Relaxed);
    let directory = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("run-{}-{id}", std::process::id()));
    if directory.exists() {
        std::fs::remove_dir_all(&directory).unwrap();
    }
    std::fs::create_dir(&directory).unwrap();
    let path = directory.join("sites.toml");
    std::fs::write(&path, text).unwrap();
    path
}

/// The program with an empty environment, so proxies or real credentials of the developer are never used.
pub fn command() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_beacon-uptime"));
    command.env_clear();
    platform::prepare(&mut command);
    command
}

pub fn check_once(config: &str) -> Output {
    command().arg("--once").arg(write_config(config)).output().unwrap()
}

fn watch_command(config_path: &Path, token: &str, chat_id: &str) -> Command {
    let mut command = command();
    command.arg(config_path).env("TELEGRAM_BOT_TOKEN", token).env("TELEGRAM_CHAT_ID", chat_id);
    command
}

/// A running program that is killed when the test ends, even if it fails.
pub struct Program {
    child: Child,
    output: Arc<Mutex<Vec<u8>>>,
}

impl Program {
    pub fn start(config: &str, token: &str, chat_id: &str) -> Self {
        Self::start_from_file(&write_config(config), token, chat_id)
    }

    pub fn start_from_file(config_path: &Path, token: &str, chat_id: &str) -> Self {
        Self::spawn(&mut watch_command(config_path, token, chat_id))
    }

    pub fn spawn(command: &mut Command) -> Self {
        let mut child = command.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        let output = Arc::new(Mutex::new(Vec::new()));
        collect(child.stdout.take().unwrap(), &output);
        collect(child.stderr.take().unwrap(), &output);
        Self { child, output }
    }

    /// Sends stdout and stderr into one pipe. Nothing is read from it unless the caller does so.
    pub fn start_with_output_pipe(config: &str, token: &str, chat_id: &str) -> (Self, PipeReader) {
        let (reader, writer) = std::io::pipe().unwrap();
        let child = watch_command(&write_config(config), token, chat_id)
            .stdout(writer.try_clone().unwrap())
            .stderr(writer)
            .spawn()
            .unwrap();
        (Self { child, output: Arc::default() }, reader)
    }

    /// Everything written to stdout and stderr so far.
    pub fn output(&self) -> String {
        String::from_utf8_lossy(&self.output.lock().unwrap()).into_owned()
    }

    pub fn wait_for_output(&self, text: &str) {
        wait_until(&format!("the output contains {text:?}"), || self.output().contains(text));
    }

    /// Does what Ctrl+C does in a terminal.
    pub fn interrupt(&self) {
        platform::interrupt(self.child.id());
    }

    /// Does what a service manager does to end the program.
    pub fn terminate(&self) {
        platform::terminate(self.child.id());
    }

    /// Lets the program read its configuration, which was changed before.
    pub fn ask_for_reload(&self) {
        platform::ask_for_reload(self.child.id());
    }

    pub fn wait_for_exit(&mut self) -> ExitStatus {
        let deadline = Instant::now() + WAIT_LIMIT;
        loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                return status;
            }
            assert!(Instant::now() < deadline, "the program did not exit");
            thread::sleep(Duration::from_millis(20));
        }
    }
}

impl Drop for Program {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn collect(mut stream: impl Read + Send + 'static, output: &Arc<Mutex<Vec<u8>>>) {
    let output = Arc::clone(output);
    thread::spawn(move || {
        let mut chunk = [0; 4096];
        while let Ok(length @ 1..) = stream.read(&mut chunk) {
            output.lock().unwrap().extend_from_slice(&chunk[..length]);
        }
    });
}
