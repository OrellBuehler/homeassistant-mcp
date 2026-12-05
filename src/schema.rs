use crate::js;
use serde_json::{json, Map, Number, Value};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Check {
    Int,
    Min(f64),
    Max(f64),
    Length(f64),
}

#[derive(Clone, Debug)]
enum Kind {
    Str(Vec<Check>),
    Num(Vec<Check>),
    Bool,
    Enum(Vec<String>),
    Literal(Value),
    Array {
        item: Box<S>,
        exact: Option<f64>,
        min: Option<f64>,
        max: Option<f64>,
    },
    Object(Vec<(String, S)>),
    Record(Box<S>),
    Unknown,
    Union(Vec<S>),
    Nullable(Box<S>),
    Optional(Box<S>),
}

#[derive(Clone, Debug)]
pub struct S {
    kind: Kind,
    description: Option<String>,
}

fn make(kind: Kind) -> S {
    S {
        kind,
        description: None,
    }
}

pub fn string() -> S {
    make(Kind::Str(Vec::new()))
}

pub fn number() -> S {
    make(Kind::Num(Vec::new()))
}

pub fn int() -> S {
    number().int()
}

pub fn boolean() -> S {
    make(Kind::Bool)
}

pub fn string_enum(values: &[&str]) -> S {
    make(Kind::Enum(values.iter().map(|v| v.to_string()).collect()))
}

pub fn literal(value: Value) -> S {
    make(Kind::Literal(value))
}

pub fn array(item: S) -> S {
    make(Kind::Array {
        item: Box::new(item),
        exact: None,
        min: None,
        max: None,
    })
}

pub fn object(fields: Vec<(&str, S)>) -> S {
    make(Kind::Object(
        fields
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect(),
    ))
}

pub fn shape(fields: Vec<(&str, S)>) -> S {
    object(fields)
}

pub fn record() -> S {
    record_of(unknown())
}

pub fn record_of(value: S) -> S {
    make(Kind::Record(Box::new(value)))
}

pub fn unknown() -> S {
    make(Kind::Unknown)
}

pub fn union(options: Vec<S>) -> S {
    make(Kind::Union(options))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Status {
    Valid,
    Dirty,
    Aborted,
}

#[derive(Clone, Debug)]
enum Seg {
    Key(String),
    Index(usize),
}

type Issues = Vec<(Vec<Seg>, String)>;
type Parsed = (Status, Option<Value>);

fn num_json(n: f64) -> Value {
    if n.fract() == 0.0 && n.abs() < 9_007_199_254_740_992.0 {
        Value::Number(Number::from(n as i64))
    } else {
        Number::from_f64(n)
            .map(Value::Number)
            .unwrap_or(Value::Null)
    }
}

fn received(value: Option<&Value>) -> &'static str {
    match value {
        None => "undefined",
        Some(Value::Null) => "null",
        Some(Value::Bool(_)) => "boolean",
        Some(Value::Number(_)) => "number",
        Some(Value::String(_)) => "string",
        Some(Value::Array(_)) => "array",
        Some(Value::Object(_)) => "object",
    }
}

fn invalid_type(expected: &str, value: Option<&Value>) -> String {
    match value {
        None => "Required".into(),
        Some(_) => format!("Expected {expected}, received {}", received(value)),
    }
}

fn join_values(values: &[String]) -> String {
    values
        .iter()
        .map(|v| format!("'{v}'"))
        .collect::<Vec<_>>()
        .join(" | ")
}

fn dot_path(path: &[Seg]) -> String {
    let mut out = String::new();
    for (i, seg) in path.iter().enumerate() {
        match seg {
            Seg::Key(k) if i == 0 => out.push_str(k),
            Seg::Index(n) if i == 0 => out.push_str(&n.to_string()),
            Seg::Key(k) => {
                out.push('.');
                out.push_str(k);
            }
            Seg::Index(n) => out.push_str(&format!("[{n}]")),
        }
    }
    out
}

fn push(path: &[Seg], issues: &mut Issues, message: String) {
    issues.push((path.to_vec(), message));
}

