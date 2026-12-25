//! Many sites that fail together, and a computer without a network connection.

use std::net::TcpListener;

use crate::support::{MockServer, Program, Reply, unused_url};
use crate::watch::{CHAT_ID, TOKEN, config, wait_for_more_checks};

fn site(name: &str, url: &str) -> String {
    format!("\n[[site]]\nname = '{name}'\ngroup = 'web'\nurl = '{url}'\ninterval_secs = 1\n")
}

#[test]
fn sites_that_fail_together_share_one_message() {
    let site_server = MockServer::start(Reply::Status(500));
    let telegram = MockServer::start(Reply::Status(200));
    let config = config(&site_server.url(), &telegram.url())
        + &site("blog", &site_server.url())
        + &site("docs", &site_server.url());
    let program = Program::start(&config, TOKEN, CHAT_ID);

    program.wait_for_output("notification sent: DOWN: 3 sites");
    let outage = &telegram.requests()[0].body;
    assert!(
        outage.contains("web%2Fblog") && outage.contains("web%2Fdocs") && outage.contains("shop"),
        "{outage}"
    );

    site_server.set_reply(Reply::Status(200));
    program.wait_for_output("notification sent: UP: 3 sites");
    assert_eq!(telegram.request_count(), 2);
}

#[test]
fn a_missing_network_connection_is_not_an_outage() {
    let site_server = MockServer::start(Reply::Status(500));
    let telegram = MockServer::start(Reply::Status(200));
    let unreachable = unused_url().replace("http://", "");
    let config =
        format!("connectivity_hosts = ['{unreachable}']\n{}", config(&site_server.url(), &telegram.url()));
    let program = Program::start(&config, TOKEN, CHAT_ID);

    program.wait_for_output("OFFLINE");
    wait_for_more_checks(&site_server, 5);

    assert_eq!(telegram.request_count(), 0, "{}", program.output());
}

#[test]
fn an_outage_is_notified_while_the_network_is_available() {
    let site_server = MockServer::start(Reply::Status(500));
    let telegram = MockServer::start(Reply::Status(200));
    let reachable = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = reachable.local_addr().unwrap();
    let config =
        format!("connectivity_hosts = ['{address}']\n{}", config(&site_server.url(), &telegram.url()));

    Program::start(&config, TOKEN, CHAT_ID).wait_for_output("notification sent: DOWN shop");
}
