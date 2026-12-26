use std::collections::HashMap;

use laravel::auth::{Auth, Authenticated};
use laravel::db;
use laravel::inertia::{self, props};
use laravel::prelude::*;
use laravel::task;
use laravel::time::ToSpan;
use laravel::validation::invalid;
use serde::Serialize;
use tokio::sync::oneshot;

use super::{sessions, site_settings};
use crate::models::site::{is_domain, normalize_domain};
use crate::models::{Funnel, Note, Segment, Site, SitePolicy, User};
use crate::{search, stats};

#[derive(Serialize)]
struct Card {
    domain: String,
    public: bool,
    visitors: i64,
    /// Visitors for each of the last 24 hours, oldest first.
    hours: Vec<i64>,
}

#[derive(db::FromRow)]
struct Hour {
    site_id: i64,
    age: i64,
    visitors: i64,
}

#[laravel::auth::page(home)]
pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<impl IntoResponse> {
    let now = laravel::now().timestamp().as_second();
    let since = now - 86_400;
    // The list of the sites lets SQLite use the index. Without it, these statements read each visit.
    let hours: Vec<Hour> = db::query!(
        "SELECT site_id, ({now} - started_at) / 3600 AS age, COUNT(DISTINCT visitor) AS visitors
         FROM visits WHERE site_id IN (SELECT id FROM sites) AND started_at > {since} GROUP BY 1, 2"
    )
    .select_as()
    .await?;
    // A visitor can be active in more than one hour, so the sum of the hours is not the total.
    let totals: HashMap<i64, i64> = db::query!(
        "SELECT site_id, COUNT(DISTINCT visitor) FROM visits
         WHERE site_id IN (SELECT id FROM sites) AND started_at > {since} GROUP BY 1"
    )
    .select_as::<(i64, i64)>()
    .await?
    .into_iter()
    .collect();

    let sites: Vec<Card> = user
        .sites()
        .await?
        .into_iter()
        .map(|site| {
            let mut series = vec![0; 24];
            for hour in hours.iter().filter(|hour| hour.site_id == site.id) {
                if let Some(slot) = usize::try_from(23 - hour.age)
                    .ok()
                    .and_then(|index| series.get_mut(index))
                {
                    *slot = hour.visitors;
                }
            }
            Card {
                domain: site.domain,
                public: site.public,
                visitors: totals.get(&site.id).copied().unwrap_or(0),
                hours: series,
            }
        })
        .collect();

    Ok(inertia::render("Sites/Index", props! { sites }))
}

async fn domains(user: &User) -> laravel::Result<Vec<String>> {
    Ok(user.sites().await?.into_iter().map(|site| site.domain).collect())
}

/// The domains for the command menu.
pub async fn names(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<Vec<String>>> {
    Ok(Json(domains(&user).await?))
}

#[laravel::input]
#[validate(authenticated)]
pub struct NewSite {
    #[validate(required, max_length(253))]
    domain: String,
    #[validate(required, max_length(64))]
    timezone: String,
}

pub async fn store(Valid(input): Valid<NewSite>) -> laravel::Result<Redirect> {
    let domain = normalize_domain(&input.domain);
    if !is_domain(&domain) {
        invalid!(domain => "Enter a domain, for example example.com.");
    }
    if Site::by_domain(&domain).await?.is_some() {
        invalid!(domain => "This site already exists.");
    }
    site_settings::check_timezone(&input.timezone)?;
    let site = Site::add(&domain, &input.timezone).await?;

    Ok(redirect!(show, &site))
}

pub async fn show(Params(domain): Params<String>, auth: Auth<User>) -> laravel::Result<Response> {
    let user = auth.user().await?;
    let site = Site::by_domain(&domain).await?;
    // The answer for a guest is the same for a private site and for an unknown site.
    if user.is_none() && !site.as_ref().is_some_and(|site| site.public) {
        return Ok(redirect!(sessions::create).into_response());
    }
    let site = site.or_abort(404)?;
    auth.authorize(SitePolicy::view, &site).await?;

    dashboard(&site, user, &format!("/sites/{}", site.domain)).await
}

/// The page of a site. `base` is the address of its reports.
pub async fn dashboard(site: &Site, user: Option<User>, base: &str) -> laravel::Result<Response> {
    let sites = match &user {
        Some(user) => domains(user).await?,
        None => Vec::new(),
    };
    let app_url = laravel::config().app.url.to_string();
    let is_member = match &user {
        Some(user) => user.has_site(site.id).await?,
        None => false,
    };
    let (can_edit, has_searches) = match user {
        Some(user) => (
            user.can(SitePolicy::update, site).await?,
            is_member && search::is_connected().await?,
        ),
        None => (false, false),
    };
    let funnels: Vec<serde_json::Value> = Funnel::query()
        .filter(Funnel::site_id.eq(site.id))
        .order_by(Funnel::name.asc())
        .get()
        .await?
        .into_iter()
        .map(|funnel| serde_json::json!({ "id": funnel.id, "name": funnel.name, "kind": funnel.kind }))
        .collect();
    // The name or the filter of a segment can have the name of a customer. The guests of a public site do not get it.
    let segments: Vec<serde_json::Value> = Segment::query()
        .filter(Segment::site_id.eq(site.id))
        .order_by(Segment::name.asc())
        .get()
        .await?
        .into_iter()
        .filter(|_| is_member)
        .map(|segment| serde_json::json!({ "id": segment.id, "name": segment.name, "filters": segment.filters }))
        .collect();
    let notes = if is_member { Note::of(site).await? } else { Vec::new() };
    let first_day = stats::first_day(site).await?;
    let has_data = first_day.is_some();
    let has_revenue = is_member && stats::has_revenue(site).await?;
    let today = laravel::now().timestamp().to_zoned_datetime(site.tz()).date();
    let is_new = first_day.is_some_and(|day| day >= today);

    Ok(inertia::render(
        "Sites/Show",
        props! {
            site => serde_json::json!({ "domain": site.domain, "base": base, "timezone": site.timezone, "public": site.public, "currency": site.currency }),
            has_revenue,
            funnels,
            segments,
            notes,
            has_data,
            is_new,
            can_edit,
            has_searches,
            sites,
            app_url,
        },
    )
    .into_response())
}

pub async fn destroy(site: Site) -> laravel::Result<Redirect> {
    let (sender, done) = oneshot::channel();
    task::background(async move {
        site.erase().await?;
        // A handler that does not wait anymore is not an error.
        let _ = sender.send(());
        Ok(())
    })?;
    // The deletion of a large site needs minutes.
    let message = match task::timeout(2.seconds(), done).await {
        Ok(result) => {
            result?;
            "Site deleted."
        }
        Err(_) => "The server deletes the site in the background. A large site needs some minutes.",
    };
    inertia::flash("toast", message)?;

    Ok(redirect!(index))
}
