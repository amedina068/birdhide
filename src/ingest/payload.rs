//! The body of an event. The script and the events API send the same fields.

use serde_json::{Map, Value};
use url::Url;

use super::source::strip_www;
use crate::models::site::{is_currency, normalize_domain};

const MAX_URL: usize = 2_000;
const MAX_NAME: usize = 120;
const MAX_PROPS: usize = 30;
const MAX_PROP_KEY: usize = 300;
const MAX_PROP_VALUE: usize = 2_000;
const MAX_PROPS_SIZE: usize = 8_000;
const MAX_AMOUNT: f64 = 1e9;
/// An engagement report longer than one day is a clock error.
const MAX_ENGAGED_MS: i64 = 86_400_000;

#[derive(Debug)]
pub struct Payload {
    pub name: String,
    pub domains: Vec<String>,
    pub url: Url,
    pub hostname: String,
    pub path: String,
    pub referrer: Option<String>,
    pub props: Map<String, Value>,
    pub interactive: bool,
    pub engaged_ms: i64,
    pub scroll: Option<i64>,
    /// Thousandths of a currency, and the code of this currency.
    pub revenue: Option<(i64, String)>,
}

impl Payload {
    pub fn parse(body: &[u8]) -> Result<Self, &'static str> {
        let body: Map<String, Value> = serde_json::from_slice(body).map_err(|_| "The body must be a JSON object.")?;
        let get = |field: &str| body.get(field).filter(|value| !value.is_null());

        let name = match get("name") {
            Some(Value::String(name)) => name.trim().to_owned(),
            Some(Value::Number(name)) => name.to_string(),
            _ => return Err("The event name is required."),
        };
        if name.is_empty() || name.chars().count() > MAX_NAME {
            return Err("The event name must have 1 to 120 characters.");
        }

        let url = get("url").and_then(Value::as_str).ok_or("The url is required.")?;
        if url.len() > MAX_URL {
            return Err("The url is too long.");
        }
        let url = Url::parse(url).map_err(|_| "The url is not valid.")?;
        if matches!(url.scheme(), "data" | "javascript") {
            return Err("The url is not valid.");
        }
        let hostname = strip_www(url.host_str().unwrap_or_default()).to_lowercase();

        let mut domains: Vec<String> = get("site")
            .and_then(Value::as_str)
            .unwrap_or(&hostname)
            .split(',')
            .map(normalize_domain)
            .filter(|domain| !domain.is_empty())
            .take(10)
            .collect();
        domains.sort();
        domains.dedup();
        if domains.is_empty() {
            return Err("The site is required.");
        }

        let mut path = percent_decode(url.path());
        // The path of `x:@host` has no slash. The dashboard then makes a link to another host.
        if !path.starts_with('/') {
            path.insert(0, '/');
        }
        if get("hash") == Some(&Value::Bool(true))
            && let Some(fragment) = url.fragment()
        {
            path.push('#');
            path.push_str(fragment);
        }

        let engaged_ms = get("engaged_ms")
            .and_then(whole)
            .filter(|ms| (0..=MAX_ENGAGED_MS).contains(ms));
        let scroll = get("scroll").and_then(whole).filter(|depth| (0..=100).contains(depth));

        Ok(Self {
            props: props(get("props"))?,
            revenue: get("revenue").map(revenue).transpose()?,
            referrer: get("referrer")
                .and_then(Value::as_str)
                .map(|referrer| referrer.chars().take(MAX_URL).collect()),
            interactive: get("interactive") != Some(&Value::Bool(false)),
            engaged_ms: engaged_ms.unwrap_or(0),
            name,
            domains,
            hostname,
            path,
            scroll,
            url,
        })
    }

    pub fn query(&self, name: &str) -> Option<String> {
        self.url
            .query_pairs()
            .find(|(key, value)| key == name && !value.trim().is_empty())
            .map(|(_, value)| value.chars().take(255).collect())
    }
}

/// Some clients send a number with decimals.
#[allow(clippy::cast_possible_truncation, reason = "the callers accept only small numbers")]
fn whole(value: &Value) -> Option<i64> {
    value.as_f64().map(|number| number.round() as i64)
}

