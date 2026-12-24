//! The connection of the server with Google Search Console.

use laravel::http::UploadedFile;
use laravel::inertia;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::search;

#[laravel::input]
#[validate(authenticated)]
pub struct Connection {
    /// The JSON key of a service account.
    #[validate(required, extensions("json"), max_kilobytes(64))]
    key: UploadedFile,
}

pub async fn store(Valid(input): Valid<Connection>) -> laravel::Result<Redirect> {
    let (found, missing) = match search::connect(&input.key.bytes().await?).await? {
        Ok(domains) => domains,
        Err(message) => invalid!(key => message),
    };
    let total = found.len() + missing.len();
    let mut message = format!("Search Console has {} of {total} sites.", found.len());
    if !missing.is_empty() {
        message = format!("{message} No property: {}.", missing.join(", "));
    }
    inertia::flash("toast", message)?;

    Ok(Redirect::back())
}

pub async fn destroy() -> laravel::Result<Redirect> {
    search::disconnect().await?;
    inertia::flash("toast", "Search Console disconnected.")?;

    Ok(Redirect::back())
}
