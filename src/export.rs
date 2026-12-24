//! Writes the reports of a site to one CSV file, as sums for each day. Birdhide can import the file again.
//!
//! The file has no visitor ids. For a full copy with each event, copy the SQLite file.

use laravel::db;

use crate::import::Sums;
use crate::models::Site;
use crate::stats::query::VISIT_COLUMNS;
use crate::stats::range::{Range, Unit};
use crate::stats::{self, sql::Sql};

pub const HEADER: [&str; 14] = [
    "report",
    "day",
    "value",
    "visitors",
    "visits",
    "pageviews",
    "events",
    "started",
    "bounces",
    "duration",
    "scroll_sum",
    "scroll_n",
    "engaged",
    "engaged_n",
];

pub fn kinds() -> impl Iterator<Item = &'static str> {
    ["total", "page", "event"]
        .into_iter()
        .chain(VISIT_COLUMNS.iter().copied())
}

/// A spreadsheet runs a cell that starts with one of these characters as a formula.
fn escape(value: &str) -> String {
    if value.starts_with(['=', '+', '-', '@', '\t', '\r', '\'']) {
        format!("'{value}")
    } else {
        value.to_owned()
    }
}

pub fn unescape(value: &str) -> String {
    value.strip_prefix('\'').unwrap_or(value).to_owned()
}

pub async fn csv(site: &Site) -> laravel::Result<Vec<u8>> {
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(HEADER)?;
    let mut write = |kind: &str, day: &str, value: &str, sums: Sums| {
        let start = [kind.to_owned(), day.to_owned(), escape(value)];
        writer.write_record(start.into_iter().chain(sums.to_array().map(|sum| sum.to_string())))
    };

    let site_id = site.id;
    let imported = db::query!(
        "SELECT kind, day, value, visitors, visits, pageviews, events, started, bounces, duration, scroll_sum,
            scroll_n, engaged, engaged_n
         FROM imported WHERE site_id = {site_id} ORDER BY kind, day, value"
    )
    .select()
    .await?;
    for row in &imported {
        let (kind, day, value): (String, String, String) = (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?);
        write(&kind, &day, &value, sums(row, 3)?)?;
    }

    let today = laravel::now().timestamp().to_zoned_datetime(site.tz()).date();
    let first = stats::first_day(site).await?.unwrap_or(today).min(today);
    if let Some(range) = Range::days(first, today, &site.tz()) {
        for kind in kinds() {
            for row in &measured(site, &range, kind).select().await? {
                let day = range.label(Unit::Day, row.try_get(0)?);
                let value: String = row.try_get(1)?;
                write(kind, &day, &value, sums(row, 2)?)?;
            }
        }
    }

    writer
        .into_inner()
        .map_err(|error| laravel::Error::msg(error.to_string()))
}

fn sums(row: &db::Row, start: usize) -> laravel::Result<Sums> {
    let mut sums = [0; 11];
    for (index, sum) in sums.iter_mut().enumerate() {
        *sum = row.try_get(start + index)?;
    }

    Ok(Sums::from(sums))
}

/// The day, the value and the columns of [`Sums`], from the visits and the events of the site.
fn measured(site: &Site, range: &Range, kind: &str) -> Sql {
    let mut sql = Sql::default();
    match kind {
        "page" => {
            let (event_day, visit_day) = (
                range.bucket_sql(Unit::Day, "at"),
                range.bucket_sql(Unit::Day, "started_at"),
            );
            sql.push(&format!(
                "SELECT day, value, SUM(visitors), SUM(visits), SUM(pageviews), SUM(pageviews), SUM(started),
                    SUM(bounces), SUM(duration), SUM(scroll_sum), SUM(scroll_n), SUM(engaged), SUM(engaged_n)
                 FROM (
                    SELECT {event_day} AS day, path AS value, COUNT(DISTINCT visitor) AS visitors,
                        COUNT(DISTINCT visit_id) AS visits, COUNT(*) AS pageviews, 0 AS started, 0 AS bounces,
                        0 AS duration, SUM(ifnull(scroll, 0)) AS scroll_sum, COUNT(scroll) AS scroll_n,
                        SUM(engaged) AS engaged, COUNT(DISTINCT CASE WHEN engaged > 0 THEN visit_id END) AS engaged_n
                    FROM events WHERE name = 'pageview' AND site_id = "
            ))
            .int(site.id)
            .push(&format!(
                " GROUP BY 1, 2 UNION ALL
                    SELECT {visit_day}, entry_page, 0, 0, 0, COUNT(*), SUM(bounce), SUM(duration), 0, 0, 0, 0
                    FROM visits WHERE entry_page <> '' AND site_id = "
            ))
            .int(site.id)
            .push(" GROUP BY 1, 2)");
        }
        "event" => {
            let day = range.bucket_sql(Unit::Day, "at");
            sql.push(&format!(
                "SELECT {day}, name, COUNT(DISTINCT visitor), 0, 0, COUNT(*), 0, 0, 0, 0, 0, 0, 0
                 FROM events WHERE name <> 'pageview' AND site_id = "
            ))
            .int(site.id);
        }
        column => {
            let day = range.bucket_sql(Unit::Day, "started_at");
            let value = if column == "total" { "''" } else { column };
            sql.push(&format!(
                "SELECT {day}, {value}, COUNT(DISTINCT visitor), COUNT(*), SUM(pageviews), SUM(events), COUNT(*),
                    SUM(bounce), SUM(duration), 0, 0, 0, 0
                 FROM visits WHERE site_id = "
            ))
            .int(site.id);
        }
    }
    sql.push(" GROUP BY 1, 2 ORDER BY 1, 2");

    sql
}