fn props(value: Option<&Value>) -> Result<Map<String, Value>, &'static str> {
    let raw = match value {
        Some(Value::Object(raw)) => raw,
        Some(_) => return Err("The props must be an object."),
        None => return Ok(Map::new()),
    };

    let mut props = Map::new();
    let mut size = 0;
    for (key, value) in raw {
        let value = match value {
            Value::String(text) => text.clone(),
            Value::Number(number) => number.to_string(),
            Value::Bool(flag) => flag.to_string(),
            _ => continue,
        };
        if key.trim().is_empty() || value.trim().is_empty() {
            continue;
        }
        if key.len() > MAX_PROP_KEY || value.len() > MAX_PROP_VALUE {
            return Err("A property key can have 300 bytes and a value can have 2000 bytes.");
        }
        size += key.len() + value.len();
        if size > MAX_PROPS_SIZE {
            return Err("The properties of one event can have 8000 bytes.");
        }
        if props.len() == MAX_PROPS {
            break;
        }
        props.insert(key.clone(), Value::String(value));
    }

    Ok(props)
}

/// An amount as a number or as text, because many shops keep it as text. A refund is less than zero.
#[allow(clippy::cast_possible_truncation, reason = "the amount has a limit")]
fn revenue(value: &Value) -> Result<(i64, String), &'static str> {
    let error =
        "The revenue must have an amount and a currency, for example {\"amount\": 19.9, \"currency\": \"USD\"}.";
    let amount = match &value["amount"] {
        Value::Number(number) => number.as_f64(),
        Value::String(text) => text.trim().parse().ok(),
        _ => None,
    };
    let amount = amount.filter(|amount: &f64| amount.abs() <= MAX_AMOUNT).ok_or(error)?;
    let currency = value["currency"].as_str().unwrap_or_default().trim().to_uppercase();
    if !is_currency(&currency) {
        return Err(error);
    }

    Ok(((amount * 1000.0).round() as i64, currency))
}

fn percent_decode(path: &str) -> String {
    let bytes = path.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        let hex = (bytes[index] == b'%')
            .then(|| path.get(index + 1..index + 3))
            .flatten()
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        decoded.push(hex.unwrap_or(bytes[index]));
        index += if hex.is_some() { 3 } else { 1 };
    }

    String::from_utf8(decoded).unwrap_or_else(|_| path.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_reads_the_path_and_the_site() {
        let named =
            Payload::parse(br#"{"name":"pageview","url":"https://www.a.dev/caf%C3%A9?x=1","site":"www.a.dev"}"#)
                .unwrap();
        let from_url = Payload::parse(br#"{"name":"pageview","url":"https://a.dev/caf%C3%A9"}"#).unwrap();

        assert_eq!((named.path.as_str(), named.hostname.as_str()), ("/café", "a.dev"));
        assert_eq!((from_url.path, from_url.domains), (named.path, named.domains));
    }

    #[test]
    fn it_keeps_only_scalar_props() {
        let payload =
            Payload::parse(br#"{"name":"Buy","url":"https://a.dev/","props":{"n":1,"ok":true,"list":[1],"empty":""}}"#)
                .unwrap();
        assert_eq!(
            Value::Object(payload.props),
            serde_json::json!({"n": "1", "ok": "true"})
        );
    }

    #[test]
    fn a_path_starts_with_a_slash() {
        let payload = Payload::parse(br#"{"name":"pageview","url":"x:@evil.test","site":"a.dev"}"#).unwrap();
        assert_eq!(payload.path, "/@evil.test");
    }

    #[test]
    fn it_rejects_bad_bodies() {
        for body in [
            "",
            "[]",
            r#"{"name":"a"}"#,
            r#"{"url":"https://a.dev"}"#,
            r#"{"name":"a","url":"nope"}"#,
            r#"{"name":"a","url":"https://a.dev","props":"plan"}"#,
            r#"{"name":"a","url":"https://a.dev","revenue":5}"#,
            r#"{"name":"a","url":"https://a.dev","revenue":{"amount":"NaN","currency":"USD"}}"#,
            r#"{"name":"a","url":"https://a.dev","revenue":{"amount":5,"currency":"dollar"}}"#,
        ] {
            assert!(Payload::parse(body.as_bytes()).is_err(), "{body}");
        }
    }
}
