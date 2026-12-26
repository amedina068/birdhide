//! The link that an administrator sends to a person. It works one time, for seven days.

use laravel::auth::Auth;
use laravel::db;
use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use sha2::{Digest, Sha256};

use super::{sessions, sites};
use crate::models::User;
use crate::models::user::Role;
use crate::{sso, two_factor};

const LIFETIME: i64 = 7 * 86_400;

#[derive(db::FromRow)]
pub struct Invitation {
    id: i64,
    email: String,
    role: String,
    all_sites: bool,
    sites: String,
}

/// Store an invitation and return its link. Only the hash of the token is stored.
pub async fn invite(email: &str, role: Role, all_sites: bool, sites: &[i64]) -> laravel::Result<String> {
    let token = laravel::str::random(40);
    let hash = hash(&token);
    let role = serde_json::to_value(role)?;
    let role = role.as_str().unwrap_or_default();
    let sites = serde_json::to_string(sites)?;
    let expires_at = laravel::now().timestamp().as_second() + LIFETIME;
    db::query!(
        "INSERT INTO invitations (email, role, all_sites, sites, token_hash, expires_at)
         VALUES ({email}, {role}, {all_sites}, {sites}, {hash}, {expires_at})
         ON CONFLICT (email) DO UPDATE SET
            role = excluded.role, all_sites = excluded.all_sites, sites = excluded.sites,
            token_hash = excluded.token_hash, expires_at = excluded.expires_at"
    )
    .insert()
    .await?;

    Ok(laravel::url::to(&format!("/invitations/{token}")).to_string())
}

/// A change of the access also ends the open invitation. The old link must not give the old access back.
pub async fn revoke(email: &str) -> laravel::Result<()> {
    db::query!("DELETE FROM invitations WHERE email = {email}")
        .delete()
        .await?;

    Ok(())
}

pub async fn show(Params(token): Params<String>) -> laravel::Result<Page> {
    let email = find(&token).await?.map(|invitation| invitation.email);

    Ok(inertia::render(
        "Invitation",
        props! { token, email, providers => sso::buttons() },
    ))
}

#[laravel::input]
#[validate(anyone)]
pub struct Acceptance {
    #[validate(required, min_length(10), confirmed)]
    password: Password,
}

pub async fn accept(
    auth: Auth<User>,
    Params(token): Params<String>,
    Valid(input): Valid<Acceptance>,
) -> laravel::Result<Redirect> {
    // The page then tells that the link does not work.
    let Some(invitation) = find(&token).await? else {
        return Ok(redirect!(show, token));
    };
    let Some(user) = use_up(invitation, input.password).await? else {
        return Ok(redirect!(show, token));
    };
    // The link replaces the password only. A person with a second step logs in with both steps.
    if two_factor::is_on(&user).await? || two_factor::needs_provider(&user).await? || sso::is_required(user.role) {
        return Ok(redirect!(sessions::create));
    }
    auth.login(&user).remember(true).await?;

    Ok(redirect!(sites::index))
}

/// Give the access of the invitation to its person. Returns `None` when another request used the invitation.
pub async fn use_up(invitation: Invitation, password: Password) -> laravel::Result<Option<User>> {
    let role: Role = serde_json::from_value(invitation.role.into())?;
    let id = invitation.id;
    // The first request that deletes the row has the invitation.
    if db::query!("DELETE FROM invitations WHERE id = {id}").delete().await? == 0 {
        return Ok(None);
    }
    let email = invitation.email.as_str();
    let user = if let Some(mut user) = User::query().filter(User::email.eq(email)).first().await? {
        update!(user {
            password: password,
            role,
            all_sites: invitation.all_sites
        })
        .await?;
        user
    } else {
        create!(User {
            name: email,
            email,
            password: password,
            role,
            all_sites: invitation.all_sites
        })
        .await?
    };
    user.set_sites(&serde_json::from_str::<Vec<i64>>(&invitation.sites)?)
        .await?;

    Ok(Some(user))
}

pub async fn destroy(Params(id): Params<i64>) -> laravel::Result<Redirect> {
    db::query!("DELETE FROM invitations WHERE id = {id}").delete().await?;

    inertia::flash("toast", "Invitation canceled.")?;

    Ok(Redirect::back())
}

pub async fn find_by_email(email: &str) -> laravel::Result<Option<Invitation>> {
    let now = laravel::now().timestamp().as_second();
    let found: Vec<Invitation> = db::query!(
        "SELECT id, email, role, all_sites, sites FROM invitations WHERE email = {email} AND expires_at > {now}"
    )
    .select_as()
    .await?;

    Ok(found.into_iter().next())
}

async fn find(token: &str) -> laravel::Result<Option<Invitation>> {
    let hash = hash(token);
    let now = laravel::now().timestamp().as_second();
    let found: Vec<Invitation> = db::query!(
        "SELECT id, email, role, all_sites, sites FROM invitations WHERE token_hash = {hash} AND expires_at > {now}"
    )
    .select_as()
    .await?;

    Ok(found.into_iter().next())
}

fn hash(token: &str) -> String {
    Sha256::digest(token.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}
