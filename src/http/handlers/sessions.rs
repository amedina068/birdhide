use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::{ValidRequest, invalid};

use super::sites;
use crate::config::sso::Sso;
use crate::models::User;
use crate::sso;
use crate::two_factor::{self, Answer};

/// The key of the session, and the seconds that the person has for the second step.
const PENDING: &str = "login_code";
const CODE_TIME: i64 = 600;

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
    inertia::render(
        "Login",
        props! { providers => sso::buttons(), only_providers => laravel::config().section::<Sso>().only },
    )
}

pub async fn store(auth: Auth<User>, request: ValidRequest<Login>) -> laravel::Result<Redirect> {
    let session = request.request().session()?.clone();
    let attempts = format!("login:{}|{}", request.email, request.request().ip_network());
    if let Err(error) = rate_limit::attempt(&attempts, Limit::per_minute(5)).await? {
        let seconds = error.retry_after().as_secs().max(1);
        invalid!(email => format!("Too many login attempts. Try again in {seconds} seconds."));
    }
    let Some(user) = auth.validate(&request.email, &request.password).await? else {
        invalid!(email => "The email or the password is wrong.");
    };
    rate_limit::clear(&attempts).await?;

    if sso::is_required(user.role) {
        invalid!(email => "This server has no password login. Use the button of your organization.");
    }
    if user.provider.is_some() && two_factor::is_required().await? && !two_factor::is_on(&user).await? {
        invalid!(email => "Use the button of your organization. The password login needs a second step on this server.");
    }
    if two_factor::is_on(&user).await? {
        wait_for_code(&session, &user);
        return Ok(redirect!(create_code));
    }
    auth.login(&user).remember(true).await?;

    Ok(Redirect::intended(sites::index, ()))
}

/// The person did the first step in this session.
pub fn wait_for_code(session: &Session, user: &User) {
    let expires_at = laravel::now().timestamp().as_second() + CODE_TIME;
    session.put(PENDING, (user.id, expires_at));
}

/// The second step. Without a correct password in this session, the page does not open.
pub async fn create_code(session: Session) -> laravel::Result<Response> {
    if pending(&session).await?.is_none() {
        return Ok(redirect!(create).into_response());
    }

    Ok(inertia::render("LoginCode", props! {}).into_response())
}

#[laravel::input]
#[validate(anyone)]
pub struct Code {
    #[validate(required, max_length(40))]
    code: String,
}

pub async fn store_code(auth: Auth<User>, session: Session, Valid(input): Valid<Code>) -> laravel::Result<Redirect> {
    let Some(user) = pending(&session).await? else {
        return Ok(redirect!(create));
    };
    match two_factor::accept(&user, &input.code).await? {
        Answer::Accepted => {}
        Answer::Wrong => invalid!(code => "This code is wrong. A code works one time. Wait for the next code."),
        Answer::TooMany => invalid!(code => "Too many wrong codes. Use a recovery code, or try again in one hour."),
    }
    session.forget(PENDING);
    auth.login(&user).remember(true).await?;

    Ok(Redirect::intended(sites::index, ()))
}

/// The person who sent the correct password in this session.
async fn pending(session: &Session) -> laravel::Result<Option<User>> {
    let Some((id, expires_at)) = session.get::<(u64, i64)>(PENDING) else {
        return Ok(None);
    };
    if expires_at < laravel::now().timestamp().as_second() {
        return Ok(None);
    }

    User::query().filter(User::id.eq(id)).first().await
}

pub async fn destroy(auth: Auth<User>) -> laravel::Result<Redirect> {
    auth.logout().await?;
    inertia::clear_history()?;

    Ok(redirect!(create))
}
