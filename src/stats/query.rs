//! The request body of a report. The API, the MCP server and the dashboard use the same body.

use laravel::time::{Timestamp, civil::Date, tz::TimeZone};
use serde::Deserialize;
use serde_json::Value;

use super::range::{Range, Unit};
use crate::models::goal::visited_path;

const MAX_ROWS: usize = 10_000;
/// The limits of one query. A guest of a public site can send queries too.
const MAX_FILTER_PARTS: usize = 300;
const MAX_INTERVALS: i64 = 50_000;
/// A query by goal reads the events one time for each page goal.
const MAX_PAGE_GOALS: usize = 20;
const MAX_DIMENSIONS: usize = 10;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Body {
    #[serde(default)]
    pub site: Option<String>,
    metrics: Vec<String>,
    period: Value,
    #[serde(default)]
    by: Vec<String>,
    #[serde(default)]
    filters: Vec<Value>,
    #[serde(default)]
    sort: Vec<String>,
    #[serde(default)]
    limit: Option<i64>,
    #[serde(default)]
    offset: i64,
    /// Add the number of all rows to the answer.
    #[serde(default)]
    count: bool,
    /// Add the label of each interval to the answer, also of the intervals with no visitors.
    #[serde(default)]
    labels: bool,
    /// `previous_period` or `year_over_year`.
    #[serde(default)]
    compare: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Include {
    pub time_labels: bool,
    pub total_rows: bool,
    pub comparison: Option<String>,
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
    Revenue,
    AverageRevenue,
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
        Value::Object(parts) => 1 + parts.values().map(count_parts).sum::<usize>(),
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
            "revenue" => Self::Revenue,
            "average_revenue" => Self::AverageRevenue,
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

    pub fn of_revenue(self) -> bool {
        matches!(self, Self::Revenue | Self::AverageRevenue)
    }
}

impl Dimension {
    fn parse(name: &str) -> Result<Self, String> {
        let error = || format!("The dimension {name} is not supported.");
        if let Some(key) = name.strip_prefix("prop:") {
            // SQLite has no escape for a quote in a JSON path.
            return if key.is_empty() || key.contains('"') {
                Err(error())
            } else {
                Ok(Self::Prop(key.to_owned()))
            };
        }
        if let Some(column) = VISIT_COLUMNS.iter().find(|column| **column == name) {
            return Ok(Self::Visit(column));
        }

        Ok(match name {
            "page" => Self::Page,
            "hostname" => Self::Hostname,
            "event" => Self::Name,
            "goal" => Self::Goal,
            "minute" => Self::Time(Unit::Minute),
            "hour" => Self::Time(Unit::Hour),
            "day" => Self::Time(Unit::Day),
            "week" => Self::Time(Unit::Week),
            "month" => Self::Time(Unit::Month),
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
    /// Reads `["country", "is", ["MX"]]`, `{"any": [...]}`, `{"all": [...]}` or `{"not": filter}`.
    pub fn parse(value: &Value) -> Result<Self, String> {
        let error = || {
            format!(
                "The filter {value} is not valid. Use [dimension, operator, values], for example [\"country\", \"is\", [\"MX\"]]."
            )
        };
        if let Value::Object(group) = value {
            let Some((key, operand)) = group.iter().next().filter(|_| group.len() == 1) else {
                return Err(error());
            };
            let list = || -> Result<Vec<Self>, String> {
                let filters = operand.as_array().filter(|filters| !filters.is_empty());
                filters.ok_or_else(error)?.iter().map(Self::parse).collect()
            };
            return match key.as_str() {
                "any" => Ok(Self::Or(list()?)),
                "all" => Ok(Self::And(list()?)),
                "not" => Ok(Self::Not(Box::new(Self::parse(operand)?))),
                _ => Err(error()),
            };
        }
        let Some([Value::String(dimension), Value::String(operator), operand]) = value.as_array().map(Vec::as_slice)
        else {
            return Err(error());
        };
        let (contains, negated) = match operator.as_str() {
            "is" => (false, false),
            "is_not" => (false, true),
            "contains" => (true, false),
            "contains_not" => (true, true),
            _ => {
                return Err(format!(
                    "The operator {operator} is not supported. Use is, is_not, contains or contains_not."
                ));
            }
        };

        let dimension = Dimension::parse(dimension)?;
        if matches!(dimension, Dimension::Time(_)) {
            return Err("A filter cannot use a dimension of time. Change the period.".to_owned());
        }
        // One value does not need a list.
        let operands = match operand {
            Value::Array(values) => values.as_slice(),
            value => std::slice::from_ref(value),
        };
        if operands.is_empty() {
            return Err(error());
        }
        let values = operands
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

    fn page_goals(&self) -> usize {
        match self {
            Self::And(filters) | Self::Or(filters) => filters.iter().map(Self::page_goals).sum(),
            Self::Not(filter) => filter.page_goals(),
            Self::Match {
                dimension: Dimension::Goal,
                values,
                ..
            } => values.iter().filter(|value| visited_path(value).is_some()).count(),
            Self::Match { .. } => 0,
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
        self.period == "all"
    }

    pub fn comparison(&self) -> Option<String> {
        self.compare.clone()
    }

    /// `true` when the answer has amounts of money. The guests of a public site cannot read them.
    pub fn wants_revenue(&self) -> bool {
        self.metrics
            .iter()
            .any(|name| Metric::parse(name).is_ok_and(Metric::of_revenue))
    }

    /// The names of the dimensions and of the metrics, in the order of a row.
    pub fn names(&self) -> (Vec<String>, Vec<String>) {
        (self.by.clone(), self.metrics.clone())
    }

    pub fn parse(self, tz: &TimeZone, now: Timestamp, earliest: Option<Date>) -> Result<Query, String> {
        let range = Range::parse(&self.period, tz, now, earliest)?;
        if self.metrics.is_empty() {
            return Err("The query must have one metric or more.".to_owned());
        }
        let metrics: Vec<Metric> = self
            .metrics
            .iter()
            .map(|name| Metric::parse(name))
            .collect::<Result<_, _>>()?;
        let dimensions: Vec<Dimension> = self
            .by
            .iter()
            .map(|name| {
                if name == "time" {
                    Ok(Dimension::Time(range.default_unit()))
                } else {
                    Dimension::parse(name)
                }
            })
            .collect::<Result<_, _>>()?;
        if has_duplicates(&self.metrics) || has_duplicates(&self.by) {
            return Err("The query has the same metric or dimension two times.".to_owned());
        }
        let limit = match self.limit {
            None => MAX_ROWS,
            Some(limit) => match usize::try_from(limit) {
                Ok(limit @ 1..=MAX_ROWS) => limit,
                _ => return Err(format!("The limit must be from 1 to {MAX_ROWS}.")),
            },
        };
        let Ok(offset) = usize::try_from(self.offset) else {
            return Err("The offset must be 0 or more.".to_owned());
        };
        if self.filters.iter().map(count_parts).sum::<usize>() > MAX_FILTER_PARTS {
            return Err("The query has too many filters.".to_owned());
        }
        if self.sort.len() > self.metrics.len() + self.by.len() {
            return Err("The query has too many sort columns.".to_owned());
        }
        if dimensions.len() > MAX_DIMENSIONS {
            return Err(format!("The query can have {MAX_DIMENSIONS} dimensions."));
        }
        for dimension in &dimensions {
            if let Dimension::Time(unit) = dimension
                && (range.end - range.start) / unit.seconds() > MAX_INTERVALS
            {
                return Err("The period is too long for this interval. Use a longer interval.".to_owned());
            }
        }
        let filters: Vec<Filter> = self.filters.iter().map(Filter::parse).collect::<Result<_, _>>()?;
        if filters.iter().map(Filter::page_goals).sum::<usize>() > MAX_PAGE_GOALS {
            return Err(format!("The filters can have {MAX_PAGE_GOALS} page goals."));
        }

        let no_visit = dimensions
            .iter()
            .any(|dimension| matches!(dimension, Dimension::Name | Dimension::Goal | Dimension::Prop(_)));
        if no_visit && metrics.iter().any(|metric| metric.of_visit()) {
            return Err("A query by event cannot have the metrics of a visit.".to_owned());
        }

        let order_by = if self.sort.is_empty() {
            match dimensions
                .iter()
                .position(|dimension| matches!(dimension, Dimension::Time(_)))
            {
                Some(index) => vec![(Column::Dimension(index), false)],
                None => vec![(Column::Metric(0), true)],
            }
        } else {
            self.sort
                .iter()
                .map(|item| {
                    let (name, descending) = match item.strip_prefix('-') {
                        Some(name) => (name, true),
                        None => (item.as_str(), false),
                    };
                    let metric = self.metrics.iter().position(|metric| metric == name);
                    let dimension = self.by.iter().position(|dimension| dimension == name);
                    let column = metric.map(Column::Metric).or(dimension.map(Column::Dimension));
                    let column = column
                        .ok_or_else(|| format!("Add {name} to the metrics or to the dimensions to sort by it."))?;
                    Ok((column, descending))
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
            include: Include {
                time_labels: self.labels,
                total_rows: self.count,
                comparison: self.compare,
            },
        })
    }
}
