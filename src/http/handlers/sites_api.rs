//! The part of the API that changes the sites. The middleware `can_manage` examined the key.

use laravel::http::Request;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::task;
use laravel::time::tz::TimeZone;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use super::invitations;
use super::stats_api::{error, find, scope};
use crate::models::api_key::Scope;
use crate::models::note::MAX_TEXT;
use crate::models::site::{is_currency, is_domain, normalize_domain};
use crate::models::user::Role;
use crate::models::{Funnel, Goal, Note, Site, User};

const MAX_EMAIL: usize = 255;

/// The fields of a body. An unknown field is an error, so a wrong name does not change a site silently.
fn read<T: DeserializeOwned>(request: &Request) -> Result<T, Response> {
    serde_json::from_slice(request.content().map_or(&[][..], |body| body)).map_err(|reason| {
        let reason = reason.to_string();
        let reason = reason.split(" at line ").next().unwrap_or_default();
        refuse(&format!("The body is not valid: {reason}."))
    })
}

fn refuse(message: &str) -> Response {
    error(StatusCode::BAD_REQUEST, message)
}

fn conflict(message: &str) -> Response {
    error(StatusCode::CONFLICT, message)
}

async fn site(request: &Request, domain: &str) -> laravel::Result<Result<Site, Response>> {
    match scope(request).await? {
        Some(scope) => find(scope, Some(domain)).await,
        None => Ok(Err(error(StatusCode::UNAUTHORIZED, "The API key is not valid."))),
    }
}

async fn describe(site: &Site) -> laravel::Result<Value> {
    let goals = Goal::query().filter(Goal::site_id.eq(site.id)).get().await?;
    let goals: Vec<Value> = goals.iter().map(describe_goal).collect();
    let funnels = Funnel::query().filter(Funnel::site_id.eq(site.id)).get().await?;
    let funnels: Vec<Value> = funnels
        .iter()
        .map(|funnel| json!({ "id": funnel.id, "name": funnel.name, "steps": funnel.steps.0, "kind": funnel.kind }))
        .collect();

    Ok(json!({
        "domain": site.domain,
        "timezone": site.timezone,
        "public": site.public,
        "currency": site.currency,
        "keep_months": site.keep_months,
        "goals": goals,
        "funnels": funnels,
    }))
}

