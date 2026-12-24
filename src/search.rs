//! The search terms of a site from Google Search Console.
//!
//! The server asks Google when a person opens the list. The request has only the dates and the page of the filter. It has
//! no data of a visitor. The property of a site is the one with the same domain, so a site needs no setup.

use std::sync::Mutex;

use laravel::http::client;
use laravel::time::{Timestamp, ToSpan};
use serde::Serialize;
use serde_json::{Value, json};

use crate::google::ServiceAccount;
use crate::models::{Site, setting};
use crate::stats::query::{Dimension, Filter, Query};

const SCOPE: &str = "https://www.googleapis.com/auth/webmasters.readonly";
const API: &str = "https://www.googleapis.com/webmasters/v3/sites";
const SETTING: &str = "search_console_key";
const MAX_TERMS: usize = 1_000;

#[derive(Serialize)]
pub struct Term {
    pub text: String,
    pub clicks: i64,
    pub impressions: i64,
    /// The share of the impressions with a click, in percent.
    pub ctr: f64,
    pub position: f64,
}

/// An access token, and the properties that the service account can read.
#[derive(Clone)]
struct Access {
    email: String,
    token: String,
    properties: Vec<String>,
    until: Timestamp,
}

/// The token is a secret, so it stays in memory.
static ACCESS: Mutex<Option<Access>> = Mutex::new(None);

#[derive(Serialize)]
pub struct Account {
    email: String,
}

async fn stored_key() -> laravel::Result<Option<ServiceAccount>> {
    Ok(setting::get(SETTING)
        .await?
        .and_then(|key| ServiceAccount::parse(key.as_bytes()).ok()))
}

pub async fn is_connected() -> laravel::Result<bool> {
    Ok(stored_key().await?.is_some())
}

pub async fn account() -> laravel::Result<Option<Account>> {
    Ok(stored_key().await?.map(|key| Account {
        email: key.client_email,
    }))
}

/// Test a key and store it. Returns the domains of the sites that have a property, and of those that have none.
pub async fn connect(json: &[u8]) -> laravel::Result<Result<(Vec<String>, Vec<String>), String>> {
    let account = match ServiceAccount::parse(json) {
        Ok(account) => account,
        Err(message) => return Ok(Err(message)),
    };
    forget();
    let access = match access(&account).await? {
        Ok(access) => access,
        Err(message) => return Ok(Err(message)),
    };
    setting::set(SETTING, &String::from_utf8_lossy(json)).await?;
    let sites = Site::query().order_by(Site::domain.asc()).get().await?;

    Ok(Ok(sites
        .into_iter()
        .map(|site| site.domain)
        .partition(|domain| property(&access.properties, domain).is_some())))
}

pub async fn disconnect() -> laravel::Result<()> {
    forget();
    setting::delete(SETTING).await
}

fn forget() {
    if let Ok(mut cached) = ACCESS.lock() {
        *cached = None;
    }
}

async fn access(account: &ServiceAccount) -> laravel::Result<Result<Access, String>> {
    let now = laravel::now().timestamp();
    let cached = ACCESS.lock().ok().and_then(|cached| cached.clone());
    if let Some(cached) = cached.filter(|cached| cached.email == account.client_email && cached.until > now) {
        return Ok(Ok(cached));
    }

    let token = match account.token(SCOPE).await? {
        Ok(token) => token,
        Err(message) => return Ok(Err(message)),
    };
    let response = client::get(API).token(&token).timeout(20.seconds()).await?;
    let body: Value = response.json().unwrap_or_default();
    if response.failed() {
        return Ok(Err(rejected(&body)));
    }
    let properties = body["siteEntry"]
        .as_array()
        .map_or(&[][..], Vec::as_slice)
        .iter()
        .filter(|entry| entry["permissionLevel"] != "siteUnverifiedUser")
        .filter_map(|entry| entry["siteUrl"].as_str().map(str::to_owned))
        .collect();
    let access = Access {
        email: account.client_email.clone(),
        token,
        properties,
        until: now + 50.minutes(),
    };
    if let Ok(mut cached) = ACCESS.lock() {
        *cached = Some(access.clone());
    }

    Ok(Ok(access))
}

