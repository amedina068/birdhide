//! The parts of the API that need an API key.

use laravel::prelude::*;
use serde_json::{Value, json};

use crate::models::{Site, api_key};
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
    if !allowed(&request).await? {
        return Ok(error(StatusCode::UNAUTHORIZED, "The API key is missing or not valid."));
    }
    let content = request.content().map_or(&[][..], |body| body);
    let body: Body = match serde_json::from_slice(content) {
        Ok(body) => body,
        Err(reason) => {
            return Ok(error(StatusCode::BAD_REQUEST, &query::explain(&reason)));
        }
    };
    let site = match find(body.site.as_deref()).await? {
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
    if !allowed(&request).await? {
        return Ok(error(StatusCode::UNAUTHORIZED, "The API key is missing or not valid."));
    }

    Ok(Json(json!({ "sites": site_list().await? })).into_response())
}

pub async fn site_list() -> laravel::Result<Vec<Value>> {
    let sites = Site::query().order_by(Site::domain.asc()).get().await?;

    Ok(sites
        .iter()
        .map(|site| json!({ "domain": site.domain, "timezone": site.timezone }))
        .collect())
}

pub async fn current_visitors(Params(domain): Params<String>, request: Request) -> laravel::Result<Response> {
    if !allowed(&request).await? {
        return Ok(error(StatusCode::UNAUTHORIZED, "The API key is missing or not valid."));
    }
    let site = match find(Some(&domain)).await? {
        Ok(site) => site,
        Err(response) => return Ok(response),
    };

    Ok(Json(json!({ "visitors": stats::current_visitors(&site).await? })).into_response())
}

pub async fn allowed(request: &Request) -> laravel::Result<bool> {
    match request.bearer_token() {
        Some(token) => api_key::exists(token).await,
        None => Ok(false),
    }
}

async fn find(domain: Option<&str>) -> laravel::Result<Result<Site, Response>> {
    let Some(domain) = domain else {
        return Ok(Err(error(StatusCode::BAD_REQUEST, "The site is required.")));
    };

    Ok(Site::by_domain(domain)
        .await?
        .ok_or_else(|| error(StatusCode::NOT_FOUND, &format!("The site {domain} does not exist."))))
}

fn error(status: StatusCode, message: &str) -> Response {
    Json(json!({ "error": message })).with_status(status).into_response()
}
