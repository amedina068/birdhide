//! One query engine for the Stats API and the dashboard.
//!
//! A query reads up to three sources: `visits`, `events` and `imported`. Each source returns plain sums for each
//! group. This module adds the sums, and then it calculates the metrics from them.

pub mod funnel;
pub mod journey;
pub mod query;
pub mod range;
pub mod rollup;
pub(crate) mod sql;

use std::cmp::Ordering;
use std::collections::HashMap;

use laravel::time::civil::Date;
use laravel::{db, task};
use serde::Serialize;
use serde_json::{Value, json};
use tokio::sync::{Semaphore, SemaphorePermit};

use crate::models::goal::{VISIT_PREFIX, visited_path};
use crate::models::{Goal, Site};
use query::{Body, Column, Dimension, Filter, Metric, Query};
use range::Unit;
use sql::{Source, Sql};

#[derive(Debug, Serialize)]
pub struct Report {
    pub results: Vec<Entry>,
    pub meta: Meta,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub comparison: Option<Box<Self>>,
}

#[derive(Debug, Serialize)]
pub struct Entry {
    pub dimensions: Vec<String>,
    pub metrics: Vec<Value>,
}

#[derive(Debug, Default, Serialize)]
pub struct Meta {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub time_labels: Option<Vec<String>>,
    /// The first and the last day of the report. A label of a month or a week has only its first day.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub days: Option<[String; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_rows: Option<usize>,
}

impl Report {
    /// The answer of the API. Each row has the names of its dimensions and metrics.
    pub fn named(self, names: &(Vec<String>, Vec<String>)) -> Value {
        let rows: Vec<Value> = self
            .results
            .into_iter()
            .map(|entry| {
                let dimensions = names
                    .0
                    .iter()
                    .cloned()
                    .zip(entry.dimensions.into_iter().map(Value::String));
                Value::Object(dimensions.chain(names.1.iter().cloned().zip(entry.metrics)).collect())
            })
            .collect();
        let mut answer = json!({ "rows": rows });
        if let Some(count) = self.meta.total_rows {
            answer["count"] = json!(count);
        }
        if let Some(labels) = self.meta.time_labels {
            answer["labels"] = json!(labels);
        }
        if let Some(comparison) = self.comparison {
            answer["comparison"] = comparison.named(names);
        }

        answer
    }
}

/// The sums of one group. All fields can be added across sources.
#[derive(Clone, Debug, Default)]
struct Sums {
    visitors: i64,
    visits: i64,
    pageviews: i64,
    events: i64,
    /// The visits that the four fields below describe.
    started: i64,
    started_pageviews: i64,
    bounces: i64,
    duration: i64,
    scroll: i64,
    scrolled: i64,
    engaged_ms: i64,
    engaged: i64,
    /// Thousandths of the currency of the site.
    revenue: i64,
    sales: i64,
}

type Groups = HashMap<Vec<String>, Sums>;

#[derive(Default)]
struct Collected {
    groups: Groups,
    /// The number of groups, when the database returned only the first ones.
    total_rows: Option<usize>,
}

/// The reports that can use the database at the same time. The events of the visitors use the other connections.
static TURNS: Semaphore = Semaphore::const_new(4);

pub(crate) async fn turn() -> laravel::Result<SemaphorePermit<'static>> {
    Ok(TURNS.acquire().await?)
}

/// The reports that guests can read at the same time. The people with an account always have the other turns.
static GUEST_TURNS: Semaphore = Semaphore::const_new(2);

/// Do the work of a guest of a public site. It continues without the request, because SQLite does not stop a statement
/// when the request ends. Thus, the turn is free only when the database is free.
pub async fn for_guest<T: Send + 'static>(
    work: impl Future<Output = laravel::Result<T>> + Send + 'static,
) -> laravel::Result<T> {
    let turn = GUEST_TURNS.acquire().await?;
    task::spawn(async move {
        let _turn = turn;
        work.await
    })
    .await?
}

/// The outer error is a fault of the server. The inner error is a fault in the query, for a `400` response.
pub async fn run(site: &Site, body: Body) -> laravel::Result<Result<Report, String>> {
    run_all(std::slice::from_ref(site), body).await
}

