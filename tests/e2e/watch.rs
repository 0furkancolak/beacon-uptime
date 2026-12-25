//! Continuous mode against a local site and a local stand-in for Telegram.

use std::os::unix::process::ExitStatusExt;
use std::time::{Duration, Instant};

use crate::support::{MockServer, Program, Reply, unused_url, wait_until};

pub const TOKEN: &str = "123456:fake-Token_for-tests";
pub const CHAT_ID: &str = "-100987654321";
const SIGINT: i32 = 2;
const FAILURE_THRESHOLD: usize = 2;

pub fn config(site_url: &str, telegram_url: &str) -> String {
    format!(
        "failure_threshold = {FAILURE_THRESHOLD}
        table_interval_secs = 1
        [telegram]
        base_url = '{telegram_url}'
        [[site]]
        name = 'shop'
        url = '{site_url}'
        interval_secs = 1
        timeout_secs = 1"
    )
}

fn start(site: &MockServer, telegram_url: &str) -> Program {
    Program::start(&config(&site.url(), telegram_url), TOKEN, CHAT_ID)
}

pub fn wait_for_requests(server: &MockServer, count: usize) {
    wait_until(&format!("{count} requests arrive"), || server.request_count() >= count);
}

pub fn wait_for_more_checks(site: &MockServer, additional: usize) {
    wait_for_requests(site, site.request_count() + additional);
}

fn assert_no_secrets(program: &Program) {
    let output = program.output();
    assert!(!output.contains(TOKEN) && !output.contains("fake-Token"), "{output}");
    assert!(!output.contains(CHAT_ID), "{output}");
}

#[test]
fn an_outage_is_notified_once_and_so_is_the_recovery() {
    let site = MockServer::start(Reply::Status(200));
    let telegram = MockServer::start(Reply::Status(200));
    let program = start(&site, &telegram.url());
    program.wait_for_output("UP");
    assert_eq!(telegram.request_count(), 0);

    site.set_reply(Reply::Status(500));
    wait_for_requests(&telegram, 1);
    program.wait_for_output("DOWN");
    wait_for_more_checks(&site, 3);
    assert_eq!(telegram.request_count(), 1);

    site.set_reply(Reply::Status(200));
    program.wait_for_output("notification sent: UP shop");
    wait_for_more_checks(&site, 3);

    let messages = telegram.requests();
    assert_eq!(messages.len(), 2);
    assert!(messages.iter().all(|message| message.path == format!("/bot{TOKEN}/sendMessage")));
    assert!(messages.iter().all(|message| message.body.contains(&format!("chat_id={CHAT_ID}"))));
    assert!(messages[0].body.contains("DOWN") && messages[0].body.contains("shop"), "{}", messages[0].body);
    assert!(messages[0].body.contains("Failing+since+20"), "{}", messages[0].body);
    assert!(messages[1].body.contains("Recovered+at+20"), "{}", messages[1].body);
    assert!(messages[1].body.contains("Downtime"), "{}", messages[1].body);
    assert_no_secrets(&program);
    assert_every_log_line_is_dated(&program);
}

fn assert_every_log_line_is_dated(program: &Program) {
    let output = program.output();
    let mut log_lines = output.lines().filter(|line| line.contains("notification")).peekable();
    assert!(log_lines.peek().is_some());
    assert!(log_lines.all(|line| line.starts_with("20") && line.contains(" UTC  ")), "{output}");
}

#[test]
fn failures_below_the_threshold_are_not_notified() {
    let site = MockServer::start(Reply::Status(500));
    let telegram = MockServer::start(Reply::Status(200));
    let program = start(&site, &telegram.url());

    program.wait_for_output("FAILING");
    site.set_reply(Reply::Status(200));
    program.wait_for_output("UP");
    wait_for_more_checks(&site, 2);

    assert_eq!(telegram.request_count(), 0);
}

#[test]
fn a_rejected_notification_is_retried_until_it_is_accepted() {
    let site = MockServer::start(Reply::CutOff);
    let telegram = MockServer::start(Reply::Status(500));
    let program = start(&site, &telegram.url());

    wait_for_requests(&telegram, 1);
    program.wait_for_output("Telegram answered HTTP 500");
    telegram.set_reply(Reply::CutOff);
    wait_for_requests(&telegram, 2);
    telegram.set_reply(Reply::Status(200));
    program.wait_for_output("notification sent: DOWN shop");
    assert!(program.output().contains("notification failed: DOWN shop: Telegram answered HTTP 500"));
    wait_for_more_checks(&site, 2);

    let messages = telegram.requests();
    assert_eq!(messages.len(), 3);
    assert!(messages.iter().all(|message| message.body == messages[0].body));
    assert_no_secrets(&program);
}

#[test]
fn checks_continue_while_telegram_hangs() {
    let site = MockServer::start(Reply::Status(500));
    let telegram = MockServer::start(Reply::Hang);
    let _program = start(&site, &telegram.url());

    wait_for_requests(&telegram, 1);
    wait_for_more_checks(&site, 4);

    assert_eq!(telegram.request_count(), 1);
}

