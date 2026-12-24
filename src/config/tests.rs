use super::*;

const MINIMAL_SITE: &str = "[[site]]\nname = 'home'\nurl = 'https://example.com/'\n";

impl Site {
    /// A valid site for the tests of other modules.
    pub fn example() -> Self {
        let mut config = parse(MINIMAL_SITE).unwrap();
        config.sites.remove(0)
    }
}

fn parse(text: &str) -> Result<Config, String> {
    Config::parse(text, Path::new("/etc/beacon/sites.toml"))
}

fn error_of(text: &str) -> String {
    parse(text).unwrap_err()
}

fn site_with(extra: &str) -> String {
    format!("{MINIMAL_SITE}{extra}\n")
}

#[test]
fn omitted_fields_get_defaults() {
    let config = parse(MINIMAL_SITE).unwrap();
    assert_eq!(config.failure_threshold, 3);
    assert_eq!(config.table_interval, Duration::from_secs(60));
    assert_eq!(config.telegram_base_url, "https://api.telegram.org");
    let site = &config.sites[0];
    assert_eq!(site.interval, Duration::from_secs(60));
    assert_eq!(site.timeout, Duration::from_secs(10));
    assert_eq!(site.expected_status, 200);
}

#[test]
fn every_field_is_read() {
    let text = "
        failure_threshold = 5
        table_interval_secs = 7
        certificate_warning_days = 0
        state_file = 'data/state.json'
        [telegram]
        base_url = 'http://127.0.0.1:9000/'
        [[site]]
        name = 'api'
        url = 'http://localhost:8080/health'
        interval_secs = 15
        timeout_secs = 4
        expected_status = 301
        expected_text = 'ready'
    ";
    let config = parse(text).unwrap();
    assert_eq!(config.failure_threshold, 5);
    assert_eq!(config.table_interval, Duration::from_secs(7));
    assert_eq!(config.telegram_base_url, "http://127.0.0.1:9000");
    let site = &config.sites[0];
    assert_eq!((site.name.as_str(), site.url.as_str()), ("api", "http://localhost:8080/health"));
    assert_eq!(site.interval, Duration::from_secs(15));
    assert_eq!(site.timeout, Duration::from_secs(4));
    assert_eq!(site.expected_status, 301);
    assert_eq!(site.expected_text.as_deref(), Some("ready"));
}

#[test]
fn out_of_range_values_are_rejected() {
    assert!(error_of(&site_with("interval_secs = 0")).contains("interval_secs must be between"));
    assert!(error_of(&site_with("timeout_secs = 301")).contains("timeout_secs must be between"));
    assert!(error_of(&site_with("expected_status = 99")).contains("expected_status must be between"));
    assert!(error_of(&site_with("expected_text = ''")).contains("expected_text is empty"));
    let long_text = format!("expected_text = '{}'", "x".repeat(MAX_EXPECTED_TEXT_BYTES + 1));
    assert!(error_of(&site_with(&long_text)).contains("expected_text is longer"));
    assert!(error_of(&format!("failure_threshold = 0\n{MINIMAL_SITE}")).contains("failure_threshold"));
    assert!(error_of(&format!("table_interval_secs = 0\n{MINIMAL_SITE}")).contains("table_interval_secs"));
}

#[test]
fn site_list_must_be_present_unique_and_bounded() {
    assert!(error_of("").contains("at least one"));
    assert!(error_of(&MINIMAL_SITE.repeat(2)).contains("more than once"));
    assert!(error_of(&MINIMAL_SITE.repeat(MAX_SITES + 1)).contains("at most"));
}

#[test]
fn unusable_names_are_rejected() {
    let with_name = |name: &str| format!("[[site]]\nname = \"{name}\"\nurl = 'http://a/'\n");
    assert!(error_of(&with_name(" ")).contains("empty"));
    assert!(error_of(&with_name("\\u001b[2J")).contains("control characters"));
    assert!(error_of(&with_name(&"x".repeat(MAX_NAME_CHARS + 1))).contains("longer than"));
}

#[test]
fn unusable_urls_are_rejected() {
    assert!(parse_http_url("example.com").is_err());
    assert!(parse_http_url("ftp://example.com/").is_err());
    assert!(parse_http_url("http://").is_err());
    assert!(parse_http_url("http://user:secret@example.com/").is_err());
    for port in ["99999", "0", "", "http"] {
        assert!(parse_http_url(&format!("http://127.0.0.1:{port}/x")).is_err(), "{port:?}");
        assert!(parse_http_url(&format!("http://[::1]:{port}/x")).is_err(), "{port:?}");
    }
    assert!(parse_http_url(&format!("http://a/{}", "x".repeat(MAX_URL_BYTES))).is_err());
}