impl S {
    pub fn describe(mut self, text: impl Into<String>) -> Self {
        self.description = Some(text.into());
        self
    }

    pub fn optional(self) -> Self {
        let description = self.description.clone();
        S {
            kind: Kind::Optional(Box::new(self)),
            description,
        }
    }

    pub fn nullable(self) -> Self {
        let description = self.description.clone();
        S {
            kind: Kind::Nullable(Box::new(self)),
            description,
        }
    }

    pub fn int(mut self) -> Self {
        if let Kind::Num(checks) = &mut self.kind {
            checks.push(Check::Int);
        }
        self
    }

    pub fn nonnegative(self) -> Self {
        self.min(0)
    }

    pub fn min(mut self, n: impl Into<f64>) -> Self {
        let n = n.into();
        match &mut self.kind {
            Kind::Str(checks) | Kind::Num(checks) => checks.push(Check::Min(n)),
            Kind::Array { min, .. } => *min = Some(n),
            _ => {}
        }
        self
    }

    pub fn max(mut self, n: impl Into<f64>) -> Self {
        let n = n.into();
        match &mut self.kind {
            Kind::Str(checks) | Kind::Num(checks) => checks.push(Check::Max(n)),
            Kind::Array { max, .. } => *max = Some(n),
            _ => {}
        }
        self
    }

    pub fn length(mut self, n: impl Into<f64>) -> Self {
        let n = n.into();
        match &mut self.kind {
            Kind::Str(checks) => checks.push(Check::Length(n)),
            Kind::Array { exact, .. } => *exact = Some(n),
            _ => {}
        }
        self
    }

    pub fn is_empty_shape(&self) -> bool {
        matches!(&self.kind, Kind::Object(fields) if fields.is_empty())
    }

    fn accepts_undefined(&self) -> bool {
        match &self.kind {
            Kind::Optional(_) | Kind::Unknown => true,
            Kind::Nullable(inner) => inner.accepts_undefined(),
            Kind::Union(options) => options.iter().any(S::accepts_undefined),
            _ => false,
        }
    }

    fn json(&self, at_property: bool) -> Value {
        let mut out = match &self.kind {
            Kind::Str(checks) => {
                let mut m = Map::new();
                m.insert("type".into(), json!("string"));
                for check in checks {
                    match check {
                        Check::Min(n) => {
                            m.insert("minLength".into(), num_json(*n));
                        }
                        Check::Max(n) => {
                            m.insert("maxLength".into(), num_json(*n));
                        }
                        Check::Length(n) => {
                            m.insert("minLength".into(), num_json(*n));
                            m.insert("maxLength".into(), num_json(*n));
                        }
                        Check::Int => {}
                    }
                }
                m
            }
            Kind::Num(checks) => {
                let mut m = Map::new();
                m.insert("type".into(), json!("number"));
                for check in checks {
                    match check {
                        Check::Int => {
                            m.insert("type".into(), json!("integer"));
                        }
                        Check::Min(n) => {
                            m.insert("minimum".into(), num_json(*n));
                        }
                        Check::Max(n) => {
                            m.insert("maximum".into(), num_json(*n));
                        }
                        Check::Length(_) => {}
                    }
                }
                m
            }
            Kind::Bool => obj(&[("type", json!("boolean"))]),
            Kind::Enum(values) => obj(&[("type", json!("string")), ("enum", json!(values))]),
            Kind::Literal(v) => {
                let ty = match v {
                    Value::String(_) => "string",
                    Value::Number(_) => "number",
                    Value::Bool(_) => "boolean",
                    _ => "null",
                };
                obj(&[("type", json!(ty)), ("const", v.clone())])
            }
            Kind::Array {
                item,
                exact,
                min,
                max,
            } => {
                let mut m = Map::new();
                m.insert("type".into(), json!("array"));
                m.insert("items".into(), item.json(false));
                if let Some(n) = min.or(*exact) {
                    m.insert("minItems".into(), num_json(n));
                }
                if let Some(n) = max.or(*exact) {
                    m.insert("maxItems".into(), num_json(n));
                }
                m
            }
            Kind::Object(fields) => {
                let mut props = Map::new();
                let mut required = Vec::new();
                for (name, field) in fields {
                    props.insert(name.clone(), field.json(true));
                    if !field.accepts_undefined() {
                        required.push(json!(name));
                    }
                }
                let mut m = Map::new();
                m.insert("type".into(), json!("object"));
                m.insert("properties".into(), Value::Object(props));
                if !required.is_empty() {
                    m.insert("required".into(), Value::Array(required));
                }
                m.insert("additionalProperties".into(), json!(false));
                m
            }
            Kind::Record(value) => obj(&[
                ("type", json!("object")),
                ("additionalProperties", value.json(false)),
            ]),
            Kind::Unknown => Map::new(),
            Kind::Union(options) => union_json(options),
            Kind::Nullable(inner) => {
                if inner.is_bare_primitive() {
                    let ty = inner.primitive_name();
                    obj(&[("type", json!([ty, "null"]))])
                } else {
                    obj(&[("anyOf", json!([inner.json(false), {"type": "null"}]))])
                }
            }
            Kind::Optional(inner) => {
                if at_property {
                    match inner.json(true) {
                        Value::Object(m) => m,
                        _ => Map::new(),
                    }
                } else {
                    obj(&[("anyOf", json!([{"not": {}}, inner.json(false)]))])
                }
            }
        };
        if let Some(d) = &self.description {
            out.insert("description".into(), json!(d));
        }
        Value::Object(out)
    }

