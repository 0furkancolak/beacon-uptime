//! `[[site]]`.

use std::collections::{BTreeMap, HashSet};
use std::net::IpAddr;
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Deserialize;
use serde_json::Value;
use ureq::http::{HeaderName, HeaderValue, Method};

use super::channel::variable;
use super::{ChannelConfig, INTERVAL_SECS, check_name, check_range, parse_http_url, read_limited};
use crate::clock::Timestamp;
use crate::http::Redirects;
use crate::maintenance::Maintenance;
use crate::secret::EnvVariable;
use crate::tls::TrustedRoots;

const MAX_SITES: usize = 200;
const MAX_EXPECTED_TEXT_BYTES: usize = 1000;
const MAX_BODY_BYTES: usize = 64 * 1024;
const MAX_HEADERS: usize = 50;
const MAX_HOST_BYTES: usize = 253;
const TIMEOUT_SECS: RangeInclusive<u64> = 1..=300;
const SLOW_MS: RangeInclusive<u64> = 1..=300_000;
const EXPECTED_STATUS: RangeInclusive<u64> = 200..=599;
/// The HTTP client sets these itself.
const RESERVED_HEADERS: [&str; 4] = ["content-length", "transfer-encoding", "connection", "host"];

#[derive(Debug, Clone)]
pub struct Site {
    pub name: String,
    pub target: Target,
    pub interval: Duration,
    pub timeout: Duration,
    /// Indices into `Config::channels`.
    pub channel_indices: Vec<usize>,
    pub group: Option<String>,
    /// An answer that takes longer counts as slow.
    pub slow_limit: Option<Duration>,
    pub maintenance: Vec<Maintenance>,
}

/// What is checked, and how.
#[derive(Debug, Clone)]
pub enum Target {
    Http(HttpTarget),
    Tcp { host: String, port: u16 },
    Dns { host: String, expected_ip: Option<IpAddr> },
}

#[derive(Debug, Clone)]
pub struct HttpTarget {
    pub url: String,
    pub method: Method,
    pub headers: Vec<(HeaderName, HeaderValue)>,
    pub secret_headers: Vec<(HeaderName, EnvVariable)>,
    pub body: Option<RequestBody>,
    pub redirects: Redirects,
    pub expected_status: u64,
    pub expected_text: Option<String>,
    pub expected_json: Option<ExpectedJson>,
    pub trusted_roots: TrustedRoots,
}

#[derive(Debug, Clone)]
pub enum RequestBody {
    Plain(String),
    Secret(EnvVariable),
}

/// A value inside a JSON response.
#[derive(Debug, Clone)]
pub struct ExpectedJson {
    /// Field names and array positions separated by dots, for example `services.0.status`.
    pub field: String,
    pub value: Value,
}

impl Site {
    /// The name as shown to people.
    pub fn label(&self) -> String {
        match &self.group {
            Some(group) => format!("{group}/{}", self.name),
            None => self.name.clone(),
        }
    }

    pub fn secrets(&self) -> Vec<&EnvVariable> {
        let Target::Http(http) = &self.target else {
            return Vec::new();
        };
        let mut secrets: Vec<_> = http.secret_headers.iter().map(|(_, variable)| variable).collect();
        if let Some(RequestBody::Secret(variable)) = &http.body {
            secrets.push(variable);
        }
        secrets
    }

    pub fn is_in_maintenance(&self, now: Timestamp) -> bool {
        self.maintenance.iter().any(|maintenance| maintenance.covers(now))
    }

