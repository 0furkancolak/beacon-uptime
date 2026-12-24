use super::*;

const MINIMAL_SITE: &str = "[[site]]\nname = 'home'\nurl = 'https://example.com/'\n";

fn error_of(text: &str) -> String {
    Config::parse(text).unwrap_err()
}

fn site_with(extra: &str) -> String {
    format!("{MINIMAL_SITE}{extra}\n")
}

#[test]
fn omitted_fields_get_defaults() {
    let config = Config::parse(MINIMAL_SITE).unwrap();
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
        [telegram]
        base_url = 'http://127.0.0.1:9000/'
        [[site]]
        name = 'api'
        url = 'http://localhost:8080/health'
        interval_secs = 15
        timeout_secs = 4
        expected_status = 301
    ";
    let config = Config::parse(text).unwrap();
    assert_eq!(config.failure_threshold, 5);
    assert_eq!(config.table_interval, Duration::from_secs(7));
    assert_eq!(config.telegram_base_url, "http://127.0.0.1:9000");
    let site = &config.sites[0];
    assert_eq!((site.name.as_str(), site.url.as_str()), ("api", "http://localhost:8080/health"));
    assert_eq!(site.interval, Duration::from_secs(15));
    assert_eq!(site.timeout, Duration::from_secs(4));
    assert_eq!(site.expected_status, 301);
}

#[test]
fn out_of_range_numbers_are_rejected() {
    assert!(error_of(&site_with("interval_secs = 0")).contains("interval_secs must be between"));
    assert!(error_of(&site_with("timeout_secs = 301")).contains("timeout_secs must be between"));
    assert!(error_of(&site_with("expected_status = 99")).contains("expected_status must be between"));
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
fn syntax_errors_name_the_line_without_quoting_it() {
    let error = error_of("failure_threshold = 3\n[telegram]\ntoken = 'top-secret'\n");
    assert!(error.contains("line 3") && error.contains("unknown field"), "{error}");
    assert!(!error.contains("top-secret"), "{error}");
}

#[test]
fn oversized_file_is_rejected() {
    let path = std::env::temp_dir().join(format!("beacon-uptime-oversized-{}.toml", std::process::id()));
    std::fs::write(&path, "#".repeat(MAX_FILE_BYTES as usize + 1)).unwrap();
    let error = Config::load(&path).unwrap_err();
    std::fs::remove_file(&path).unwrap();
    assert!(error.contains("larger than"), "{error}");
}
