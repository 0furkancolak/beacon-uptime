//! Sends an HTTP request and looks at the response.

use std::io::Read;
use std::time::Duration;

use serde_json::Value;
use ureq::http::{HeaderMap, HeaderValue, Method, Request, Response};
use ureq::{Agent, Body};

use crate::config::{ExpectedJson, HttpTarget, RequestBody};
use crate::http::{describe_error, new_agent};

#[cfg(test)]
mod tests;

/// Only this much of a response is read to look for the expected contents.
const MAX_READ_BYTES: u64 = 1024 * 1024;

pub struct HttpProbe {
    agent: Agent,
    target: HttpTarget,
    headers: HeaderMap,
    body: String,
}

impl HttpProbe {
    pub fn new(target: &HttpTarget, timeout: Duration) -> Result<Self, String> {
        let mut headers: HeaderMap = target.headers.iter().cloned().collect();
        for (name, variable) in &target.secret_headers {
            let mut value = HeaderValue::from_str(&variable.read()?).map_err(|_| variable.invalid())?;
            value.set_sensitive(true);
            headers.insert(name.clone(), value);
        }
        let body = match &target.body {
            None => String::new(),
            Some(RequestBody::Plain(text)) => text.clone(),
            Some(RequestBody::Secret(variable)) => variable.read()?,
        };
        let agent = new_agent(timeout, &target.trusted_roots, target.redirects);
        Ok(Self { agent, target: target.clone(), headers, body })
    }

    pub fn check(&self) -> Result<(), String> {
        let response = self.send().map_err(|error| describe_error(&error))?;
        self.check_status(&response)?;
        self.check_body(response)
    }

    fn send(&self) -> Result<Response<Body>, ureq::Error> {
        let method = &self.target.method;
        let mut request = Request::builder().method(method).uri(&self.target.url);
        if let Some(headers) = request.headers_mut() {
            headers.extend(self.headers.clone());
        }
        if matches!(*method, Method::POST | Method::PUT | Method::PATCH) {
            self.agent.run(request.body(self.body.as_str())?)
        } else {
            self.agent.run(request.body(())?)
        }
    }

    fn check_status(&self, response: &Response<Body>) -> Result<(), String> {
        let expected = self.target.expected_status;
        match response.status().as_u16() {
            status if u64::from(status) == expected => Ok(()),
            status => Err(format!("HTTP {status}, expected {expected}")),
        }
    }

    /// Reads the body only when something is expected in it.
    fn check_body(&self, response: Response<Body>) -> Result<(), String> {
        let HttpTarget { expected_text, expected_json, .. } = &self.target;
        if expected_text.is_none() && expected_json.is_none() {
            return Ok(());
        }
        let mut body = Vec::new();
        let mut reader = response.into_body().into_reader().take(MAX_READ_BYTES);
        reader.read_to_end(&mut body).map_err(|error| describe_error(&error.into()))?;

        if expected_text.as_ref().is_some_and(|text| !contains(&body, text.as_bytes())) {
            return Err("expected text not found".into());
        }
        expected_json.as_ref().map_or(Ok(()), |expected| check_json(&body, expected))
    }
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|window| window == needle)
}

/// The found value is not quoted, since the response is not under our control.
fn check_json(body: &[u8], expected: &ExpectedJson) -> Result<(), String> {
    let document: Value = serde_json::from_slice(body).map_err(|_| "the response is not valid JSON")?;
    let field = &expected.field;
    let found = find_field(&document, field).ok_or_else(|| format!("JSON field {field} is missing"))?;
    if is_same_value(found, &expected.value) {
        return Ok(());
    }
    Err(format!("JSON field {field} has an unexpected value"))
}

fn find_field<'a>(document: &'a Value, path: &str) -> Option<&'a Value> {
    path.split('.').try_fold(document, |value, step| match value {
        Value::Array(items) => items.get(step.parse::<usize>().ok()?),
        _ => value.get(step),
    })
}

/// Treats `1` and `1.0` as the same number.
fn is_same_value(found: &Value, expected: &Value) -> bool {
    match (found.as_f64(), expected.as_f64()) {
        (Some(found), Some(expected)) => found == expected,
        _ => found == expected,
    }
}
