mod access;
mod console;
mod ingest;
mod manage;
mod mcp;
mod people;
mod reports;
mod rollup;
mod search;
mod setup;
mod stats;
mod transfers;

use app::models::{Site, api_key};
use aws_lc_rs::encoding::AsDer;
use aws_lc_rs::rsa::{KeyPair, KeySize};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

pub const CHROME: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Safari/537.36";
pub const IPHONE: &str = "Mozilla/5.0 (iPhone; CPU iPhone OS 18_5 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.5 Mobile/15E148 Safari/604.1";

/// The JSON key of a service account, with a new RSA key.
pub fn google_key() -> String {
    let pair = KeyPair::generate(KeySize::Rsa2048).expect("a key");
    let der = pair.as_der().expect("a PKCS 8 document");
    let pem = format!(
        "-----BEGIN PRIVATE KEY-----\n{}\n-----END PRIVATE KEY-----\n",
        STANDARD.encode(der.as_ref())
    );

    json!({ "client_email": "bot@project.test", "private_key": pem }).to_string()
}

/// One browser on one network.
pub struct Visitor<'a> {
    pub app: &'a Application,
    pub site: &'a Site,
    pub ip: [u8; 4],
    pub agent: &'a str,
}

impl<'a> Visitor<'a> {
    pub fn new(app: &'a Application, site: &'a Site, last: u8) -> Self {
        Self {
            app,
            site,
            ip: [203, 0, 113, last],
            agent: CHROME,
        }
    }

    pub async fn view(&self, path: &str) {
        self.send(json!({ "n": "pageview", "u": format!("https://{}{path}", self.site.domain) }))
            .await;
    }

    pub async fn view_from(&self, path: &str, referrer: &str) {
        let url = format!("https://{}{path}", self.site.domain);
        self.send(json!({ "n": "pageview", "u": url, "r": referrer })).await;
    }

    pub async fn event(&self, name: &str, path: &str, props: Value) {
        self.send(json!({ "n": name, "u": format!("https://{}{path}", self.site.domain), "p": props }))
            .await;
    }

    /// Sends the body as the script does: as plain text.
    pub async fn send(&self, mut payload: Value) {
        payload["d"] = json!(self.site.domain);
        self.app
            .post("/api/event")
            .with_ip(self.ip)
            .header("user-agent", self.agent)
            .header("content-type", "text/plain")
            .body(payload.to_string())
            .await
            .assert_accepted()
            .assert_header_missing("x-plausible-dropped");
    }
}

/// Send a query with an API key and return the results as `[[dimensions..., metrics...], ...]`.
pub async fn query(app: &Application, site: &Site, body: Value) -> laravel::Result<Value> {
    let report = report(app, site, body).await?;
    let rows = report["results"].as_array().expect("results").iter().map(|row| {
        let columns = [&row["dimensions"], &row["metrics"]];
        columns
            .iter()
            .flat_map(|part| part.as_array().expect("a list").clone())
            .collect::<Value>()
    });

    Ok(rows.collect())
}

pub async fn report(app: &Application, site: &Site, mut body: Value) -> laravel::Result<Value> {
    let token = api_key::create(&laravel::str::random(8)).await?;
    body["site_id"] = json!(site.domain);
    let response = app.post("/api/v2/query").token(token).json(&body).await;
    response.assert_ok();

    Ok(response.json())
}
