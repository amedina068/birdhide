//! The parts of the API that need an API key.

use laravel::prelude::*;
use serde_json::{Value, json};

use crate::models::Site;
use crate::models::api_key::{self, Scope};
use crate::stats::{
    self,
    query::{self, Body},
};

/// A client of the API gets JSON for an unknown path too.
pub async fn missing() -> Response {
    error(
        StatusCode::NOT_FOUND,
        "This endpoint does not exist. See https://plume.amedina.me/docs/api.",
    )
}

pub async fn query(request: Request) -> laravel::Result<Response> {
    let Some(scope) = scope(&request).await? else {
        return Ok(error(StatusCode::UNAUTHORIZED, "The API key is missing or not valid."));
    };
    let content = request.content().map_or(&[][..], |body| body);
    let body: Body = match serde_json::from_slice(content) {
        Ok(body) => body,
        Err(reason) => {
            return Ok(error(StatusCode::BAD_REQUEST, &query::explain(&reason)));
        }
    };
    let site = match find(scope, body.site.as_deref()).await? {
        Ok(site) => site,
        Err(response) => return Ok(response),
    };

    let names = body.names();

    Ok(match stats::run(&site, body).await? {
        Ok(report) => Json(report.named(&names)).into_response(),
        Err(message) => error(StatusCode::BAD_REQUEST, &message),
    })
}

pub async fn sites(request: Request) -> laravel::Result<Response> {
    let Some(scope) = scope(&request).await? else {
        return Ok(error(StatusCode::UNAUTHORIZED, "The API key is missing or not valid."));
    };

    Ok(Json(json!({ "sites": site_list(scope).await? })).into_response())
}

pub async fn site_list(scope: Scope) -> laravel::Result<Vec<Value>> {
    let sites = Site::query().order_by(Site::domain.asc()).get().await?;

    Ok(sites
        .iter()
        .filter(|site| scope.has(site))
        .map(|site| json!({ "domain": site.domain, "timezone": site.timezone, "currency": site.currency }))
        .collect())
}

pub async fn current_visitors(Params(domain): Params<String>, request: Request) -> laravel::Result<Response> {
    let Some(scope) = scope(&request).await? else {
        return Ok(error(StatusCode::UNAUTHORIZED, "The API key is missing or not valid."));
    };
    let site = match find(scope, Some(&domain)).await? {
        Ok(site) => site,
        Err(response) => return Ok(response),
    };

    Ok(Json(json!({ "visitors": stats::current_visitors(&site).await? })).into_response())
}

pub async fn scope(request: &Request) -> laravel::Result<Option<Scope>> {
    match request.bearer_token() {
        Some(token) => api_key::scope(token).await,
        None => Ok(None),
    }
}

/// A site that the key cannot read gets the answer of an unknown site.
pub async fn find(scope: Scope, domain: Option<&str>) -> laravel::Result<Result<Site, Response>> {
    let Some(domain) = domain else {
        return Ok(Err(error(StatusCode::BAD_REQUEST, "The site is required.")));
    };

    Ok(Site::by_domain(domain)
        .await?
        .filter(|site| scope.has(site))
        .ok_or_else(|| error(StatusCode::NOT_FOUND, &format!("The site {domain} does not exist."))))
}

pub fn error(status: StatusCode, message: &str) -> Response {
    Json(json!({ "error": message })).with_status(status).into_response()
}
