//! `--tui`: a live screen on a thread of its own, so a paused terminal never delays the checks.

use std::io::{self, ErrorKind, IsTerminal, Write};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, SyncSender};
use std::thread;
use std::time::Duration;

use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{
    self, Event as TerminalEvent, KeyCode, KeyEvent, KeyEventKind, KeyModifiers,
};

use crate::checks::Event;
use crate::overview::Overview;

mod view;

use view::View;

/// Outdated updates are dropped while the terminal is stuck.
const QUEUE_CAPACITY: usize = 64;
const INPUT_WAIT: Duration = Duration::from_millis(100);
/// A stuck terminal must not prevent the program from ending.
const CLOSE_WAIT: Duration = Duration::from_secs(1);

pub enum Update {
    Overview(Overview),
    Message(String),
}

/// Restores the terminal when it is dropped.
pub struct Tui {
    updates: SyncSender<Update>,
    is_closing: Arc<AtomicBool>,
    closed: Receiver<()>,
}

/// Turns the diagnostics into messages on the screen.
pub struct MessageWriter {
    updates: SyncSender<Update>,
}

impl Write for MessageWriter {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let message = String::from_utf8_lossy(bytes).trim_end().to_owned();
        self.updates.send(Update::Message(message)).map_err(|_| ErrorKind::BrokenPipe)?;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Messages may be written before the screen is opened.
pub fn updates() -> (MessageWriter, Receiver<Update>) {
    let (updates, receiver) = mpsc::sync_channel(QUEUE_CAPACITY);
    (MessageWriter { updates }, receiver)
}

impl Tui {
    pub fn check_terminal() -> Result<(), String> {
        if io::stdin().is_terminal() && io::stdout().is_terminal() {
            return Ok(());
        }
        Err("--tui needs a terminal".into())
    }

    pub fn open(
        updates: SyncSender<Update>,
        receiver: Receiver<Update>,
        events: Sender<Event>,
    ) -> Result<Self, String> {
        let terminal = ratatui::try_init()
            .map_err(|error| format!("the live screen cannot be opened: {}", error.kind()))?;
        let is_closing = Arc::new(AtomicBool::new(false));
        let (closed_sender, closed) = mpsc::channel();
        let mut screen = Screen { terminal, updates: receiver, is_closing: Arc::clone(&is_closing) };
        thread::spawn(move || {
            screen.run();
            screen.close();
            // Either the user wants to quit, or the program is ending and nobody listens.
            let _ = closed_sender.send(());
            let _ = events.send(Event::QuitRequested);
        });
        Ok(Self { updates, is_closing, closed })
    }

    pub fn show(&self, overview: Overview) {
        // A full queue means that the terminal is stuck, and a closed one that the program is ending.
        let _ = self.updates.try_send(Update::Overview(overview));
    }
}

impl MessageWriter {
    pub fn update_sender(&self) -> SyncSender<Update> {
        self.updates.clone()
    }
}

impl Drop for Tui {
    fn drop(&mut self) {
        self.is_closing.store(true, Ordering::Relaxed);
        let _ = self.closed.recv_timeout(CLOSE_WAIT);
    }
}

struct Screen {
    terminal: DefaultTerminal,
    updates: Receiver<Update>,
    is_closing: Arc<AtomicBool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Action {
    Quit,
    SelectNext,
    SelectPrevious,
}

impl Screen {
    /// Ends when the user quits, the program closes the screen or the terminal is gone.
    fn run(&mut self) {
        let mut view = View::default();
        while !self.is_closing.load(Ordering::Relaxed) {
            for update in self.updates.try_iter() {
                view.apply(update);
            }
            if self.terminal.draw(|frame| view.draw(frame)).is_err() {
                return;
            }
            match next_action() {
                Ok(None) => {}
                Ok(Some(Action::SelectNext)) => view.select_next(),
                Ok(Some(Action::SelectPrevious)) => view.select_previous(),
                Ok(Some(Action::Quit)) | Err(_) => return,
            }
        }
    }

    /// After the terminal window was closed, the library would report that on the closed stderr and panic.
    fn close(mut self) {
        let is_cursor_visible = self.terminal.show_cursor().is_ok();
        let _ = ratatui::try_restore();
        if !is_cursor_visible {
            std::mem::forget(self.terminal);
        }
    }
}

fn next_action() -> io::Result<Option<Action>> {
    if !event::poll(INPUT_WAIT)? {
        return Ok(None);
    }
    match event::read()? {
        TerminalEvent::Key(key) if key.kind != KeyEventKind::Release => Ok(action_for(key)),
        _ => Ok(None),
    }
}

fn action_for(key: KeyEvent) -> Option<Action> {
    match key.code {
        // The terminal no longer turns Ctrl+C into a signal while the screen is open.
        KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => Some(Action::Quit),
        KeyCode::Char('q') => Some(Action::Quit),
        KeyCode::Down | KeyCode::Char('j') => Some(Action::SelectNext),
        KeyCode::Up | KeyCode::Char('k') => Some(Action::SelectPrevious),
        _ => None,
    }
}
