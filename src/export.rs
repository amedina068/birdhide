//! Writes the reports of a site to one CSV file, as sums for each day. Birdhide can import the file again.
//!
//! The file has no visitor ids. For a full copy with each event, copy the SQLite file.

use laravel::db;
use laravel::stream::{Stream, try_stream};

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

const ROWS: i64 = 20_000;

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

/// The parts of the file, in order. One statement reads one month or fewer rows than [`ROWS`], because all rows of a
/// large site do not fit in the memory of a small server.
pub fn csv(site: Site) -> impl Stream<Item = laravel::Result<Vec<u8>>> + Send {
    try_stream! {
        let mut writer = csv::Writer::from_writer(Vec::new());
        writer.write_record(HEADER)?;
        yield finish(writer)?;

        let today = laravel::now().timestamp().to_zoned_datetime(site.tz()).date();
        let first = stats::first_visit_day(&site).await?.filter(|first| *first <= today);
        for kind in kinds() {
            let mut last = (String::new(), String::new());
            loop {
                let rows = imported(&site, kind, &last).await?;
                let Some(row) = rows.last() else { break };
                last = (row.try_get(0)?, row.try_get(1)?);
                let mut writer = csv::Writer::from_writer(Vec::new());
                for row in &rows {
                    write(&mut writer, kind, row.try_get(0)?, row.try_get(1)?, sums(row, 2)?)?;
                }
                yield finish(writer)?;
            }

            let mut next = first;
            while let Some(day) = next {
                let end = day.last_of_month().min(today);
                next = (end < today).then(|| end.tomorrow()).transpose()?;
                let Some(range) = Range::days(day, end, &site.tz()) else { break };
                let turn = stats::turn().await?;
                let rows = measured(&site, &range, kind).select().await?;
                drop(turn);
                let mut writer = csv::Writer::from_writer(Vec::new());
                for row in &rows {
                    let day = range.label(Unit::Day, row.try_get(0)?);
                    write(&mut writer, kind, day, row.try_get(1)?, sums(row, 2)?)?;
                }
                yield finish(writer)?;
            }
        }
    }
}

type Writer = csv::Writer<Vec<u8>>;

fn write(writer: &mut Writer, kind: &str, day: String, value: String, sums: Sums) -> laravel::Result<()> {
    let start = [kind.to_owned(), day, escape(&value)];
    writer.write_record(start.into_iter().chain(sums.to_array().map(|sum| sum.to_string())))?;

    Ok(())
}

fn finish(writer: Writer) -> laravel::Result<Vec<u8>> {
    writer
        .into_inner()
        .map_err(|error| laravel::Error::msg(error.to_string()))
}

/// The imported rows after a day and a value.
async fn imported(site: &Site, kind: &str, (day, value): &(String, String)) -> laravel::Result<Vec<db::Row>> {
    let site_id = site.id;
    db::query!(
        "SELECT day, value, visitors, visits, pageviews, events, started, bounces, duration, scroll_sum, scroll_n,
            engaged, engaged_n
         FROM imported WHERE site_id = {site_id} AND kind = {kind} AND (day, value) > ({day}, {value})
         ORDER BY day, value LIMIT {ROWS}"
    )
    .select()
    .await
}

fn sums(row: &db::Row, start: usize) -> laravel::Result<Sums> {
    let mut sums = [0; 11];
    for (index, sum) in sums.iter_mut().enumerate() {
        *sum = row.try_get(start + index)?;
    }

    Ok(Sums::from(sums))
}

/// The day, the value and the columns of [`Sums`], from the visits and the events of a range.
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
            .int(site.id);
            between(&mut sql, range, "at");
            sql.push(&format!(
                " GROUP BY 1, 2 UNION ALL
                    SELECT {visit_day}, entry_page, 0, 0, 0, COUNT(*), SUM(bounce), SUM(duration), 0, 0, 0, 0
                    FROM visits WHERE entry_page <> '' AND site_id = "
            ))
            .int(site.id);
            between(&mut sql, range, "started_at");
            sql.push(" GROUP BY 1, 2)");
        }
        "event" => {
            let day = range.bucket_sql(Unit::Day, "at");
            sql.push(&format!(
                "SELECT {day}, name, COUNT(DISTINCT visitor), 0, 0, COUNT(*), 0, 0, 0, 0, 0, 0, 0
                 FROM events WHERE name <> 'pageview' AND site_id = "
            ))
            .int(site.id);
            between(&mut sql, range, "at");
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
            between(&mut sql, range, "started_at");
        }
    }
    sql.push(" GROUP BY 1, 2 ORDER BY 1, 2");

    sql
}

fn between(sql: &mut Sql, range: &Range, column: &str) {
    sql.push(&format!(" AND {column} >= "))
        .int(range.start)
        .push(&format!(" AND {column} < "))
        .int(range.end);
}