    fn is_bare_primitive(&self) -> bool {
        match &self.kind {
            Kind::Str(c) | Kind::Num(c) => c.is_empty(),
            Kind::Bool => true,
            _ => false,
        }
    }

    fn primitive_name(&self) -> &'static str {
        match &self.kind {
            Kind::Str(_) => "string",
            Kind::Num(_) => "number",
            _ => "boolean",
        }
    }

    pub fn input_schema(&self) -> Map<String, Value> {
        let mut out = Map::new();
        if self.is_empty_shape() {
            out.insert(
                "$schema".into(),
                json!("http://json-schema.org/draft-07/schema#"),
            );
            out.insert("type".into(), json!("object"));
            out.insert("properties".into(), json!({}));
            return out;
        }
        if let Value::Object(m) = self.json(false) {
            out = m;
        }
        out.remove("description");
        out.insert(
            "$schema".into(),
            json!("http://json-schema.org/draft-07/schema#"),
        );
        out
    }

    pub fn parse(&self, value: Option<&Value>) -> Result<Value, String> {
        let mut issues = Issues::new();
        let (status, out) = self.check(value, &mut Vec::new(), &mut issues);
        if status == Status::Valid && issues.is_empty() {
            Ok(out.unwrap_or(Value::Null))
        } else {
            Err(issues
                .iter()
                .map(|(path, message)| {
                    if path.is_empty() {
                        message.clone()
                    } else {
                        format!("{message} at {}", dot_path(path))
                    }
                })
                .collect::<Vec<_>>()
                .join("\n"))
        }
    }

    fn check(&self, value: Option<&Value>, path: &mut Vec<Seg>, issues: &mut Issues) -> Parsed {
        match &self.kind {
            Kind::Unknown => (Status::Valid, value.cloned()),
            Kind::Optional(inner) => match value {
                None => (Status::Valid, None),
                Some(_) => inner.check(value, path, issues),
            },
            Kind::Nullable(inner) => match value {
                Some(Value::Null) => (Status::Valid, value.cloned()),
                _ => inner.check(value, path, issues),
            },
            Kind::Bool => match value {
                Some(Value::Bool(_)) => (Status::Valid, value.cloned()),
                _ => abort(path, issues, invalid_type("boolean", value)),
            },
            Kind::Str(checks) => {
                let Some(Value::String(s)) = value else {
                    return abort(path, issues, invalid_type("string", value));
                };
                let len = s.encode_utf16().count() as f64;
                let mut status = Status::Valid;
                for check in checks {
                    let message = match check {
                        Check::Min(n) if len < *n => Some(format!(
                            "String must contain at least {} character(s)",
                            js::number_to_string(*n)
                        )),
                        Check::Max(n) if len > *n => Some(format!(
                            "String must contain at most {} character(s)",
                            js::number_to_string(*n)
                        )),
                        Check::Length(n) if len != *n => Some(format!(
                            "String must contain exactly {} character(s)",
                            js::number_to_string(*n)
                        )),
                        _ => None,
                    };
                    if let Some(message) = message {
                        push(path, issues, message);
                        status = Status::Dirty;
                    }
                }
                (status, value.cloned())
            }
            Kind::Num(checks) => {
                let Some(Value::Number(n)) = value else {
                    return abort(path, issues, invalid_type("number", value));
                };
                let x = n.as_f64().unwrap_or(f64::NAN);
                let mut status = Status::Valid;
                for check in checks {
                    let message = match check {
                        Check::Int if x.fract() != 0.0 => {
                            Some("Expected integer, received float".to_string())
                        }
                        Check::Min(m) if x < *m => Some(format!(
                            "Number must be greater than or equal to {}",
                            js::number_to_string(*m)
                        )),
                        Check::Max(m) if x > *m => Some(format!(
                            "Number must be less than or equal to {}",
                            js::number_to_string(*m)
                        )),
                        _ => None,
                    };
                    if let Some(message) = message {
                        push(path, issues, message);
                        status = Status::Dirty;
                    }
                }
                (status, value.cloned())
            }
            Kind::Enum(values) => match value {
                Some(Value::String(s)) if values.contains(s) => (Status::Valid, value.cloned()),
                Some(Value::String(s)) => abort(
                    path,
                    issues,
                    format!(
                        "Invalid enum value. Expected {}, received '{s}'",
                        join_values(values)
                    ),
                ),
                _ => abort(path, issues, invalid_type(&join_values(values), value)),
            },
            Kind::Literal(expected) => {
                if value == Some(expected) {
                    (Status::Valid, value.cloned())
                } else {
                    abort(
                        path,
                        issues,
                        format!(
                            "Invalid literal value, expected {}",
                            js::stringify(expected)
                        ),
                    )
                }
            }
            Kind::Array {
                item,
                exact,
                min,
                max,
            } => {
                let Some(Value::Array(items)) = value else {
                    return abort(path, issues, invalid_type("array", value));
                };
                let len = items.len() as f64;
                let mut status = Status::Valid;
                if let Some(n) = exact {
                    if len != *n {
                        push(
                            path,
                            issues,
                            format!(
                                "Array must contain exactly {} element(s)",
                                js::number_to_string(*n)
                            ),
                        );
                        status = Status::Dirty;
                    }
                }
                if let Some(n) = min {
                    if len < *n {
                        push(
                            path,
                            issues,
                            format!(
                                "Array must contain at least {} element(s)",
                                js::number_to_string(*n)
                            ),
                        );
                        status = Status::Dirty;
                    }
                }
                if let Some(n) = max {
                    if len > *n {
                        push(
                            path,
                            issues,
                            format!(
                                "Array must contain at most {} element(s)",
                                js::number_to_string(*n)
                            ),
                        );
                        status = Status::Dirty;
                    }
                }
                let mut out = Vec::with_capacity(items.len());
                for (i, entry) in items.iter().enumerate() {
                    path.push(Seg::Index(i));
                    let (s, v) = item.check(Some(entry), path, issues);
                    path.pop();
                    status = merge(status, s);
                    out.push(v.unwrap_or(Value::Null));
                }
                if status == Status::Aborted {
                    (Status::Aborted, None)
                } else {
                    (status, Some(Value::Array(out)))
                }
            }
            Kind::Object(fields) => {
                let Some(Value::Object(map)) = value else {
                    return abort(path, issues, invalid_type("object", value));
                };
                let mut status = Status::Valid;
                let mut out = Map::new();
                for (name, field) in fields {
                    path.push(Seg::Key(name.clone()));
                    let (s, v) = field.check(map.get(name), path, issues);
                    path.pop();
                    status = merge(status, s);
                    if let Some(v) = v {
                        out.insert(name.clone(), v);
                    }
                }
                if status == Status::Aborted {
                    (Status::Aborted, None)
                } else {
                    (status, Some(Value::Object(out)))
                }
            }
            Kind::Record(inner) => {
                let Some(Value::Object(map)) = value else {
                    return abort(path, issues, invalid_type("object", value));
                };
                let mut status = Status::Valid;
                let mut out = Map::new();
                for (key, entry) in map {
                    path.push(Seg::Key(key.clone()));
                    let (s, v) = inner.check(Some(entry), path, issues);
                    path.pop();
                    status = merge(status, s);
                    if let Some(v) = v {
                        out.insert(key.clone(), v);
                    }
                }
                if status == Status::Aborted {
                    (Status::Aborted, None)
                } else {
                    (status, Some(Value::Object(out)))
                }
            }
            Kind::Union(options) => {
                let mut results = Vec::new();
                for option in options {
                    let mut local = Issues::new();
                    let (status, out) = option.check(value, path, &mut local);
                    if status == Status::Valid {
                        return (status, out);
                    }
                    results.push((status, out, local));
                }
                for (status, out, local) in results {
                    if status == Status::Dirty {
                        issues.extend(local);
                        return (Status::Dirty, out);
                    }
                }
                abort(path, issues, "Invalid input".into())
            }
        }
    }
}

