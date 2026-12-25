use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::rate_limit::Limit;

use super::sites;
use crate::models::User;

#[laravel::input]
#[validate(anyone)]
pub struct Login {
    #[validate(required, email)]
    #[transform(lowercase)]
    email: String,
    #[validate(required)]
    password: Password,
}

#[laravel::auth::page(login)]
pub async fn create() -> Page {
    inertia::render("Login", props! {})
}

pub async fn store(auth: Auth<User>, Valid(input): Valid<Login>) -> laravel::Result<Redirect> {
    auth.attempt(&input.email, &input.password)
        .remember(true)
        .throttle(Limit::per_minute(5))
        .await?;

    Ok(Redirect::intended(sites::index, ()))
}

pub async fn destroy(auth: Auth<User>) -> laravel::Result<Redirect> {
    auth.logout().await?;
    inertia::clear_history()?;

    Ok(redirect!(create))
}
