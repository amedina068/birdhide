//! The event body of the Plausible script. Each field has a short name (script) and a long name (events API).

use serde_json::{Map, Value};
use url::Url;

use super::source::strip_www;
use crate::models::site::normalize_domain;

const MAX_URL: usize = 2_000;
const MAX_NAME: usize = 120;
const MAX_PROPS: usize = 30;
const MAX_PROP_KEY: usize = 300;
const MAX_PROP_VALUE: usize = 2_000;
const MAX_PROPS_SIZE: usize = 8_000;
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
}

impl Payload {
    pub fn parse(body: &[u8]) -> Result<Self, &'static str> {
        let body: Map<String, Value> = serde_json::from_slice(body).map_err(|_| "The body must be a JSON object.")?;
        let get = |short: &str, long: &str| {
            body.get(short)
                .or_else(|| body.get(long))
                .filter(|value| !value.is_null())
        };

        let name = match get("n", "name") {
            Some(Value::String(name)) => name.trim().to_owned(),
            Some(Value::Number(name)) => name.to_string(),
            _ => return Err("The event name is required."),
        };
        if name.is_empty() || name.chars().count() > MAX_NAME {
            return Err("The event name must have 1 to 120 characters.");
        }

        let url = get("u", "url").and_then(Value::as_str).ok_or("The url is required.")?;
        if url.len() > MAX_URL {
            return Err("The url is too long.");
        }
        let url = Url::parse(url).map_err(|_| "The url is not valid.")?;
        if matches!(url.scheme(), "data" | "javascript") {
            return Err("The url is not valid.");
        }
        let hostname = strip_www(url.host_str().unwrap_or_default()).to_lowercase();

        let mut domains: Vec<String> = get("d", "domain")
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
            return Err("The domain is required.");
        }

        let mut path = percent_decode(url.path());
        // The path of `x:@host` has no slash. The dashboard then makes a link to another host.
        if !path.starts_with('/') {
            path.insert(0, '/');
        }
        if get("h", "hashMode").is_some_and(|hash| hash == 1 || hash == true)
            && let Some(fragment) = url.fragment()
        {
            path.push('#');
            path.push_str(fragment);
        }

        let engaged_ms = body
            .get("e")
            .and_then(whole)
            .filter(|ms| (0..=MAX_ENGAGED_MS).contains(ms));
        let scroll = body.get("sd").and_then(whole).filter(|depth| (0..=100).contains(depth));

        Ok(Self {
            props: props(get("p", "props").or_else(|| get("m", "meta")))?,
            referrer: get("r", "referrer")
                .and_then(Value::as_str)
                .map(|referrer| referrer.chars().take(MAX_URL).collect()),
            interactive: get("i", "interactive") != Some(&Value::Bool(false)),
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
    // The old script sends the properties as a JSON string.
    let decoded = match value {
        Some(Value::String(text)) => serde_json::from_str(text).unwrap_or(Value::Null),
        Some(value) => value.clone(),
        None => Value::Null,
    };
    let Value::Object(raw) = decoded else {
        return Ok(Map::new());
    };

    let mut props = Map::new();
    let mut size = 0;
    for (key, value) in raw {
        let value = match value {
            Value::String(text) => text,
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
        props.insert(key, Value::String(value));
    }

    Ok(props)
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
    fn it_reads_the_script_and_the_api_names() {
        let script =
            Payload::parse(br#"{"n":"pageview","u":"https://www.a.dev/caf%C3%A9?x=1","d":"a.dev","r":null}"#).unwrap();
        let api =
            Payload::parse(br#"{"name":"pageview","url":"https://a.dev/caf%C3%A9","domain":"www.a.dev"}"#).unwrap();

        assert_eq!((script.path.as_str(), script.hostname.as_str()), ("/café", "a.dev"));
        assert_eq!((api.path, api.domains), (script.path, script.domains));
    }

    #[test]
    fn it_keeps_only_scalar_props() {
        let payload =
            Payload::parse(br#"{"n":"Buy","u":"https://a.dev/","p":{"n":1,"ok":true,"list":[1],"empty":""}}"#).unwrap();
        assert_eq!(
            Value::Object(payload.props),
            serde_json::json!({"n": "1", "ok": "true"})
        );
    }

    #[test]
    fn a_path_starts_with_a_slash() {
        let payload = Payload::parse(br#"{"n":"pageview","u":"x:@evil.test","d":"a.dev"}"#).unwrap();
        assert_eq!(payload.path, "/@evil.test");
    }

    #[test]
    fn it_rejects_bad_bodies() {
        for body in [
            "",
            "[]",
            r#"{"n":"a"}"#,
            r#"{"u":"https://a.dev"}"#,
            r#"{"n":"a","u":"nope"}"#,
        ] {
            assert!(Payload::parse(body.as_bytes()).is_err(), "{body}");
        }
    }
}
