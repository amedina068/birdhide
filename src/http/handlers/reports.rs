//! JSON for the dashboard. A guest can read only the reports of a public site.

use laravel::auth::{Auth, Authenticated};
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::models::{Funnel, Site, SitePolicy, User};
use crate::search;
use crate::stats::{self, funnel, query::Body};

pub async fn show(site: Site, auth: Auth<User>, request: Request) -> laravel::Result<Response> {
    auth.authorize(SitePolicy::view, &site).await?;
    let body = match body(&request) {
        Ok(body) => body,
        Err(response) => return Ok(response),
    };

    let is_member = match auth.user().await? {
        Some(user) => user.has_site(site.id).await?,
        None => false,
    };
    if body.wants_revenue() && !is_member {
        return Ok(invalid(
            "Only the people with access to this site can read its revenue.",
        ));
    }

    let run = async move { stats::run(&site, body).await };

    Ok(match for_reader(&auth, run).await? {
        Ok(report) => Json(report).into_response(),
        Err(message) => invalid(&message),
    })
}

pub async fn current(site: Site, auth: Auth<User>) -> laravel::Result<Json<i64>> {
    auth.authorize(SitePolicy::view, &site).await?;

    Ok(Json(stats::current_visitors(&site).await?))
}

/// The names of the custom properties that the events of a query have.
pub async fn properties(site: Site, auth: Auth<User>, request: Request) -> laravel::Result<Response> {
    auth.authorize(SitePolicy::view, &site).await?;
    let body = match body(&request) {
        Ok(body) => body,
        Err(response) => return Ok(response),
    };

    let run = async move {
        Ok(match stats::prepare(&site, body).await? {
            Ok(query) => Ok(stats::property_names(&site, &query).await?),
            Err(message) => Err(message),
        })
    };

    Ok(match for_reader(&auth, run).await? {
        Ok(names) => Json(names).into_response(),
        Err(message) => invalid(&message),
    })
}

pub async fn funnel(
    Params((_, id)): Params<(String, i64)>,
    site: Site,
    auth: Auth<User>,
    request: Request,
) -> laravel::Result<Response> {
    auth.authorize(SitePolicy::view, &site).await?;
    let Some(funnel) = Funnel::query()
        .filter(Funnel::site_id.eq(site.id))
        .filter(Funnel::id.eq(id))
        .first()
        .await?
    else {
        laravel::abort!(404);
    };
    let body = match body(&request) {
        Ok(body) => body,
        Err(response) => return Ok(response),
    };

    let run = async move {
        Ok(match stats::prepare(&site, body).await? {
            Ok(query) => Ok(funnel::run(&site, &funnel, &query).await?),
            Err(message) => Err(message),
        })
    };

    Ok(match for_reader(&auth, run).await? {
        Ok(steps) => Json(steps).into_response(),
        Err(message) => invalid(&message),
    })
}

/// The search terms of Google Search Console. A guest of a public site cannot read them.
pub async fn searches(
    Authenticated(user): Authenticated<User>,
    site: Site,
    request: Request,
) -> laravel::Result<Response> {
    if !user.has_site(site.id).await? {
        laravel::abort!(404);
    }
    let body = match body(&request) {
        Ok(body) => body,
        Err(response) => return Ok(response),
    };
    let query = match stats::prepare(&site, body).await? {
        Ok(query) => query,
        Err(message) => return Ok(invalid(&message)),
    };

    Ok(match search::terms(&site, &query).await? {
        Ok(terms) => {
            let rows: Vec<Value> = terms
                .iter()
                .map(|term| {
                    json!({
                        "dimensions": [term.text],
                        "metrics": [term.clicks, term.impressions, term.position],
                    })
                })
                .collect();
            Json(json!({ "results": rows, "meta": {} })).into_response()
        }
        Err(message) => invalid(&message),
    })
}

async fn for_reader<T: Send + 'static>(
    auth: &Auth<User>,
    work: impl Future<Output = laravel::Result<T>> + Send + 'static,
) -> laravel::Result<T> {
    if auth.user().await?.is_none() {
        return stats::for_guest(work).await;
    }

    work.await
}

fn body(request: &Request) -> Result<Body, Response> {
    serde_json::from_slice(request.content().map_or(&[][..], |body| body))
        .map_err(|error| invalid(&format!("The query is not valid: {error}.")))
}

fn invalid(message: &str) -> Response {
    Json(json!({ "error": message }))
        .with_status(StatusCode::BAD_REQUEST)
        .into_response()
}