/// A site and its query. The queries of two sites are different only in the time zone of the period.
type Part<'a> = (&'a Site, Query);

/// One report with the sums of all the sites. A visitor ID is different on each site, so the sum of the visitors is
/// exact. The days of each site use its own time zone.
pub async fn run_all(sites: &[Site], body: Body) -> laravel::Result<Result<Report, String>> {
    if sites.len() > 1 && body.wants_revenue() {
        return Ok(Err(
            "A report of more than one site has no revenue, because the sites can use other currencies.".to_owned(),
        ));
    }
    let mut earliest = None;
    if body.wants_all() {
        for site in sites {
            earliest = earliest.into_iter().chain(first_day(site).await?).min();
        }
    }
    let now = laravel::now().timestamp();
    let parts: Result<Vec<Part<'_>>, String> = sites
        .iter()
        .map(|site| Ok((site, body.clone().parse(&site.tz(), now, earliest)?)))
        .collect();
    let mut parts = match parts {
        Ok(parts) => parts,
        Err(message) => return Ok(Err(message)),
    };

    let _turn = turn().await?;
    let mut report = execute(&parts).await?;
    if let Some(mode) = &body.comparison() {
        for (_, query) in &mut parts {
            let has_time = query
                .dimensions
                .iter()
                .any(|dimension| matches!(dimension, Dimension::Time(_)));
            query.range = match query.range.compared(mode) {
                // A chart shows the complete day before.
                Ok(range) if has_time => range,
                Ok(range) => range.until_same_time(&query.range, now),
                Err(message) => return Ok(Err(message)),
            };
        }
        report.comparison = Some(Box::new(execute(&parts).await?));
    }

    Ok(Ok(report))
}

pub async fn prepare(site: &Site, body: Body) -> laravel::Result<Result<Query, String>> {
    let earliest = if body.wants_all() { first_day(site).await? } else { None };

    Ok(body.parse(&site.tz(), laravel::now().timestamp(), earliest))
}

