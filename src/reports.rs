//! Weekly and monthly reports by email. The server sends them, so no cron job is necessary.

use laravel::db;
use laravel::mail::{self, Mailable};
use laravel::time::ToSpan;
use laravel::time::civil::{Date, Weekday};
use serde::Serialize;
use serde_json::{Value, json};

use crate::models::Site;
use crate::stats;

/// The local hour of the site from which a report can go out.
const SEND_HOUR: i8 = 8;

#[derive(Mailable)]
#[mail(subject = "{title}: {domain}")]
pub struct TrafficReport {
    pub title: String,
    pub domain: String,
    pub dates: String,
    pub totals: Vec<Total>,
    pub lists: Vec<List>,
    pub url: String,
}

#[derive(Mailable)]
#[mail(subject = "Test email from Plume")]
pub struct TestMail {
    pub url: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Total {
    pub name: &'static str,
    pub value: String,
    pub change: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct List {
    pub name: &'static str,
    pub rows: Vec<(String, i64)>,
}

/// Split a list of addresses. Returns `None` if one address is not valid.
pub fn parse_recipients(text: &str) -> Option<Vec<String>> {
    text.split([',', ' ', '\n'])
        .map(str::trim)
        .filter(|address| !address.is_empty())
        .map(|address| {
            let (name, host) = address.split_once('@')?;
            let valid = !name.is_empty() && host.contains('.') && !address.contains(['<', '>', '"']);
            valid.then(|| address.to_lowercase())
        })
        .collect()
}

/// Send each report of today that did not go out yet. The table `sent_reports` prevents a second copy.
pub async fn send_due() -> laravel::Result<()> {
    let sites = Site::query().get().await?;
    for site in sites {
        let now = laravel::now().timestamp().to_zoned_datetime(site.tz());
        if now.hour() < SEND_HOUR {
            continue;
        }
        let today = now.date();
        let yesterday = today.yesterday()?;
        if today.weekday() == Weekday::Monday {
            let first = today.checked_sub(7.days())?;
            send(&site, "Weekly report", &site.weekly_to, first, yesterday).await?;
        }
        if today.day() == 1 {
            let first = yesterday.first_of_month();
            send(&site, "Monthly report", &site.monthly_to, first, yesterday).await?;
        }
    }

    Ok(())
}

async fn send(site: &Site, title: &str, recipients: &str, first: Date, last: Date) -> laravel::Result<()> {
    let period = format!("{first}/{last}");
    let site_id = site.id;
    for email in parse_recipients(recipients).unwrap_or_default() {
        let sent = db::query!(
            "SELECT 1 FROM sent_reports WHERE site_id = {site_id} AND period = {period} AND email = {email}"
        )
        .scalar::<i64>()
        .await?;
        if sent.is_some() {
            continue;
        }
        // An error for one address must not stop the other reports. The next tick tries again.
        if let Err(error) = mail::to(email.as_str())
            .send(build(site, title, first, last).await?)
            .await
        {
            tracing::error!(site = %site.domain, %error, "The email report did not go out.");
            continue;
        }
        db::query!("INSERT INTO sent_reports (site_id, period, email) VALUES ({site_id}, {period}, {email})")
            .insert()
            .await?;
    }

    Ok(())
}

async fn build(site: &Site, title: &str, first: Date, last: Date) -> laravel::Result<TrafficReport> {
    let range = json!([first.to_string(), last.to_string()]);
    let totals = run(
        site,
        json!({
            "metrics": ["visitors", "pageviews", "bounce_rate"],
            "period": range,
            "compare": "previous_period",
        }),
    )
    .await?;
    let numbers = |report: Option<&stats::Report>| -> Vec<Option<f64>> {
        report
            .and_then(|report| report.results.first())
            .map(|row| row.metrics.iter().map(Value::as_f64).collect())
            .unwrap_or_default()
    };
    let (now, before) = (numbers(Some(&totals)), numbers(totals.comparison.as_deref()));
    let totals = ["Unique visitors", "Page views", "Bounce rate"]
        .into_iter()
        .enumerate()
        .map(|(index, name)| {
            let value = now.get(index).copied().flatten();
            let old = before.get(index).copied().flatten();
            total(name, value, old, name == "Bounce rate")
        })
        .collect();

    let mut lists = Vec::new();
    for (name, dimension) in [("Top sources", "source"), ("Top pages", "page")] {
        let report = run(
            site,
            json!({
                "metrics": ["visitors"],
                "period": range,
                "by": [dimension],
                "limit": 5,
            }),
        )
        .await?;
        let rows = report
            .results
            .into_iter()
            .map(|row| {
                let visitors = row.metrics.first().and_then(Value::as_i64).unwrap_or(0);
                // A visitor can write each text here. A short text has no space for a false message.
                (row.dimensions.concat().chars().take(60).collect(), visitors)
            })
            .collect();
        lists.push(List { name, rows });
    }

    let app_url = laravel::config().app.url.to_string();
    Ok(TrafficReport {
        title: title.to_owned(),
        domain: site.domain.clone(),
        dates: format!("{} – {}", first.strftime("%b %-d"), last.strftime("%b %-d, %Y")),
        totals,
        lists,
        url: format!(
            "{}/sites/{}?period=custom&from={first}&to={last}",
            app_url.trim_end_matches('/'),
            site.domain
        ),
    })
}

async fn run(site: &Site, body: Value) -> laravel::Result<stats::Report> {
    stats::run(site, serde_json::from_value(body)?)
        .await?
        .map_err(laravel::Error::msg)
}

fn total(name: &'static str, now: Option<f64>, before: Option<f64>, rate: bool) -> Total {
    let unit = if rate { "%" } else { "" };
    let value = now.map_or_else(|| "–".to_owned(), |now| format!("{now}{unit}"));
    let change = match (now, before) {
        (Some(now), Some(before)) if rate => format!("{:+.0} points", now - before),
        (Some(now), Some(before)) if before > 0.0 => format!("{:+.0}%", (now - before) / before * 100.0),
        _ => String::new(),
    };

    Total { name, value, change }
}
