//! The second step of the login, on the account page.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use laravel::auth::Authenticated;
use laravel::hash::Password;
use laravel::inertia;
use laravel::prelude::*;
use laravel::validation::invalid;
use qrcode::QrCode;
use qrcode::render::svg;
use serde_json::json;

use crate::models::User;
use crate::two_factor;

#[laravel::input]
#[validate(authenticated)]
pub struct CurrentPassword {
    #[validate(required, current_password)]
    current_password: Password,
}

/// Make a secret. The page gets it one time.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(_): Valid<CurrentPassword>,
) -> laravel::Result<Redirect> {
    if two_factor::is_on(&user).await? {
        return Ok(Redirect::back());
    }
    let secret = two_factor::start(&user).await?;
    let image = QrCode::new(two_factor::address(&user, &secret))
        .map_err(|error| laravel::Error::msg(error.to_string()))?
        .render::<svg::Color>()
        .build();
    let image = format!("data:image/svg+xml;base64,{}", STANDARD.encode(image));
    inertia::flash("two_factor", json!({ "secret": secret, "image": image }))?;

    Ok(Redirect::back())
}

#[laravel::input]
#[validate(authenticated)]
pub struct Confirmation {
    #[validate(required, max_length(20))]
    code: String,
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<Confirmation>,
) -> laravel::Result<Redirect> {
    let Some(codes) = two_factor::confirm(&user, input.code.trim()).await? else {
        invalid!(code => "This code is wrong. Wait for the next code, then try again.");
    };
    inertia::flash("recovery_codes", codes)?;

    Ok(Redirect::back())
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    Valid(_): Valid<CurrentPassword>,
) -> laravel::Result<Redirect> {
    if two_factor::is_required().await? {
        invalid!(current_password => "This server requires the two-step login.");
    }
    two_factor::stop(&user).await?;
    inertia::flash("toast", "The login has one step now.")?;

    Ok(Redirect::back())
}
