//! Maintenance, slow answers and reminders.

use std::time::Duration;

use crate::support::{MockServer, Program, Reply};
use crate::watch::{CHAT_ID, TOKEN, config, wait_for_more_checks};

fn start(site: &MockServer, telegram: &MockServer, before: &str, after: &str) -> Program {
    let config = format!("{before}\n{}\n{after}\n", config(&site.url(), &telegram.url()));
    Program::start(&config, TOKEN, CHAT_ID)
}

#[test]
fn nothing_is_notified_during_maintenance() {
    let site = MockServer::start(Reply::Status(500));
    let telegram = MockServer::start(Reply::Status(200));
    let period = "[[maintenance]]\nstart = '2020-01-01 00:00'\nend = '9000-01-01 00:00'\nsites = ['shop']";
    let program = start(&site, &telegram, "", period);

    program.wait_for_output("MAINTENANCE");
    wait_for_more_checks(&site, 5);

    assert_eq!(telegram.request_count(), 0, "{}", program.output());
}

#[test]
fn slow_answers_are_notified_once_and_so_is_the_end() {
    let site = MockServer::start(Reply::DelayedOk(Duration::from_millis(300)));
    let telegram = MockServer::start(Reply::Status(200));
    let program = start(&site, &telegram, "slow_threshold = 2", "slow_ms = 200\n");

    program.wait_for_output("notification sent: SLOW shop");
    program.wait_for_output("ok, slow");
    wait_for_more_checks(&site, 3);
    assert_eq!(telegram.request_count(), 1);
    assert!(telegram.requests()[0].body.contains("limit+200+ms"), "{}", telegram.requests()[0].body);

    site.set_reply(Reply::Status(200));
    program.wait_for_output("notification sent: NORMAL SPEED shop");
}

#[test]
fn a_lasting_outage_is_repeated() {
    let site = MockServer::start(Reply::Status(500));
    let telegram = MockServer::start(Reply::Status(200));
    let program = start(&site, &telegram, "reminder_secs = 2", "");

    program.wait_for_output("notification sent: STILL DOWN shop");

    let messages = telegram.requests();
    assert!(messages[0].body.contains("DOWN") && !messages[0].body.contains("STILL"));
    assert!(messages[1].body.contains("Down+for+"), "{}", messages[1].body);
}
