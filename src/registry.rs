use crate::error::{Error, Result};
use crate::hass::rest::HassClient;
use crate::hass::ws::HassWsClient;
use crate::js;
use crate::schema::S;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};
use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::ops::Deref;
use std::pin::Pin;
use std::sync::Arc;

pub struct CtxInner {
    pub client: HassClient,
    pub ws: HassWsClient,
}

#[derive(Clone)]
pub struct Ctx(Arc<CtxInner>);

impl Ctx {
    pub fn new(client: HassClient, ws: HassWsClient) -> Self {
        Self(Arc::new(CtxInner { client, ws }))
    }
}

impl Deref for Ctx {
    type Target = CtxInner;
    fn deref(&self) -> &CtxInner {
        &self.0
    }
}

#[derive(Clone, Debug, Default)]
pub struct Args(pub Map<String, Value>);

impl Args {
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.0.get(key)
    }

    pub fn has(&self, key: &str) -> bool {
        self.0.contains_key(key)
    }

    pub fn present(&self, key: &str) -> Option<&Value> {
        self.0.get(key).filter(|v| !v.is_null())
    }

    pub fn str(&self, key: &str) -> Option<&str> {
        self.0.get(key).and_then(Value::as_str)
    }

    pub fn req(&self, key: &str) -> &str {
        self.str(key).unwrap_or("")
    }

    pub fn bool(&self, key: &str) -> Option<bool> {
        self.0.get(key).and_then(Value::as_bool)
    }

    pub fn f64(&self, key: &str) -> Option<f64> {
        self.0.get(key).and_then(Value::as_f64)
    }

    pub fn i64(&self, key: &str) -> Option<i64> {
        self.0.get(key).and_then(Value::as_i64)
    }

    pub fn strings(&self, key: &str) -> Option<Vec<String>> {
        self.0.get(key).and_then(Value::as_array).map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        })
    }

    pub fn object(&self, key: &str) -> Option<&Map<String, Value>> {
        self.0.get(key).and_then(Value::as_object)
    }

    pub fn to_value(&self) -> Value {
        Value::Object(self.0.clone())
    }

    pub fn parse<T: DeserializeOwned>(&self) -> Result<T> {
        serde_json::from_value(Value::Object(self.0.clone()))
            .map_err(|e| Error::named("TypeError", e.to_string()))
    }
}

pub type Handler =
    Arc<dyn Fn(Ctx, Args) -> Pin<Box<dyn Future<Output = Result<Value>> + Send>> + Send + Sync>;

pub struct Entry {
    pub name: &'static str,
    pub description: String,
    pub schema: S,
    pub handler: Handler,
}

pub struct Outcome {
    pub text: String,
    pub is_error: bool,
    pub protocol: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Gate {
    pub read_only: bool,
    pub disabled: HashSet<String>,
}

pub struct Registry {
    pub ctx: Ctx,
    entries: Vec<Entry>,
    index: HashMap<&'static str, usize>,
    gate: Gate,
    write: &'static [&'static str],
}

impl Registry {
    pub fn new(ctx: Ctx) -> Self {
        Self::gated(ctx, Gate::default())
    }

    pub fn gated(ctx: Ctx, gate: Gate) -> Self {
        Self {
            ctx,
            entries: Vec::new(),
            index: HashMap::new(),
            gate,
            write: &[],
        }
    }

    pub fn set_write(&mut self, write: &'static [&'static str]) {
        self.write = write;
    }

    pub fn tool<F, Fut>(
        &mut self,
        name: &'static str,
        description: impl Into<String>,
        schema: S,
        handler: F,
    ) where
        F: Fn(Ctx, Args) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<Value>> + Send + 'static,
    {
        if self.gate.disabled.contains(name) {
            return;
        }
        if self.gate.read_only && self.write.contains(&name) {
            return;
        }
        assert!(
            !self.index.contains_key(name),
            "Tool {name} is already registered"
        );
        let handler: Handler = Arc::new(move |c, a| Box::pin(handler(c, a)));
        self.index.insert(name, self.entries.len());
        self.entries.push(Entry {
            name,
            description: description.into(),
            schema,
            handler,
        });
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub fn names(&self) -> Vec<&'static str> {
        self.entries.iter().map(|e| e.name).collect()
    }

    pub fn entry(&self, name: &str) -> Option<&Entry> {
        self.index.get(name).map(|i| &self.entries[*i])
    }

    pub async fn call(&self, name: &str, arguments: Option<Map<String, Value>>) -> Outcome {
        let Some(entry) = self.entry(name) else {
            return Outcome {
                text: format!("MCP error -32602: Tool {name} not found"),
                is_error: true,
                protocol: false,
            };
        };
        let args = if entry.schema.is_empty_shape() {
            Args::default()
        } else {
            let raw = js::normalize(Value::Object(arguments.unwrap_or_default()));
            match entry.schema.parse(Some(&raw)) {
                Ok(Value::Object(m)) => Args(m),
                Ok(_) => Args::default(),
                Err(msg) => {
                    return Outcome {
                        text: format!(
                            "MCP error -32602: Input validation error: Invalid arguments for tool {name}: {msg}"
                        ),
                        is_error: true,
                        protocol: false,
                    }
                }
            }
        };
        match (entry.handler)(self.ctx.clone(), args).await {
            Ok(Value::String(s)) => Outcome {
                text: s,
                is_error: false,
                protocol: false,
            },
            Ok(v) => Outcome {
                text: js::stringify(&v),
                is_error: false,
                protocol: false,
            },
            Err(e) if e.name == "InvalidToolResult" => Outcome {
                text: e.message,
                is_error: true,
                protocol: true,
            },
            Err(e) => Outcome {
                text: e.to_string(),
                is_error: true,
                protocol: false,
            },
        }
    }
}
