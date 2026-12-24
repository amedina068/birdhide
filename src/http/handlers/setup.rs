//! The page that creates the first user. It exists only while the server has no user.

use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::model::create;
use laravel::prelude::*;
use sha2::{Digest, Sha256};

use super::sites;
use crate::models::User;
use crate::models::user::Role;

#[laravel::query]
pub struct Link {
    token: Option<String>,
}

#[laravel::input]
#[validate(anyone)]
pub struct Owner {
    #[validate(required)]
    token: String,
    #[validate(required, email, max_length(255))]
    #[transform(lowercase)]
    email: String,
    #[validate(required, min_length(10), confirmed)]
    password: Password,
}

pub async fn create(Query(link): Query<Link>) -> laravel::Result<Page> {
    let token = link.token.unwrap_or_default();
    check(&token).await?;

    Ok(inertia::render("Setup", props! { token }))
}

pub async fn store(auth: Auth<User>, Valid(input): Valid<Owner>) -> laravel::Result<Redirect> {
    check(&input.token).await?;
    let user = create!(User {
        name: input.email.as_str(),
        email: input.email.as_str(),
        password: input.password,
        role: Role::Admin,
        all_sites: false
    })
    .await?;
    auth.login(&user).remember(true).await?;

    Ok(redirect!(sites::index))
}

async fn check(token: &str) -> laravel::Result<()> {
    if is_open().await? && setup_token().is_some_and(|expected| expected == token) {
        return Ok(());
    }

    Err(laravel::abort(404))
}

pub async fn is_open() -> laravel::Result<bool> {
    Ok(User::query().first().await?.is_none())
}

/// The token comes from the application key, so each process of the server knows it and no table stores it.
fn setup_token() -> Option<String> {
    let config = laravel::config();
    let key = config.app.key.as_deref().filter(|key| !key.is_empty())?;
    let digest = Sha256::digest(format!("birdhide setup {key}"));

    Some(digest.iter().take(20).map(|byte| format!("{byte:02x}")).collect())
}

/// The address of the page, or `None` when the server has a user.
pub async fn url() -> laravel::Result<Option<String>> {
    let Some(token) = setup_token() else {
        return Ok(None);
    };

    Ok(is_open()
        .await?
        .then(|| laravel::url::to(&format!("/setup?token={token}")).to_string()))
}
