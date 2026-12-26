use laravel::inertia;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::{Note, Site};

#[laravel::input]
#[validate(authenticated)]
pub struct NewNote {
    #[validate(required, max_length(10))]
    day: String,
    #[validate(required, max_length(200))]
    text: String,
}

pub async fn store(site: Site, Valid(input): Valid<NewNote>) -> laravel::Result<Redirect> {
    if let Err(message) = Note::add(&site, &input.day, &input.text).await? {
        invalid!(day => message);
    }
    inertia::flash("toast", "Note added.")?;

    Ok(Redirect::back())
}

pub async fn destroy(Params((_, id)): Params<(String, i64)>, site: Site) -> laravel::Result<Redirect> {
    Note::query()
        .filter(Note::site_id.eq(site.id))
        .filter(Note::id.eq(id))
        .delete()
        .await?;
    inertia::flash("toast", "Note deleted.")?;

    Ok(Redirect::back())
}
