//! Compiles the dimensions and the filters of a query to SQL. All text from a request goes into a bound parameter.

use std::time::Instant;

use laravel::db::{self, Row};
use laravel::stream::Stream;
use laravel::task;

use super::query::{Dimension, Filter};
use super::range::Range;
use crate::models::goal::{glob, visited_path};

/// The table that a statement reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// `events e`, joined with `visits v` when necessary.
    Events,
    /// `visits v`. A page is the entry page of the visit.
    Visits,
    /// `imported`, with rows of one dimension.
    Imported,
    /// `imported`, with rows of pages. Goals match only paths.
    ImportedPages,
}

enum Bind {
    Int(i64),
    Text(String),
}

#[derive(Default)]
pub struct Sql {
    text: String,
    binds: Vec<Bind>,
}

impl Sql {
    pub fn push(&mut self, text: &str) -> &mut Self {
        self.text.push_str(text);
        self
    }

    pub fn int(&mut self, value: i64) -> &mut Self {
        self.binds.push(Bind::Int(value));
        self.push("?")
    }

    pub fn text(&mut self, value: impl Into<String>) -> &mut Self {
        self.binds.push(Bind::Text(value.into()));
        self.push("?")
    }

    fn statement(self) -> laravel::Result<db::Query<'static>> {
        let connection = db::default_connection()?;
        let mut query = connection.query(db::AssertSqlSafe(self.text));
        for bind in self.binds {
            query = match bind {
                Bind::Int(value) => query.bind(value),
                Bind::Text(value) => query.bind(value),
            };
        }

        Ok(query)
    }

    pub async fn select(self) -> laravel::Result<Vec<Row>> {
        self.statement()?.select().await
    }

    /// The rows one by one.
    pub fn cursor(self) -> laravel::Result<impl Stream<Item = laravel::Result<Row>> + Send + Unpin> {
        Ok(self.statement()?.cursor())
    }

    pub async fn insert(self) -> laravel::Result<()> {
        self.statement()?.insert().await?;

        Ok(())
    }

    pub async fn delete(self) -> laravel::Result<u64> {
        self.statement()?.delete().await
    }

    pub fn dimension(&mut self, dimension: &Dimension, source: Source, range: &Range) -> &mut Self {
        match (dimension, source) {
            (Dimension::Time(unit), Source::Events) => self.push(&range.bucket_sql(*unit, "e.at")),
            (Dimension::Time(unit), Source::Visits) => self.push(&range.bucket_sql(*unit, "v.started_at")),
            (_, Source::Imported | Source::ImportedPages) => self.push("value"),
            (Dimension::Visit(column), _) => self.push("v.").push(column),
            (Dimension::Page, Source::Events) => self.push("e.path"),
            (Dimension::Page, Source::Visits) => self.push("v.entry_page"),
            (Dimension::Hostname, Source::Events) => self.push("e.hostname"),
            (Dimension::Hostname, Source::Visits) => self.push("v.hostname"),
            (Dimension::Name | Dimension::Goal, _) => self.push("e.name"),
            (Dimension::Prop(key), _) => self
                .push("ifnull(json_extract(e.props, ")
                .text(format!("$.\"{key}\""))
                .push("), '')"),
        }
    }

    pub fn filters(&mut self, filters: &[Filter], source: Source, range: &Range) -> &mut Self {
        self.join(filters, " AND ", source, range)
    }

    fn join(&mut self, filters: &[Filter], separator: &str, source: Source, range: &Range) -> &mut Self {
        self.push("(");
        for (index, filter) in filters.iter().enumerate() {
            if index > 0 {
                self.push(separator);
            }
            self.filter(filter, source, range);
        }
        self.push(")")
    }

    fn filter(&mut self, filter: &Filter, source: Source, range: &Range) -> &mut Self {
        match filter {
            Filter::And(filters) => self.join(filters, " AND ", source, range),
            Filter::Or(filters) => self.join(filters, " OR ", source, range),
            Filter::Not(filter) => self.push("NOT ").filter(filter, source, range),
            Filter::Match {
                dimension,
                contains,
                negated,
                values,
            } => {
                if *negated {
                    self.push("NOT ");
                }
                self.push("(");
                for (index, value) in values.iter().enumerate() {
                    if index > 0 {
                        self.push(" OR ");
                    }
                    if *dimension == Dimension::Goal {
                        self.goal(value, *contains, source);
                    } else if *contains {
                        self.push("instr(lower(").dimension(dimension, source, range);
                        self.push("), lower(").text(value).push(")) > 0");
                    } else {
                        self.dimension(dimension, source, range).push(" = ").text(value);
                    }
                }
                self.push(")")
            }
        }
    }

    /// The condition for one goal: a custom event, or a page view of a path.
    pub fn goal(&mut self, goal: &str, contains: bool, source: Source) -> &mut Self {
        let path = visited_path(goal);
        match source {
            Source::Events | Source::Visits => match path {
                Some(path) => self
                    .push("(e.name = 'pageview' AND e.path GLOB ")
                    .text(glob(path))
                    .push(")"),
                None if contains => self
                    .push("(e.name <> 'pageview' AND instr(lower(e.name), lower(")
                    .text(goal)
                    .push(")) > 0)"),
                None => self.push("e.name = ").text(goal),
            },
            Source::ImportedPages => match path {
                Some(path) => self.push("value GLOB ").text(glob(path)),
                None => self.push("0"),
            },
            Source::Imported => match path {
                Some(_) => self.push("0"),
                None if contains => self.push("instr(lower(value), lower(").text(goal).push(")) > 0"),
                None => self.push("value = ").text(goal),
            },
        }
    }
}

/// Delete the rows of a condition in small steps. `key` has the columns of the primary key. The events of the visitors
/// get the write lock between two steps.
pub async fn delete_in_steps(table: &str, key: &str, condition: impl Fn(&mut Sql)) -> laravel::Result<()> {
    loop {
        let step = Instant::now();
        let mut sql = Sql::default();
        sql.push(&format!(
            "DELETE FROM {table} WHERE ({key}) IN (SELECT {key} FROM {table} WHERE "
        ));
        condition(&mut sql);
        sql.push(" LIMIT 5000)");
        if sql.delete().await? == 0 {
            return Ok(());
        }
        task::sleep(step.elapsed()).await;
    }
}
