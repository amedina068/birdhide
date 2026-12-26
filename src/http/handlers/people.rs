//! The people of the server and their access. Only an administrator gets here.

use laravel::auth::Authenticated;
use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;

use super::invitations;
use crate::models::user::Role;
use crate::models::{Site, User};
use crate::two_factor;

#[derive(Serialize)]
struct Person {
    id: u64,
    email: String,
    role: Role,
    all_sites: bool,
    sites: Vec<i64>,
    /// The login provider of the person, or `None` for a password.
    provider: Option<String>,
    two_factor: bool,
}

#[derive(Serialize)]
struct SiteName {
    id: i64,
    domain: String,
}

#[derive(Serialize, db::FromRow)]
struct Invited {
    id: i64,
    email: String,
    role: String,
    all_sites: bool,
    /// A JSON list of IDs.
    sites: String,
    expires_at: i64,
}

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let mut people = Vec::new();
    for person in User::query().order_by(User::email.asc()).get().await? {
        people.push(Person {
            sites: person.site_ids().await?.unwrap_or_default(),
            two_factor: two_factor::is_on(&person).await?,
            id: person.id,
            email: person.email,
            role: person.role,
            all_sites: person.all_sites,
            provider: person.provider,
        });
    }
    let sites: Vec<SiteName> = Site::query()
        .order_by(Site::domain.asc())
        .get()
        .await?
        .into_iter()
        .map(|site| SiteName {
            id: site.id,
            domain: site.domain,
        })
        .collect();
    let now = laravel::now().timestamp().as_second();
    let invited: Vec<Invited> = db::query!(
        "SELECT id, email, role, all_sites, sites, expires_at FROM invitations WHERE expires_at > {now} ORDER BY email"
    )
    .select_as()
    .await?;

    Ok(inertia::render(
        "People",
        props! {
            people,
            sites,
            invited,
            me => user.id,
            two_factor => two_factor::is_on(&user).await?,
            two_factor_required => two_factor::is_required().await?,
        },
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct NewPerson {
    #[validate(required, email, max_length(255))]
    #[transform(lowercase)]
    email: String,
    role: Role,
    #[serde(default)]
    all_sites: bool,
    #[serde(default)]
    sites: Vec<i64>,
}

/// Create an invitation. For a person with an account, the link sets a new password.
pub async fn store(
    Authenticated(me): Authenticated<User>,
    Valid(input): Valid<NewPerson>,
) -> laravel::Result<Redirect> {
    if input.email == me.email {
        invalid!(email => "You cannot invite yourself. Change your password on the account page.");
    }
    check_sites(input.role, input.all_sites, &input.sites).await?;
    let link = match User::query().filter(User::email.eq(&input.email)).first().await? {
        // The link of a person with an account sets a new password. It must not change the access silently.
        Some(person) => {
            inertia::flash("known", true)?;
            let sites = person.site_ids().await?.unwrap_or_default();
            invitations::invite(&person.email, person.role, person.all_sites, &sites).await?
        }
        None => invitations::invite(&input.email, input.role, input.all_sites, &input.sites).await?,
    };
    inertia::flash("link", link)?;

    Ok(Redirect::back())
}

#[laravel::input]
#[validate(authenticated)]
pub struct Security {
    required: bool,
}

/// Each person must use the two-step login, or not.
pub async fn secure(
    Authenticated(me): Authenticated<User>,
    Valid(input): Valid<Security>,
) -> laravel::Result<Redirect> {
    if input.required && me.provider.is_none() && !two_factor::is_on(&me).await? {
        invalid!(required => "Turn on your own two-step login first, on the account page.");
    }
    two_factor::set_required(input.required).await?;
    let message = if input.required {
        "Each person must use the two-step login now."
    } else {
        "The two-step login is optional now."
    };
    inertia::flash("toast", message)?;

    Ok(Redirect::back())
}

#[laravel::input]
#[validate(authenticated)]
pub struct AccessChange {
    role: Role,
    #[serde(default)]
    all_sites: bool,
    #[serde(default)]
    sites: Vec<i64>,
}

/// Nobody can change or delete their own access, so the server always has an administrator.
pub async fn update(
    Authenticated(me): Authenticated<User>,
    Params(id): Params<u64>,
    Valid(input): Valid<AccessChange>,
) -> laravel::Result<Redirect> {
    let mut person = other(&me, id).await?;
    check_sites(input.role, input.all_sites, &input.sites).await?;
    update!(person {
        role: input.role,
        all_sites: input.all_sites
    })
    .await?;
    person.set_sites(&input.sites).await?;
    invitations::revoke(&person.email).await?;
    inertia::flash("toast", "Access changed.")?;

    Ok(Redirect::back())
}

pub async fn destroy(Authenticated(me): Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Redirect> {
    let person = other(&me, id).await?;
    invitations::revoke(&person.email).await?;
    person.delete().await?;
    inertia::flash("toast", "Person deleted.")?;

    Ok(Redirect::back())
}

/// Another administrator can delete a site while the form is open.
async fn check_sites(role: Role, all_sites: bool, ids: &[i64]) -> laravel::Result<()> {
    if role == Role::Admin || all_sites {
        return Ok(());
    }
    if ids.is_empty() {
        invalid!(sites => "Select one site or more.");
    }
    let known = Site::query().get().await?;
    if !ids.iter().all(|id| known.iter().any(|site| site.id == *id)) {
        invalid!(sites => "One of these sites does not exist anymore. Reload the page.");
    }

    Ok(())
}

async fn other(me: &User, id: u64) -> laravel::Result<User> {
    if me.id == id {
        laravel::abort!(403);
    }

    User::find_or_fail(id).await
}
