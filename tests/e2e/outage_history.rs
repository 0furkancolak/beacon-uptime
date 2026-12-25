//! `beacon-uptime history`.

use std::path::Path;
use std::process::Output;

use crate::support::{MockServer, Program, Reply, command, write_config};
use crate::watch::{CHAT_ID, TOKEN, config};

fn history(arguments: &[&str], config_path: &Path, site: &[&str]) -> Output {
    command().arg("history").args(arguments).arg(config_path).args(site).output().unwrap()
}

#[test]
fn finished_and_ongoing_outages_are_listed_with_duration_and_reason() {
    let site = MockServer::start(Reply::Status(500));
    let telegram = MockServer::start(Reply::Status(200));
    let config_path = write_config(&config(&site.url(), &telegram.url()));
    let program = Program::start_from_file(&config_path, TOKEN, CHAT_ID);
    program.wait_for_output("notification sent: DOWN shop");
    site.set_reply(Reply::Status(200));
    program.wait_for_output("notification sent: UP shop");
    site.set_reply(Reply::Status(404));
    program.wait_for_output("HTTP 404");
    crate::support::wait_until("the second outage is sent", || telegram.request_count() == 3);
    crate::support::wait_until("the second delivery is saved", || {
        program.output().matches("notification sent: DOWN shop").count() == 2
    });

    let output = history(&["--json"], &config_path, &["shop"]);

    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let outages = report[0]["outages"].as_array().unwrap();
    assert_eq!(outages.len(), 2, "{report}");
    assert_eq!(outages[0]["reason"], "HTTP 404, expected 200");
    assert!(outages[0]["until"].is_null());
    assert_eq!(outages[1]["reason"], "HTTP 500, expected 200");
    assert!(outages[1]["until"].is_string() && outages[1]["duration_secs"].as_u64().unwrap() >= 1);
    assert!(report[0]["uptime_30d_percent"].as_f64().unwrap() < 100.0);

    let text = String::from_utf8(history(&[], &config_path, &[]).stdout).unwrap();
    assert!(
        text.starts_with("shop  up 24h ") && text.contains("HTTP 404, expected 200 (still down)"),
        "{text}"
    );
}

#[test]
fn a_new_configuration_has_no_history_yet() {
    let config_path = write_config(&config("http://127.0.0.1:1/", "http://127.0.0.1:1"));
    let text = String::from_utf8(history(&[], &config_path, &[]).stdout).unwrap();
    assert_eq!(text, "shop  up 24h -, 7d -, 30d -\n  no outages recorded\n");

    let unknown = history(&[], &config_path, &["blog"]);
    assert_eq!(unknown.status.code(), Some(2));
}
