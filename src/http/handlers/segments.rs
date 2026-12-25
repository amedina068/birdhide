use laravel::inertia;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::Value;

use crate::models::segment::Filters;
use crate::models::{Segment, Site};
use crate::stats::query::Filter;

#[laravel::input]
#[validate(authenticated)]
pub struct NewSegment {
    #[validate(required, max_length(100))]
    name: String,
    #[validate(min_items(1), max_items(50))]
    filters: Vec<Value>,
}

pub async fn store(site: Site, Valid(input): Valid<NewSegment>) -> laravel::Result<Redirect> {
    if let Some(message) = input.filters.iter().find_map(|filter| Filter::parse(filter).err()) {
        invalid!(filters => message);
    }
    let same = Segment::query()
        .filter(Segment::site_id.eq(site.id))
        .filter(Segment::name.eq(&input.name));
    if same.exists().await? {
        invalid!(name => "This segment already exists.");
    }
    create!(Segment {
        site_id: site.id,
        name: input.name,
        filters: Filters(input.filters)
    })
    .await?;
    inertia::flash("toast", "Segment saved.")?;

    Ok(Redirect::back())
}

#[laravel::input]
#[validate(authenticated)]
pub struct SegmentName {
    #[validate(required, max_length(100))]
    name: String,
}

pub async fn update(
    Params((_, id)): Params<(String, i64)>,
    site: Site,
    Valid(input): Valid<SegmentName>,
) -> laravel::Result<Redirect> {
    let same = Segment::query()
        .filter(Segment::site_id.eq(site.id))
        .filter(Segment::name.eq(&input.name))
        .filter(Segment::id.ne(id));
    if same.exists().await? {
        invalid!(name => "This segment already exists.");
    }
    let Some(mut segment) = Segment::query()
        .filter(Segment::site_id.eq(site.id))
        .filter(Segment::id.eq(id))
        .first()
        .await?
    else {
        return Err(laravel::abort(404));
    };
    update!(segment { name: input.name }).await?;
    inertia::flash("toast", "Segment renamed.")?;

    Ok(Redirect::back())
}

pub async fn destroy(Params((_, id)): Params<(String, i64)>, site: Site) -> laravel::Result<Redirect> {
    Segment::query()
        .filter(Segment::site_id.eq(site.id))
        .filter(Segment::id.eq(id))
        .delete()
        .await?;

    inertia::flash("toast", "Segment deleted.")?;

    Ok(Redirect::back())
}
