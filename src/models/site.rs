use laravel::auth::{Access, policy};
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::{Timestamp, tz::TimeZone};

use super::User;
use super::user::Role;
use crate::import::queue;
use crate::stats::sql::delete_in_steps;

#[model(route_key = "domain")]
pub struct Site {
    pub id: i64,
    pub domain: String,
    /// Nothing reads this column. SQLite cannot remove a column with a UNIQUE rule.
    pub script_id: String,
    pub timezone: String,
    pub public: bool,
    /// The addresses that get the weekly report, divided by commas.
    pub weekly_to: String,
    pub monthly_to: String,
    /// The addresses that get the traffic alerts, divided by commas.
    pub alert_to: String,
    /// The number of current visitors that starts an alert. Zero means no alert.
    pub alert_above: i64,
    /// An alert goes out if fewer visitors come in 12 hours. Zero means no alert.
    pub alert_below: i64,
    /// The addresses and networks whose events do not count, one on each line.
    pub exclude_addresses: String,
    /// The paths whose events do not count, one on each line. `*` matches any text.
    pub exclude_pages: String,
    /// The server deletes the data before this number of complete months. Zero means no limit.
    pub keep_months: i64,
    /// The reports add only the amounts in this currency. Plume does not convert money.
    pub currency: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Site {
    pub fn tz(&self) -> TimeZone {
        TimeZone::get(&self.timezone).unwrap_or(TimeZone::UTC)
    }

    pub async fn by_domain(domain: &str) -> laravel::Result<Option<Self>> {
        Self::query().filter(Self::domain.eq(domain)).first().await
    }

    /// Create a site with the default settings.
    pub async fn add(domain: &str, timezone: &str) -> laravel::Result<Self> {
        create!(Site {
            domain,
            script_id: new_script_id(),
            timezone,
            public: false,
            weekly_to: "",
            monthly_to: "",
            alert_to: "",
            alert_above: 0,
            alert_below: 0,
            exclude_addresses: "",
            exclude_pages: "",
            keep_months: 0,
            currency: "USD"
        })
        .await
    }

    /// Delete the site and all its data. One statement for a large site holds the write lock for minutes, and the
    /// events of all sites get an error after five seconds. Thus, the large tables go first, in small steps.
    pub async fn erase(self) -> laravel::Result<()> {
        queue::delete_files(&self).await?;
        for (table, key) in [
            ("events", "id"),
            ("visits", "id"),
            ("imported", "site_id, kind, day, value"),
            ("daily", "site_id, report, day, value"),
            ("monthly", "site_id, report, month, value"),
        ] {
            delete_in_steps(table, key, |sql| {
                sql.push("site_id = ").int(self.id);
            })
            .await?;
        }

        self.delete().await
    }
}

pub struct SitePolicy;

#[policy]
impl SitePolicy {
    /// A person with no access gets a `404`, so the answer does not tell that the site exists.
    pub async fn view(user: Option<&User>, site: &Site) -> laravel::Result<Access> {
        let allowed = site.public
            || match user {
                Some(user) => user.has_site(site.id).await?,
                None => false,
            };

        Ok(if allowed {
            Access::allow()
        } else {
            Access::deny_as_not_found()
        })
    }

    pub async fn update(user: &User, site: &Site) -> laravel::Result<Access> {
        Ok(if user.role == Role::Viewer || !user.has_site(site.id).await? {
            Access::deny_as_not_found()
        } else {
            Access::allow()
        })
    }
}

/// The stored form of a domain: lowercase, with no scheme, no `www.`, no port and no path.
pub fn normalize_domain(input: &str) -> String {
    let input = input.trim().to_lowercase();
    let host = input.split_once("://").map_or(input.as_str(), |(_, rest)| rest);
    let host = host.split(['/', '?', '#', ':']).next().unwrap_or_default();

    host.strip_prefix("www.").unwrap_or(host).to_owned()
}

/// A normalized domain must look like a host name, for example `example.com` or `localhost`.
pub fn is_domain(domain: &str) -> bool {
    if domain == "localhost" || domain.parse::<std::net::Ipv4Addr>().is_ok() {
        return true;
    }
    let has_name = |label: &str| label.chars().any(char::is_alphabetic);
    domain.rsplit_once('.').is_some_and(|(_, last)| has_name(last))
        && domain.split('.').all(|label| {
            !label.is_empty()
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .chars()
                    .all(|char| char.is_alphanumeric() || matches!(char, '-' | '_'))
        })
}

/// Three capital letters, as in ISO 4217.
pub fn is_currency(code: &str) -> bool {
    code.len() == 3 && code.bytes().all(|byte| byte.is_ascii_uppercase())
}

pub fn new_script_id() -> String {
    laravel::str::random(21)
}

#[factory(Site)]
pub struct SiteFactory;

impl SiteFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<Site> {
        create!(Site {
            domain: format!("{}.test", laravel::str::random(12).to_lowercase()),
            script_id: new_script_id(),
            timezone: "UTC",
            public: false,
            weekly_to: "",
            monthly_to: "",
            alert_to: "",
            alert_above: 0,
            alert_below: 0,
            exclude_addresses: "",
            exclude_pages: "",
            keep_months: 0,
            currency: "USD",
        })
    }

    pub fn public(self) -> Self {
        self.state(|site, _| site.public(true))
    }
}
