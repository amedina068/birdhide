//! Sums for each day and each month, so a long period does not read each visit again.
//!
//! A tick fills `daily` for each complete local day, and `monthly` for each complete month. `monthly` also holds the
//! imported history. A query with one dimension reads the months, then the other days, then the visits of the last
//! days. A query that these sums cannot answer exactly reads the visits and the events.
//!
//! A visitor ID lives for one UTC day, so it can be in two local days that follow each other. The `again_` columns
//! count the visitors of a value that the day before also had. A period adds all days, and it subtracts `again_` for
//! each day after its first one. The result is the same as `COUNT(DISTINCT visitor)` over the period.

use std::collections::HashSet;
use std::time::{Duration, Instant};

use laravel::db::Row;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use laravel::{db, task};

use super::query::{Column, Dimension, Filter, Metric, Query, VISIT_COLUMNS};
use super::range::{Range, Unit};
use super::sql::{Source, Sql, delete_in_steps};
use super::{Collected, add, groups};
use crate::models::goal::VISIT_PREFIX;
use crate::models::{Goal, Site};

const SUMS: [&str; 12] = [
    "visitors",
    "visits",
    "pageviews",
    "events",
    "started",
    "started_pageviews",
    "bounces",
    "duration",
    "scroll",
    "scrolled",
    "engaged_ms",
    "engaged",
];
/// The sums that count a visitor or a visit one time, and the column that corrects each one.
const AGAIN: [(&str, &str); 3] = [
    ("visitors", "again_visitors"),
    ("visits", "again_visits"),
    ("engaged", "again_engaged"),
];
/// A visit can continue after midnight, and the script can send its reading time later. A day is complete when the
/// day after it is also complete.
const OPEN_DAYS: i64 = 2;
/// If more days than this wait for their sums, a query reads the visits instead.
const MAX_OPEN_DAYS: i64 = 4;
/// The work of one tick. The server has a pause after each step, so events do not wait for the write lock.
const BUDGET: Duration = Duration::from_secs(300);
/// The rows of a month that one transaction writes.
const PART_ROWS: i64 = 20_000;

/// The sums that a report row holds.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Report {
    Total,
    /// A column of `visits`.
    Visit(&'static str),
    Page,
    /// The names of the events, with `pageview`.
    Event,
    /// The path of a page goal.
    Goal(String),
}

impl Report {
    fn name(&self) -> String {
        match self {
            Self::Total => "total".to_owned(),
            Self::Visit(column) => (*column).to_owned(),
            Self::Page => "page".to_owned(),
            Self::Event => "event".to_owned(),
            Self::Goal(path) => format!("{VISIT_PREFIX}{path}"),
        }
    }

    async fn all(site: &Site) -> laravel::Result<Vec<Self>> {
        let goals = Goal::query().filter(Goal::site_id.eq(site.id)).get().await?;

        Ok([Self::Total, Self::Page, Self::Event]
            .into_iter()
            .chain(VISIT_COLUMNS.iter().map(|column| Self::Visit(column)))
            .chain(goals.into_iter().map(|goal| Self::Goal(goal.path)))
            .collect())
    }
}

/// The last day and the last month that the tables hold for one report.
#[derive(Clone, Copy, Debug, db::FromRow)]
struct Progress {
    day: i64,
    month: i64,
}

async fn progress(site: &Site, report: &Report) -> laravel::Result<Option<Progress>> {
    let (id, name, timezone) = (site.id, report.name(), &site.timezone);

    db::query!("SELECT day, month FROM rollups WHERE site_id = {id} AND report = {name} AND timezone = {timezone}")
        .select_one_as()
        .await
}

pub fn epoch_day(date: Date) -> i64 {
    i64::from((date - Date::constant(1970, 1, 1)).get_days())
}

fn date(day: i64) -> laravel::Result<Date> {
    Ok(Timestamp::from_second(day * 86_400)?
        .to_zoned_datetime(laravel::time::tz::TimeZone::UTC)
        .date())
}

