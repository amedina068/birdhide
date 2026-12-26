//! One dashboard with the sum of all the sites that the person can open.

use laravel::auth::Authenticated;
use laravel::inertia::{self, props};
use laravel::prelude::*;

use super::reports::{self, Reader};
use super::sites;
use crate::models::{Site, User};
use crate::stats;

async fn sites_of(user: &User) -> laravel::Result<Vec<Site>> {
    let sites = user.sites().await?;
    if sites.is_empty() {
        laravel::abort!(404);
    }

    Ok(sites)
}

pub async fn show(Authenticated(user): Authenticated<User>) -> laravel::Result<Response> {
    let sites = user.sites().await?;
    if sites.len() < 2 {
        return Ok(redirect!(sites::index).into_response());
    }
    let mut has_data = false;
    for site in &sites {
        has_data = has_data || stats::first_day(site).await?.is_some();
    }
    let none: [(); 0] = [];
    let domains: Vec<&String> = sites.iter().map(|site| &site.domain).collect();

    Ok(inertia::render(
        "Sites/Show",
        props! {
            // The days of each site use its own time zone. The chart needs one time zone to find the current hour.
            site => serde_json::json!({
                "domain": "All sites", "base": "/all", "timezone": sites[0].timezone, "public": false,
                "currency": sites[0].currency, "all": true,
            }),
            has_revenue => false,
            funnels => none,
            segments => none,
            notes => none,
            has_data,
            is_new => false,
            can_edit => false,
            has_searches => false,
            sites => domains,
            app_url => laravel::config().app.url.to_string(),
        },
    )
    .into_response())
}

pub async fn current(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<i64>> {
    reports::count_current(&sites_of(&user).await?).await
}

pub async fn query(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Response> {
    reports::report(sites_of(&user).await?, &request, Reader::Member).await
}

pub async fn properties(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Response> {
    reports::property_names(sites_of(&user).await?, &request, Reader::Member).await
}