#[test]
fn telegram_base_url_must_protect_the_token() {
    assert!(check_telegram_base_url("https://api.telegram.org").is_ok());
    assert!(check_telegram_base_url("http://127.0.0.1:80").is_ok());
    assert!(check_telegram_base_url("http://[::1]:80").is_ok());
    assert!(check_telegram_base_url("http://localhost:80").is_ok());
    assert!(check_telegram_base_url("http://example.com").unwrap_err().contains("https://"));
    assert!(check_telegram_base_url("http://127.0.0.1.example.com").is_err());
    assert!(check_telegram_base_url("https://example.com/?a=b").is_err());
}

#[test]
fn ports_and_ipv6_hosts_are_accepted() {
    for url in ["http://a:8080/x", "http://[::1]/", "http://[::1]:65535/", "https://a"] {
        assert!(parse_http_url(url).is_ok(), "{url}");
    }
}

#[test]
fn a_wrong_type_is_reported_with_its_field_and_line() {
    let error = error_of("# comment\nfailure_threshold = 'three'\n");
    assert_eq!(error, "line 2: failure_threshold has the wrong type or value, expected u64");
}

#[test]
fn a_missing_field_is_named() {
    let error = error_of("[[site]]\nname = 'home'\n");
    assert!(error.contains("missing field `url`"), "{error}");
}

#[test]
fn a_misplaced_token_is_never_quoted() {
    let secret = "123456:FAKE-secret";
    let misplaced = [
        format!("failure_threshold = '{secret}'"),
        format!("failure_threshold = '{secret}, expected {secret}'"),
        format!("'{secret}' = 1"),
        format!("[telegram]\n'{secret}' = 1"),
        format!("['{secret}']\na = 1"),
        format!("{secret} = 1"),
        format!("failure_threshold = {secret}"),
        format!("'{secret}' = 1\n'{secret}' = 2"),
        format!("site = '{secret}'"),
        format!("telegram = '{secret}'"),
        "failure_threshold = 123456".into(),
        "failure_threshold = -123456".into(),
    ];
    for text in misplaced {
        let error = error_of(&text);
        assert!(!error.contains("123456") && !error.contains("FAKE"), "{text}\n{error}");
        assert!(error.contains("line ") || error.contains("failure_threshold"), "{text}\n{error}");
    }
}

#[test]
fn oversized_file_is_rejected() {
    let path = std::env::temp_dir().join(format!("beacon-uptime-oversized-{}.toml", std::process::id()));
    std::fs::write(&path, "#".repeat(MAX_FILE_BYTES as usize + 1)).unwrap();
    let error = Config::load(&path).unwrap_err();
    std::fs::remove_file(&path).unwrap();
    assert!(error.contains("larger than"), "{error}");
}

#[test]
fn the_state_file_is_next_to_the_configuration_unless_configured() {
    let state_path = |text: &str| parse(text).unwrap().state_path;
    let with_setting = |setting: &str| format!("{setting}\n{MINIMAL_SITE}");
    assert_eq!(state_path(MINIMAL_SITE), Some("/etc/beacon/sites.state.json".into()));
    assert_eq!(state_path(&with_setting("state_file = 'a.json'")), Some("/etc/beacon/a.json".into()));
    assert_eq!(state_path(&with_setting("state_file = '/var/a.json'")), Some("/var/a.json".into()));
    assert_eq!(state_path(&with_setting("save_state = false")), None);
}

#[test]
fn the_certificate_warning_can_be_changed_and_turned_off() {
    let warning = |days: u64| parse(&format!("certificate_warning_days = {days}\n{MINIMAL_SITE}")).unwrap();
    assert_eq!(
        parse(MINIMAL_SITE).unwrap().certificate_warning,
        Some(Duration::from_secs(14 * SECS_PER_DAY))
    );
    assert_eq!(warning(3).certificate_warning, Some(Duration::from_secs(3 * SECS_PER_DAY)));
    assert_eq!(warning(0).certificate_warning, None);
    assert!(error_of(&format!("certificate_warning_days = 366\n{MINIMAL_SITE}")).contains("must be between"));
}

#[test]
fn an_unusable_ca_file_is_an_error() {
    assert!(error_of(&site_with("ca_file = 'missing.pem'")).contains("ca_file cannot be read"));
    assert!(TrustedRoots::from_pem(b"not a certificate").is_err());
    let broken = b"-----BEGIN CERTIFICATE-----\nAAAA\n-----END CERTIFICATE-----\n";
    assert!(TrustedRoots::from_pem(broken).is_err());
}