/// A month as a number, for example `202612`.
fn month_of(date: Date) -> i64 {
    i64::from(date.year()) * 100 + i64::from(date.month())
}

fn first_of(month: i64) -> laravel::Result<Date> {
    let part = |value: i64| i16::try_from(value).map_err(|error| laravel::Error::msg(error.to_string()));
    let number = i8::try_from(month % 100).map_err(|error| laravel::Error::msg(error.to_string()))?;

    Ok(Date::new(part(month / 100)?, number, 1)?)
}

fn sum_list(prefix: &str) -> String {
    SUMS.iter()
        .chain(AGAIN.iter().map(|(_, again)| again))
        .map(|name| format!("{prefix}{name}"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Select `day`, `value` and all sums for some complete local days, from the visits and the events.
fn measure(sql: &mut Sql, site: &Site, report: &Report, first: i64, last: i64) -> laravel::Result<()> {
    // The day before the first day shows which visitors come again.
    let range = Range::days(date(first - 1)?, date(last)?, &site.tz())
        .ok_or_else(|| laravel::Error::msg("the days are not valid"))?;
    let visits = |sql: &mut Sql, value: &str, counts: bool| {
        let day = range.bucket_sql(Unit::Day, "started_at");
        let (visitors, all, again) = if counts {
            ("COUNT(*)", "SUM(n)", "SUM(again)")
        } else {
            ("0", "0", "0")
        };
        let (pageviews, events) = if counts {
            ("SUM(views)", "SUM(events)")
        } else {
            ("0", "0")
        };
        sql.push(&format!(
            "SELECT day, value, {visitors} AS visitors, {all} AS visits, {pageviews} AS pageviews, {events} AS events,
                SUM(n) AS started, SUM(views) AS started_pageviews, SUM(bounces) AS bounces, SUM(duration) AS duration,
                0 AS scroll, 0 AS scrolled, 0 AS engaged_ms, 0 AS engaged,
                {again} AS again_visitors, 0 AS again_visits, 0 AS again_engaged
             FROM (
                SELECT *, COUNT(*) OVER (
                    PARTITION BY value, visitor ORDER BY day RANGE BETWEEN 1 PRECEDING AND 1 PRECEDING
                ) AS again
                FROM (
                    SELECT {day} AS day, {value} AS value, visitor, COUNT(*) AS n, SUM(pageviews) AS views,
                        SUM(events) AS events, SUM(bounce) AS bounces, SUM(duration) AS duration
                    FROM visits WHERE site_id = "
        ))
        .int(site.id)
        .push(" AND started_at >= ")
        .int(range.start)
        .push(" AND started_at < ")
        .int(range.end)
        .push(" GROUP BY 1, 2, 3)) WHERE day >= ")
        .int(first)
        .push(" GROUP BY 1, 2");
    };
    let events = |sql: &mut Sql, value: &str, reading_only: bool, condition: &dyn Fn(&mut Sql)| {
        let day = range.bucket_sql(Unit::Day, "at");
        let count = |text: &'static str| if reading_only { "0" } else { text };
        sql.push(&format!(
            "SELECT day, value, {}, {}, {}, {}, 0, 0, 0, 0, SUM(scroll), SUM(scrolled), SUM(engaged_ms),
                COUNT(DISTINCT CASE WHEN engaged_ms > 0 THEN visit_id END), {}, {},
                COUNT(DISTINCT CASE WHEN engaged_ms > 0 AND again_engaged > 0 THEN visit_id END)
             FROM (
                SELECT *,
                    COUNT(*) OVER (
                        PARTITION BY value, visitor ORDER BY day RANGE BETWEEN 1 PRECEDING AND 1 PRECEDING
                    ) AS again_visitor,
                    COUNT(*) OVER visit AS again_visit,
                    ifnull(SUM(engaged_ms) OVER visit, 0) AS again_engaged
                FROM (
                    SELECT {day} AS day, {value} AS value, visitor, visit_id, SUM(name = 'pageview') AS views,
                        COUNT(*) AS n, SUM(ifnull(scroll, 0)) AS scroll, COUNT(scroll) AS scrolled,
                        SUM(engaged) AS engaged_ms
                    FROM events WHERE site_id = ",
            count("COUNT(DISTINCT visitor) AS visitors"),
            count("COUNT(DISTINCT visit_id)"),
            count("SUM(views)"),
            count("SUM(n)"),
            count("COUNT(DISTINCT CASE WHEN again_visitor > 0 THEN visitor END)"),
            count("COUNT(DISTINCT CASE WHEN again_visit > 0 THEN visit_id END)"),
        ))
        .int(site.id)
        .push(" AND at >= ")
        .int(range.start)
        .push(" AND at < ")
        .int(range.end);
        condition(sql);
        sql.push(
            " GROUP BY 1, 2, 3, 4)
             WINDOW visit AS (PARTITION BY value, visit_id ORDER BY day RANGE BETWEEN 1 PRECEDING AND 1 PRECEDING)
            ) WHERE day >= ",
        )
        .int(first)
        .push(" GROUP BY 1, 2");
    };

    match report {
        Report::Visit(column) => visits(sql, column, true),
        Report::Total | Report::Page => {
            // Two selects describe one group: the visits, and the events with the reading time.
            let sums: Vec<String> = sum_list("").split(", ").map(|name| format!("SUM({name})")).collect();
            sql.push(&format!("SELECT day, value, {} FROM (", sums.join(", ")));
            if *report == Report::Total {
                visits(sql, "''", true);
                sql.push(" UNION ALL ");
                events(sql, "''", true, &|_| ());
            } else {
                visits(sql, "entry_page", false);
                sql.push(" UNION ALL ");
                events(sql, "path", false, &|sql| {
                    sql.push(" AND name = 'pageview'");
                });
            }
            sql.push(") GROUP BY 1, 2");
        }
        Report::Event => events(sql, "name", false, &|_| ()),
        Report::Goal(path) => events(sql, "''", false, &|sql| {
            sql.push(" AND name = 'pageview' AND path GLOB ")
                .text(crate::models::goal::glob(path));
        }),
    }

    Ok(())
}

/// Select the imported days as rows of `daily`. Plausible and Google export no visitor IDs, so nothing comes again.
fn imported(sql: &mut Sql, site: &Site, report: &Report, first: Date, last: Date) {
    let day = "CAST(strftime('%s', day) AS INTEGER) / 86400";
    let columns = "visitors, visits, pageviews, events, started, pageviews, bounces, duration, scroll_sum, scroll_n,
        engaged, engaged_n, 0, 0, 0";
    let value = if matches!(report, Report::Goal(_)) {
        "''"
    } else {
        "value"
    };
    sql.push(&format!(
        "SELECT {day}, {value}, {columns} FROM imported WHERE site_id = "
    ))
    .int(site.id)
    .push(" AND kind = ")
    .text(match report {
        Report::Goal(_) => "page".to_owned(),
        report => report.name(),
    })
    .push(" AND day >= ")
    .text(first.to_string())
    .push(" AND day <= ")
    .text(last.to_string());
    if let Report::Goal(path) = report {
        sql.push(" AND value GLOB ").text(crate::models::goal::glob(path));
    }
}

/// How a query maps to reports. `None` means that only the visits and the events have the answer.
fn reports(query: &Query, goals: &[Goal]) -> Option<(Option<Unit>, Vec<Report>)> {
    let mut unit = None;
    let mut found = None;
    for dimension in &query.dimensions {
        match dimension {
            Dimension::Time(Unit::Hour | Unit::Minute) => return None,
            Dimension::Time(time) => unit = Some(*time),
            _ if found.is_some() => return None,
            other => found = Some(other),
        }
    }
    let uses = |test: fn(Metric) -> bool| query.metrics.iter().any(|metric| test(*metric));

    let reports = match found {
        None => match query.filters.as_slice() {
            [] => vec![Report::Total],
            // A visitor can have two values, so only one value gives an exact sum.
            [
                Filter::Match {
                    dimension: Dimension::Visit(column),
                    contains: false,
                    negated: false,
                    values,
                },
            ] if values.len() == 1 && !uses(Metric::of_reading) => vec![Report::Visit(column)],
            _ => return None,
        },
        Some(dimension) => {
            let same = query
                .filters
                .iter()
                .all(|filter| !filter.uses(|other| other != dimension));
            match dimension {
                Dimension::Visit(column) if same && !uses(Metric::of_reading) => vec![Report::Visit(column)],
                Dimension::Page if same && !uses(|metric| metric == Metric::Events) => vec![Report::Page],
                Dimension::Name if same && !uses(Metric::of_visit) => vec![Report::Event],
                Dimension::Goal if query.filters.is_empty() && !uses(Metric::of_visit) => {
                    let mut paths: Vec<&String> = goals.iter().map(|goal| &goal.path).collect();
                    paths.sort();
                    paths.dedup();
                    std::iter::once(Report::Event)
                        .chain(paths.into_iter().cloned().map(Report::Goal))
                        .collect()
                }
                _ => return None,
            }
        }
    };

    Some((unit, reports))
}

/// Answer a query from the sums, or return `None`.
pub(super) async fn read(site: &Site, query: &Query) -> laravel::Result<Option<Collected>> {
    if !query.range.full_days {
        return Ok(None);
    }
    let goals = if query.dimensions.contains(&Dimension::Goal) {
        Goal::query().filter(Goal::site_id.eq(site.id)).get().await?
    } else {
        Vec::new()
    };
    let Some((unit, reports)) = reports(query, &goals) else {
        return Ok(None);
    };
    let (first, last) = (epoch_day(query.range.first), epoch_day(query.range.last));
    let mut parts = Vec::with_capacity(reports.len());
    for report in &reports {
        match progress(site, report).await? {
            Some(done) if done.day >= first && last - done.day <= MAX_OPEN_DAYS => parts.push(done),
            _ => return Ok(None),
        }
    }

    let single = reports.len() == 1;
    let mut collected = Collected::default();
    for (report, done) in reports.iter().zip(parts) {
        let sql = select(site, query, unit, report, done, single)?;
        let (found, total) = groups(sql, query, single).await?;
        for (key, sums) in found {
            add(collected.groups.entry(key).or_default(), &sums);
        }
        collected.total_rows = total;
    }

    Ok(Some(collected))
}

/// One statement that adds the months, the days, the imported days and the last days of one report.
fn select(
    site: &Site,
    query: &Query,
    unit: Option<Unit>,
    report: &Report,
    done: Progress,
    single: bool,
) -> laravel::Result<Sql> {
    let (first, last) = (query.range.first, query.range.last);
    let (first_day, last_day) = (epoch_day(first), epoch_day(last));
    // Complete months between the start and the end of the range. The other days come from `daily`.
    let from = if first.day() == 1 {
        first
    } else {
        first.last_of_month().tomorrow()?
    };
    let to = if last == last.last_of_month() {
        last
    } else {
        last.first_of_month().yesterday()?
    };
    let to = to.min(if done.month > 0 {
        first_of(done.month)?.last_of_month()
    } else {
        Date::constant(1, 1, 1)
    });
    let months = (from < to && matches!(unit, None | Some(Unit::Month))).then_some((from, to));

    let columns = sum_list("");
    let mut sql = Sql::default();
    let bucket = match unit {
        Some(Unit::Week) => "(day + 3) / 7".to_owned(),
        Some(Unit::Month) => "CAST(strftime('%Y%m', day * 86400, 'unixepoch') AS INTEGER)".to_owned(),
        Some(_) => "day".to_owned(),
        None => "0".to_owned(),
    };
    // The first day of each bucket keeps the visitors that come again.
    let starts = match unit {
        Some(Unit::Week) => format!("(day + 3) % 7 = 0 OR day = {first_day}"),
        Some(Unit::Month) => format!("strftime('%d', day * 86400, 'unixepoch') = '01' OR day = {first_day}"),
        Some(_) => "1".to_owned(),
        None => format!("day = {first_day}"),
    };

    let (counted, corrected) = (query.dimensions.len(), |name: &str| {
        AGAIN.iter().find(|(sum, _)| *sum == name).map_or_else(
            || format!("SUM({name})"),
            |(_, again)| format!("SUM({name} - CASE WHEN starts THEN 0 ELSE {again} END)"),
        )
    });
    sql.push("SELECT ");
    for dimension in &query.dimensions {
        match (dimension, report) {
            (Dimension::Time(_), _) => sql.push("CAST(bucket AS TEXT), "),
            (_, Report::Goal(_)) => sql.text(report.name()).push(", "),
            _ => sql.push("value, "),
        };
    }
    // A long period has many rows, so the statement adds only the columns that the metrics use.
    let sums: Vec<String> = SUMS
        .iter()
        .map(|name| {
            if *name == "visitors" || query.metrics.iter().any(|metric| columns_of(*metric).contains(name)) {
                format!("{} AS {name}_sum", corrected(name))
            } else {
                "0".to_owned()
            }
        })
        .collect();
    sql.push(&sums.join(", "));
    sql.push(", COUNT(*) OVER () FROM (");

    let mut join = "";
    if let Some((from, to)) = months {
        let starts = if unit.is_some() {
            "1".to_owned()
        } else {
            format!("month = {} AND {}", month_of(from), i64::from(from == first))
        };
        sql.push(&format!(
            "SELECT month AS bucket, ({starts}) AS starts, value, {columns} FROM monthly WHERE site_id = "
        ))
        .int(site.id)
        .push(" AND report = ")
        .text(report.name())
        .push(" AND month >= ")
        .int(month_of(from))
        .push(" AND month <= ")
        .int(month_of(to));
        join = " UNION ALL ";
    }

    let gaps = match months {
        Some((from, to)) => vec![(first_day, epoch_day(from) - 1), (epoch_day(to) + 1, last_day)],
        None => vec![(first_day, last_day)],
    };
    for (start, end) in gaps.into_iter().filter(|(start, end)| start <= end) {
        sql.push(join)
            .push(&format!(
                "SELECT {bucket} AS bucket, ({starts}) AS starts, value, {columns} FROM (
                SELECT day, value, {columns} FROM daily WHERE site_id = "
            ))
            .int(site.id)
            .push(" AND report = ")
            .text(report.name())
            .push(" AND day >= ")
            .int(start)
            .push(" AND day <= ")
            .int(end.min(done.day))
            .push(" UNION ALL ");
        imported(&mut sql, site, report, date(start)?, date(end)?);
        if end > done.day {
            sql.push(" UNION ALL SELECT * FROM (");
            measure(&mut sql, site, report, start.max(done.day + 1), end)?;
            sql.push(")");
        }
        sql.push(")");
        join = " UNION ALL ";
    }
    sql.push(")");

    let mut condition = " WHERE ";
    if *report == Report::Event && query.dimensions.contains(&Dimension::Goal) {
        sql.push(" WHERE value <> 'pageview'");
        condition = " AND ";
    }
    if !query.filters.is_empty() {
        sql.push(condition)
            .filters(&query.filters, Source::Imported, &query.range);
    }
    if counted > 0 {
        let names: Vec<String> = (1..=counted).map(|index| index.to_string()).collect();
        sql.push(" GROUP BY ")
            .push(&names.join(", "))
            .push(" HAVING visitors_sum > 0");
        // The database returns only the rows of this page. A long period can have hundreds of thousands of pages.
        if single
            && unit.is_none()
            && let Some((Column::Metric(index), true)) = query.order_by.first()
            && let Some(name) = plain(query.metrics[*index])
        {
            sql.push(&format!(" ORDER BY {name}_sum DESC, 1 LIMIT "))
                .int(i64::try_from(query.offset + query.limit).unwrap_or(i64::MAX));
        }
    }

    Ok(sql)
}

fn columns_of(metric: Metric) -> &'static [&'static str] {
    match metric {
        Metric::Visitors | Metric::Percentage | Metric::ConversionRate | Metric::GroupConversionRate => &["visitors"],
        Metric::Visits => &["visits"],
        Metric::Pageviews => &["pageviews"],
        Metric::Events => &["events"],
        Metric::ViewsPerVisit => &["started", "started_pageviews"],
        Metric::BounceRate => &["started", "bounces"],
        Metric::VisitDuration => &["started", "duration"],
        Metric::ScrollDepth => &["scroll", "scrolled"],
        Metric::TimeOnPage => &["engaged_ms", "engaged"],
        // These sums are not in the tables. `read_revenue` adds them.
        Metric::Revenue | Metric::AverageRevenue => &[],
    }
}

/// The sum that has the same order as a metric.
fn plain(metric: Metric) -> Option<&'static str> {
    match metric {
        Metric::Visitors | Metric::Percentage => Some("visitors"),
        Metric::Visits => Some("visits"),
        Metric::Pageviews => Some("pageviews"),
        Metric::Events => Some("events"),
        _ => None,
    }
}

/// Fill the sums of all sites, for a limited time. The next tick continues.
pub async fn run_due() -> laravel::Result<()> {
    let start = Instant::now();
    for site in Site::query().get().await? {
        if !run(&site, Some(start + BUDGET)).await? {
            break;
        }
    }

    Ok(())
}

/// Fill the sums of one site. Returns `false` when the time is over.
pub async fn run(site: &Site, until: Option<Instant>) -> laravel::Result<bool> {
    let reports = Report::all(site).await?;
    forget(site, &reports).await?;
    let today = laravel::now().timestamp().to_zoned_datetime(site.tz()).date();
    let closed = epoch_day(today) - OPEN_DAYS;
    let first_visit = super::first_visit_day(site).await?.map_or(closed + 1, epoch_day);
    let last_month = date(closed)?.tomorrow()?.first_of_month().yesterday()?;

    for report in &reports {
        let mut stored = progress(site, report).await?;
        loop {
            let step = Instant::now();
            let done = stored.unwrap_or(Progress {
                day: first_visit.min(closed + 1) - 1,
                month: 0,
            });
            let next = if done.day < closed {
                fill_day(site, report, stored, done).await?
            } else {
                let first = if done.month == 0 {
                    // An import can add older days during this run, so this step reads the first day again.
                    let first = super::first_day(site).await?.unwrap_or(today);
                    first.min(date(closed)?).first_of_month()
                } else {
                    first_of(done.month)?.last_of_month().tomorrow()?
                };
                if first > last_month {
                    break;
                }
                fill_month(site, report, stored, done, first).await?
            };
            // An import or a second process can change the progress. Then the next step continues from its state.
            stored = match next {
                Some(next) => Some(next),
                None => progress(site, report).await?,
            };
            if stored.is_none() {
                break;
            }
            if until.is_some_and(|until| Instant::now() > until) {
                return Ok(false);
            }
            if until.is_some() {
                task::sleep(step.elapsed()).await;
            }
        }
    }

    Ok(true)
}

/// Remove the sums of deleted goals, and all sums that use an old time zone.
async fn forget(site: &Site, reports: &[Report]) -> laravel::Result<()> {
    let (id, timezone) = (site.id, &site.timezone);
    let known: HashSet<String> = reports.iter().map(Report::name).collect();
    let stored = db::query!("SELECT report, timezone FROM rollups WHERE site_id = {id}")
        .select()
        .await?;
    for row in stored {
        let (report, zone): (String, String) = (row.try_get(0)?, row.try_get(1)?);
        if known.contains(&report) && zone == *timezone {
            continue;
        }
        // No query uses a report with no time zone. If the server stops here, the next tick deletes the other rows.
        db::query!("UPDATE rollups SET timezone = '' WHERE site_id = {id} AND report = {report}")
            .update()
            .await?;
        for (table, period) in [("daily", "day"), ("monthly", "month")] {
            delete_in_steps(table, &format!("site_id, report, {period}, value"), |sql| {
                sql.push("site_id = ").int(id).push(" AND report = ").text(&report);
            })
            .await?;
        }
        db::query!("DELETE FROM rollups WHERE site_id = {id} AND report = {report} AND timezone = ''")
            .delete()
            .await?;
    }

    Ok(())
}

/// The rows of one day or one month that new rows replace. The values start after `after`, and they end with `last`.
struct Part {
    table: &'static str,
    period: &'static str,
    number: i64,
    after: Option<String>,
    last: Option<String>,
}

impl Part {
    fn delete(&self, site: &Site, report: &Report) -> Sql {
        let mut sql = Sql::default();
        sql.push(&format!("DELETE FROM {} WHERE site_id = ", self.table))
            .int(site.id)
            .push(" AND report = ")
            .text(report.name())
            .push(&format!(" AND {} = ", self.period))
            .int(self.number);
        if let Some(after) = &self.after {
            sql.push(" AND value > ").text(after);
        }
        if let Some(last) = &self.last {
            sql.push(" AND value <= ").text(last);
        }

        sql
    }

    fn insert(&self, site: &Site, report: &Report, rows: &[Row]) -> laravel::Result<Sql> {
        let mut sql = Sql::default();
        sql.push(&format!(
            "INSERT INTO {} (site_id, report, {}, value, {}) VALUES ",
            self.table,
            self.period,
            sum_list("")
        ));
        for (index, row) in rows.iter().enumerate() {
            sql.push(if index > 0 { ", (" } else { "(" })
                .int(site.id)
                .push(", ")
                .text(report.name())
                .push(", ")
                .int(self.number)
                .push(", ")
                .text(row.try_get::<String>(1)?);
            for column in 0..SUMS.len() + AGAIN.len() {
                sql.push(", ").int(row.try_get(column + 2)?);
            }
            sql.push(")");
        }

        Ok(sql)
    }
}

/// Store the rows of one step. Returns `false`, and stores nothing, if the progress is not `stored` now.
async fn save(
    site: &Site,
    report: &Report,
    stored: Option<Progress>,
    next: Progress,
    part: &Part,
    mut rows: &[Row],
) -> laravel::Result<bool> {
    let (id, name, timezone) = (site.id, report.name(), &site.timezone);
    let Progress { day, month } = next;
    let mut statements = vec![part.delete(site, report)];
    // A connection keeps its prepared statements, so the statements have only three lengths.
    for size in [200, 10, 1] {
        while let Some((first, others)) = rows.split_at_checked(size) {
            statements.push(part.insert(site, report, first)?);
            rows = others;
        }
    }

    db::transaction(async |tx| {
        let changed = match stored {
            Some(old) => {
                db::query!(
                    tx,
                    "UPDATE rollups SET day = {day}, month = {month}
                     WHERE site_id = {id} AND report = {name} AND timezone = {timezone}
                        AND day = {old.day} AND month = {old.month}"
                )
                .update()
                .await?
            }
            None => db::query!(
                tx,
                "INSERT INTO rollups (site_id, report, timezone, day, month)
                 VALUES ({id}, {name}, {timezone}, {day}, {month}) ON CONFLICT DO NOTHING"
            )
            .insert()
            .await?
            .rows_affected(),
        };
        if changed == 0 {
            return Ok(false);
        }
        for sql in statements {
            sql.insert().await?;
        }

        Ok(true)
    })
    .await
}

/// The sums need much more time than their rows. Thus, a read without the write lock calculates them.
/// Returns the new progress, or `None` if a second writer changed the progress.
async fn fill_day(
    site: &Site,
    report: &Report,
    stored: Option<Progress>,
    done: Progress,
) -> laravel::Result<Option<Progress>> {
    let day = done.day + 1;
    let next = Progress { day, ..done };
    let mut sql = Sql::default();
    measure(&mut sql, site, report, day, day)?;
    let rows = sql.select().await?;
    let part = Part {
        table: "daily",
        period: "day",
        number: day,
        after: None,
        last: None,
    };

    Ok(save(site, report, stored, next, &part, &rows).await?.then_some(next))
}

/// A month can have hundreds of thousands of pages, so it goes to the table in parts. No query reads the month before
/// the last part changes the progress.
async fn fill_month(
    site: &Site,
    report: &Report,
    mut stored: Option<Progress>,
    done: Progress,
    first: Date,
) -> laravel::Result<Option<Progress>> {
    let month = month_of(first);
    let mut after = None;
    loop {
        let rows = month_part(site, report, first, after.as_deref()).select().await?;
        let last: Option<String> = match rows.last() {
            Some(row) if i64::try_from(rows.len())? == PART_ROWS => Some(row.try_get(1)?),
            _ => None,
        };
        let next = if last.is_some() {
            done
        } else {
            Progress { month, ..done }
        };
        let part = Part {
            table: "monthly",
            period: "month",
            number: month,
            after,
            last,
        };
        if !save(site, report, stored, next, &part, &rows).await? {
            return Ok(None);
        }
        if part.last.is_none() {
            return Ok(Some(next));
        }
        stored = Some(next);
        after = part.last;
    }
}

fn month_part(site: &Site, report: &Report, first: Date, after: Option<&str>) -> Sql {
    let last = first.last_of_month();
    let first_day = epoch_day(first);
    let columns = sum_list("");
    let sums: Vec<String> = SUMS
        .iter()
        .map(|name| {
            AGAIN.iter().find(|(sum, _)| sum == name).map_or_else(
                || format!("SUM({name})"),
                |(_, again)| format!("SUM({name} - CASE WHEN day = {first_day} THEN 0 ELSE {again} END)"),
            )
        })
        .chain(
            AGAIN
                .iter()
                .map(|(_, again)| format!("SUM(CASE WHEN day = {first_day} THEN {again} ELSE 0 END)")),
        )
        .collect();

    let mut sql = Sql::default();
    sql.push(&format!(
        "SELECT 0, value, {} FROM (SELECT day, value, {columns} FROM daily WHERE site_id = ",
        sums.join(", ")
    ))
    .int(site.id)
    .push(" AND report = ")
    .text(report.name())
    .push(" AND day >= ")
    .int(first_day)
    .push(" AND day <= ")
    .int(epoch_day(last))
    .push(" UNION ALL ");
    imported(&mut sql, site, report, first, last);
    sql.push(")");
    if let Some(after) = after {
        sql.push(" WHERE value > ").text(after);
    }
    sql.push(" GROUP BY value ORDER BY value LIMIT ").int(PART_ROWS);

    sql
}

/// An import changes old months. The next tick calculates them again. Until then, no query reads the old rows.
pub async fn forget_months(site: &Site) -> laravel::Result<()> {
    let id = site.id;
    db::query!("UPDATE rollups SET month = 0 WHERE site_id = {id}")
        .update()
        .await?;

    Ok(())
}
