use laravel::stream::TryStreamExt;
use serde::Serialize;

use super::query::Query;
use super::sql::{Source, Sql};
use crate::models::goal::{matches, visited_path};
use crate::models::{Funnel, Site};

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct Step {
    pub goal: String,
    pub visitors: usize,
}

/// Count the visitors that reach each step in order. The range and the filters come from a normal query.
pub async fn run(site: &Site, funnel: &Funnel, query: &Query) -> laravel::Result<Vec<Step>> {
    let _turn = super::turn().await?;
    let steps = &funnel.steps.0;
    let mut sql = Sql::default();
    sql.push("SELECT e.visitor, e.name, e.path FROM events e ")
        .push(super::visits_of(query))
        .push("WHERE e.site_id = ")
        .int(site.id)
        .push(" AND e.at >= ")
        .int(query.range.start)
        .push(" AND e.at < ")
        .int(query.range.end)
        .push(" AND (");
    for (index, step) in steps.iter().enumerate() {
        if index > 0 {
            sql.push(" OR ");
        }
        sql.goal(step, false, Source::Events);
    }
    sql.push(")");
    if !query.filters.is_empty() {
        sql.push(" AND ").filters(&query.filters, Source::Events, &query.range);
    }
    sql.push(" ORDER BY e.visitor, e.at, e.id");

    let mut reached = vec![0; steps.len()];
    let mut progress = (None, 0);
    // The events of a large site do not fit in the memory.
    let mut rows = sql.cursor()?;
    while let Some(row) = rows.try_next().await? {
        let visitor: i64 = row.try_get(0)?;
        let (name, path): (String, String) = (row.try_get(1)?, row.try_get(2)?);
        if progress.0 != Some(visitor) {
            progress = (Some(visitor), 0);
        }
        if steps.get(progress.1).is_some_and(|step| reaches(step, &name, &path)) {
            reached[progress.1] += 1;
            progress.1 += 1;
        }
    }

    Ok(steps
        .iter()
        .zip(reached)
        .map(|(goal, visitors)| Step {
            goal: goal.clone(),
            visitors,
        })
        .collect())
}

fn reaches(goal: &str, name: &str, path: &str) -> bool {
    match visited_path(goal) {
        Some(pattern) => name == "pageview" && matches(pattern, path),
        None => name == goal,
    }
}