fn rejected(body: &Value) -> String {
    let reason = body["error"]["message"].as_str().unwrap_or("no reason");
    format!("Search Console rejected the request: {reason}")
}

/// A domain property has the data of all hosts and protocols, so it comes first.
fn property<'a>(properties: &'a [String], domain: &str) -> Option<&'a str> {
    [
        format!("sc-domain:{domain}"),
        format!("https://{domain}/"),
        format!("https://www.{domain}/"),
        format!("http://{domain}/"),
    ]
    .iter()
    .find_map(|name| properties.iter().find(|property| *property == name))
    .map(String::as_str)
}

/// The search terms with the most clicks. The inner error is a message for the user.
pub async fn terms(site: &Site, query: &Query) -> laravel::Result<Result<Vec<Term>, String>> {
    let Some(account) = stored_key().await? else {
        return Ok(Err("An administrator must connect Search Console first.".to_owned()));
    };
    let filters = match query.filters.iter().map(page_filter).collect::<Result<Vec<_>, _>>() {
        Ok(filters) => filters,
        Err(message) => return Ok(Err(message)),
    };
    let access = match access(&account).await? {
        Ok(access) => access,
        Err(message) => return Ok(Err(message)),
    };
    let Some(property) = property(&access.properties, &site.domain) else {
        return Ok(Err(format!(
            "Search Console has no property for {}. Add {} as a user of the property.",
            site.domain, account.client_email
        )));
    };

    let url = format!("{API}/{}/searchAnalytics/query", encode(property));
    let mut body = json!({
        "startDate": query.range.first.to_string(),
        "endDate": query.range.last.to_string(),
        "dimensions": ["query"],
        "rowLimit": query.limit.clamp(1, MAX_TERMS),
        "dataState": "all",
    });
    if !filters.is_empty() {
        body["dimensionFilterGroups"] = json!([{ "groupType": "and", "filters": filters }]);
    }
    let response = client::post(url)
        .token(&access.token)
        .timeout(20.seconds())
        .json(body)
        .await?;
    let body: Value = response.json().unwrap_or_default();
    if response.failed() {
        return Ok(Err(rejected(&body)));
    }

    let number = |row: &Value, name: &str| row[name].as_f64().unwrap_or(0.0);
    let tenth = |value: f64| (value * 10.0).round() / 10.0;
    Ok(Ok(body["rows"]
        .as_array()
        .map_or(&[][..], Vec::as_slice)
        .iter()
        .map(|row| Term {
            text: row["keys"][0].as_str().unwrap_or_default().to_owned(),
            clicks: number(row, "clicks") as i64,
            impressions: number(row, "impressions") as i64,
            ctr: tenth(number(row, "ctr") * 100.0),
            position: tenth(number(row, "position")),
        })
        .collect()))
}

/// Search Console knows full URLs. The expression accepts each protocol and each host of the site.
fn page_filter(filter: &Filter) -> Result<Value, String> {
    let Filter::Match {
        dimension: Dimension::Page,
        contains,
        negated,
        values,
    } = filter
    else {
        return Err(
            "Search Console knows only the filter by page. Remove the other filters to see the terms.".to_owned(),
        );
    };
    let paths: Vec<String> = values.iter().map(|value| escape(value)).collect();
    let paths = paths.join("|");
    let expression = if *contains {
        format!("^https?://[^/]+.*({paths})")
    } else {
        format!("^https?://[^/]+({paths})([?#].*)?$")
    };
    let operator = if *negated { "excludingRegex" } else { "includingRegex" };

    Ok(json!({ "dimension": "page", "operator": operator, "expression": expression }))
}

fn escape(text: &str) -> String {
    text.chars()
        .flat_map(|char| {
            let special = r"\.+*?()|[]{}^$".contains(char);
            special.then_some('\\').into_iter().chain([char])
        })
        .collect()
}

fn encode(text: &str) -> String {
    text.replace('%', "%25").replace(':', "%3A").replace('/', "%2F")
}
