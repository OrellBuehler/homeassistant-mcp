use homeassistant_mcp::schema::*;
use serde_json::{json, Value};

fn input(fields: Vec<(&str, S)>) -> Value {
    Value::Object(shape(fields).input_schema())
}

fn check(fields: Vec<(&str, S)>, value: Value) -> Result<Value, String> {
    shape(fields).parse(Some(&value))
}

#[test]
fn emits_object_schema_in_zod_key_order() {
    let schema = input(vec![
        ("a", string().describe("A")),
        ("b", int().min(1).optional()),
    ]);
    assert_eq!(
        serde_json::to_string(&schema).unwrap(),
        r#"{"type":"object","properties":{"a":{"type":"string","description":"A"},"b":{"type":"integer","minimum":1}},"required":["a"],"additionalProperties":false,"$schema":"http://json-schema.org/draft-07/schema#"}"#
    );
}

#[test]
fn unknown_fields_are_not_required() {
    let schema = input(vec![("body", unknown().optional()), ("x", unknown())]);
    assert!(schema.get("required").is_none());
}

#[test]
fn nullable_primitives_use_a_type_array() {
    let schema = input(vec![("n", string().nullable().optional())]);
    assert_eq!(
        schema["properties"]["n"],
        json!({"type": ["string", "null"]})
    );
}

#[test]
fn enums_and_arrays() {
    let schema = input(vec![
        ("m", string_enum(&["GET", "POST"])),
        ("l", array(string()).optional()),
    ]);
    assert_eq!(
        schema["properties"]["m"],
        json!({"type": "string", "enum": ["GET", "POST"]})
    );
    assert_eq!(
        schema["properties"]["l"],
        json!({"type": "array", "items": {"type": "string"}})
    );
}

#[test]
fn reproduces_zod3_messages() {
    let f = || {
        vec![
            ("s", string().min(2)),
            ("n", int().nonnegative().optional()),
        ]
    };
    assert_eq!(check(f(), json!({})).unwrap_err(), "Required at s");
    assert_eq!(
        check(f(), json!({"s": 1})).unwrap_err(),
        "Expected string, received number at s"
    );
    assert_eq!(
        check(f(), json!({"s": "a"})).unwrap_err(),
        "String must contain at least 2 character(s) at s"
    );
    assert_eq!(
        check(f(), json!({"s": "ab", "n": 1.5})).unwrap_err(),
        "Expected integer, received float at n"
    );
    assert_eq!(
        check(f(), json!({"s": "ab", "n": -1})).unwrap_err(),
        "Number must be greater than or equal to 0 at n"
    );
    assert_eq!(
        check(vec![("e", string_enum(&["A", "B"]))], json!({"e": "x"})).unwrap_err(),
        "Invalid enum value. Expected 'A' | 'B', received 'x' at e"
    );
}

#[test]
fn collects_every_issue_joined_by_newlines() {
    let err = check(
        vec![("a", string()), ("b", number())],
        json!({"a": 1, "b": "x"}),
    )
    .unwrap_err();
    assert_eq!(
        err,
        "Expected string, received number at a\nExpected number, received string at b"
    );
}

#[test]
fn strips_unknown_keys_and_keeps_valid_values() {
    let out = check(vec![("a", string())], json!({"a": "x", "extra": 1})).unwrap();
    assert_eq!(out, json!({"a": "x"}));
}

#[test]
fn array_paths_and_min_length() {
    let f = || vec![("l", array(string()).min(1))];
    assert_eq!(
        check(f(), json!({"l": []})).unwrap_err(),
        "Array must contain at least 1 element(s) at l"
    );
    assert_eq!(
        check(f(), json!({"l": ["a", 2]})).unwrap_err(),
        "Expected string, received number at l[1]"
    );
}

#[test]
fn unions_accept_any_branch_and_report_invalid_input() {
    let f = || vec![("u", union(vec![string(), number()]))];
    assert!(check(f(), json!({"u": "a"})).is_ok());
    assert!(check(f(), json!({"u": 1})).is_ok());
    assert_eq!(
        check(f(), json!({"u": true})).unwrap_err(),
        "Invalid input at u"
    );
}

fn sn() -> S {
    union(vec![string(), number()])
}

fn member() -> S {
    union(vec![
        string(),
        object(vec![("i", string()), ("e", int().min(0))]),
    ])
}

