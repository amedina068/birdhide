use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::tz::TimeZone;
use laravel::validation::invalid;

use crate::models::{Funnel, Goal, Segment, Site};
use crate::reports;

pub async fn edit(site: Site) -> laravel::Result<Page> {
    let goals = Goal::query()
        .filter(Goal::site_id.eq(site.id))
        .order_by(Goal::path.asc())
        .get()
        .await?;
    let funnels = Funnel::query()
        .filter(Funnel::site_id.eq(site.id))
        .order_by(Funnel::name.asc())
        .get()
        .await?;
    let segments = Segment::query()
        .filter(Segment::site_id.eq(site.id))
        .order_by(Segment::name.asc())
        .get()
        .await?;
    let app_url = laravel::config().app.url.to_string();

    Ok(inertia::render(
        "Sites/Settings",
        props! { site, goals, funnels, segments, app_url },
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Settings {
    #[validate(required, max_length(64))]
    timezone: String,
    #[validate(required, alpha_dash, ascii, min_length(8), max_length(64))]
    script_id: String,
    public: bool,
    #[validate(max_length(1000))]
    weekly_to: Option<String>,
    #[validate(max_length(1000))]
    monthly_to: Option<String>,
    #[validate(max_length(1000))]
    alert_to: Option<String>,
    #[validate(between(0, 1_000_000))]
    #[serde(default)]
    alert_above: i64,
    #[validate(between(0, 1_000_000))]
    #[serde(default)]
    alert_below: i64,
}

pub async fn update(mut site: Site, Valid(input): Valid<Settings>) -> laravel::Result<Redirect> {
    check_timezone(&input.timezone)?;
    let Some(weekly_to) = reports::parse_recipients(input.weekly_to.as_deref().unwrap_or_default()) else {
        invalid!(weekly_to => "Enter email addresses, divided by commas.");
    };
    let Some(monthly_to) = reports::parse_recipients(input.monthly_to.as_deref().unwrap_or_default()) else {
        invalid!(monthly_to => "Enter email addresses, divided by commas.");
    };
    let Some(alert_to) = reports::parse_recipients(input.alert_to.as_deref().unwrap_or_default()) else {
        invalid!(alert_to => "Enter email addresses, divided by commas.");
    };
    let other = Site::query()
        .filter(Site::script_id.eq(&input.script_id))
        .first()
        .await?;
    if other.is_some_and(|other| other.id != site.id) {
        invalid!(script_id => "Another site uses this script ID.");
    }
    update!(site {
        timezone: input.timezone,
        script_id: input.script_id,
        public: input.public,
        weekly_to: weekly_to.join(","),
        monthly_to: monthly_to.join(","),
        alert_to: alert_to.join(","),
        alert_above: input.alert_above,
        alert_below: input.alert_below
    })
    .await?;
    inertia::flash("toast", "Settings saved.")?;

    Ok(Redirect::back())
}

pub fn check_timezone(name: &str) -> laravel::Result<()> {
    if TimeZone::get(name).is_err() {
        invalid!(timezone => "Select a time zone from the list.");
    }

    Ok(())
}
