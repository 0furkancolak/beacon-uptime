//! Checking the configuration, reloading it, stopping, and the service definition.

use crate::support::platform::was_terminated;
use crate::support::{MockServer, Program, Reply, command, unused_url, write_config};
use crate::watch::{CHAT_ID, TOKEN, config, wait_for_more_checks, wait_for_requests};

#[test]
fn check_validates_without_using_the_network() {
    let site = MockServer::start(Reply::Status(200));
    let config_path = write_config(&config(&site.url(), &unused_url()));
    let mut check = command();
    check.arg("check").arg(&config_path);

    let missing = check.output().unwrap();
    assert_eq!(missing.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&missing.stderr).contains("TELEGRAM_BOT_TOKEN is not set"));

    let valid = check.env("TELEGRAM_BOT_TOKEN", TOKEN).env("TELEGRAM_CHAT_ID", CHAT_ID).output().unwrap();
    assert!(valid.status.success());
    assert!(String::from_utf8_lossy(&valid.stdout).ends_with("ok, 1 site(s) and 1 channel(s)\n"));
    assert_eq!(site.request_count(), 0);
}

#[test]
fn a_reload_changes_the_sites_and_keeps_outages() {
    let shop = MockServer::start(Reply::Status(500));
    let blog = MockServer::start(Reply::Status(200));
    let telegram = MockServer::start(Reply::Status(200));
    let old_config = config(&shop.url(), &telegram.url());
    let config_path = write_config(&old_config);
    let program = Program::start_from_file(&config_path, TOKEN, CHAT_ID);
    program.wait_for_output("notification sent: DOWN shop");

    let blog_site = format!("\n[[site]]\nname = 'blog'\nurl = '{}'\ninterval_secs = 1\n", blog.url());
    std::fs::write(&config_path, old_config + &blog_site).unwrap();
    program.ask_for_reload();

    program.wait_for_output("configuration reloaded, watching 2 site(s)");
    wait_for_requests(&blog, 2);
    wait_for_more_checks(&shop, 4);
    assert_eq!(telegram.request_count(), 1, "{}", program.output());
}

#[test]
fn removed_sites_are_no_longer_checked_after_a_reload() {
    let shop = MockServer::start(Reply::Status(200));
    let blog = MockServer::start(Reply::Status(200));
    let telegram_url = unused_url();
    let config_path = write_config(&config(&shop.url(), &telegram_url));
    let program = Program::start_from_file(&config_path, TOKEN, CHAT_ID);
    wait_for_requests(&shop, 2);

    std::fs::write(&config_path, config(&blog.url(), &telegram_url).replace("shop", "blog")).unwrap();
    program.ask_for_reload();
    wait_for_requests(&blog, 1);
    let checks_of_shop = shop.request_count();
    wait_for_more_checks(&blog, 3);

    assert_eq!(shop.request_count(), checks_of_shop);
}

#[test]
fn changed_channels_need_a_restart() {
    let shop = MockServer::start(Reply::Status(200));
    let config_path = write_config(&config(&shop.url(), "http://127.0.0.1:1"));
    let program = Program::start_from_file(&config_path, TOKEN, CHAT_ID);
    wait_for_requests(&shop, 1);

    std::fs::write(&config_path, config(&shop.url(), "http://127.0.0.1:2")).unwrap();
    program.ask_for_reload();

    program.wait_for_output("changed channels or another state file need a restart");
    wait_for_more_checks(&shop, 2);
}

#[test]
fn an_unusable_new_configuration_is_refused() {
    let shop = MockServer::start(Reply::Status(200));
    let config_path = write_config(&config(&shop.url(), &unused_url()));
    let program = Program::start_from_file(&config_path, TOKEN, CHAT_ID);
    wait_for_requests(&shop, 1);

    std::fs::write(&config_path, "failure_threshold = ").unwrap();
    program.ask_for_reload();

    program.wait_for_output("the old configuration stays in use: invalid configuration");
    wait_for_more_checks(&shop, 2);
}

#[test]
fn statistics_are_saved_when_the_program_is_stopped() {
    let site = MockServer::start(Reply::Status(200));
    let config_path = write_config(&config(&site.url(), &unused_url()));
    let mut program = Program::start_from_file(&config_path, TOKEN, CHAT_ID);
    program.wait_for_output("UP");

    program.terminate();

    assert!(was_terminated(program.wait_for_exit()));
    let saved = std::fs::read_to_string(config_path.with_extension("state.json")).unwrap();
    assert!(saved.contains("\"passed\":"), "{saved}");
}

#[test]
fn the_live_screen_needs_a_terminal() {
    let config_path = write_config(&config(&unused_url(), &unused_url()));
    let output = command().arg("--tui").arg(&config_path).output().unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(String::from_utf8_lossy(&output.stderr), "error: --tui needs a terminal\n");
}

#[cfg(windows)]
#[test]
fn the_service_definition_is_refused_on_windows() {
    let config_path = write_config(&config(&unused_url(), &unused_url()));
    let output = command().arg("launchd").arg(&config_path).output().unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("launchd is part of macOS"));
}

#[cfg(unix)]
#[test]
fn the_service_definition_names_every_secret_but_no_value() {
    let extra = "\nsecret_headers = { Authorization = 'SHOP_AUTH' }\n";
    let config_path = write_config(&(config(&unused_url(), &unused_url()) + extra));

    let output = command().arg("launchd").arg(&config_path).env("SHOP_AUTH", "secret-1").output().unwrap();

    assert!(output.status.success());
    let plist = String::from_utf8(output.stdout).unwrap();
    assert!(plist.starts_with("<?xml") && plist.ends_with("</plist>\n"), "{plist}");
    for name in ["TELEGRAM_BOT_TOKEN", "TELEGRAM_CHAT_ID", "SHOP_AUTH"] {
        assert!(plist.contains(&format!("export {name}\n")), "{plist}");
    }
    assert!(!plist.contains("secret-1"));
    assert!(plist.contains(config_path.to_str().unwrap()));
}
