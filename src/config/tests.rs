use super::site::*;
use super::*;
use crate::tls::TrustedRoots;

const MINIMAL_SITE: &str = "[[site]]\nname = 'home'\nurl = 'https://example.com/'\n";

impl Site {
    /// A valid site for the tests of other modules.
    pub fn example() -> Self {
        let mut config = parse(MINIMAL_SITE).unwrap();
        config.sites.remove(0)
    }
}

impl Rules {
    pub fn with_failure_threshold(failure_threshold: u64) -> Self {
        Self { failure_threshold, slow_threshold: 2, reminder_interval: None }
    }
}

fn parse(text: &str) -> Result<Config, String> {
    Config::parse(text, Path::new("/etc/beacon/sites.toml"))
}

fn http(site: &Site) -> &HttpTarget {
    match &site.target {
        Target::Http(target) => target,
        other => panic!("not an http site: {other:?}"),
    }
}

fn telegram_base_url(config: &Config) -> &str {
    match &config.channels[0].kind {
        ChannelKind::Telegram(settings) => &settings.base_url,
        ChannelKind::Webhook(_) => panic!("not a telegram channel"),
    }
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
    assert_eq!(config.rules.failure_threshold, 3);
    assert_eq!(config.table_interval, Duration::from_secs(60));
    assert_eq!(telegram_base_url(&config), "https://api.telegram.org");
    assert_eq!(config.channels[0].name, DEFAULT_CHANNEL);
    assert_eq!(config.sites[0].channel_indices, [0]);
    let site = &config.sites[0];
    assert_eq!(site.interval, Duration::from_secs(60));
    assert_eq!(site.timeout, Duration::from_secs(10));
    assert_eq!(http(site).expected_status, 200);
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
    assert_eq!(config.rules.failure_threshold, 5);
    assert_eq!(config.table_interval, Duration::from_secs(7));
    assert_eq!(telegram_base_url(&config), "http://127.0.0.1:9000");
    let site = &config.sites[0];
    assert_eq!((site.name.as_str(), http(site).url.as_str()), ("api", "http://localhost:8080/health"));
    assert_eq!(site.interval, Duration::from_secs(15));
    assert_eq!(site.timeout, Duration::from_secs(4));
    assert_eq!(http(site).expected_status, 301);
    assert_eq!(http(site).expected_text.as_deref(), Some("ready"));
}

#[test]
fn out_of_range_values_are_rejected() {
    assert!(error_of(&site_with("interval_secs = 0")).contains("interval_secs must be between"));
    assert!(error_of(&site_with("timeout_secs = 301")).contains("timeout_secs must be between"));
    assert!(error_of(&site_with("expected_status = 99")).contains("expected_status must be between"));
    assert!(error_of(&site_with("expected_text = ''")).contains("expected_text is empty"));
    let long_text = format!("expected_text = '{}'", "x".repeat(1000 + 1));
    assert!(error_of(&site_with(&long_text)).contains("expected_text is longer"));
    assert!(error_of(&format!("failure_threshold = 0\n{MINIMAL_SITE}")).contains("failure_threshold"));
    assert!(error_of(&format!("table_interval_secs = 0\n{MINIMAL_SITE}")).contains("table_interval_secs"));
}

