use serde_json::json;

use super::*;

const BODY: &[u8] = br#"{"db":{"ok":true,"load":1},"nodes":[{"state":"up"}]}"#;

fn check(field: &str, value: Value) -> Result<(), String> {
    check_json(BODY, &ExpectedJson { field: field.into(), value })
}

#[test]
fn nested_fields_and_array_positions_are_found() {
    assert_eq!(check("db.ok", json!(true)), Ok(()));
    assert_eq!(check("db.load", json!(1.0)), Ok(()));
    assert_eq!(check("nodes.0.state", json!("up")), Ok(()));
}

#[test]
fn differences_are_explained_without_quoting_the_response() {
    assert_eq!(
        check("nodes.0.state", json!("down")).unwrap_err(),
        "JSON field nodes.0.state has an unexpected value"
    );
    assert_eq!(check("db.ok", json!("true")).unwrap_err(), "JSON field db.ok has an unexpected value");
    assert_eq!(check("nodes.1.state", json!("up")).unwrap_err(), "JSON field nodes.1.state is missing");
    let expected = ExpectedJson { field: "a".into(), value: json!(1) };
    assert_eq!(check_json(b"<html>", &expected).unwrap_err(), "the response is not valid JSON");
}
