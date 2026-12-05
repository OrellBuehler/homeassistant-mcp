#[derive(Clone, Debug)]
pub struct Config {
    pub base_url: String,
    pub ws_url: String,
    pub token: String,
}

fn normalize_base_url(url: &str) -> String {
    let lower = url.to_ascii_lowercase();
    let with_scheme = if lower.starts_with("http://") || lower.starts_with("https://") {
        url.to_string()
    } else {
        format!("http://{url}")
    };
    with_scheme.trim_end_matches('/').to_string()
}

pub fn derive_ws_url(base_url: &str) -> String {
    let lower = base_url.to_ascii_lowercase();
    let ws = if lower.starts_with("https:") {
        format!("wss:{}", &base_url[6..])
    } else if lower.starts_with("http:") {
        format!("ws:{}", &base_url[5..])
    } else {
        base_url.to_string()
    };
    format!("{ws}/api/websocket")
}

fn non_empty(value: Option<String>) -> Option<String> {
    value.filter(|v| !v.is_empty())
}

impl Config {
    pub fn from_env() -> Result<Self, String> {
        Self::from_lookup(|k| std::env::var(k).ok())
    }

    pub fn from_lookup(get: impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        let raw_url = non_empty(get("HASS_URL"))
            .or_else(|| non_empty(get("HASS_SERVER")))
            .unwrap_or_default();
        let raw_url = raw_url.trim();
        let token = get("HASS_TOKEN").unwrap_or_default();
        let token = token.trim();
        if raw_url.is_empty() || token.is_empty() {
            return Err("HASS_URL (or HASS_SERVER) and HASS_TOKEN environment variables are required. HASS_TOKEN must be a Home Assistant long-lived access token.".into());
        }
        let base_url = normalize_base_url(raw_url);
        Ok(Self {
            ws_url: derive_ws_url(&base_url),
            base_url,
            token: token.to_string(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn load(pairs: &[(&str, &str)]) -> Result<Config, String> {
        let map: HashMap<String, String> = pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        Config::from_lookup(|k| map.get(k).cloned())
    }

    #[test]
    fn derives_base_and_websocket_urls_from_hass_url() {
        let c = load(&[
            ("HASS_URL", "https://ha.example.com:8123/"),
            ("HASS_TOKEN", "tok"),
        ])
        .unwrap();
        assert_eq!(c.base_url, "https://ha.example.com:8123");
        assert_eq!(c.ws_url, "wss://ha.example.com:8123/api/websocket");
        assert_eq!(c.token, "tok");
    }

    #[test]
    fn accepts_hass_server_and_prepends_http_when_the_scheme_is_missing() {
        let c = load(&[
            ("HASS_URL", ""),
            ("HASS_SERVER", "homeassistant.local:8123"),
            ("HASS_TOKEN", "tok"),
        ])
        .unwrap();
        assert_eq!(c.base_url, "http://homeassistant.local:8123");
        assert_eq!(c.ws_url, "ws://homeassistant.local:8123/api/websocket");
    }

    #[test]
    fn fails_when_required_variables_are_missing() {
        let e = load(&[("HASS_URL", ""), ("HASS_SERVER", ""), ("HASS_TOKEN", "")]).unwrap_err();
        assert!(e.contains("HASS_URL (or HASS_SERVER) and HASS_TOKEN"));
        assert!(load(&[("HASS_URL", "http://x")]).is_err());
        assert!(load(&[("HASS_TOKEN", "t")]).is_err());
    }

    #[test]
    fn whitespace_only_hass_url_does_not_fall_back_to_hass_server() {
        assert!(load(&[
            ("HASS_URL", "  "),
            ("HASS_SERVER", "x:1"),
            ("HASS_TOKEN", "t")
        ])
        .is_err());
    }

    #[test]
    fn keeps_the_scheme_case_and_strips_all_trailing_slashes() {
        let c = load(&[("HASS_URL", " HTTPS://Ha.Local/// "), ("HASS_TOKEN", " t ")]).unwrap();
        assert_eq!(c.base_url, "HTTPS://Ha.Local");
        assert_eq!(c.ws_url, "wss://Ha.Local/api/websocket");
        assert_eq!(c.token, "t");
    }
}
