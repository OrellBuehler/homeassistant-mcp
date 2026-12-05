use crate::js;
use serde_json::{Map, Value};

pub trait ToParam {
    fn to_param(&self) -> Option<String>;
}

impl ToParam for &str {
    fn to_param(&self) -> Option<String> {
        Some((*self).to_string())
    }
}
impl ToParam for String {
    fn to_param(&self) -> Option<String> {
        Some(self.clone())
    }
}
impl ToParam for bool {
    fn to_param(&self) -> Option<String> {
        Some(self.to_string())
    }
}
impl ToParam for i64 {
    fn to_param(&self) -> Option<String> {
        Some(self.to_string())
    }
}
impl ToParam for usize {
    fn to_param(&self) -> Option<String> {
        Some(self.to_string())
    }
}
impl ToParam for f64 {
    fn to_param(&self) -> Option<String> {
        Some(js::number_to_string(*self))
    }
}
impl ToParam for Vec<String> {
    fn to_param(&self) -> Option<String> {
        (!self.is_empty()).then(|| self.join(","))
    }
}
impl<T: ToParam> ToParam for Option<T> {
    fn to_param(&self) -> Option<String> {
        self.as_ref().and_then(ToParam::to_param)
    }
}
impl<T: ToParam + ?Sized> ToParam for &T {
    fn to_param(&self) -> Option<String> {
        (**self).to_param()
    }
}
impl ToParam for Value {
    fn to_param(&self) -> Option<String> {
        match self {
            Value::Null => None,
            Value::Array(items) if items.is_empty() => None,
            other => Some(js::to_js_string(other)),
        }
    }
}

#[derive(Clone, Default, Debug)]
pub struct Qs(Vec<(String, String)>);

impl Qs {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add(mut self, key: &str, value: impl ToParam) -> Self {
        if let Some(v) = value.to_param() {
            if let Some(slot) = self.0.iter_mut().find(|(k, _)| k == key) {
                slot.1 = v;
            } else {
                self.0.push((key.to_string(), v));
            }
        }
        self
    }

    pub fn finish(&self) -> String {
        if self.0.is_empty() {
            return String::new();
        }
        let mut ser = url::form_urlencoded::Serializer::new(String::new());
        for (k, v) in &self.0 {
            ser.append_pair(k, v);
        }
        format!("?{}", ser.finish())
    }
}

pub fn build_qs(params: &[(&str, Value)]) -> String {
    let mut qs = Qs::new();
    for (k, v) in params {
        qs = qs.add(k, v);
    }
    qs.finish()
}

pub fn domain_of(entity_id: &str) -> &str {
    entity_id.split('.').next().unwrap_or("")
}

pub fn summarize_state(state: &Value) -> Value {
    let attrs = state.get("attributes").and_then(Value::as_object);
    let attr = |key: &str| attrs.and_then(|a| a.get(key));
    let mut out = Map::new();
    out.insert(
        "entity_id".into(),
        state.get("entity_id").cloned().unwrap_or(Value::Null),
    );
    out.insert(
        "state".into(),
        state.get("state").cloned().unwrap_or(Value::Null),
    );
    if let Some(v) = attr("friendly_name") {
        out.insert("friendly_name".into(), v.clone());
    }
    if let Some(v) = attr("device_class") {
        out.insert("device_class".into(), v.clone());
    }
    if let Some(v) = attr("unit_of_measurement") {
        out.insert("unit".into(), v.clone());
    }
    Value::Object(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn builds_empty_query_for_no_params() {
        assert_eq!(build_qs(&[]), "");
        assert_eq!(build_qs(&[("a", Value::Null), ("b", Value::Null)]), "");
    }

    #[test]
    fn joins_arrays_with_commas() {
        assert_eq!(build_qs(&[("ids", json!([1, 2, 3]))]), "?ids=1%2C2%2C3");
    }

    #[test]
    fn serializes_scalars_and_keeps_zero_and_false() {
        assert_eq!(
            build_qs(&[("a", json!(1)), ("b", json!(true))]),
            "?a=1&b=true"
        );
        assert_eq!(
            build_qs(&[("a", json!(0)), ("b", json!(false))]),
            "?a=0&b=false"
        );
    }

    #[test]
    fn skips_empty_arrays() {
        assert_eq!(build_qs(&[("a", json!([])), ("b", json!(1))]), "?b=1");
    }

    #[test]
    fn url_encodes_values_and_array_elements() {
        assert_eq!(build_qs(&[("q", json!("a b&c"))]), "?q=a+b%26c");
        assert_eq!(build_qs(&[("ids", json!(["x&y", "z"]))]), "?ids=x%26y%2Cz");
    }

    #[test]
    fn builder_sets_in_order_and_replaces_duplicates() {
        let qs = Qs::new()
            .add("a", "1")
            .add("b", None::<String>)
            .add("c", Some(2i64))
            .add("a", "3")
            .add("d", vec!["x".to_string(), "y".to_string()])
            .add("e", Vec::<String>::new())
            .add("f", 0.5f64);
        assert_eq!(qs.finish(), "?a=3&c=2&d=x%2Cy&f=0.5");
    }

    #[test]
    fn domain_is_the_part_before_the_dot() {
        assert_eq!(domain_of("light.kitchen"), "light");
        assert_eq!(domain_of("binary_sensor.front_door"), "binary_sensor");
    }

    #[test]
    fn summarizes_selected_attributes() {
        assert_eq!(
            summarize_state(&json!({
                "entity_id": "sensor.temp",
                "state": "21.5",
                "attributes": {
                    "friendly_name": "Temp",
                    "unit_of_measurement": "°C",
                    "device_class": "temperature",
                    "extra": "dropped"
                }
            })),
            json!({
                "entity_id": "sensor.temp",
                "state": "21.5",
                "friendly_name": "Temp",
                "device_class": "temperature",
                "unit": "°C"
            })
        );
        assert_eq!(
            summarize_state(&json!({"entity_id": "x.y", "state": "1"})),
            json!({"entity_id": "x.y", "state": "1"})
        );
    }
}