#[test]
fn site_list_must_be_present_unique_and_bounded() {
    assert!(error_of("").contains("at least one"));
    assert!(error_of(&MINIMAL_SITE.repeat(2)).contains("more than once"));
    assert!(error_of(&MINIMAL_SITE.repeat(200 + 1)).contains("at most"));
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
fn urls_with_secrets_must_not_be_readable_on_the_network() {
    assert!(check_secret_url("https://api.telegram.org").is_ok());
    assert!(check_secret_url("http://127.0.0.1:80").is_ok());
    assert!(check_secret_url("http://[::1]:80").is_ok());
    assert!(check_secret_url("http://localhost:80").is_ok());
    assert!(check_secret_url("http://example.com").unwrap_err().contains("https://"));
    assert!(check_secret_url("http://127.0.0.1.example.com").is_err());
    let with_base_url = |url: &str| format!("[telegram]\nbase_url = '{url}'\n{MINIMAL_SITE}");
    assert!(error_of(&with_base_url("http://example.com")).contains("telegram.base_url must use https://"));
    assert!(error_of(&with_base_url("https://example.com/?a=b")).contains("query"));
}

#[test]
fn sites_choose_among_the_configured_channels() {
    let channels = "[[channel]]\nname = 'ops'\ntype = 'slack'\nurl_env = 'OPS_URL'\n\
                    [[channel]]\nname = 'me'\ntype = 'telegram'\nchat_id_env = 'MY_CHAT'\n";
    let indices = |site_extra: &str| {
        parse(&format!("{channels}{}", site_with(site_extra)))
            .map(|config| config.sites[0].channel_indices.clone())
    };
    assert_eq!(indices(""), Ok(vec![0, 1]));
    assert_eq!(indices("channels = ['me']"), Ok(vec![1]));
    assert_eq!(indices("channels = []"), Ok(vec![]));
    assert!(indices("channels = ['nobody']").unwrap_err().contains("does not exist"));
}

#[test]
fn a_secret_in_place_of_a_variable_name_is_refused_without_quoting_it() {
    let channel = |fields: &str| format!("[[channel]]\nname = 'ops'\n{fields}\n{MINIMAL_SITE}");
    let error = error_of(&channel("type = 'slack'\nurl_env = 'https://hooks.example.com/secret'"));
    assert!(error.contains("url_env must be the name") && !error.contains("secret"), "{error}");
    assert!(error_of(&channel("type = 'slack'")).contains("url_env is missing"));
    assert!(error_of(&channel("type = 'telegram'\nurl_env = 'A'")).contains("not used"));
    assert!(error_of(&channel("type = 'pigeon'")).contains("line 3"));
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

fn address_of(fields: &str) -> Result<String, String> {
    parse(&format!("[[site]]\nname = 'x'\n{fields}\n")).map(|config| config.sites[0].address())
}

#[test]
fn tcp_and_dns_sites_are_read() {
    let tcp = |address: &str| address_of(&format!("type = 'tcp'\naddress = '{address}'"));
    assert_eq!(tcp("db.local:5432").unwrap(), "tcp://db.local:5432");
    assert_eq!(tcp("[::1]:22").unwrap(), "tcp://[::1]:22");
    for broken in ["db.local", "db.local:0", "db.local:99999", ":22", "::1:22", "a b:22"] {
        assert!(tcp(broken).is_err(), "{broken}");
    }
    assert_eq!(address_of("type = 'dns'\nhost = 'example.com'").unwrap(), "dns://example.com");
    assert!(address_of("type = 'dns'\nhost = 'example.com'\nexpected_ip = 'x'").is_err());
}

#[test]
fn fields_of_another_site_type_are_refused() {
    let error = address_of("type = 'tcp'\naddress = 'a:1'\nexpected_status = 200").unwrap_err();
    assert!(error.contains("expected_status does not belong"), "{error}");
    assert!(address_of("url = 'http://a/'\nhost = 'a'").is_err());
    assert!(address_of("type = 'tcp'").unwrap_err().contains("missing field `address`"));
}

#[test]
fn request_settings_that_cannot_work_are_refused() {
    let refused = [
        ("method = 'get'", "method must be"),
        ("body = 'x'", "need the method POST"),
        ("method = 'POST'\nbody = 'x'\nbody_env = 'X'", "cannot be combined"),
        ("method = 'HEAD'\nexpected_text = 'x'", "no response body"),
        ("follow_redirects = true\nsecret_headers = { Authorization = 'TOKEN' }", "cannot be combined"),
        ("method = 'POST'\nfollow_redirects = true\nbody_env = 'BODY'", "cannot be combined"),
        ("headers = { 'bad name' = 'x' }", "invalid name"),
        ("headers = { Accept = \"a\\nb\" }", "invalid value"),
        ("headers = { Content-Length = '5' }", "set automatically"),
        ("json_field = 'a'", "belong together"),
        ("json_field = 'a..b'\njson_equals = 1", "single dots"),
        ("json_field = 'a'\njson_equals = [1]", "json_equals must be"),
    ];
    for (settings, expected) in refused {
        let error = error_of(&site_with(settings));
        assert!(error.contains(expected), "{settings}\n{error}");
    }
    let error = error_of(&site_with("secret_headers = { Authorization = 'Bearer secret' }"));
    assert!(error.contains("environment variable") && !error.contains("Bearer"), "{error}");
}

fn with_maintenance(maintenance: &str) -> Result<Config, String> {
    parse(&format!(
        "utc_offset = '+03:00'\n[[maintenance]]\n{maintenance}\n
         [[site]]\nname = 'a'\nurl = 'http://a/'\ngroup = 'web'\n
         [[site]]\nname = 'b'\nurl = 'http://b/'\n"
    ))
}

#[test]
fn maintenance_belongs_to_the_named_sites_and_groups() {
    let sites_in = |scope: &str| -> Vec<String> {
        let config =
            with_maintenance(&format!("daily_start = '01:00'\ndaily_end = '02:00'\n{scope}")).unwrap();
        let affected = config.sites.iter().filter(|site| !site.maintenance.is_empty());
        affected.map(Site::label).collect()
    };
    assert_eq!(sites_in(""), ["web/a", "b"]);
    assert_eq!(sites_in("groups = ['web']"), ["web/a"]);
    assert_eq!(sites_in("sites = ['b']"), ["b"]);
    assert_eq!(sites_in("sites = []"), Vec::<String>::new());
}

#[test]
fn unclear_maintenance_is_refused() {
    let refused = [
        ("start = '2026-12-25 02:00'", "needs either"),
        ("start = '2026-12-25 02:00'\nend = '2026-12-25 01:00'", "later than start"),
        ("start = 'tomorrow'\nend = '2026-12-25 01:00'", "start must look like"),
        ("daily_start = '02:00'\ndaily_end = '02:00'", "must differ"),
        ("daily_start = '02:00'\ndaily_end = '03:00'\ndays = ['Sunday']", "lower-case"),
        ("daily_start = '02:00'\ndaily_end = '03:00'\ndays = []", "days is empty"),
        ("daily_start = '02:00'\ndaily_end = '03:00'\nsites = ['c']", "site that does not exist"),
        ("daily_start = '02:00'\ndaily_end = '03:00'\ngroups = ['c']", "group that does not exist"),
    ];
    for (maintenance, expected) in refused {
        let error = with_maintenance(maintenance).unwrap_err();
        assert!(error.contains(expected) && error.contains("maintenance number 1"), "{maintenance}\n{error}");
    }
}

#[test]
fn unclear_summaries_are_refused() {
    let summary = |fields: &str| parse(&format!("{MINIMAL_SITE}\n[summary]\n{fields}\n"));
    assert!(summary("every = 'day'\nat = '09:00'").unwrap().summary.is_some());
    assert!(summary("every = 'week'\nat = '09:00'\nweekday = 'monday'").is_ok());
    let refused = [
        ("every = 'week'\nat = '09:00'", "weekday is missing"),
        ("every = 'day'\nat = '09:00'\nweekday = 'monday'", "needs every"),
        ("every = 'day'\nat = '9'", "summary.at must look like"),
        ("every = 'day'\nat = '09:00'\nchannels = ['x']", "does not exist"),
    ];
    for (fields, expected) in refused {
        let error = summary(fields).unwrap_err();
        assert!(error.contains(expected), "{fields}\n{error}");
    }
}