#[test]
fn an_unreachable_telegram_does_not_leak_the_token() {
    let site = MockServer::start(Reply::Status(500));
    let program = start(&site, &unused_url());

    program.wait_for_output("notification failed");
    wait_for_more_checks(&site, 2);

    assert_no_secrets(&program);
}

#[test]
fn ctrl_c_stops_the_program_in_the_middle_of_a_check() {
    let site = MockServer::start(Reply::Hang);
    let telegram = MockServer::start(Reply::Status(200));
    let mut program = start(&site, &telegram.url());
    wait_for_requests(&site, 1);

    program.interrupt();

    let status = program.wait_for_exit();
    assert_eq!(status.signal(), Some(SIGINT));
}

fn extra_sites(count: usize, url: &str) -> String {
    let padding = "x".repeat(40);
    let site = |index| {
        format!("\n[[site]]\nname = 'extra-{index}-{padding}'\nurl = '{url}'\ninterval_secs = 86400\n")
    };
    (0..count).map(site).collect()
}

#[test]
fn notifications_are_sent_while_nobody_reads_the_output() {
    // Each table is over 15 KB and one is printed per second, so a 64 KB pipe is full after five of them.
    const EXTRA_SITES: usize = 190;
    const CHECKS_UNTIL_PIPE_IS_FULL: usize = 7;
    let site = MockServer::start(Reply::Status(200));
    let telegram = MockServer::start(Reply::Status(200));
    let config = config(&site.url(), &telegram.url()) + &extra_sites(EXTRA_SITES, &unused_url());
    let (_program, _unread_output) = Program::start_with_output_pipe(&config, TOKEN, CHAT_ID);
    wait_for_more_checks(&site, CHECKS_UNTIL_PIPE_IS_FULL);

    site.set_reply(Reply::Status(500));
    wait_for_requests(&telegram, 1);
    site.set_reply(Reply::Status(200));
    wait_for_requests(&telegram, 2);
}

fn table_count(program: &Program) -> usize {
    program.output().matches("SITE ").count()
}

pub fn with_rare_tables(config: String) -> String {
    config.replace("table_interval_secs = 1", "table_interval_secs = 3600")
}

#[test]
fn first_results_of_many_sites_share_one_table() {
    let site = MockServer::start(Reply::Status(200));
    let telegram = MockServer::start(Reply::Status(200));
    let config = config(&site.url(), &telegram.url()) + &extra_sites(30, &site.url());
    let program = Program::start(&with_rare_tables(config), TOKEN, CHAT_ID);

    program.wait_for_output("UP");
    wait_for_more_checks(&site, 3);

    let tables = table_count(&program);
    assert!(tables <= 2, "{tables} tables:\n{}", program.output());
}

#[test]
fn a_slow_site_does_not_hold_back_the_first_table() {
    let site = MockServer::start(Reply::Status(200));
    let silent = MockServer::start(Reply::Hang);
    let telegram = MockServer::start(Reply::Status(200));
    let slow_site = format!("\n[[site]]\nname = 'slow'\nurl = '{}'\ntimeout_secs = 300\n", silent.url());
    let config = config(&site.url(), &telegram.url()) + &slow_site;
    let program = Program::start(&with_rare_tables(config), TOKEN, CHAT_ID);

    program.wait_for_output("PENDING");
    site.set_reply(Reply::Status(500));
    program.wait_for_output("DOWN     2");
}

#[test]
fn a_closed_output_stops_the_program() {
    let site = MockServer::start(Reply::Status(200));
    let telegram = MockServer::start(Reply::Status(200));
    let (mut program, output) =
        Program::start_with_output_pipe(&config(&site.url(), &telegram.url()), TOKEN, CHAT_ID);

    drop(output);

    assert_eq!(program.wait_for_exit().code(), Some(2));
}

#[test]
fn a_slow_telegram_answer_does_not_cause_a_duplicate() {
    let site = MockServer::start(Reply::Status(500));
    let telegram = MockServer::start(Reply::DelayedOk(Duration::from_secs(17)));
    let program = start(&site, &telegram.url());

    program.wait_for_output("notification sent");

    assert_eq!(telegram.request_count(), 1);
}

#[test]
fn the_wait_requested_by_telegram_is_respected() {
    const RATE_LIMITED: &str = r#"{"ok":false,"error_code":429,"parameters":{"retry_after":4}}"#;
    let site = MockServer::start(Reply::Status(500));
    let telegram = MockServer::start(Reply::Body(429, RATE_LIMITED));
    let program = start(&site, &telegram.url());

    wait_for_requests(&telegram, 1);
    let first_attempt_at = Instant::now();
    program.wait_for_output("retrying in 4s");
    telegram.set_reply(Reply::Status(200));
    wait_for_requests(&telegram, 2);

    assert!(first_attempt_at.elapsed() >= Duration::from_millis(3800), "{:?}", first_attempt_at.elapsed());
}

#[test]
fn a_rejected_token_is_explained_and_not_hammered() {
    let site = MockServer::start(Reply::Status(500));
    let telegram = MockServer::start(Reply::Status(401));
    let program = start(&site, &telegram.url());

    program.wait_for_output("check TELEGRAM_BOT_TOKEN");
    wait_for_more_checks(&site, 4);

    assert_eq!(telegram.request_count(), 1);
    assert_no_secrets(&program);
}
