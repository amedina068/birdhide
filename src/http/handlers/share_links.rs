use laravel::inertia;
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::invalid;

use super::{reports, sites};
use crate::models::{Funnel, ShareLink, Site};

#[laravel::input]
#[validate(authenticated)]
pub struct NewLink {
    #[validate(required, max_length(100))]
    name: String,
}

pub async fn store(site: Site, Valid(input): Valid<NewLink>) -> laravel::Result<Redirect> {
    let same = ShareLink::query()
        .filter(ShareLink::site_id.eq(site.id))
        .filter(ShareLink::name.eq(&input.name));
    if same.exists().await? {
        invalid!(name => "This link already exists.");
    }
    create!(ShareLink {
        site_id: site.id,
        name: input.name,
        token: laravel::str::random(32)
    })
    .await?;
    inertia::flash("toast", "Link created.")?;

    Ok(Redirect::back())
}

pub async fn destroy(Params((_, id)): Params<(String, i64)>, site: Site) -> laravel::Result<Redirect> {
    ShareLink::query()
        .filter(ShareLink::site_id.eq(site.id))
        .filter(ShareLink::id.eq(id))
        .delete()
        .await?;
    inertia::flash("toast", "Link deleted.")?;

    Ok(Redirect::back())
}

/// The token is the permission. A person with an account also gets the page of a guest.
async fn site(token: &str) -> laravel::Result<Site> {
    ShareLink::site(token).await?.or_abort(404)
}

pub async fn show(Params(token): Params<String>) -> laravel::Result<Response> {
    let site = site(&token).await?;

    sites::dashboard(&site, None, &format!("/share/{token}")).await
}

pub async fn current(Params(token): Params<String>) -> laravel::Result<Json<i64>> {
    reports::count_current(&[site(&token).await?]).await
}

pub async fn query(Params(token): Params<String>, request: Request) -> laravel::Result<Response> {
    reports::report(vec![site(&token).await?], &request, reports::Reader::Guest).await
}

pub async fn properties(Params(token): Params<String>, request: Request) -> laravel::Result<Response> {
    reports::property_names(vec![site(&token).await?], &request, reports::Reader::Guest).await
}

pub async fn funnel(Params((token, id)): Params<(String, i64)>, request: Request) -> laravel::Result<Response> {
    let site = site(&token).await?;
    let funnel = Funnel::query()
        .filter(Funnel::site_id.eq(site.id))
        .filter(Funnel::id.eq(id))
        .first()
        .await?
        .or_abort(404)?;

    reports::funnel_steps(site, funnel, &request, reports::Reader::Guest).await
}

pub async fn journey(Params(token): Params<String>, request: Request) -> laravel::Result<Response> {
    reports::next_actions(site(&token).await?, &request, reports::Reader::Guest).await
}
