//! Checks other than a plain GET request.

use std::net::TcpListener;
use std::process::Output;

use crate::support::{MockServer, Reply, check_once, command, unused_url, write_config};

fn site(name: &str, fields: &str) -> String {
    format!("[[site]]\nname = '{name}'\ntimeout_secs = 2\n{fields}\n")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn line<'a>(table: &'a str, name: &str) -> &'a str {
    table.lines().find(|line| line.starts_with(name)).unwrap_or_else(|| panic!("no {name} in:\n{table}"))
}

#[test]
fn tcp_ports_are_checked() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let open = listener.local_addr().unwrap().to_string();
    let closed = unused_url().replace("http://", "");
    // Windows tries a closed port again for about two seconds before it reports the refusal.
    let refused = site("closed", &format!("type = 'tcp'\naddress = '{closed}'"))
        .replace("timeout_secs = 2", "timeout_secs = 10");
    let config = site("open", &format!("type = 'tcp'\naddress = '{open}'")) + &refused;

    let table = stdout(&check_once(&config));

    assert!(line(&table, "open").contains("UP"), "{table}");
    assert!(line(&table, "closed").ends_with("connection refused"), "{table}");
}

#[test]
fn names_are_resolved() {
    // "localhost" is answered by the machine itself, so no name server is asked.
    let config = site("known", "type = 'dns'\nhost = 'localhost'")
        + &site("moved", "type = 'dns'\nhost = 'localhost'\nexpected_ip = '192.0.2.1'");

    let table = stdout(&check_once(&config));

    assert!(line(&table, "known").contains("UP"), "{table}");
    assert!(line(&table, "moved").contains("another address"), "{table}");
}

#[test]
fn a_json_field_must_have_the_expected_value() {
    let server = MockServer::start(Reply::Body(200, r#"{"checks":[{"state":"ok"}],"queue":7}"#));
    let expecting = |name: &str, field: &str, value: &str| {
        site(name, &format!("url = '{}'\njson_field = '{field}'\njson_equals = {value}", server.url()))
    };
    let config = expecting("same", "checks.0.state", "'ok'")
        + &expecting("other", "queue", "0")
        + &expecting("missing", "database", "true");

    let table = stdout(&check_once(&config));

    assert!(line(&table, "same").contains("UP"), "{table}");
    assert!(line(&table, "other").ends_with("JSON field queue has an unexpected value"), "{table}");
    assert!(line(&table, "missing").ends_with("JSON field database is missing"), "{table}");
}

#[test]
fn method_headers_and_secret_values_are_sent() {
    let server = MockServer::start(Reply::Status(200));
    let config = write_config(&site(
        "api",
        &format!(
            "url = '{}'\nmethod = 'POST'\nheaders = {{ X-Client = 'beacon' }}\n\
             secret_headers = {{ Authorization = 'API_AUTH' }}\nbody_env = 'API_BODY'",
            server.url()
        ),
    ));

    let mut command = command();
    command.arg("--once").arg(&config).env("API_AUTH", "Bearer secret-1");
    let missing = command.output().unwrap();
    assert_eq!(missing.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&missing.stderr).contains("API_BODY is not set"));

    let output = command.env("API_BODY", "secret-2").output().unwrap();
    assert!(output.status.success(), "{}", stdout(&output));
    let request = &server.requests()[0];
    assert_eq!((request.method.as_str(), request.body.as_str()), ("POST", "secret-2"));
    assert!(request.headers.contains(&"x-client: beacon".into()), "{:?}", request.headers);
    assert!(request.headers.contains(&"authorization: bearer secret-1".into()), "{:?}", request.headers);
}

#[test]
fn every_method_reaches_the_server() {
    let server = MockServer::start(Reply::Status(200));
    let methods = ["GET", "HEAD", "POST", "PUT", "PATCH", "DELETE", "OPTIONS"];
    let sites = methods.map(|method| site(method, &format!("url = '{}'\nmethod = '{method}'", server.url())));

    let output = check_once(&sites.concat());

    assert!(output.status.success(), "{}", stdout(&output));
    let received: Vec<String> = server.requests().into_iter().map(|request| request.method).collect();
    assert!(methods.iter().all(|method| received.contains(&(*method).to_owned())), "{received:?}");
}

#[test]
fn redirects_are_followed_only_when_asked() {
    let destination = MockServer::start(Reply::Body(200, "arrived"));
    let redirecting = MockServer::start(Reply::Redirect(destination.url()));
    let endless = MockServer::start(Reply::Redirect("/again".into()));
    let following = |name: &str, server: &MockServer| {
        site(name, &format!("url = '{}'\nfollow_redirects = true\nexpected_text = 'arrived'", server.url()))
    };
    let config = following("followed", &redirecting)
        + &following("endless", &endless)
        + &site("direct", &format!("url = '{}'", redirecting.url()));

    let table = stdout(&check_once(&config));

    assert!(line(&table, "followed").contains("UP"), "{table}");
    assert!(line(&table, "endless").contains("redirects"), "{table}");
    assert!(line(&table, "direct").ends_with("HTTP 302, expected 200"), "{table}");
}
