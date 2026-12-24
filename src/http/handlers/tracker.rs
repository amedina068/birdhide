use laravel::prelude::*;
use serde_json::json;

use crate::models::Site;

const SCRIPT: &str = include_str!("../../../resources/tracker/script.min.js");

/// Serves `plume.js`, its old name `birdhide.js`, and each script name of Plausible: `plausible.js`, `script.<features>.js` and `pa-<id>.js`.
pub async fn show(Params(file): Params<String>) -> laravel::Result<Response> {
    let Some(name) = file.strip_suffix(".js") else {
        laravel::abort!(404);
    };

    let config = if let Some(id) = name.strip_prefix("pa-") {
        let site = Site::query().filter(Site::script_id.eq(id)).first().await?;
        let Some(site) = site else {
            laravel::abort!(404);
        };
        json!({
            "domain": site.domain,
            "waitForInit": true,
            "outboundLinks": true,
            "fileDownloads": true,
            "formSubmissions": true,
            "taggedEvents": true,
        })
    } else if name == "plume" || name == "birdhide" {
        json!({ "outboundLinks": true, "fileDownloads": true, "taggedEvents": true })
    } else {
        let mut parts = name.split('.');
        if !matches!(parts.next(), Some("script" | "plausible" | "analytics")) {
            laravel::abort!(404);
        }
        let features: Vec<&str> = parts.collect();
        let has = |feature: &str| features.contains(&feature);
        json!({
            "outboundLinks": has("outbound-links"),
            "fileDownloads": has("file-downloads"),
            "taggedEvents": has("tagged-events"),
            "pageviewProps": has("pageview-props"),
            "hashBasedRouting": has("hash"),
            "captureOnLocalhost": has("local"),
            "autoCapturePageviews": !has("manual"),
        })
    };

    Ok(SCRIPT
        .replace("__CONFIG__", &config.to_string())
        .with_header("content-type", "application/javascript; charset=utf-8")
        .with_header("cache-control", "public, max-age=3600")
        .with_header("access-control-allow-origin", "*")
        .with_header("cross-origin-resource-policy", "cross-origin")
        .into_response())
}
