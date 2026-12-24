use laravel::auth::Authenticated;
use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;

use crate::models::{User, api_key};
use crate::search;

#[derive(Serialize, db::FromRow)]
struct Key {
    name: String,
    created_at: i64,
}

/// The account page. Only an administrator gets the server settings.
pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    if !user.is_admin() {
        return Ok(inertia::render("Account", props! {}));
    }
    let keys: Vec<Key> = db::query!("SELECT name, created_at FROM api_keys ORDER BY name")
        .select_as()
        .await?;

    Ok(inertia::render(
        "Account",
        props! { keys, search => search::account().await? },
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct KeyName {
    #[validate(required, max_length(100))]
    name: String,
}

/// The plain token is in the flash data one time. After that, nobody can read it again.
pub async fn store(Valid(input): Valid<KeyName>) -> laravel::Result<Redirect> {
    let name = &input.name;
    if db::query!("SELECT 1 FROM api_keys WHERE name = {name}")
        .scalar::<i64>()
        .await?
        .is_some()
    {
        invalid!(name => "This key already exists.");
    }
    inertia::flash("token", api_key::create(name).await?)?;

    Ok(Redirect::back())
}

pub async fn destroy(Valid(input): Valid<KeyName>) -> laravel::Result<Redirect> {
    api_key::delete(&input.name).await?;

    inertia::flash("toast", "Key deleted.")?;

    Ok(Redirect::back())
}
