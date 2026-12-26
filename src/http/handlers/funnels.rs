use laravel::inertia;
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::funnel::{Kind, Steps};
use crate::models::{Funnel, Site};

#[laravel::input]
#[validate(authenticated)]
pub struct NewFunnel {
    #[validate(required, max_length(100))]
    name: String,
    #[validate(bail, min_items(2), max_items(8), each(required, max_length(500)))]
    steps: Vec<String>,
    kind: Option<Kind>,
}

pub async fn store(site: Site, Valid(input): Valid<NewFunnel>) -> laravel::Result<Redirect> {
    let same = Funnel::query()
        .filter(Funnel::site_id.eq(site.id))
        .filter(Funnel::name.eq(&input.name));
    if same.exists().await? {
        invalid!(name => "This funnel already exists.");
    }
    create!(Funnel {
        site_id: site.id,
        name: input.name,
        steps: Steps(input.steps),
        kind: input.kind.unwrap_or(Kind::Ordered)
    })
    .await?;

    inertia::flash("toast", "Funnel added.")?;

    Ok(Redirect::back())
}

pub async fn destroy(Params((_, id)): Params<(String, i64)>, site: Site) -> laravel::Result<Redirect> {
    Funnel::query()
        .filter(Funnel::site_id.eq(site.id))
        .filter(Funnel::id.eq(id))
        .delete()
        .await?;

    inertia::flash("toast", "Funnel deleted.")?;

    Ok(Redirect::back())
}