fn describe_goal(goal: &Goal) -> Value {
    json!({ "id": goal.id, "path": goal.path })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NewSite {
    domain: String,
    timezone: Option<String>,
}

pub async fn store(request: Request) -> laravel::Result<Response> {
    if scope(&request).await? != Some(Scope::AllSites) {
        return Ok(error(StatusCode::FORBIDDEN, "A key of one site cannot add a site."));
    }
    let input: NewSite = match read(&request) {
        Ok(input) => input,
        Err(response) => return Ok(response),
    };
    let domain = normalize_domain(&input.domain);
    let timezone = input.timezone.unwrap_or_else(|| "UTC".to_owned());
    if domain.len() > 253 || !is_domain(&domain) {
        return Ok(refuse("The domain is not valid. Use a domain like example.com."));
    }
    if TimeZone::get(&timezone).is_err() {
        return Ok(refuse(&format!("The time zone {timezone} does not exist.")));
    }
    if Site::by_domain(&domain).await?.is_some() {
        return Ok(conflict(&format!("The site {domain} already exists.")));
    }
    let site = Site::add(&domain, &timezone).await?;

    Ok(Json(describe(&site).await?)
        .with_status(StatusCode::CREATED)
        .into_response())
}

pub async fn show(Params(domain): Params<String>, request: Request) -> laravel::Result<Response> {
    Ok(match site(&request, &domain).await? {
        Ok(site) => Json(describe(&site).await?).into_response(),
        Err(response) => response,
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Change {
    timezone: Option<String>,
    public: Option<bool>,
    currency: Option<String>,
}

pub async fn update(Params(domain): Params<String>, request: Request) -> laravel::Result<Response> {
    let mut site = match site(&request, &domain).await? {
        Ok(site) => site,
        Err(response) => return Ok(response),
    };
    let input: Change = match read(&request) {
        Ok(input) => input,
        Err(response) => return Ok(response),
    };
    let timezone = input.timezone.unwrap_or_else(|| site.timezone.clone());
    if TimeZone::get(&timezone).is_err() {
        return Ok(refuse(&format!("The time zone {timezone} does not exist.")));
    }
    let public = input.public.unwrap_or(site.public);
    let currency = input.currency.unwrap_or_else(|| site.currency.clone());
    if !is_currency(&currency) {
        return Ok(refuse("The currency must have three capital letters, for example USD."));
    }
    update!(site {
        timezone,
        public,
        currency
    })
    .await?;

    Ok(Json(describe(&site).await?).into_response())
}

/// The deletion of a large site needs minutes, so it continues after the answer.
pub async fn destroy(Params(domain): Params<String>, request: Request) -> laravel::Result<Response> {
    if scope(&request).await? != Some(Scope::AllSites) {
        return Ok(error(StatusCode::FORBIDDEN, "A key of one site cannot delete a site."));
    }
    let site = match site(&request, &domain).await? {
        Ok(site) => site,
        Err(response) => return Ok(response),
    };
    task::background(async move { site.erase().await })?;

    Ok(StatusCode::ACCEPTED.into_response())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NewGoal {
    path: String,
}

pub async fn store_goal(Params(domain): Params<String>, request: Request) -> laravel::Result<Response> {
    let site = match site(&request, &domain).await? {
        Ok(site) => site,
        Err(response) => return Ok(response),
    };
    let NewGoal { path } = match read(&request) {
        Ok(input) => input,
        Err(response) => return Ok(response),
    };
    if !path.starts_with('/') || path.chars().count() > 500 {
        return Ok(refuse("The path must start with / and can have 500 characters."));
    }
    let same = Goal::query()
        .filter(Goal::site_id.eq(site.id))
        .filter(Goal::path.eq(&path));
    if same.exists().await? {
        return Ok(conflict("This goal already exists."));
    }
    let goal = create!(Goal { site_id: site.id, path }).await?;

    Ok(Json(describe_goal(&goal))
        .with_status(StatusCode::CREATED)
        .into_response())
}

pub async fn destroy_goal(Params((domain, id)): Params<(String, i64)>, request: Request) -> laravel::Result<Response> {
    let site = match site(&request, &domain).await? {
        Ok(site) => site,
        Err(response) => return Ok(response),
    };
    let deleted = Goal::query()
        .filter(Goal::site_id.eq(site.id))
        .filter(Goal::id.eq(id))
        .delete()
        .await?;

    Ok(if deleted == 0 {
        error(StatusCode::NOT_FOUND, "This goal does not exist.")
    } else {
        StatusCode::NO_CONTENT.into_response()
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NewNote {
    /// The default is the current day of the site.
    day: Option<String>,
    text: String,
}

pub async fn store_note(Params(domain): Params<String>, request: Request) -> laravel::Result<Response> {
    let site = match site(&request, &domain).await? {
        Ok(site) => site,
        Err(response) => return Ok(response),
    };
    let input: NewNote = match read(&request) {
        Ok(input) => input,
        Err(response) => return Ok(response),
    };
    if input.text.trim().is_empty() || input.text.chars().count() > MAX_TEXT {
        return Ok(refuse(&format!("The text must have 1 to {MAX_TEXT} characters.")));
    }
    let today = laravel::now().timestamp().to_zoned_datetime(site.tz()).date();
    let day = input.day.unwrap_or_else(|| today.to_string());

    Ok(match Note::add(&site, &day, &input.text).await? {
        Ok(note) => Json(json!({ "id": note.id, "day": note.day, "text": note.text }))
            .with_status(StatusCode::CREATED)
            .into_response(),
        Err(message) => refuse(message),
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NewPerson {
    email: String,
    role: Role,
}

/// A key cannot invite an administrator, and it cannot change a person with an account.
pub async fn invite(Params(domain): Params<String>, request: Request) -> laravel::Result<Response> {
    let site = match site(&request, &domain).await? {
        Ok(site) => site,
        Err(response) => return Ok(response),
    };
    let input: NewPerson = match read(&request) {
        Ok(input) => input,
        Err(response) => return Ok(response),
    };
    let email = input.email.trim().to_lowercase();
    if crate::reports::parse_recipients(&email).is_none_or(|list| list.len() != 1) || email.len() > MAX_EMAIL {
        return Ok(refuse("The email is not valid."));
    }
    if input.role == Role::Admin {
        return Ok(refuse("The role must be viewer or editor."));
    }
    if User::query().filter(User::email.eq(&email)).exists().await? {
        return Ok(conflict(
            "This person has an account. Change the access on the People page.",
        ));
    }
    if invitations::find_by_email(&email).await?.is_some() {
        return Ok(conflict(
            "This person has an open invitation. Cancel it on the People page first.",
        ));
    }
    let link = invitations::invite(&email, input.role, false, &[site.id]).await?;

    Ok(Json(json!({ "email": email, "link": link }))
        .with_status(StatusCode::CREATED)
        .into_response())
}
