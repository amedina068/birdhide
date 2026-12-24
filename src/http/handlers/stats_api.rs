//! The parts of the Plausible Stats API that need an API key.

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
        "This endpoint does not exist. Birdhide has /api/event, /api/v2/query and /api/v1/stats/realtime/visitors.",
    )
}

pub async fn query(request: Request) -> laravel::Result<Response> {
    if !allowed(&request).await? {
        return Ok(error(StatusCode::UNAUTHORIZED, "The API key is missing or not valid."));
    }
    let content = request.content().map_or(&[][..], |body| body);
    let echo: Value = serde_json::from_slice(content).unwrap_or_default();
    let body: Body = match serde_json::from_slice(content) {
        Ok(body) => body,
        Err(reason) => {
            return Ok(error(StatusCode::BAD_REQUEST, &query::explain(&reason)));
        }
    };
    let site = match find(body.site_id.as_deref()).await? {
        Ok(site) => site,
        Err(response) => return Ok(response),
    };

    Ok(match stats::run(&site, body).await? {
        Ok(report) => {
            let mut response = serde_json::to_value(report)?;
            response["query"] = echo;
            Json(response).into_response()
        }
        Err(message) => error(StatusCode::BAD_REQUEST, &message),
    })
}

#[laravel::query]
pub struct SiteFilter {
    site_id: Option<String>,
}

pub async fn current_visitors(Query(filter): Query<SiteFilter>, request: Request) -> laravel::Result<Response> {
    if !allowed(&request).await? {
        return Ok(error(StatusCode::UNAUTHORIZED, "The API key is missing or not valid."));
    }
    let site = match find(filter.site_id.as_deref()).await? {
        Ok(site) => site,
        Err(response) => return Ok(response),
    };

    Ok(Json(stats::current_visitors(&site).await?).into_response())
}

pub async fn allowed(request: &Request) -> laravel::Result<bool> {
    match request.bearer_token() {
        Some(token) => api_key::exists(token).await,
        None => Ok(false),
    }
}

async fn find(domain: Option<&str>) -> laravel::Result<Result<Site, Response>> {
    let Some(domain) = domain else {
        return Ok(Err(error(StatusCode::BAD_REQUEST, "The site_id is required.")));
    };

    Ok(Site::by_domain(domain)
        .await?
        .ok_or_else(|| error(StatusCode::NOT_FOUND, &format!("The site {domain} does not exist."))))
}

fn error(status: StatusCode, message: &str) -> Response {
    Json(json!({ "error": message })).with_status(status).into_response()
}
