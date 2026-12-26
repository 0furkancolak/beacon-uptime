//! `--once` mode and start-up errors.

use std::process::Output;
use std::time::{Duration, Instant};

use crate::support::{MockServer, Reply, check_once, command, unused_url, write_config};

const EXIT_SITE_FAILED: Option<i32> = Some(1);
const EXIT_PROGRAM_ERROR: Option<i32> = Some(2);

fn site(name: &str, url: &str, expected_status: u16) -> String {
    format!(
        "[[site]]\nname = '{name}'\nurl = '{url}'\ntimeout_secs = 1\nexpected_status = {expected_status}\n"
    )
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

fn stderr(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).unwrap()
}

fn table_line<'a>(table: &'a str, name: &str) -> &'a str {
    table.lines().find(|line| line.starts_with(name)).unwrap_or_else(|| panic!("no {name} in:\n{table}"))
}

#[test]
fn expected_statuses_pass_and_redirects_are_not_followed() {
    let healthy = MockServer::start(Reply::Status(200));
    let redirecting = MockServer::start(Reply::Status(301));
    let config = site("healthy", &healthy.url(), 200) + &site("redirecting", &redirecting.url(), 301);

    let output = check_once(&config);

    assert!(output.status.success(), "{}", stderr(&output));
    assert!(table_line(&stdout(&output), "healthy").contains("UP"));
    assert!(table_line(&stdout(&output), "redirecting").contains("UP"));
    assert_eq!(redirecting.request_count(), 1);
}

#[test]
fn each_kind_of_failure_is_explained() {
    let broken = MockServer::start(Reply::Status(503));
    let cut_off = MockServer::start(Reply::CutOff);
    // Windows tries a closed port again for about two seconds before it reports the refusal.
    let refused = site("refused", &unused_url(), 200).replace("timeout_secs = 1", "timeout_secs = 10");
    let config = site("broken", &broken.url(), 200) + &site("cut-off", &cut_off.url(), 200) + &refused;

    let output = check_once(&config);

    let table = stdout(&output);
    assert_eq!(output.status.code(), EXIT_SITE_FAILED);
    assert!(table_line(&table, "broken").ends_with("HTTP 503, expected 200"));
    assert!(table_line(&table, "refused").ends_with("connection refused"), "{table}");
    assert!(
        table_line(&table, "cut-off")
            .ends_with("the server closed the connection before the response was complete"),
        "{table}"
    );
    assert!(table.lines().next().is_some_and(|line| line.ends_with(" UTC")), "{table}");
}

#[test]
fn a_silent_server_times_out() {
    let silent = MockServer::start(Reply::Hang);
    let started_at = Instant::now();

    let output = check_once(&site("silent", &silent.url(), 200));

    assert_eq!(output.status.code(), EXIT_SITE_FAILED);
    assert!(table_line(&stdout(&output), "silent").ends_with("timed out"));
    assert!(started_at.elapsed() < Duration::from_secs(10));
}

#[test]
fn a_broken_configuration_is_an_error() {
    let output = check_once("[[site]\n");
    assert_eq!(output.status.code(), EXIT_PROGRAM_ERROR);
    assert!(stderr(&output).contains("line 1"), "{}", stderr(&output));

    let output = command().args(["--once", "no-such-file.toml"]).output().unwrap();
    assert_eq!(output.status.code(), EXIT_PROGRAM_ERROR);
    assert!(stderr(&output).contains("cannot read no-such-file.toml"));
}

#[test]
fn watching_requires_valid_credentials_and_never_echoes_them() {
    let config = write_config(&site("home", &unused_url(), 200));

    let output = command().arg(&config).output().unwrap();
    assert_eq!(output.status.code(), EXIT_PROGRAM_ERROR);
    assert!(stderr(&output).contains("TELEGRAM_BOT_TOKEN is not set"));

    let output = command()
        .arg(&config)
        .env("TELEGRAM_BOT_TOKEN", "bad/secret")
        .env("TELEGRAM_CHAT_ID", "1")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), EXIT_PROGRAM_ERROR);
    assert!(stderr(&output).contains("TELEGRAM_BOT_TOKEN is not valid"));
    assert!(!stderr(&output).contains("secret"));
}

#[test]
fn the_body_must_contain_the_expected_text() {
    let healthy = MockServer::start(Reply::Body(200, "<h1>Hoş geldiniz</h1>"));
    let wrong = MockServer::start(Reply::Body(200, "database error"));
    let cut_off = MockServer::start(Reply::CutOffBody("database"));
    let expecting =
        |name, server: &MockServer| site(name, &server.url(), 200) + "expected_text = 'Hoş geldiniz'\n";
    let config =
        expecting("healthy", &healthy) + &expecting("wrong", &wrong) + &expecting("cut-off", &cut_off);

    let output = check_once(&config);

    let table = stdout(&output);
    assert_eq!(output.status.code(), EXIT_SITE_FAILED, "{}", stderr(&output));
    assert!(table_line(&table, "healthy").ends_with("ok"), "{table}");
    assert!(table_line(&table, "wrong").ends_with("expected text not found"), "{table}");
    assert!(table_line(&table, "cut-off").contains("closed the connection"), "{table}");
}

#[test]
fn json_output_describes_every_site() {
    let healthy = MockServer::start(Reply::Status(200));
    let broken = MockServer::start(Reply::Status(503));
    let config = write_config(&(site("healthy", &healthy.url(), 200) + &site("broken", &broken.url(), 200)));

    let output = command().args(["--once", "--json"]).arg(&config).output().unwrap();

    assert_eq!(output.status.code(), EXIT_SITE_FAILED, "{}", stderr(&output));
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["all_passed"], false);
    assert!(report["checked_at"].as_str().unwrap().ends_with('Z'));
    let [healthy, broken] = report["sites"].as_array().unwrap().as_slice() else { panic!("{report}") };
    assert_eq!((&healthy["name"], &healthy["passed"]), (&"healthy".into(), &true.into()));
    assert_eq!(healthy["last_24h"]["uptime_percent"], 100.0);
    assert_eq!(broken["failure"], "HTTP 503, expected 200");
    assert_eq!(broken["last_24h"]["uptime_percent"], 0.0);
    assert!(broken["last_24h"]["average_response_ms"].is_null());
}
