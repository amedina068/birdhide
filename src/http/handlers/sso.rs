//! The login with the provider of an organization.

use laravel::auth::Auth;
use laravel::auth::social::{self, Provider};
use laravel::inertia;
use laravel::prelude::*;

use super::{sessions, sites};
use crate::models::User;
use crate::{sso, two_factor};

pub async fn create(Params(provider): Params<Provider>) -> laravel::Result<Redirect> {
    if !sso::buttons().iter().any(|button| button.is(&provider)) {
        laravel::abort!(404);
    }
    if let Err(error) = sso::discover(&provider).await {
        tracing::error!(%error, "The addresses of the login provider did not load.");
        return refuse("The login provider does not answer. Try again later.");
    }

    social::redirect(provider)
}

pub async fn store(
    Params(provider): Params<Provider>,
    auth: Auth<User>,
    session: Session,
) -> laravel::Result<Redirect> {
    if let Err(error) = sso::discover(&provider).await {
        tracing::error!(%error, "The addresses of the login provider did not load.");
        return refuse("The login provider does not answer. Try again later.");
    }
    let profile = match social::user(provider).await {
        Ok(profile) => profile,
        Err(social::Error::Denied) => return refuse("You canceled the login."),
        Err(social::Error::InvalidState) => return refuse("The login took too long. Try again."),
        Err(error) => return Err(error.into()),
    };
    let user = match sso::person(&profile).await? {
        Ok(user) => user,
        Err(message) => return refuse(message),
    };
    if two_factor::is_on(&user).await? {
        sessions::wait_for_code(&session, &user);
        return Ok(redirect!(sessions::create_code));
    }
    // There is no remember cookie. Thus, a person who loses the account at the provider also loses this session.
    auth.login(&user).await?;

    Ok(Redirect::intended(sites::index, ()))
}

fn refuse(message: &str) -> laravel::Result<Redirect> {
    inertia::flash("refused", message)?;

    Ok(redirect!(sessions::create))
}