async fn execute(parts: &[Part<'_>]) -> laravel::Result<Report> {
    let query = &parts[0].1;
    let Collected { mut groups, total_rows } = collect_all(parts).await?;
    if query.dimensions.is_empty() && groups.is_empty() {
        groups.insert(Vec::new(), Sums::default());
    }
    let totals = Totals::load(parts).await?;

    let mut results: Vec<Entry> = groups
        .into_iter()
        .map(|(dimensions, sums)| Entry {
            metrics: query
                .metrics
                .iter()
                .map(|metric| value(*metric, &sums, &dimensions, query, &totals))
                .collect(),
            dimensions,
        })
        .collect();
    results.sort_by(|left, right| compare(left, right, &query.order_by));

    let total_rows = query.include.total_rows.then(|| total_rows.unwrap_or(results.len()));
    let unit = query.dimensions.iter().find_map(|dimension| match dimension {
        Dimension::Time(unit) => Some(*unit),
        _ => None,
    });

    Ok(Report {
        results: results.into_iter().skip(query.offset).take(query.limit).collect(),
        meta: Meta {
            time_labels: unit
                .filter(|_| query.include.time_labels)
                .map(|unit| query.range.labels(unit)),
            days: query
                .include
                .time_labels
                .then(|| [query.range.first.to_string(), query.range.last.to_string()]),
            total_rows,
        },
        comparison: None,
    })
}

/// The visitors that `percentage` and the conversion rates divide by.
#[derive(Default)]
struct Totals {
    percentage: i64,
    /// Visitors with no goal filter, by the time dimensions of the query.
    conversion: Groups,
    /// Visitors with no goal filter, by all dimensions except the goal.
    group: Groups,
}

impl Totals {
    async fn load(parts: &[Part<'_>]) -> laravel::Result<Self> {
        let mut totals = Self::default();
        let query = &parts[0].1;
        let base = |dimensions: Vec<Dimension>, filters: Vec<Filter>| -> Vec<Part<'_>> {
            parts
                .iter()
                .map(|(site, query)| {
                    let query = Query {
                        metrics: vec![Metric::Visitors],
                        dimensions: dimensions.clone(),
                        filters: filters.clone(),
                        ..query.clone()
                    };
                    (*site, query)
                })
                .collect()
        };
        let without_goals = || -> Vec<Filter> {
            let of_goal = |dimension: &Dimension| matches!(dimension, Dimension::Goal | Dimension::Prop(_));
            query
                .filters
                .iter()
                .filter(|filter| !filter.uses(of_goal))
                .cloned()
                .collect()
        };
        let dimensions =
            |keep: fn(&Dimension) -> bool| query.dimensions.iter().filter(|item| keep(item)).cloned().collect();

        if query.metrics.contains(&Metric::Percentage) {
            let sums = collect_all(&base(Vec::new(), query.filters.clone())).await?.groups;
            totals.percentage = sums.values().map(|sums| sums.visitors).sum();
        }
        if query.metrics.contains(&Metric::ConversionRate) {
            totals.conversion = collect_all(&base(dimensions(is_time), without_goals())).await?.groups;
        }
        if query.metrics.contains(&Metric::GroupConversionRate) {
            totals.group = collect_all(&base(dimensions(is_group), without_goals())).await?.groups;
        }

        Ok(totals)
    }

    fn visitors(groups: &Groups, row: &[String], query: &Query, keep: fn(&Dimension) -> bool) -> i64 {
        let kept = query
            .dimensions
            .iter()
            .zip(row)
            .filter(|(dimension, _)| keep(dimension));
        let key: Vec<String> = kept.map(|(_, value)| value.clone()).collect();

        groups.get(&key).map_or(0, |sums| sums.visitors)
    }
}

fn is_time(dimension: &Dimension) -> bool {
    matches!(dimension, Dimension::Time(_))
}

fn is_group(dimension: &Dimension) -> bool {
    !matches!(dimension, Dimension::Goal | Dimension::Prop(_))
}

fn value(metric: Metric, sums: &Sums, row: &[String], query: &Query, totals: &Totals) -> Value {
    #[expect(clippy::cast_precision_loss, reason = "the sums are far below 2^52")]
    let ratio = |part: i64, whole: i64| (whole > 0).then(|| part as f64 / whole as f64);
    #[expect(clippy::cast_possible_truncation, reason = "the value is a rounded average")]
    let whole = |value: Option<f64>| value.map(|value| value.round() as i64);
    let decimals = |value: Option<f64>| (value.unwrap_or(0.0) * 100.0).round() / 100.0;
    let percent = |part: i64, whole: i64| decimals(ratio(part * 100, whole));

    match metric {
        Metric::Visitors => json!(sums.visitors),
        Metric::Visits => json!(sums.visits),
        Metric::Pageviews => json!(sums.pageviews),
        Metric::Events => json!(sums.events),
        Metric::ViewsPerVisit => json!(decimals(ratio(sums.started_pageviews, sums.started))),
        Metric::BounceRate => json!(whole(ratio(sums.bounces * 100, sums.started)).unwrap_or(0)),
        Metric::VisitDuration => json!(whole(ratio(sums.duration, sums.started)).unwrap_or(0)),
        Metric::ScrollDepth => json!(whole(ratio(sums.scroll, sums.scrolled))),
        Metric::TimeOnPage => json!(whole(ratio(sums.engaged_ms, sums.engaged * 1000))),
        Metric::Revenue => json!(ratio(sums.revenue, 1000).unwrap_or(0.0)),
        Metric::AverageRevenue => json!(ratio(sums.revenue, sums.sales * 1000).map(|value| decimals(Some(value)))),
        Metric::Percentage => json!(percent(sums.visitors, totals.percentage)),
        Metric::ConversionRate => {
            json!(percent(
                sums.visitors,
                Totals::visitors(&totals.conversion, row, query, is_time)
            ))
        }
        Metric::GroupConversionRate => {
            json!(percent(
                sums.visitors,
                Totals::visitors(&totals.group, row, query, is_group)
            ))
        }
    }
}

fn compare(left: &Entry, right: &Entry, order_by: &[(Column, bool)]) -> Ordering {
    let number = |value: &Value| value.as_f64().unwrap_or(-1.0);
    for (column, descending) in order_by {
        let ordering = match column {
            Column::Metric(index) => number(&left.metrics[*index]).total_cmp(&number(&right.metrics[*index])),
            Column::Dimension(index) => left.dimensions[*index].cmp(&right.dimensions[*index]),
        };
        let ordering = if *descending { ordering.reverse() } else { ordering };
        if ordering.is_ne() {
            return ordering;
        }
    }

    left.dimensions.cmp(&right.dimensions)
}

async fn collect_all(parts: &[Part<'_>]) -> laravel::Result<Collected> {
    if let [(site, query)] = parts {
        return collect(site, query).await;
    }
    let mut collected = Collected::default();
    for (site, query) in parts {
        // The first ten sources of one site are not the first ten of all the sites.
        let query = Query {
            limit: usize::MAX,
            offset: 0,
            ..query.clone()
        };
        for (key, sums) in collect(site, &query).await?.groups {
            add(collected.groups.entry(key).or_default(), &sums);
        }
    }

    Ok(collected)
}

async fn collect(site: &Site, query: &Query) -> laravel::Result<Collected> {
    let mut collected = match rollup::read(site, query).await? {
        Some(collected) => collected,
        None => measure(site, query).await?,
    };
    if query.metrics.iter().any(|metric| metric.of_revenue()) {
        for pass in passes(site, query).await? {
            // A sale can be in an hour in which no visit started, so this source can add a group.
            for (key, sums) in read_revenue(site, query, &pass).await? {
                add(collected.groups.entry(key).or_default(), &sums);
            }
        }
    }

    Ok(collected)
}

/// The sums from the visits, the events and the imported days.
async fn measure(site: &Site, query: &Query) -> laravel::Result<Collected> {
    let by_event = query.dimensions.iter().any(Dimension::of_event)
        || query.filters.iter().any(|filter| filter.uses(Dimension::of_event));
    let mut groups = Groups::new();

    if by_event {
        for goal in passes(site, query).await? {
            for (key, sums) in read_events(site, query, &goal, true).await? {
                add(groups.entry(key).or_default(), &sums);
            }
        }
    } else {
        groups = read_visits(site, query, true).await?;
    }

    // The second source only completes groups. It must not add a group that has no visitors.
    if by_event && query.metrics.iter().any(|metric| metric.of_visit()) {
        complete(&mut groups, read_visits(site, query, false).await?);
    }
    if !by_event && query.metrics.iter().any(|metric| metric.of_reading()) {
        complete(&mut groups, read_events(site, query, &Pass::All, false).await?);
    }

    for (key, sums) in read_imported(site, query).await? {
        add(groups.entry(key).or_default(), &sums);
    }

    Ok(Collected {
        groups,
        total_rows: None,
    })
}

fn complete(groups: &mut Groups, other: Groups) {
    for (key, sums) in other {
        if let Some(group) = groups.get_mut(&key) {
            add(group, &sums);
        }
    }
}

fn add(sums: &mut Sums, other: &Sums) {
    sums.visitors += other.visitors;
    sums.visits += other.visits;
    sums.pageviews += other.pageviews;
    sums.events += other.events;
    sums.started += other.started;
    sums.started_pageviews += other.started_pageviews;
    sums.bounces += other.bounces;
    sums.duration += other.duration;
    sums.scroll += other.scroll;
    sums.scrolled += other.scrolled;
    sums.engaged_ms += other.engaged_ms;
    sums.engaged += other.engaged;
    sums.revenue += other.revenue;
    sums.sales += other.sales;
}

/// One page view can reach many goals, so a query by goal reads the events one time for each page goal.
enum Pass {
    All,
    CustomEvents,
    /// The name of a page goal.
    Page(String),
}

async fn passes(site: &Site, query: &Query) -> laravel::Result<Vec<Pass>> {
    if !query.dimensions.contains(&Dimension::Goal) {
        return Ok(vec![Pass::All]);
    }

    let configured = Goal::query().filter(Goal::site_id.eq(site.id)).get().await?;
    let mut names: Vec<String> = configured
        .iter()
        .map(|goal| format!("{VISIT_PREFIX}{}", goal.path))
        .collect();
    // A query can name a page goal that the site does not have.
    for filter in &query.filters {
        if let Filter::Match {
            dimension: Dimension::Goal,
            negated: false,
            values,
            ..
        } = filter
        {
            names.extend(values.iter().filter(|value| visited_path(value).is_some()).cloned());
            names.retain(|name| values.contains(name));
        }
    }
    names.sort();
    names.dedup();

    Ok(std::iter::once(Pass::CustomEvents)
        .chain(names.into_iter().map(Pass::Page))
        .collect())
}

/// Add the dimension columns. A page goal is a constant, because the statement reads only one of them.
fn select_dimensions(sql: &mut Sql, query: &Query, source: Source, pass: &Pass) {
    for (index, dimension) in query.dimensions.iter().enumerate() {
        sql.push("CAST(");
        match (dimension, pass) {
            (Dimension::Goal, Pass::Page(name)) => sql.text(name),
            _ => sql.dimension(dimension, source, &query.range),
        };
        sql.push(&format!(" AS TEXT) AS d{}, ", index + 1));
    }
}

fn group_by(sql: &mut Sql, count: usize) {
    if count > 0 {
        let columns: Vec<String> = (1..=count).map(|index| index.to_string()).collect();
        sql.push(" GROUP BY ").push(&columns.join(", "));
    }
}

async fn read_visits(site: &Site, query: &Query, primary: bool) -> laravel::Result<Groups> {
    let count = query.dimensions.len();
    let mut sql = Sql::default();
    // The visitor hash changes each UTC day, so a visitor never counts in two days. A count for each day
    // and a sum give the same number as one large DISTINCT, and SQLite does this many times faster.
    if primary {
        sql.push("SELECT ")
            .push(&(1..=count).map(|index| format!("d{index}, ")).collect::<String>());
        sql.push(
            "SUM(visitors), SUM(visits), SUM(pageviews), SUM(events),
             SUM(visits), SUM(pageviews), SUM(bounces), SUM(duration), 0, 0, 0, 0 FROM (",
        );
    }
    sql.push("SELECT ");
    select_dimensions(&mut sql, query, Source::Visits, &Pass::All);
    sql.push(if primary {
        "COUNT(DISTINCT v.visitor) AS visitors, COUNT(*) AS visits, SUM(v.pageviews) AS pageviews,
         SUM(v.events) AS events, SUM(v.bounce) AS bounces, SUM(v.duration) AS duration"
    } else {
        "0, 0, 0, 0, COUNT(*), SUM(v.pageviews), SUM(v.bounce), SUM(v.duration), 0, 0, 0, 0"
    });
    sql.push(" FROM visits v WHERE v.site_id = ")
        .int(site.id)
        .push(" AND v.started_at >= ")
        .int(query.range.start)
        .push(" AND v.started_at < ")
        .int(query.range.end);

    if !query.filters.is_empty() {
        let of_one_event =
            |dimension: &Dimension| matches!(dimension, Dimension::Name | Dimension::Goal | Dimension::Prop(_));
        if query.filters.iter().any(|filter| filter.uses(of_one_event)) {
            sql.push(" AND EXISTS (SELECT 1 FROM events e WHERE e.visit_id = v.id AND ")
                .filters(&query.filters, Source::Events, &query.range)
                .push(")");
        } else {
            sql.push(" AND ").filters(&query.filters, Source::Visits, &query.range);
        }
    }
    if primary {
        let days = (1..=count).map(|index| format!("{index}, ")).collect::<String>();
        sql.push(" GROUP BY ").push(&days).push("v.started_at / 86400)");
    }
    group_by(&mut sql, count);

    Ok(groups(sql, query, false).await?.0)
}

fn visits_of(query: &Query) -> &'static str {
    if query.uses_visits() {
        "JOIN visits v ON v.id = e.visit_id "
    } else {
        ""
    }
}

async fn read_events(site: &Site, query: &Query, pass: &Pass, primary: bool) -> laravel::Result<Groups> {
    let reads = |metric: Metric| query.metrics.contains(&metric);
    // Only page views have a page. Without this condition, a query by page also counts custom events.
    let pages_only = query.dimensions.contains(&Dimension::Page) && !reads(Metric::Events) && {
        let of_event =
            |dimension: &Dimension| matches!(dimension, Dimension::Name | Dimension::Goal | Dimension::Prop(_));
        !query.dimensions.iter().any(of_event) && !query.filters.iter().any(|filter| filter.uses(of_event))
    };

    let mut sql = Sql::default();
    sql.push("SELECT ");
    select_dimensions(&mut sql, query, Source::Events, pass);
    if primary {
        sql.push("COUNT(DISTINCT e.visitor), ")
            .push(if reads(Metric::Visits) {
                "COUNT(DISTINCT e.visit_id), "
            } else {
                "0, "
            })
            .push("SUM(e.name = 'pageview'), COUNT(*), ");
    } else {
        sql.push("0, 0, 0, 0, ");
    }
    sql.push("0, 0, 0, 0, ").push(if query.metrics.iter().any(|metric| metric.of_reading()) {
        "SUM(e.scroll), COUNT(e.scroll), SUM(e.engaged), COUNT(DISTINCT CASE WHEN e.engaged > 0 THEN e.visit_id END)"
    } else {
        "0, 0, 0, 0"
    });
    sql.push(" FROM events e ")
        .push(visits_of(query))
        .push("WHERE e.site_id = ")
        .int(site.id)
        .push(" AND e.at >= ")
        .int(query.range.start)
        .push(" AND e.at < ")
        .int(query.range.end);
    match pass {
        Pass::All if pages_only => sql.push(" AND e.name = 'pageview'"),
        Pass::All => &mut sql,
        Pass::CustomEvents => sql.push(" AND e.name <> 'pageview'"),
        Pass::Page(name) => sql.push(" AND ").goal(name, false, Source::Events),
    };
    if !query.filters.is_empty() {
        sql.push(" AND ").filters(&query.filters, Source::Events, &query.range);
    }
    group_by(&mut sql, query.dimensions.len());

    Ok(groups(sql, query, false).await?.0)
}

/// The amounts of the events. Few events have one, so the index of these events makes this fast for each period.
async fn read_revenue(site: &Site, query: &Query, pass: &Pass) -> laravel::Result<Groups> {
    let mut sql = Sql::default();
    sql.push("SELECT ");
    select_dimensions(&mut sql, query, Source::Events, pass);
    sql.push("SUM(e.revenue), COUNT(*) FROM events e ")
        .push(visits_of(query))
        .push("WHERE e.revenue IS NOT NULL AND e.site_id = ")
        .int(site.id)
        .push(" AND e.currency = ")
        .text(&site.currency)
        .push(" AND e.at >= ")
        .int(query.range.start)
        .push(" AND e.at < ")
        .int(query.range.end);
    match pass {
        Pass::All => &mut sql,
        Pass::CustomEvents => sql.push(" AND e.name <> 'pageview'"),
        Pass::Page(name) => sql.push(" AND ").goal(name, false, Source::Events),
    };
    if !query.filters.is_empty() {
        sql.push(" AND ").filters(&query.filters, Source::Events, &query.range);
    }
    group_by(&mut sql, query.dimensions.len());

    let mut groups = Groups::new();
    for row in sql.select().await? {
        let count = query.dimensions.len();
        let sales: i64 = row.try_get(count + 1)?;
        if sales > 0 {
            let sums = Sums {
                revenue: row.try_get(count)?,
                sales,
                ..Sums::default()
            };
            add(groups.entry(key(&row, query)?).or_default(), &sums);
        }
    }

    Ok(groups)
}

/// `true` when an event of the site has an amount in the currency of the site.
pub async fn has_revenue(site: &Site) -> laravel::Result<bool> {
    let (id, currency) = (site.id, &site.currency);
    let found = db::query!(
        "SELECT 1 FROM events INDEXED BY events_site_revenue
         WHERE site_id = {id} AND revenue IS NOT NULL AND currency = {currency} LIMIT 1"
    )
    .scalar::<i64>()
    .await?;

    Ok(found.is_some())
}

/// The names of the group of a row, from its first columns.
fn key(row: &db::Row, query: &Query) -> laravel::Result<Vec<String>> {
    let mut key = Vec::with_capacity(query.dimensions.len());
    for (index, dimension) in query.dimensions.iter().enumerate() {
        let value: String = row.try_get(index)?;
        key.push(match dimension {
            Dimension::Time(unit) => query.range.label(*unit, value.parse().unwrap_or_default()),
            _ => label(dimension, value),
        });
    }

    Ok(key)
}

/// Read the rows of a statement. With `counted`, the last column has the number of all groups.
async fn groups(sql: Sql, query: &Query, counted: bool) -> laravel::Result<(Groups, Option<usize>)> {
    let mut groups = Groups::new();
    let mut total = counted.then_some(0);
    for row in sql.select().await? {
        if counted {
            total = usize::try_from(row.try_get::<i64>(query.dimensions.len() + 12)?).ok();
        }
        let mut sums = [0_i64; 12];
        for (index, sum) in sums.iter_mut().enumerate() {
            *sum = row.try_get::<Option<i64>>(query.dimensions.len() + index)?.unwrap_or(0);
        }
        // Without dimensions, SQL returns one row of zeros for an empty table.
        if sums[0] == 0 && sums[4] == 0 && sums[9] == 0 && sums[11] == 0 {
            continue;
        }
        add(groups.entry(key(&row, query)?).or_default(), &Sums::from(sums));
    }

    Ok((groups, total))
}

impl From<[i64; 12]> for Sums {
    fn from(sums: [i64; 12]) -> Self {
        let [
            visitors,
            visits,
            pageviews,
            events,
            started,
            started_pageviews,
            bounces,
            duration,
            scroll,
            scrolled,
            engaged_ms,
            engaged,
        ] = sums;

        Self {
            visitors,
            visits,
            pageviews,
            events,
            started,
            started_pageviews,
            bounces,
            duration,
            scroll,
            scrolled,
            engaged_ms,
            engaged,
            revenue: 0,
            sales: 0,
        }
    }
}

fn label(dimension: &Dimension, value: String) -> String {
    if value.is_empty() {
        dimension.empty_label().to_owned()
    } else {
        value
    }
}

/// Imported rows have the sums of one day for one dimension. They can answer a query only when the query
/// uses no other dimension.
async fn read_imported(site: &Site, query: &Query) -> laravel::Result<Groups> {
    let mut groups = Groups::new();
    let mut unit = None;
    let mut found: Vec<&Dimension> = Vec::new();
    for dimension in &query.dimensions {
        match dimension {
            Dimension::Time(Unit::Hour | Unit::Minute) => return Ok(groups),
            Dimension::Time(time) => unit = Some(*time),
            dimension => found.push(dimension),
        }
    }
    query.filters.iter().for_each(|filter| filter.dimensions(&mut found));
    if !query.range.full_days || found.iter().any(|dimension| *dimension != found[0]) {
        return Ok(groups);
    }

    let passes = match found.first() {
        Some(Dimension::Goal) if query.dimensions.contains(&Dimension::Goal) => passes(site, query).await?,
        Some(Dimension::Goal) => vec![Pass::CustomEvents, Pass::Page(String::new())],
        _ => vec![Pass::All],
    };
    for pass in passes {
        let source = if matches!(pass, Pass::Page(_)) {
            Source::ImportedPages
        } else {
            Source::Imported
        };
        let kind = match (found.first(), source) {
            (None, _) => "total",
            (Some(Dimension::Goal), Source::ImportedPages) | (Some(Dimension::Page), _) => "page",
            (Some(Dimension::Goal | Dimension::Name), _) => "event",
            (Some(Dimension::Visit(column)), _) => column,
            (Some(_), _) => return Ok(groups),
        };

        let mut sql = Sql::default();
        sql.push("SELECT ")
            .push(if unit.is_some() { "day" } else { "''" })
            .push(", ");
        match &pass {
            Pass::Page(name) => sql.text(name),
            _ => sql.push("value"),
        };
        sql.push(
            ", SUM(visitors), SUM(visits), SUM(pageviews), SUM(events), SUM(started), SUM(pageviews), SUM(bounces),
             SUM(duration), SUM(scroll_sum), SUM(scroll_n), SUM(engaged), SUM(engaged_n)
             FROM imported WHERE site_id = ",
        )
        .int(site.id)
        .push(" AND kind = ")
        .text(kind)
        .push(" AND day >= ")
        .text(query.range.first.to_string())
        .push(" AND day <= ")
        .text(query.range.last.to_string());
        if let Pass::Page(name) = &pass
            && !name.is_empty()
        {
            sql.push(" AND ").goal(name, false, source);
        }
        if !query.filters.is_empty() {
            sql.push(" AND ").filters(&query.filters, source, &query.range);
        }
        sql.push(" GROUP BY 1, 2");

        for row in sql.select().await? {
            let day: String = row.try_get(0)?;
            let value: String = row.try_get(1)?;
            let key = query
                .dimensions
                .iter()
                .map(|dimension| match (dimension, unit) {
                    (Dimension::Time(_), Some(unit)) => day
                        .parse()
                        .map_or_else(|_| day.clone(), |day| query.range.day_label(unit, day)),
                    _ => label(dimension, value.clone()),
                })
                .collect();
            let mut sums = [0_i64; 12];
            for (index, sum) in sums.iter_mut().enumerate() {
                *sum = row.try_get(index + 2)?;
            }
            add(groups.entry(key).or_default(), &Sums::from(sums));
        }
    }

    Ok(groups)
}

/// The local day of the first visit.
pub async fn first_visit_day(site: &Site) -> laravel::Result<Option<Date>> {
    let id = site.id;
    let first = db::query!("SELECT started_at FROM visits WHERE site_id = {id} ORDER BY started_at LIMIT 1")
        .scalar::<i64>()
        .await?;

    Ok(first
        .and_then(|second| laravel::time::Timestamp::from_second(second).ok())
        .map(|at| at.to_zoned_datetime(site.tz()).date()))
}

/// The first local day that has a visit or an imported row.
pub async fn first_day(site: &Site) -> laravel::Result<Option<Date>> {
    let id = site.id;
    let visit = first_visit_day(site).await?;
    let imported = db::query!("SELECT day FROM imported WHERE site_id = {id} AND kind = 'total' ORDER BY day LIMIT 1")
        .scalar::<String>()
        .await?
        .and_then(|day| day.parse().ok());

    Ok(visit.into_iter().chain(imported).min())
}

/// The visitors that sent an event in the last five minutes.
pub async fn current_visitors(site: &Site) -> laravel::Result<i64> {
    let since = laravel::now().timestamp().as_second() - 300;

    visitors_since(site, since).await
}

/// Without the index name, SQLite reads each visit of the site.
pub async fn visitors_since(site: &Site, since: i64) -> laravel::Result<i64> {
    let id = site.id;
    let count = db::query!(
        "SELECT COUNT(DISTINCT visitor) FROM visits INDEXED BY visits_site_last
         WHERE site_id = {id} AND last_at >= {since}"
    )
    .scalar::<i64>()
    .await?;

    Ok(count.unwrap_or(0))
}

pub async fn property_names(site: &Site, query: &Query) -> laravel::Result<Vec<String>> {
    let _turn = turn().await?;
    let mut sql = Sql::default();
    sql.push("SELECT prop.key, COUNT(*) FROM events e ")
        .push(visits_of(query))
        .push("JOIN json_each(e.props) prop WHERE e.props IS NOT NULL AND e.site_id = ")
        .int(site.id)
        .push(" AND e.at >= ")
        .int(query.range.start)
        .push(" AND e.at < ")
        .int(query.range.end);
    if !query.filters.is_empty() {
        sql.push(" AND ").filters(&query.filters, Source::Events, &query.range);
    }
    sql.push(" GROUP BY 1 ORDER BY 2 DESC, 1 LIMIT 50");

    sql.select().await?.iter().map(|row| row.try_get(0)).collect()
}
