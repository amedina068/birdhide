use laravel::prelude::*;

const SCRIPT: &str = include_str!("../../../resources/tracker/script.min.js");

pub async fn show() -> Response {
    SCRIPT
        .with_header("content-type", "application/javascript; charset=utf-8")
        .with_header("cache-control", "public, max-age=3600")
        .with_header("access-control-allow-origin", "*")
        .with_header("cross-origin-resource-policy", "cross-origin")
        .into_response()
}
