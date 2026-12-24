//! The request body of the Plausible Stats API v2.

use laravel::time::{Timestamp, civil::Date, tz::TimeZone};
use serde::Deserialize;
use serde_json::Value;

use super::range::{Range, Unit};

const MAX_ROWS: usize = 10_000;
/// The limits of one query. A guest of a public site can send queries too.
const MAX_FILTER_PARTS: usize = 300;
const MAX_INTERVALS: i64 = 50_000;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Body {
    #[serde(default)]
    pub site_id: Option<String>,
    metrics: Vec<String>,
    date_range: Value,
    #[serde(default)]
    dimensions: Vec<String>,
    #[serde(default)]
    filters: Vec<Value>,
    #[serde(default)]
    order_by: Vec<(String, String)>,
    #[serde(default)]
    include: Include,
    #[serde(default)]
    pagination: Pagination,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Include {
    pub time_labels: bool,
    pub total_rows: bool,
    /// `previous_period` or `year_over_year`. This field is an extension for the dashboard.
    pub comparison: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
struct Pagination {
    limit: Option<i64>,
    offset: i64,
}

#[derive(Clone, Debug)]
pub struct Query {
    pub metrics: Vec<Metric>,
    pub range: Range,
    pub dimensions: Vec<Dimension>,
    pub filters: Vec<Filter>,
    pub order_by: Vec<(Column, bool)>,
    pub limit: usize,
    pub offset: usize,
    pub include: Include,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Metric {
    Visitors,
    Visits,
    Pageviews,
    ViewsPerVisit,
    BounceRate,
    VisitDuration,
    Events,
    ScrollDepth,
    TimeOnPage,
    Percentage,
    ConversionRate,
    GroupConversionRate,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Dimension {
    /// A column of `visits`.
    Visit(&'static str),
    Page,
    Hostname,
    Name,
    Goal,
    Prop(String),
    Time(Unit),
}

/// An index into the metrics or the dimensions of the query. In `order_by`, `true` means descending.
#[derive(Clone, Copy, Debug)]
pub enum Column {
    Metric(usize),
    Dimension(usize),
}

#[derive(Clone, Debug)]
pub enum Filter {
    And(Vec<Self>),
    Or(Vec<Self>),
    Not(Box<Self>),
    Match {
        dimension: Dimension,
        contains: bool,
        negated: bool,
        values: Vec<String>,
    },
}

pub const VISIT_COLUMNS: &[&str] = &[
    "channel",
    "source",
    "referrer",
    "utm_source",
    "utm_medium",
    "utm_campaign",
    "utm_content",
    "utm_term",
    "entry_page",
    "exit_page",
    "country",
    "region",
    "city",
    "device",
    "browser",
    "browser_version",
    "os",
    "os_version",
];

/// The message for a body that does not match. The position in the JSON does not help, because clients write one line.
pub fn explain(error: &serde_json::Error) -> String {
    let text = error.to_string();
    let reason = text.split(" at line ").next().unwrap_or_default();
    if error.is_data() {
        format!("The query is not valid: {reason}.")
    } else {
        format!("The body is not valid JSON: {reason}.")
    }
}

fn has_duplicates(names: &[String]) -> bool {
    let mut sorted: Vec<&String> = names.iter().collect();
    sorted.sort_unstable();
    sorted.windows(2).any(|pair| pair[0] == pair[1])
}

fn count_parts(filter: &Value) -> usize {
    match filter {
        Value::Array(parts) => 1 + parts.iter().map(count_parts).sum::<usize>(),
        _ => 1,
    }
}

impl Metric {
    fn parse(name: &str) -> Result<Self, String> {
        Ok(match name {
            "visitors" => Self::Visitors,
            "visits" => Self::Visits,
            "pageviews" => Self::Pageviews,
            "views_per_visit" => Self::ViewsPerVisit,
            "bounce_rate" => Self::BounceRate,
            "visit_duration" => Self::VisitDuration,
            "events" => Self::Events,
            "scroll_depth" => Self::ScrollDepth,
            "time_on_page" => Self::TimeOnPage,
            "percentage" => Self::Percentage,
            "conversion_rate" => Self::ConversionRate,
            "group_conversion_rate" => Self::GroupConversionRate,
            _ => return Err(format!("The metric {name} is not supported.")),
        })
    }

    /// Metrics that only a full visit has.
    pub fn of_visit(self) -> bool {
        matches!(self, Self::BounceRate | Self::VisitDuration | Self::ViewsPerVisit)
    }

    pub fn of_reading(self) -> bool {
        matches!(self, Self::ScrollDepth | Self::TimeOnPage)
    }
}

impl Dimension {
    fn parse(name: &str) -> Result<Self, String> {
        let error = || format!("The dimension {name} is not supported.");
        if let Some(key) = name.strip_prefix("event:props:") {
            // SQLite has no escape for a quote in a JSON path.
            return if key.is_empty() || key.contains('"') {
                Err(error())
            } else {
                Ok(Self::Prop(key.to_owned()))
            };
        }
        if let Some(name) = name.strip_prefix("visit:") {
            let column = VISIT_COLUMNS.iter().find(|column| **column == name);
            return column.map(|column| Self::Visit(column)).ok_or_else(error);
        }

        Ok(match name {
            "event:page" => Self::Page,
            "event:hostname" => Self::Hostname,
            "event:name" => Self::Name,
            "event:goal" => Self::Goal,
            "time:minute" => Self::Time(Unit::Minute),
            "time:hour" => Self::Time(Unit::Hour),
            "time:day" => Self::Time(Unit::Day),
            "time:week" => Self::Time(Unit::Week),
            "time:month" => Self::Time(Unit::Month),
            _ => return Err(error()),
        })
    }

    pub fn of_event(&self) -> bool {
        !matches!(self, Self::Visit(_) | Self::Time(_))
    }

    /// The text for rows with no value.
    pub fn empty_label(&self) -> &'static str {
        match self {
            Self::Visit("source" | "referrer") => "Direct / None",
            Self::Prop(_) => "(none)",
            _ => "(not set)",
        }
    }
}

impl Query {
    /// An event has no country or source, so some queries of the events also need the visits.
    pub fn uses_visits(&self) -> bool {
        let of_visit = |dimension: &Dimension| matches!(dimension, Dimension::Visit(_));

        self.dimensions.iter().any(of_visit) || self.filters.iter().any(|filter| filter.uses(of_visit))
    }
}

impl Filter {
    pub fn parse(value: &Value) -> Result<Self, String> {
        let error = || format!("The filter {value} is not supported.");
        let parts = value.as_array().ok_or_else(error)?;
        let operator = parts.first().and_then(Value::as_str).ok_or_else(error)?;
        let operand = parts.get(1).ok_or_else(error)?;

        let (contains, negated) = match operator {
            "and" | "or" => {
                let filters = operand
                    .as_array()
                    .filter(|filters| !filters.is_empty())
                    .ok_or_else(error)?
                    .iter()
                    .map(Self::parse)
                    .collect::<Result<_, _>>()?;
                return Ok(if operator == "and" {
                    Self::And(filters)
                } else {
                    Self::Or(filters)
                });
            }
            "not" => return Ok(Self::Not(Box::new(Self::parse(operand)?))),
            "is" => (false, false),
            "is_not" => (false, true),
            "contains" => (true, false),
            "contains_not" => (true, true),
            _ => return Err(error()),
        };

        let dimension = Dimension::parse(operand.as_str().ok_or_else(error)?)?;
        if matches!(dimension, Dimension::Time(_)) {
            return Err(error());
        }
        let values = parts
            .get(2)
            .and_then(Value::as_array)
            .filter(|values| !values.is_empty())
            .ok_or_else(error)?
            .iter()
            .map(|value| {
                let text = value.as_str().ok_or_else(error)?;
                Ok(if !contains && text == dimension.empty_label() {
                    String::new()
                } else {
                    text.to_owned()
                })
            })
            .collect::<Result<_, String>>()?;

        Ok(Self::Match {
            dimension,
            contains,
            negated,
            values,
        })
    }

    pub fn dimensions<'a>(&'a self, found: &mut Vec<&'a Dimension>) {
        match self {
            Self::And(filters) | Self::Or(filters) => filters.iter().for_each(|filter| filter.dimensions(found)),
            Self::Not(filter) => filter.dimensions(found),
            Self::Match { dimension, .. } => found.push(dimension),
        }
    }

    pub fn uses(&self, test: impl Fn(&Dimension) -> bool) -> bool {
        let mut found = Vec::new();
        self.dimensions(&mut found);
        found.into_iter().any(test)
    }
}

impl Body {
    /// `true` when the range needs the first day with data.
    pub fn wants_all(&self) -> bool {
        self.date_range == "all"
    }

    pub fn parse(self, tz: &TimeZone, now: Timestamp, earliest: Option<Date>) -> Result<Query, String> {
        let range = Range::parse(&self.date_range, tz, now, earliest)?;
        if self.metrics.is_empty() {
            return Err("The query must have one metric or more.".to_owned());
        }
        let metrics: Vec<Metric> = self
            .metrics
            .iter()
            .map(|name| Metric::parse(name))
            .collect::<Result<_, _>>()?;
        let dimensions: Vec<Dimension> = self
            .dimensions
            .iter()
            .map(|name| {
                if name == "time" {
                    Ok(Dimension::Time(range.default_unit()))
                } else {
                    Dimension::parse(name)
                }
            })
            .collect::<Result<_, _>>()?;
        if has_duplicates(&self.metrics) || has_duplicates(&self.dimensions) {
            return Err("The query has the same metric or dimension two times.".to_owned());
        }
        let limit = match self.pagination.limit {
            None => MAX_ROWS,
            Some(limit @ 1..) => usize::try_from(limit).unwrap_or(MAX_ROWS).min(MAX_ROWS),
            Some(_) => return Err("The pagination.limit must be 1 or more.".to_owned()),
        };
        let Ok(offset) = usize::try_from(self.pagination.offset) else {
            return Err("The pagination.offset must be 0 or more.".to_owned());
        };
        if self.filters.iter().map(count_parts).sum::<usize>() > MAX_FILTER_PARTS {
            return Err("The query has too many filters.".to_owned());
        }
        if self.order_by.len() > self.metrics.len() + self.dimensions.len() {
            return Err("The query has too many order_by columns.".to_owned());
        }
        for dimension in &dimensions {
            if let Dimension::Time(unit) = dimension
                && (range.end - range.start) / unit.seconds() > MAX_INTERVALS
            {
                return Err("The date_range is too long for this interval.".to_owned());
            }
        }
        let filters: Vec<Filter> = self.filters.iter().map(Filter::parse).collect::<Result<_, _>>()?;

        let no_visit = dimensions
            .iter()
            .any(|dimension| matches!(dimension, Dimension::Name | Dimension::Goal | Dimension::Prop(_)));
        if no_visit && metrics.iter().any(|metric| metric.of_visit()) {
            return Err("A query by event cannot have the metrics of a visit.".to_owned());
        }

        let order_by = if self.order_by.is_empty() {
            match dimensions
                .iter()
                .position(|dimension| matches!(dimension, Dimension::Time(_)))
            {
                Some(index) => vec![(Column::Dimension(index), false)],
                None => vec![(Column::Metric(0), true)],
            }
        } else {
            self.order_by
                .iter()
                .map(|(name, direction)| {
                    let metric = self
                        .metrics
                        .iter()
                        .position(|metric| metric == name)
                        .map(Column::Metric);
                    let dimension = self.dimensions.iter().position(|dimension| dimension == name);
                    let column = metric.or(dimension.map(Column::Dimension));
                    let column = column.ok_or_else(|| format!("The query cannot order by {name}."))?;
                    match direction.as_str() {
                        "asc" => Ok((column, false)),
                        "desc" => Ok((column, true)),
                        _ => Err(format!("The order direction {direction} is not valid.")),
                    }
                })
                .collect::<Result<_, String>>()?
        };

        Ok(Query {
            metrics,
            range,
            dimensions,
            filters,
            order_by,
            limit,
            offset,
            include: self.include,
        })
    }
}
