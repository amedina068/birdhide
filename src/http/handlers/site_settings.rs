use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::tz::TimeZone;
use laravel::validation::invalid;

use crate::ingest::exclude;
use crate::models::site::is_currency;
use crate::models::{Funnel, Goal, Segment, ShareLink, Site};
use crate::reports;

pub async fn edit(site: Site, request: Request) -> laravel::Result<Page> {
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
    let links = ShareLink::query()
        .filter(ShareLink::site_id.eq(site.id))
        .order_by(ShareLink::name.asc())
        .get()
        .await?;
    let config = laravel::config();
    let app_url = config.app.url.to_string();
    let sends_email = config.mail.default != "log";
    // The form can add this address to the list. Plume does not store it.
    let my_address = request.ip_network();

    Ok(inertia::render(
        "Sites/Settings",
        props! { site, goals, funnels, segments, links, app_url, sends_email, my_address },
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Settings {
    #[validate(required, max_length(64))]
    timezone: String,
    public: bool,
    #[validate(max_length(1000))]
    weekly_to: Option<String>,
    #[validate(max_length(1000))]
    monthly_to: Option<String>,
    #[validate(max_length(1000))]
    alert_to: Option<String>,
    #[validate(between(0, 1_000_000).message("Enter a number from 0 to 1,000,000."))]
    #[serde(default)]
    alert_above: i64,
    #[validate(between(0, 1_000_000).message("Enter a number from 0 to 1,000,000."))]
    #[serde(default)]
    alert_below: i64,
    #[validate(max_length(5000))]
    exclude_addresses: Option<String>,
    #[validate(max_length(5000))]
    exclude_pages: Option<String>,
    #[validate(between(0, 120))]
    #[serde(default)]
    keep_months: i64,
    #[validate(max_length(3))]
    currency: Option<String>,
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
    let exclude_addresses = match exclude::parse_addresses(input.exclude_addresses.as_deref().unwrap_or_default()) {
        Ok(list) => list,
        Err(item) => invalid!(exclude_addresses => format!("{item} is not an address, for example 203.0.113.5.")),
    };
    let exclude_pages = match exclude::parse_pages(input.exclude_pages.as_deref().unwrap_or_default()) {
        Ok(list) => list,
        Err(item) => invalid!(exclude_pages => format!("{item} is not a page. A page starts with /.")),
    };
    let currency = input
        .currency
        .map_or_else(|| site.currency.clone(), |code| code.trim().to_uppercase());
    if !is_currency(&currency) {
        invalid!(currency => "Enter the three letters of a currency, for example USD.");
    }
    update!(site {
        timezone: input.timezone,
        public: input.public,
        weekly_to: weekly_to.join(","),
        monthly_to: monthly_to.join(","),
        alert_to: alert_to.join(","),
        alert_above: input.alert_above,
        alert_below: input.alert_below,
        exclude_addresses,
        exclude_pages,
        keep_months: input.keep_months,
        currency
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
