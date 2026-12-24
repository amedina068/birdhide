//! The login of a Google service account, for the APIs of Google Analytics and of Search Console.

use aws_lc_rs::rand::SystemRandom;
use aws_lc_rs::signature::{RSA_PKCS1_SHA256, RsaKeyPair};
use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use laravel::http::client;
use serde::Deserialize;
use serde_json::{Value, json};

const TOKEN_URL: &str = "https://oauth2.googleapis.com/token";

#[derive(Deserialize)]
pub struct ServiceAccount {
    pub client_email: String,
    private_key: String,
}

impl ServiceAccount {
    pub fn parse(json: &[u8]) -> Result<Self, String> {
        serde_json::from_slice(json).map_err(|_| "This file is not the JSON key of a service account.".to_owned())
    }

    /// A signed request for an access token, in the JWT format.
    fn assertion(&self, scope: &str, now: i64) -> Result<String, String> {
        let error = || "The private key of the service account is not valid.".to_owned();
        let pem: String = self
            .private_key
            .lines()
            .filter(|line| !line.starts_with("-----"))
            .collect();
        let der = STANDARD.decode(pem.trim()).map_err(|_| error())?;
        let key = RsaKeyPair::from_pkcs8(&der).map_err(|_| error())?;

        let part = |value: Value| URL_SAFE_NO_PAD.encode(value.to_string());
        let header = part(json!({ "alg": "RS256", "typ": "JWT" }));
        let claims = part(json!({
            "iss": self.client_email, "scope": scope, "aud": TOKEN_URL, "iat": now, "exp": now + 3_600,
        }));
        let message = format!("{header}.{claims}");
        let mut signature = vec![0; key.public_modulus_len()];
        key.sign(
            &RSA_PKCS1_SHA256,
            &SystemRandom::new(),
            message.as_bytes(),
            &mut signature,
        )
        .map_err(|_| error())?;

        Ok(format!("{message}.{}", URL_SAFE_NO_PAD.encode(signature)))
    }

    /// Get an access token for one hour. The inner error is a message for the user.
    pub async fn token(&self, scope: &str) -> laravel::Result<Result<String, String>> {
        let assertion = match self.assertion(scope, laravel::now().timestamp().as_second()) {
            Ok(assertion) => assertion,
            Err(message) => return Ok(Err(message)),
        };
        let response = client::post(TOKEN_URL)
            .form([
                ("grant_type", "urn:ietf:params:oauth:grant-type:jwt-bearer"),
                ("assertion", assertion.as_str()),
            ])
            .await?;
        let body: Value = response.json().unwrap_or_default();

        Ok(body["access_token"].as_str().map(str::to_owned).ok_or_else(|| {
            let reason = body["error_description"].as_str().unwrap_or("no reason");
            format!("Google rejected the service account: {reason}")
        }))
    }
}