#[test]
fn a_failed_union_reports_after_the_other_issues_of_the_parse() {
    let f = || vec![("a", sn()), ("b", string())];
    assert_eq!(
        check(f(), json!({"a": true, "b": 1})).unwrap_err(),
        "Expected string, received number at b\nInvalid input at a"
    );
    let f = || vec![("a", sn()), ("b", string()), ("c", sn())];
    assert_eq!(
        check(f(), json!({"a": true, "b": 1, "c": null})).unwrap_err(),
        "Expected string, received number at b\nInvalid input at a\nInvalid input at c"
    );
}

#[test]
fn unions_inside_arrays_optionals_and_records_are_deferred_too() {
    let f = || vec![("l", array(sn())), ("s", string())];
    assert_eq!(
        check(f(), json!({"l": [true, 1, null], "s": 1})).unwrap_err(),
        "Expected string, received number at s\nInvalid input at l[0]\nInvalid input at l[2]"
    );
    let f = || vec![("a", sn().optional()), ("s", string())];
    assert_eq!(
        check(f(), json!({"a": true, "s": 1})).unwrap_err(),
        "Expected string, received number at s\nInvalid input at a"
    );
    let f = || vec![("a", sn().nullable()), ("s", string())];
    assert_eq!(
        check(f(), json!({"a": true, "s": 1})).unwrap_err(),
        "Expected string, received number at s\nInvalid input at a"
    );
    let f = || vec![("r", record_of(sn())), ("s", string())];
    assert_eq!(
        check(f(), json!({"r": {"p": true, "q": 1, "t": null}, "s": 1})).unwrap_err(),
        "Expected string, received number at s\nInvalid input at r.p\nInvalid input at r.t"
    );
    let f = || vec![("e", array(sn())), ("a", sn()), ("s", string())];
    assert_eq!(
        check(f(), json!({"e": [], "a": true, "s": 1})).unwrap_err(),
        "Expected string, received number at s\nInvalid input at a"
    );
}

#[test]
fn deferred_unions_settle_in_the_order_zod_resolves_them() {
    let f = || vec![("g", int()), ("m", array(member()).min(1))];
    assert_eq!(
        check(f(), json!({"g": 1.5, "m": [{"i": 1, "e": -1}, 5, "ok"]})).unwrap_err(),
        "Expected integer, received float at g\nInvalid input at m[1]\nInvalid input at m[0]"
    );
    let f = || vec![("m", array(sn())), ("n", array(sn())), ("s", string())];
    assert_eq!(
        check(f(), json!({"m": [1, true], "n": [false], "s": 5})).unwrap_err(),
        "Expected string, received number at s\nInvalid input at m[1]\nInvalid input at n[0]"
    );
}

#[test]
fn a_union_tried_as_an_option_leaves_nothing_behind_when_another_option_wins() {
    let inner = || union(vec![literal(json!(1)), literal(json!(2))]);
    let f = || vec![("a", union(vec![inner(), string()])), ("s", string())];
    assert_eq!(
        check(f(), json!({"a": "x", "s": 1})).unwrap_err(),
        "Expected string, received number at s"
    );
    assert_eq!(
        check(f(), json!({"a": true, "s": 1})).unwrap_err(),
        "Expected string, received number at s\nInvalid input at a"
    );
    assert!(check(f(), json!({"a": 2, "s": "x"})).is_ok());
    let f = || {
        vec![
            (
                "a",
                union(vec![object(vec![("x", sn().optional())]), string()]),
            ),
            ("s", string()),
        ]
    };
    assert_eq!(
        check(f(), json!({"a": {"x": true}, "s": 1})).unwrap_err(),
        "Expected string, received number at s\nInvalid input at a"
    );
    assert!(check(f(), json!({"a": "x", "s": "y"})).is_ok());
}

#[test]
fn a_dirty_option_adds_its_issues_with_the_deferred_ones() {
    let f = || {
        vec![
            ("a", union(vec![string().min(3), number()])),
            ("s", string()),
        ]
    };
    assert_eq!(
        check(f(), json!({"a": "x", "s": 1})).unwrap_err(),
        "Expected string, received number at s\nString must contain at least 3 character(s) at a"
    );
}

#[test]
fn parses_do_not_share_state() {
    let schema = shape(vec![("a", sn()), ("s", string())]);
    let bad = json!({"a": true, "s": 1});
    let first = schema.parse(Some(&bad)).unwrap_err();
    assert_eq!(schema.parse(Some(&bad)).unwrap_err(), first);
    assert!(schema.parse(Some(&json!({"a": 1, "s": "x"}))).is_ok());
    assert_eq!(
        schema.parse(Some(&json!({"a": 1, "s": 2}))).unwrap_err(),
        "Expected string, received number at s"
    );
}
