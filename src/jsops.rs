use crate::error::{Error, Result};
use crate::registry::Args;
use serde_json::{Map, Value};

pub fn type_error(message: impl Into<String>) -> Error {
    Error::named("TypeError", message)
}

pub fn nullish(value: Option<&Value>) -> &'static str {
    if value.is_none() {
        "undefined"
    } else {
        "null"
    }
}

pub fn read_in<'a>(value: Option<&'a Value>, key: &str) -> Result<Option<&'a Value>> {
    match value {
        None | Some(Value::Null) => Err(type_error(format!(
            "Cannot read properties of {} (reading '{key}')",
            nullish(value)
        ))),
        Some(Value::Object(map)) => Ok(map.get(key)),
        Some(_) => Ok(None),
    }
}

pub fn read<'a>(value: &'a Value, key: &str) -> Result<Option<&'a Value>> {
    read_in(Some(value), key)
}

pub fn peek<'a>(value: Option<&'a Value>, key: &str) -> Option<&'a Value> {
    match value {
        Some(Value::Object(map)) => map.get(key),
        _ => None,
    }
}

pub fn present(value: Option<&Value>) -> Option<&Value> {
    value.filter(|v| !v.is_null())
}

pub fn or_null(value: Option<&Value>) -> Value {
    or_else(value, Value::Null)
}

pub fn or_else(value: Option<&Value>, default: Value) -> Value {
    match value {
        None | Some(Value::Null) => default,
        Some(v) => v.clone(),
    }
}

pub fn truthy(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().is_some_and(|f| f != 0.0 && !f.is_nan()),
        Some(Value::String(s)) => !s.is_empty(),
        Some(_) => true,
    }
}

pub fn array_in<'a>(value: Option<&'a Value>, var: &str, method: &str) -> Result<&'a Vec<Value>> {
    match value {
        Some(Value::Array(items)) => Ok(items),
        None | Some(Value::Null) => Err(type_error(format!(
            "Cannot read properties of {} (reading '{method}')",
            nullish(value)
        ))),
        Some(_) => Err(type_error(format!("{var}.{method} is not a function"))),
    }
}

pub fn array_of<'a>(value: &'a Value, var: &str, method: &str) -> Result<&'a Vec<Value>> {
    array_in(Some(value), var, method)
}

pub fn prop<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    value.as_object().and_then(|map| map.get(key))
}

pub fn defined(args: &Args, keys: &[&str]) -> Map<String, Value> {
    keys.iter()
        .filter_map(|key| args.get(key).map(|v| ((*key).to_string(), v.clone())))
        .collect()
}
