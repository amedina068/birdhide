use laravel::inertia;
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::{Goal, Site};

#[laravel::input]
#[validate(authenticated)]
pub struct NewGoal {
    #[validate(required, max_length(500), starts_with("/").message("Start the path with a slash, for example /thanks."))]
    path: String,
}

pub async fn store(site: Site, Valid(input): Valid<NewGoal>) -> laravel::Result<Redirect> {
    let same = Goal::query()
        .filter(Goal::site_id.eq(site.id))
        .filter(Goal::path.eq(&input.path));
    if same.exists().await? {
        invalid!(path => "This goal already exists.");
    }
    create!(Goal {
        site_id: site.id,
        path: input.path
    })
    .await?;

    inertia::flash("toast", "Goal added.")?;

    Ok(Redirect::back())
}

pub async fn destroy(Params((_, id)): Params<(String, i64)>, site: Site) -> laravel::Result<Redirect> {
    Goal::query()
        .filter(Goal::site_id.eq(site.id))
        .filter(Goal::id.eq(id))
        .delete()
        .await?;

    inertia::flash("toast", "Goal deleted.")?;

    Ok(Redirect::back())
}
