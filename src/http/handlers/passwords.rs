use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::inertia;
use laravel::prelude::*;

use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct NewPassword {
    #[validate(required, current_password)]
    current_password: Password,
    #[validate(required, min_length(10))]
    password: Password,
    #[validate(required, same(password).message("Write the same password two times."))]
    password_confirmation: Password,
}

/// The change ends the sessions of the other devices.
pub async fn update(auth: Auth<User>, Valid(input): Valid<NewPassword>) -> laravel::Result<Redirect> {
    auth.update_password(&input.password).await?;
    inertia::flash("toast", "Password changed.")?;

    Ok(Redirect::back())
}
