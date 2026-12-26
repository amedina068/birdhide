//! JSON for the dashboard. A guest can read only the reports of a public site.

use laravel::auth::{Auth, Authenticated};
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::models::{Funnel, Site, SitePolicy, User};
use crate::search;
use crate::stats::{self, funnel, query::Body};

/// Who reads a report. A guest gets fewer turns on the database, and only a member sees the revenue.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Reader {
    /// A person with no account, or a link that somebody shared.
    Guest,
    /// A person with an account and no access to this public site.
    Visitor,
    Member,
}

impl Reader {
    async fn of(auth: &Auth<User>, site: &Site) -> laravel::Result<Self> {
        auth.authorize(SitePolicy::view, site).await?;

        Ok(match auth.user().await? {
            Some(user) if user.has_site(site.id).await? => Self::Member,
            Some(_) => Self::Visitor,
            None => Self::Guest,
        })
    }

    async fn run<T: Send + 'static>(
        self,
        work: impl Future<Output = laravel::Result<T>> + Send + 'static,
    ) -> laravel::Result<T> {
        if self == Self::Guest {
            return stats::for_guest(work).await;
        }

        work.await
    }
}

pub async fn show(site: Site, auth: Auth<User>, request: Request) -> laravel::Result<Response> {
    let reader = Reader::of(&auth, &site).await?;

    report(vec![site], &request, reader).await
}

/// The sum of the sites, as JSON.
pub async fn report(sites: Vec<Site>, request: &Request, reader: Reader) -> laravel::Result<Response> {
    let body = match body(request) {
        Ok(body) => body,
        Err(response) => return Ok(response),
    };
    if body.wants_revenue() && reader != Reader::Member {
        return Ok(invalid(
            "Only the people with access to this site can read its revenue.",
        ));
    }

    Ok(
        match reader.run(async move { stats::run_all(&sites, body).await }).await? {
            Ok(report) => Json(report).into_response(),
            Err(message) => invalid(&message),
        },
    )
}

pub async fn current(site: Site, auth: Auth<User>) -> laravel::Result<Json<i64>> {
    auth.authorize(SitePolicy::view, &site).await?;

    count_current(&[site]).await
}

pub async fn count_current(sites: &[Site]) -> laravel::Result<Json<i64>> {
    let mut count = 0;
    for site in sites {
        count += stats::current_visitors(site).await?;
    }

    Ok(Json(count))
}

pub async fn properties(site: Site, auth: Auth<User>, request: Request) -> laravel::Result<Response> {
    let reader = Reader::of(&auth, &site).await?;

    property_names(vec![site], &request, reader).await
}

/// The names of the custom properties that the events of a query have.
pub async fn property_names(sites: Vec<Site>, request: &Request, reader: Reader) -> laravel::Result<Response> {
    let body = match body(request) {
        Ok(body) => body,
        Err(response) => return Ok(response),
    };
    let run = async move {
        let mut names: Vec<String> = Vec::new();
        for site in &sites {
            let query = match stats::prepare(site, body.clone()).await? {
                Ok(query) => query,
                Err(message) => return Ok(Err(message)),
            };
            for name in stats::property_names(site, &query).await? {
                if !names.contains(&name) {
                    names.push(name);
                }
            }
        }
        Ok(Ok(names))
    };

    Ok(match reader.run(run).await? {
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
    let reader = Reader::of(&auth, &site).await?;
    let funnel = Funnel::query()
        .filter(Funnel::site_id.eq(site.id))
        .filter(Funnel::id.eq(id))
        .first()
        .await?
        .or_abort(404)?;

    funnel_steps(site, funnel, &request, reader).await
}

pub async fn funnel_steps(site: Site, funnel: Funnel, request: &Request, reader: Reader) -> laravel::Result<Response> {
    let body = match body(request) {
        Ok(body) => body,
        Err(response) => return Ok(response),
    };
    let run = async move {
        Ok(match stats::prepare(&site, body).await? {
            Ok(query) => Ok(funnel::run(&site, &funnel, &query).await?),
            Err(message) => Err(message),
        })
    };

    Ok(match reader.run(run).await? {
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

fn body(request: &Request) -> Result<Body, Response> {
    serde_json::from_slice(request.content().map_or(&[][..], |body| body))
        .map_err(|error| invalid(&format!("The query is not valid: {error}.")))
}

fn invalid(message: &str) -> Response {
    Json(json!({ "error": message }))
        .with_status(StatusCode::BAD_REQUEST)
        .into_response()
}
