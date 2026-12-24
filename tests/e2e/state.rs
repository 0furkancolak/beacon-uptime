//! What survives a restart.

use std::path::{Path, PathBuf};

use crate::support::{MockServer, Program, Reply, command, write_config};
use crate::watch::{CHAT_ID, TOKEN, config, wait_for_more_checks, wait_for_requests};

fn start(config_path: &Path) -> Program {
    Program::start_from_file(config_path, TOKEN, CHAT_ID)
}

fn state_path(config_path: &Path) -> PathBuf {
    config_path.with_extension("state.json")
}

/// Runs the program until the outage of the site has been delivered to Telegram, then stops it.
fn run_until_outage_is_sent(config_path: &Path) {
    let program = start(config_path);
    program.wait_for_output("notification sent: DOWN shop");
}

#[test]
fn an_outage_is_not_notified_again_after_a_restart() {
    let site = MockServer::start(Reply::Status(500));
    let telegram = MockServer::start(Reply::Status(200));
    let config_path = write_config(&config(&site.url(), &telegram.url()));
    run_until_outage_is_sent(&config_path);

    let program = start(&config_path);
    wait_for_more_checks(&site, 4);
    assert_eq!(telegram.request_count(), 1, "{}", program.output());

    site.set_reply(Reply::Status(200));
    program.wait_for_output("notification sent: UP shop");
    assert_eq!(telegram.request_count(), 2);
}

#[test]
fn a_recovery_during_a_restart_is_notified() {
    let site = MockServer::start(Reply::Status(500));
    let telegram = MockServer::start(Reply::Status(200));
    let config_path = write_config(&config(&site.url(), &telegram.url()));
    run_until_outage_is_sent(&config_path);

    site.set_reply(Reply::Status(200));
    let program = start(&config_path);

    program.wait_for_output("notification sent: UP shop");
    assert!(telegram.requests()[1].body.contains("Downtime"));
}

#[test]
fn an_unsent_notification_is_sent_after_a_restart() {
    let site = MockServer::start(Reply::Status(500));
    let telegram = MockServer::start(Reply::Status(500));
    let config_path = write_config(&config(&site.url(), &telegram.url()));
    start(&config_path).wait_for_output("notification failed: DOWN shop");
    let saved = std::fs::read_to_string(state_path(&config_path)).unwrap();
    assert!(saved.contains("DOWN shop"), "{saved}");
    assert!(!saved.contains(TOKEN) && !saved.contains(CHAT_ID), "{saved}");
    let failed_attempts = telegram.request_count();

    telegram.set_reply(Reply::Status(200));
    let program = start(&config_path);
    program.wait_for_output("notification sent: DOWN shop");
    wait_for_more_checks(&site, 4);

    assert_eq!(telegram.request_count(), failed_attempts + 1);
}

#[test]
fn a_damaged_state_file_is_set_aside() {
    let site = MockServer::start(Reply::Status(500));
    let telegram = MockServer::start(Reply::Status(200));
    let config_path = write_config(&config(&site.url(), &telegram.url()));
    std::fs::write(state_path(&config_path), "{\"version\":1,\"sites\":[{\"na").unwrap();

    let program = start(&config_path);

    program.wait_for_output("notification sent: DOWN shop");
    assert!(program.output().contains("the state file is damaged"), "{}", program.output());
    assert!(config_path.with_extension("state.json.corrupt").exists());
}

#[test]
fn an_unwritable_state_file_does_not_stop_the_checks() {
    let site = MockServer::start(Reply::Status(500));
    let telegram = MockServer::start(Reply::Status(200));
    let config =
        "state_file = 'no-such-directory/state.json'\n".to_owned() + &config(&site.url(), &telegram.url());

    let program = Program::start(&config, TOKEN, CHAT_ID);

    program.wait_for_output("notification sent: DOWN shop");
    assert!(program.output().contains("the state will not be saved"), "{}", program.output());
}

#[test]
fn saving_can_be_turned_off() {
    let site = MockServer::start(Reply::Status(500));
    let telegram = MockServer::start(Reply::Status(200));
    let config = "save_state = false\n".to_owned() + &config(&site.url(), &telegram.url());
    let config_path = write_config(&config);

    run_until_outage_is_sent(&config_path);

    let files = std::fs::read_dir(config_path.parent().unwrap()).unwrap().count();
    assert_eq!(files, 1, "only the configuration may be there");
}

#[test]
fn two_programs_cannot_share_a_state_file() {
    let site = MockServer::start(Reply::Status(200));
    let telegram = MockServer::start(Reply::Status(200));
    let config_path = write_config(&config(&site.url(), &telegram.url()));
    let first = start(&config_path);
    wait_for_requests(&site, 1);

    let mut second = start(&config_path);

    assert_eq!(second.wait_for_exit().code(), Some(2));
    second.wait_for_output("already in use");
    drop(first);
}

#[test]
fn a_single_check_shows_stored_statistics_without_changing_them() {
    let site = MockServer::start(Reply::Status(500));
    let telegram = MockServer::start(Reply::Status(200));
    let config_path = write_config(&config(&site.url(), &telegram.url()));
    run_until_outage_is_sent(&config_path);
    let saved = std::fs::read(state_path(&config_path)).unwrap();
    site.set_reply(Reply::Status(200));

    let output = command().args(["--once", "--json"]).arg(&config_path).output().unwrap();

    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let last_24h = &report["sites"][0]["last_24h"];
    assert!(last_24h["checks"].as_u64().unwrap() >= 2, "{report}");
    assert!(last_24h["uptime_percent"].as_f64().unwrap() < 100.0, "{report}");
    assert_eq!(std::fs::read(state_path(&config_path)).unwrap(), saved);
    assert_eq!(telegram.request_count(), 1);
}
