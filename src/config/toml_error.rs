//! Describes TOML errors without quoting the file.
//!
//! The library's messages repeat values and unknown keys, either of which could be a token pasted into
//! the wrong place. Only texts that come from this program's own field definitions are passed on.

const FIELD_NAMES: &[&str] = &[
    "failure_threshold",
    "table_interval_secs",
    "telegram",
    "base_url",
    "site",
    "name",
    "url",
    "interval_secs",
    "timeout_secs",
    "expected_status",
    "expected_text",
    "certificate_warning_days",
    "save_state",
    "state_file",
    "ca_file",
    "channel",
    "channels",
    "type",
    "url_env",
    "token_env",
    "chat_id_env",
    "address",
    "host",
    "expected_ip",
    "method",
    "headers",
    "secret_headers",
    "body",
    "body_env",
    "follow_redirects",
    "json_field",
    "json_equals",
    "group",
    "slow_ms",
    "slow_threshold",
    "reminder_secs",
    "utc_offset",
    "maintenance",
    "start",
    "end",
    "daily_start",
    "daily_end",
    "days",
    "sites",
    "groups",
    "grouping_secs",
    "connectivity_hosts",
    "html_file",
    "html_show_addresses",
    "summary",
    "every",
    "at",
    "weekday",
];

pub fn describe(text: &str, error: &toml::de::Error) -> String {
    let error_start = error.span().map(|span| span.start);
    let Some(before_error) = error_start.and_then(|start| text.get(..start)) else {
        return describe_problem(error.message(), None);
    };
    let line_index = before_error.matches('\n').count();
    let field = text.lines().nth(line_index).and_then(known_field);
    format!("line {}: {}", line_index + 1, describe_problem(error.message(), field))
}

fn describe_problem(library_message: &str, field: Option<&str>) -> String {
    if library_message.starts_with("missing field") {
        return library_message.to_owned();
    }
    // The expectation is the last part and never contains text from the file.
    let expectation = library_message.rsplit_once(", expected ").map(|(_, expectation)| expectation);
    match expectation {
        Some(expected) if library_message.starts_with("unknown field") => {
            format!("unknown field, expected {expected}")
        }
        Some(expected) if library_message.starts_with("invalid ") => {
            format!("{} has the wrong type or value, expected {expected}", field.unwrap_or("a field"))
        }
        _ => "invalid TOML syntax".into(),
    }
}

fn known_field(line: &str) -> Option<&'static str> {
    let (key, _) = line.split_once('=')?;
    FIELD_NAMES.iter().copied().find(|field| *field == key.trim())
}
