//! HTTPS sites and the warning before a certificate expires.

use std::path::PathBuf;
use std::time::Duration;

use crate::support::{HttpsServer, MockServer, Program, Reply, check_once, command, write_config};
use crate::watch::{CHAT_ID, TOKEN};

const DAY: Duration = Duration::from_secs(24 * 60 * 60);

fn config(server: &HttpsServer, telegram_url: &str) -> String {
    format!(
        "certificate_warning_days = 14
        table_interval_secs = 1
        [telegram]
        base_url = '{telegram_url}'
        [[site]]
        name = 'shop'
        url = '{}'
        interval_secs = 1
        ca_file = 'ca.pem'",
        server.url()
    )
}

fn write_config_with_ca(server: &HttpsServer, telegram_url: &str) -> PathBuf {
    let path = write_config(&config(server, telegram_url));
    std::fs::write(path.with_file_name("ca.pem"), server.ca_pem()).unwrap();
    path
}

#[test]
fn a_certificate_from_the_configured_authority_is_accepted() {
    let server = HttpsServer::start(60 * DAY);
    let path = write_config_with_ca(&server, "http://127.0.0.1:1");

    let output = command().args(["--once", "--json"]).arg(path).output().unwrap();

    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stdout));
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(report["sites"][0]["certificate_expires_at"].as_str().unwrap().ends_with('Z'), "{report}");
}

#[test]
fn a_certificate_from_an_unknown_authority_fails_the_check() {
    let server = HttpsServer::start(60 * DAY);
    let output = check_once(&format!("[[site]]\nname = 'shop'\nurl = '{}'\n", server.url()));
    let table = String::from_utf8(output.stdout).unwrap();
    assert!(!output.status.success() && table.contains("certificate may be invalid"), "{table}");
}

#[test]
fn an_expiring_certificate_is_notified_once_even_after_a_restart() {
    let server = HttpsServer::start(5 * DAY + DAY / 2);
    let telegram = MockServer::start(Reply::Status(200));
    let path = write_config_with_ca(&server, &telegram.url());

    Program::start_from_file(&path, TOKEN, CHAT_ID).wait_for_output("notification sent: CERTIFICATE shop");
    let restarted = Program::start_from_file(&path, TOKEN, CHAT_ID);
    restarted.wait_for_output("certificate expires");
    std::thread::sleep(Duration::from_secs(2));

    let messages = telegram.requests();
    assert_eq!(messages.len(), 1);
    assert!(messages[0].body.contains("5+days"), "{}", messages[0].body);
}

#[test]
fn a_certificate_with_enough_time_left_is_not_notified() {
    let server = HttpsServer::start(15 * DAY);
    let telegram = MockServer::start(Reply::Status(200));
    let path = write_config_with_ca(&server, &telegram.url());

    let program = Program::start_from_file(&path, TOKEN, CHAT_ID);
    program.wait_for_output("UP");
    std::thread::sleep(Duration::from_secs(2));

    assert_eq!(telegram.request_count(), 0);
}
