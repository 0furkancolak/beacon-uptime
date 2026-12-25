//! The status page and the summary message.

use crate::support::{MockServer, Program, Reply, command, wait_until, write_config};
use crate::watch::{CHAT_ID, TOKEN, config, wait_for_more_checks, wait_for_requests};

#[test]
fn a_single_check_writes_a_page_without_addresses() {
    let site = MockServer::start(Reply::Status(500));
    let config_path = write_config(&config(&site.url(), "http://127.0.0.1:1"));
    let page_path = config_path.with_extension("html");

    let write_page = || {
        let output = command().args(["--once", "--html"]).arg(&page_path).arg(&config_path).output().unwrap();
        assert_eq!(output.status.code(), Some(1));
        std::fs::read_to_string(&page_path).unwrap()
    };

    let page = write_page();
    assert!(page.starts_with("<!DOCTYPE html>") && page.contains("<td>shop</td>"), "{page}");
    assert!(!page.contains(&site.url()), "{page}");

    let shown = format!("html_show_addresses = true\n{}", std::fs::read_to_string(&config_path).unwrap());
    std::fs::write(&config_path, shown).unwrap();
    assert!(write_page().contains(&site.url()));
}

#[test]
fn the_page_is_kept_up_to_date_while_watching() {
    let site = MockServer::start(Reply::Status(500));
    let telegram = MockServer::start(Reply::Status(200));
    let config_path =
        write_config(&format!("html_file = 'status.html'\n{}", config(&site.url(), &telegram.url())));
    let _program = Program::start_from_file(&config_path, TOKEN, CHAT_ID);

    let page_path = config_path.with_file_name("status.html");
    wait_until("the page shows the outage", || {
        std::fs::read_to_string(&page_path).is_ok_and(|page| page.contains("1 site is down"))
    });
}

#[test]
fn a_missed_summary_is_sent_once() {
    let site = MockServer::start(Reply::Status(200));
    let telegram = MockServer::start(Reply::Status(200));
    let schedule = "\n[summary]\nevery = 'day'\nat = '00:00'\n";
    let config_path = write_config(&(config(&site.url(), &telegram.url()) + schedule));
    let state = r#"{"version":1,"sites":[],"pending_notifications":[],"last_summary_at":1000}"#;
    std::fs::write(config_path.with_extension("state.json"), state).unwrap();

    let program = Program::start_from_file(&config_path, TOKEN, CHAT_ID);
    program.wait_for_output("notification sent: SUMMARY");
    assert!(telegram.requests()[0].body.contains("last+24+hours"), "{}", telegram.requests()[0].body);
    drop(program);

    let _restarted = Program::start_from_file(&config_path, TOKEN, CHAT_ID);
    wait_for_more_checks(&site, 5);
    assert_eq!(telegram.request_count(), 1);
}

#[test]
fn the_first_run_does_not_start_with_a_summary() {
    let site = MockServer::start(Reply::Status(200));
    let telegram = MockServer::start(Reply::Status(200));
    let schedule = "\n[summary]\nevery = 'day'\nat = '00:00'\n";
    let _program = Program::start(&(config(&site.url(), &telegram.url()) + schedule), TOKEN, CHAT_ID);
    wait_for_requests(&site, 6);
    assert_eq!(telegram.request_count(), 0);
}