fn merge(a: Status, b: Status) -> Status {
    match (a, b) {
        (Status::Aborted, _) | (_, Status::Aborted) => Status::Aborted,
        (Status::Dirty, _) | (_, Status::Dirty) => Status::Dirty,
        _ => Status::Valid,
    }
}

fn abort(path: &[Seg], issues: &mut Issues, message: String) -> Parsed {
    push(path, issues, message);
    (Status::Aborted, None)
}

fn obj(pairs: &[(&str, Value)]) -> Map<String, Value> {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.clone()))
        .collect()
}

fn union_json(options: &[S]) -> Map<String, Value> {
    if options.iter().all(S::is_bare_primitive) {
        let mut types: Vec<&str> = Vec::new();
        for o in options {
            let t = o.primitive_name();
            if !types.contains(&t) {
                types.push(t);
            }
        }
        return if types.len() > 1 {
            obj(&[("type", json!(types))])
        } else {
            obj(&[("type", json!(types[0]))])
        };
    }
    if options
        .iter()
        .all(|o| matches!(o.kind, Kind::Literal(_)) && o.description.is_none())
    {
        let mut types: Vec<&str> = Vec::new();
        let mut values: Vec<Value> = Vec::new();
        let mut primitive = true;
        for o in options {
            if let Kind::Literal(v) = &o.kind {
                let t = match v {
                    Value::String(_) => "string",
                    Value::Number(_) => "number",
                    Value::Bool(_) => "boolean",
                    Value::Null => "null",
                    _ => {
                        primitive = false;
                        continue;
                    }
                };
                if !types.contains(&t) {
                    types.push(t);
                }
                if !values.contains(v) {
                    values.push(v.clone());
                }
            }
        }
        if primitive {
            let ty = if types.len() > 1 {
                json!(types)
            } else {
                json!(types[0])
            };
            return obj(&[("type", ty), ("enum", Value::Array(values))]);
        }
    }
    if options.iter().all(|o| matches!(o.kind, Kind::Enum(_))) {
        let mut values: Vec<String> = Vec::new();
        for o in options {
            if let Kind::Enum(vs) = &o.kind {
                for v in vs {
                    if !values.contains(v) {
                        values.push(v.clone());
                    }
                }
            }
        }
        return obj(&[("type", json!("string")), ("enum", json!(values))]);
    }
    let any_of: Vec<Value> = options
        .iter()
        .map(|o| o.json(false))
        .filter(|v| v.as_object().map(|m| !m.is_empty()).unwrap_or(false))
        .collect();
    obj(&[("anyOf", Value::Array(any_of))])
}