    /// Shown to people, and together with the name identifies the site in the state file.
    pub fn address(&self) -> String {
        match &self.target {
            Target::Http(http) => http.url.clone(),
            Target::Tcp { host, port } if host.contains(':') => format!("tcp://[{host}]:{port}"),
            Target::Tcp { host, port } => format!("tcp://{host}:{port}"),
            Target::Dns { host, .. } => format!("dns://{host}"),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawSite {
    name: String,
    #[serde(default)]
    r#type: RawSiteType,
    #[serde(default = "super::default_interval_secs")]
    interval_secs: u64,
    #[serde(default = "default_timeout_secs")]
    timeout_secs: u64,
    channels: Option<Vec<String>>,
    group: Option<String>,
    slow_ms: Option<u64>,

    // Only for "tcp".
    address: Option<String>,

    // Only for "dns".
    host: Option<String>,
    expected_ip: Option<IpAddr>,

    // Only for "http".
    url: Option<String>,
    method: Option<String>,
    headers: Option<BTreeMap<String, String>>,
    secret_headers: Option<BTreeMap<String, String>>,
    body: Option<String>,
    body_env: Option<String>,
    follow_redirects: Option<bool>,
    expected_status: Option<u64>,
    expected_text: Option<String>,
    json_field: Option<String>,
    json_equals: Option<Value>,
    ca_file: Option<PathBuf>,
}

#[derive(Deserialize, Default, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum RawSiteType {
    #[default]
    Http,
    Tcp,
    Dns,
}

fn default_timeout_secs() -> u64 {
    10
}

pub fn validate(
    raw_sites: Vec<RawSite>,
    directory: &Path,
    channels: &[ChannelConfig],
) -> Result<Vec<Site>, String> {
    if raw_sites.is_empty() {
        return Err("at least one [[site]] is required".into());
    }
    if raw_sites.len() > MAX_SITES {
        return Err(format!("at most {MAX_SITES} sites are supported"));
    }

    let mut seen_names = HashSet::new();
    let mut sites = Vec::with_capacity(raw_sites.len());
    for raw in raw_sites {
        check_name("site", &raw.name)?;
        let name = raw.name.clone();
        if !seen_names.insert(name.clone()) {
            return Err(format!("site name {name:?} is used more than once"));
        }
        let site =
            validate_site(raw, directory, channels).map_err(|reason| format!("site {name:?}: {reason}"))?;
        sites.push(site);
    }
    Ok(sites)
}

fn validate_site(raw: RawSite, directory: &Path, channels: &[ChannelConfig]) -> Result<Site, String> {
    check_range("interval_secs", raw.interval_secs, &INTERVAL_SECS)?;
    check_range("timeout_secs", raw.timeout_secs, &TIMEOUT_SECS)?;
    refuse_fields_of_other_types(&raw)?;
    raw.group.as_deref().map_or(Ok(()), |group| check_name("group", group))?;
    raw.slow_ms.map_or(Ok(()), |limit| check_range("slow_ms", limit, &SLOW_MS))?;
    Ok(Site {
        name: raw.name.clone(),
        interval: Duration::from_secs(raw.interval_secs),
        timeout: Duration::from_secs(raw.timeout_secs),
        channel_indices: find_channels(raw.channels.as_deref(), channels)?,
        group: raw.group.clone(),
        slow_limit: raw.slow_ms.map(Duration::from_millis),
        maintenance: Vec::new(),
        target: match raw.r#type {
            RawSiteType::Http => Target::Http(validate_http(raw, directory)?),
            RawSiteType::Tcp => validate_tcp(raw.address)?,
            RawSiteType::Dns => validate_dns(raw.host, raw.expected_ip)?,
        },
    })
}

fn refuse_fields_of_other_types(raw: &RawSite) -> Result<(), String> {
    let fields = [
        (RawSiteType::Tcp, "address", raw.address.is_some()),
        (RawSiteType::Dns, "host", raw.host.is_some()),
        (RawSiteType::Dns, "expected_ip", raw.expected_ip.is_some()),
        (RawSiteType::Http, "url", raw.url.is_some()),
        (RawSiteType::Http, "method", raw.method.is_some()),
        (RawSiteType::Http, "headers", raw.headers.is_some()),
        (RawSiteType::Http, "secret_headers", raw.secret_headers.is_some()),
        (RawSiteType::Http, "body", raw.body.is_some()),
        (RawSiteType::Http, "body_env", raw.body_env.is_some()),
        (RawSiteType::Http, "follow_redirects", raw.follow_redirects.is_some()),
        (RawSiteType::Http, "expected_status", raw.expected_status.is_some()),
        (RawSiteType::Http, "expected_text", raw.expected_text.is_some()),
        (RawSiteType::Http, "json_field", raw.json_field.is_some()),
        (RawSiteType::Http, "json_equals", raw.json_equals.is_some()),
        (RawSiteType::Http, "ca_file", raw.ca_file.is_some()),
    ];
    let misplaced = fields.iter().find(|(owner, _, is_present)| *is_present && *owner != raw.r#type);
    misplaced.map_or(Ok(()), |(_, field, _)| Err(format!("{field} does not belong to this type of site")))
}

fn validate_tcp(address: Option<String>) -> Result<Target, String> {
    let address = address.ok_or("missing field `address`")?;
    let (host, port) = parse_host_and_port("address", &address)?;
    Ok(Target::Tcp { host, port })
}

pub fn parse_host_and_port(field: &str, address: &str) -> Result<(String, u16), String> {
    let explanation = || format!("{field} must look like host:port or [ipv6]:port");
    let (host, port) = address.rsplit_once(':').ok_or_else(explanation)?;
    let bare_host = host.strip_prefix('[').and_then(|host| host.strip_suffix(']')).unwrap_or(host);
    let is_ambiguous_ipv6 = bare_host.contains(':') && bare_host.len() == host.len();
    let port = port.parse().ok().filter(|port| *port > 0).ok_or_else(explanation)?;
    if is_ambiguous_ipv6 {
        return Err(explanation());
    }
    check_host(field, bare_host)?;
    Ok((bare_host.to_owned(), port))
}

fn validate_dns(host: Option<String>, expected_ip: Option<IpAddr>) -> Result<Target, String> {
    let host = host.ok_or("missing field `host`")?;
    check_host("host", &host)?;
    Ok(Target::Dns { host, expected_ip })
}

fn check_host(field: &str, host: &str) -> Result<(), String> {
    let is_allowed = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ':');
    if host.is_empty() || host.len() > MAX_HOST_BYTES || !host.chars().all(is_allowed) {
        return Err(format!("{field} does not contain a valid host name"));
    }
    Ok(())
}

fn validate_http(raw: RawSite, directory: &Path) -> Result<HttpTarget, String> {
    let url = raw.url.ok_or("missing field `url`")?;
    parse_http_url(&url).map_err(|reason| format!("url {reason}"))?;
    let expected_status = raw.expected_status.unwrap_or(200);
    check_range("expected_status", expected_status, &EXPECTED_STATUS)?;
    check_expected_text(raw.expected_text.as_deref())?;

    let target = HttpTarget {
        url,
        method: validate_method(raw.method.as_deref())?,
        headers: validate_headers(raw.headers.unwrap_or_default())?,
        secret_headers: validate_secret_headers(raw.secret_headers.unwrap_or_default())?,
        body: validate_body(raw.body, raw.body_env)?,
        redirects: if raw.follow_redirects == Some(true) { Redirects::Follow } else { Redirects::Return },
        expected_status,
        expected_text: raw.expected_text,
        expected_json: validate_expected_json(raw.json_field, raw.json_equals)?,
        trusted_roots: load_trusted_roots(raw.ca_file.map(|file| directory.join(file)).as_deref())?,
    };
    check_combinations(&target)?;
    Ok(target)
}

fn check_combinations(target: &HttpTarget) -> Result<(), String> {
    let has_body = target.body.is_some();
    if has_body && !matches!(target.method, Method::POST | Method::PUT | Method::PATCH) {
        return Err("body and body_env need the method POST, PUT or PATCH".into());
    }
    if target.method == Method::HEAD && (target.expected_text.is_some() || target.expected_json.is_some()) {
        return Err("a HEAD request has no response body to search".into());
    }
    // The other server would receive the secret as well.
    let sends_secret =
        !target.secret_headers.is_empty() || matches!(target.body, Some(RequestBody::Secret(_)));
    if target.redirects == Redirects::Follow && sends_secret {
        return Err("follow_redirects cannot be combined with secret_headers or body_env".into());
    }
    Ok(())
}

fn validate_method(method: Option<&str>) -> Result<Method, String> {
    match method {
        None | Some("GET") => Ok(Method::GET),
        Some("HEAD") => Ok(Method::HEAD),
        Some("POST") => Ok(Method::POST),
        Some("PUT") => Ok(Method::PUT),
        Some("PATCH") => Ok(Method::PATCH),
        Some("DELETE") => Ok(Method::DELETE),
        Some("OPTIONS") => Ok(Method::OPTIONS),
        Some(_) => Err("method must be GET, HEAD, POST, PUT, PATCH, DELETE or OPTIONS".into()),
    }
}

fn validate_headers(headers: BTreeMap<String, String>) -> Result<Vec<(HeaderName, HeaderValue)>, String> {
    let validate = |(name, value): (String, String)| {
        let value = HeaderValue::from_str(&value).map_err(|_| "headers contains an invalid value")?;
        Ok((validate_header_name("headers", &name)?, value))
    };
    check_header_count("headers", headers.len())?;
    headers.into_iter().map(validate).collect()
}

fn validate_secret_headers(
    headers: BTreeMap<String, String>,
) -> Result<Vec<(HeaderName, EnvVariable)>, String> {
    let validate = |(name, variable_name): (String, String)| {
        Ok((validate_header_name("secret_headers", &name)?, variable("secret_headers", variable_name)?))
    };
    check_header_count("secret_headers", headers.len())?;
    headers.into_iter().map(validate).collect()
}

fn check_header_count(field: &str, count: usize) -> Result<(), String> {
    if count > MAX_HEADERS { Err(format!("{field} has more than {MAX_HEADERS} entries")) } else { Ok(()) }
}

fn validate_header_name(field: &str, name: &str) -> Result<HeaderName, String> {
    let name: HeaderName = name.parse().map_err(|_| format!("{field} contains an invalid name"))?;
    if RESERVED_HEADERS.contains(&name.as_str()) {
        return Err(format!("{field} must not contain {name}, it is set automatically"));
    }
    Ok(name)
}

fn validate_body(body: Option<String>, body_env: Option<String>) -> Result<Option<RequestBody>, String> {
    match (body, body_env) {
        (Some(_), Some(_)) => Err("body and body_env cannot be combined".into()),
        (Some(body), None) if body.len() > MAX_BODY_BYTES => {
            Err(format!("body is longer than {MAX_BODY_BYTES} bytes"))
        }
        (Some(body), None) => Ok(Some(RequestBody::Plain(body))),
        (None, Some(name)) => Ok(Some(RequestBody::Secret(variable("body_env", name)?))),
        (None, None) => Ok(None),
    }
}

fn validate_expected_json(
    field: Option<String>,
    value: Option<Value>,
) -> Result<Option<ExpectedJson>, String> {
    match (field, value) {
        (None, None) => Ok(None),
        (Some(field), _) if field.split('.').any(str::is_empty) => {
            Err("json_field must be names separated by single dots".into())
        }
        (Some(_), Some(Value::Object(_) | Value::Array(_))) => {
            Err("json_equals must be a text, a number, true or false".into())
        }
        (Some(field), Some(value)) => Ok(Some(ExpectedJson { field, value })),
        _ => Err("json_field and json_equals belong together".into()),
    }
}

fn check_expected_text(text: Option<&str>) -> Result<(), String> {
    match text {
        Some("") => Err("expected_text is empty".into()),
        Some(text) if text.len() > MAX_EXPECTED_TEXT_BYTES => {
            Err(format!("expected_text is longer than {MAX_EXPECTED_TEXT_BYTES} bytes"))
        }
        _ => Ok(()),
    }
}

/// A site without a `channels` list uses all of them.
pub fn find_channels(names: Option<&[String]>, channels: &[ChannelConfig]) -> Result<Vec<usize>, String> {
    let Some(names) = names else {
        return Ok((0..channels.len()).collect());
    };
    let find = |name: &String| channels.iter().position(|channel| channel.name == *name);
    let indices: Option<Vec<_>> = names.iter().map(find).collect();
    indices.ok_or_else(|| "channels names a channel that does not exist".into())
}

fn load_trusted_roots(ca_path: Option<&Path>) -> Result<TrustedRoots, String> {
    let Some(path) = ca_path else {
        return Ok(TrustedRoots::BuiltIn);
    };
    let pem = read_limited(path).map_err(|reason| format!("ca_file cannot be read: {reason}"))?;
    TrustedRoots::from_pem(pem.as_bytes()).map_err(|reason| format!("ca_file {reason}"))
}
